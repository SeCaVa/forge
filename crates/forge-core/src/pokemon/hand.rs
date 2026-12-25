//! The person's Pokémon as they end up being drawn: as their look says, or as the person has drawn them by hand, point
//! by point.

use super::*;
use crate::drawings::art::Ink;
use crate::drawings::mons::{self, frames, moves, poses};
use crate::drawings::sheet::{cut, paste, sixteen, Sheet};
use crate::drawings::{Body, Colours, Opened};
use crate::pokeart::{points_of, write_print, Points, SIDE, SMALL};

/// What the engine's macro puts before the name of a footprint.
pub(crate) const FOOTPRINT: &str = "gMonFootprint_";
/// The side of a footprint.
pub(crate) const PRINT: usize = 16;

/// Instead of one of the lists of the game: a small one is painted with colours of its own.
pub(super) const OWN_COLOURS: usize = 6;

/// What the person has drawn by hand of one of theirs.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hand {
    /// In a battle, from the front and from behind.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub battle: bool,
    /// In the menus: the list of the game it was painted with, or [`OWN_COLOURS`]. Its colours are in its picture.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<usize>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub footprint: bool,
    /// On the maps.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub follow: bool,
}

impl Hand {
    pub(super) fn nothing(&self) -> bool {
        *self == Hand::default()
    }
}

/// Which of the drawings of a Pokémon.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Which {
    /// In a battle: from the front, from behind and with its other colours.
    Battle,
    /// The same of the females, when they are not like the males.
    Female,
    /// In the menus.
    Icon,
    IconFemale,
    Footprint,
    /// On the maps: the one that walks behind the hero.
    Follow,
    FollowFemale,
}

impl Which {
    pub(crate) const ALL: [Which; 7] = [
        Which::Battle,
        Which::Female,
        Which::Icon,
        Which::IconFemale,
        Which::Footprint,
        Which::Follow,
        Which::FollowFemale,
    ];

    /// It has a list of colours of its own, and another for the shiny one.
    pub(crate) fn coated(self) -> bool {
        matches!(self, Which::Battle | Which::Female | Which::Follow | Which::FollowFemale)
    }
}

/// How one of the person's is drawn in the game.
pub(super) struct Last {
    /// Two poses, one over the other, unless the one it is like only has one.
    pub front: Indexed,
    pub back: Indexed,
    pub colours: Vec<[u8; 3]>,
    pub shiny: Vec<[u8; 3]>,
    /// As it is painted: the game shows it with the list that looks the most like it.
    pub icon: Points,
    /// The picture of its footprint, if it is not the one of the other.
    pub footprint: Option<Vec<u8>>,
}

/// The files of what is drawn by hand.
struct Mine {
    front: String,
    back: String,
    colours: String,
    shiny: String,
    icon: String,
    footprint: String,
    follow: String,
    follow_colours: [String; 2],
}

fn mine(id: &str) -> Mine {
    let of = |file: &str| format!("{DRAWINGS}/{}/dibujo/{file}", id.to_lowercase());
    Mine {
        front: of("delante.png"),
        back: of("detras.png"),
        colours: of("normal.pal"),
        shiny: of("variocolor.pal"),
        icon: of("icono.png"),
        footprint: of("huella.png"),
        follow: of("andando.png"),
        follow_colours: ["andando_normal.pal", "andando_variocolor.pal"].map(of),
    }
}

/// The name of any of the footprints the engine has.
pub(super) fn any_footprint(pictures: &str) -> Option<String> {
    let mut all = pictures.match_indices(FOOTPRINT).map(|(at, _)| &pictures[at..]);
    let named = |text: &str| {
        let end = text.find(|c| !is_word(c))?;
        text[end..].starts_with("[]").then(|| text[..end].to_string())
    };
    all.find_map(named)
}

/// What an entry says of where a drawing is, now that it is another one: its feet stay where they were, and so does
/// the shadow under them. `front`: the one the shadow goes with.
pub(crate) fn fitted(r: &Reader, entry: &[Part], front: bool, old: &Indexed, new: &Indexed) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let (Some((left, was)), Some((now_left, now))) = (pokeart::place(old), pokeart::place(new)) else { return out };
    let side = if front { "front" } else { "back" };
    if rounded(was) != rounded(now) {
        out.push((format!("{side}PicSize"), size_of(now)));
    }
    let down = now.below as i64 - was.below as i64;
    if down != 0 {
        let field = format!("{side}PicYOffset");
        let below = r.number(entry, &field).unwrap_or(0) as i64 + down;
        out.push((field, below.clamp(0, SIDE as i64).to_string()));
    }
    let said = entry.iter().find(|p| p.name == "SHADOW" && front).map(shadow_of).unwrap_or_default();
    let number = |n: usize| r.defs.number(said.get(n)?);
    if let (Some(x), Some(y)) = (number(0), number(1)) {
        // Twice the middle, to round only once.
        let aside = ((2 * now_left + now.w) as i64 - (2 * left + was.w) as i64) / 2;
        let put = |out: &mut Vec<(String, String)>, n: usize, was: i64, now: i64| {
            if was != now {
                out.push((SHADOW[n].to_string(), now.clamp(-128, 127).to_string()));
            }
        };
        put(&mut out, 0, x, x + aside);
        put(&mut out, 1, y, y - down);
        if shadow_size(was) != shadow_size(now) {
            out.push((SHADOW[2].to_string(), shadow_size(now).to_string()));
        }
    }
    out
}

/// The game counts these eight by eight.
fn rounded(p: Place) -> (usize, usize) {
    (p.w.div_ceil(8), p.h.div_ceil(8))
}

pub(crate) fn size_of(p: Place) -> String {
    format!("MON_COORDS_SIZE({}, {})", p.w, p.h)
}

/// As the engine's own drawings of its size have it.
fn shadow_size(p: Place) -> &'static str {
    match p.w {
        0..=40 => "SHADOW_SIZE_S",
        41..=56 => "SHADOW_SIZE_M",
        _ => "SHADOW_SIZE_L",
    }
}

/// The first pose, or the first two, of a drawing.
fn stacked(poses: &[Vec<u8>], side: usize, colours: &[[u8; 3]]) -> Indexed {
    let mut img =
        Indexed { w: side, h: side * poses.len(), px: vec![0; side * side * poses.len()], colours: colours.to_vec() };
    for (n, pose) in poses.iter().enumerate() {
        paste(&mut img, (0, n * side), side, pose);
    }
    img
}

fn unstacked(img: &Indexed, side: usize) -> Vec<Vec<u8>> {
    (0..img.h / side).map(|n| cut(img, (0, n * side), (side, side))).collect()
}

/// How one of the person's goes about on the maps.
pub(super) struct Going {
    pub body: Body,
    pub sheet: Sheet,
    /// The name of the picture of the one it is like.
    pub picture: String,
}

impl Reader<'_> {
    /// How one of the person's goes about on the maps, or `None` if the one it is like does not.
    pub(super) fn going(&mut self, m: &Monster) -> Result<Option<Going>> {
        let Some((mut body, picture)) = mons::going(self, &m.base)? else { return Ok(None) };
        let mut sheet = body.art.sheet(&self.files, false)?;
        let of = mine(&m.id);
        if m.hand.follow {
            // Another one it is like may be bigger, or have more poses: then the person's is no use any more.
            let (own, other) = (self.indexed(&of.follow)?, self.indexed(&body.art.files[0])?);
            if (own.w, own.h) == (other.w, other.h) {
                let [normal, shiny] = of.follow_colours;
                body.art.files = vec![of.follow];
                body.art.ink = Ink::Own { normal, shiny: Some(shiny), engine: None };
                body.art.mine = true;
                sheet = body.art.sheet(&self.files, false)?;
            }
        }
        if let (Look::Dyed { turn, shiny }, false) = (&m.look, body.art.mine) {
            let was = sheet.colours.clone();
            sheet.shiny = Some(pokeart::turned_list(&was, *shiny));
            sheet.colours = pokeart::turned_list(&was, *turn);
        }
        Ok(Some(Going { body, sheet, picture }))
    }

    fn indexed(&self, rel: &str) -> Result<Indexed> {
        read_indexed(&self.files.bytes(rel)?, rel)
    }

    /// How one of the person's is drawn, in the end.
    pub(super) fn last(&mut self, m: &Monster) -> Result<Last> {
        let of = mine(&m.id);
        let mut out = if m.hand.battle {
            let (front, back) = (self.indexed(&of.front)?, self.indexed(&of.back)?);
            let (colours, shiny) = (self.colours(&of.colours)?, self.colours(&of.shiny)?);
            let icon = pokeart::icon_of(&front, &colours)?;
            Last { front, back, colours, shiny, icon, footprint: None }
        } else {
            self.by_look(m)?
        };
        if m.hand.icon.is_some() {
            let picture = self.indexed(&of.icon)?;
            out.icon = points_of(&picture, &picture.colours);
        }
        if m.hand.footprint {
            out.footprint = Some(self.files.bytes(&of.footprint)?);
        }
        Ok(out)
    }

    fn by_look(&mut self, m: &Monster) -> Result<Last> {
        if let Look::Own { shiny, back } = m.look {
            let [of_front, of_back] = drawings(&m.id);
            let back = if back { self.files.maybe(&of_back)? } else { None };
            let art = pokeart::art(&self.files.bytes(&of_front)?, back.as_deref())?;
            let icon = pokeart::icon_of(&art.front, &art.colours)?;
            let shiny = pokeart::turned_list(&art.colours, shiny);
            return Ok(Last { front: art.front, back: art.back, colours: art.colours, shiny, icon, footprint: None });
        }
        let entry = self.entry(&m.base)?;
        let d = self.drawn(&entry)?;
        let (colours, shiny, icon) = match m.look {
            Look::Dyed { turn, shiny } => {
                let turned = |turn| pokeart::turned_list(&d.colours, turn);
                (turned(turn), turned(shiny), pokeart::icon_turned(&d.icon, &d.icon_colours, turn))
            }
            _ => (d.colours, d.shiny, points_of(&d.icon, &d.icon_colours)),
        };
        Ok(Last { front: d.front, back: d.back, colours, shiny, icon, footprint: None })
    }

    /// What the entry of one with a drawing of its own says of where it is and how it moves.
    pub(super) fn placed(&mut self, m: &Monster, entry: &[Part], d: &Last) -> Result<Vec<Part>> {
        let mut out = Vec::new();
        if let Look::Own { .. } = m.look {
            let whole = Place { w: SIDE, h: SIDE, below: 0 };
            let of = |img: &Indexed| pokeart::place(img).map_or(whole, |(_, p)| p);
            let (front, back) = (of(&d.front), of(&d.back));
            out.push(Part::field("frontPicSize", size_of(front)));
            out.push(Part::field("frontPicYOffset", front.below));
            out.push(Part::field("backPicSize", size_of(back)));
            out.push(Part::field("backPicYOffset", back.below));
            // Whether it flies is as in the other. Its shadow, where the engine's own drawings of its size have it.
            let up = self.number(entry, "enemyMonElevation").unwrap_or(0) as i32;
            let y = 13 - front.below as i32 + up;
            let text = format!("SHADOW(0, {y}, {})", shadow_size(front));
            out.push(Part { name: "SHADOW".to_string(), text });
        } else {
            let was = self.drawn(entry)?;
            let mut again = fitted(self, entry, true, &was.front, &d.front);
            again.extend(fitted(self, entry, false, &was.back, &d.back));
            let names: Vec<&str> =
                again.iter().map(|(f, _)| if SHADOW.contains(&&**f) { "SHADOW" } else { f }).collect();
            let whole = said_again(entry.to_vec(), &again.iter().cloned().collect());
            out.extend(whole.into_iter().filter(|p| names.contains(&p.name.as_str())));
        }
        // One that only had a pose does not move: with two, it does.
        let poses = unstacked(&d.front, SIDE);
        if poses.len() > 1 && poses[0] != poses[1] && frames(self, entry)?.is_none() {
            out.push(Part::field("frontAnimFrames", "sAnims_TwoFramePlaceHolder"));
        }
        Ok(out)
    }
}

/// The one of the person's the engine calls that.
fn whose(all: &[Monster], species: &str) -> Result<usize> {
    let at = all.iter().position(|m| constant(&m.id) == species);
    at.ok_or_else(|| ForgeError::new("pokemon_file", species))
}

/// Its small one, as it is painted.
pub(crate) fn icon_of(host: &Host, root: &str, species: &str) -> Result<Sheet> {
    let (front, colours) = front_of(host, root, species)?;
    Ok(small(&pokeart::painted(&pokeart::icon_of(&front, &colours)?)))
}

/// The small one as a drawing to paint on, with colours of its own.
fn small(picture: &Indexed) -> Sheet {
    Sheet::of(SMALL, SMALL, &unstacked(picture, SMALL), &picture.colours)
}

/// How it looks from the front in a battle, with its colours.
fn front_of(host: &Host, root: &str, species: &str) -> Result<(Indexed, Vec<[u8; 3]>)> {
    let all = load(host, root)?;
    let d = Reader::new(host, root)?.last(&all[whose(&all, species)?])?;
    Ok((d.front, d.colours))
}

/// Opens a drawing of one of the person's Pokémon.
pub(crate) fn drawing(host: &Host, root: &str, species: &str, which: Which) -> Result<Opened> {
    let all = load(host, root)?;
    let m = &all[whose(&all, species)?];
    let mut r = Reader::new(host, root)?;
    let d = r.last(m)?;
    let mut out = Opened {
        sheet: Sheet::of(SIDE, SIDE, &[], &d.colours),
        poses: Vec::new(),
        moves: Vec::new(),
        colours: Colours::Free,
        lists: Vec::new(),
        same: Vec::new(),
        tinted: Vec::new(),
        changed: false,
        recoloured: false,
        reduced: false,
        floors: Vec::new(),
        film: None,
    };
    match which {
        Which::Battle => {
            let mut all = unstacked(&d.front, SIDE);
            // The one it is like may have only one: there is always room for the other.
            all.truncate(2);
            if all.len() == 1 {
                all.push(all[0].clone());
            }
            all.extend(unstacked(&d.back, SIDE).into_iter().take(1));
            out.poses = poses(&["front", "front", "back"][3 - all.len()..]);
            let mut entry = r.own_motion(m, true)?;
            entry.extend(r.entry(&m.base)?);
            out.moves = moves("front", Some(frames(&r, &entry)?.unwrap_or_default()));
            out.sheet = Sheet { shiny: Some(sixteen(&d.shiny)), ..Sheet::of(SIDE, SIDE, &all, &d.colours) };
            out.changed = m.hand.battle;
        }
        Which::Icon => {
            // One drawn by hand has its colours where the person left them.
            let picture = match m.hand.icon {
                Some(_) => r.indexed(&mine(&m.id).icon)?,
                None => pokeart::painted(&d.icon),
            };
            out.sheet = small(&picture);
            out.poses = poses(&vec!["icon"; out.sheet.poses.len()]);
            out.moves = moves("icon", None);
            out.changed = m.hand.icon.is_some();
        }
        Which::Footprint => {
            let picture = match d.footprint {
                Some(bytes) => Some(read_indexed(&bytes, FOOTPRINT)?),
                None => crate::drawings::mons::footprint(&mut r, &m.base)?,
            };
            let points = picture.map_or(vec![0; PRINT * PRINT], |img| cut(&img, (0, 0), (PRINT, PRINT)));
            out.poses = poses(&["footprint"]);
            out.colours = Colours::Print;
            out.sheet = Sheet::of(PRINT, PRINT, &[points], &crate::drawings::art::PRINT);
            out.changed = m.hand.footprint;
        }
        Which::Follow => {
            let g = r.going(m)?.ok_or_else(|| ForgeError::new("pokemon_file", species))?;
            out.changed = g.body.art.mine;
            (out.sheet, out.poses, out.moves) = (g.sheet, g.body.poses, g.body.moves);
        }
        Which::Female | Which::IconFemale | Which::FollowFemale => {
            return Err(ForgeError::new("pokemon_file", species));
        }
    }
    Ok(out)
}

/// Which drawings there are of one of the person's Pokémon.
pub(crate) fn whose_parts(host: &Host, root: &str, species: &str) -> Result<Vec<Which>> {
    let all = load(host, root)?;
    let m = &all[whose(&all, species)?];
    let mut out = vec![Which::Battle, Which::Icon, Which::Footprint];
    if mons::going(&mut Reader::new(host, root)?, &m.base)?.is_some() {
        out.push(Which::Follow);
    }
    Ok(out)
}

/// Leaves a drawing of one of the person's Pokémon like that, or as its look says.
pub(crate) fn draw(host: &Host, root: &str, species: &str, which: Which, sheet: Option<&Sheet>) -> Result<()> {
    let f = files(host, root);
    let mut all = load(host, root)?;
    let at = whose(&all, species)?;
    let of = mine(&all[at].id);
    if let Some(sheet) = sheet {
        let now = drawing(host, root, species, which)?;
        let points = sheet.points()?;
        let shape = |s: &Sheet| (s.width, s.height, s.poses.len());
        if shape(sheet) != shape(&now.sheet) || sheet.list.is_some_and(|n| n >= now.lists.len()) {
            return Err(ForgeError::new("drawing_bad", format!("{:?}", shape(sheet))));
        }
        if sheet.same(&now.sheet) {
            return Ok(());
        }
        let drawn = |poses: &[Vec<u8>], side| pokeart::write_sprite(&stacked(poses, side, &sheet.colours));
        match which {
            Which::Battle => {
                f.write(&of.front, &drawn(&points[..points.len() - 1], SIDE)?)?;
                f.write(&of.back, &drawn(&points[points.len() - 1..], SIDE)?)?;
                f.write(&of.colours, &write_colours(&sheet.colours))?;
                f.write(&of.shiny, &write_colours(sheet.shiny.as_ref().unwrap_or(&sheet.colours)))?;
            }
            Which::Footprint => f.write(&of.footprint, &write_print(&stacked(&points, PRINT, &sheet.colours))?)?,
            Which::Follow => {
                let g = Reader::new(host, root)?.going(&all[at])?;
                let mut art = g.ok_or_else(|| ForgeError::new("pokemon_file", species))?.body.art;
                if !art.mine {
                    // The first time, in the picture of the one it is like: each pose goes in its place.
                    let [normal, shiny] = of.follow_colours;
                    f.write(&of.follow, &f.bytes(&art.files[0])?)?;
                    f.write(&normal, &write_colours(&sheet.colours))?;
                    art.files = vec![of.follow];
                    art.ink = Ink::Own { normal, shiny: Some(shiny), engine: None };
                    art.mine = true;
                }
                art.save(&f, sheet)?;
            }
            _ => f.write(&of.icon, &drawn(&points, SMALL)?)?,
        }
    }
    let hand = &mut all[at].hand;
    match which {
        Which::Battle => hand.battle = sheet.is_some(),
        Which::Icon => hand.icon = sheet.map(|_| OWN_COLOURS),
        Which::Footprint => hand.footprint = sheet.is_some(),
        Which::Follow => hand.follow = sheet.is_some(),
        Which::Female | Which::IconFemale | Which::FollowFemale => {
            return Err(ForgeError::new("pokemon_file", species));
        }
    }
    store(&f, all)
}

#[cfg(test)]
mod tests {
    use super::super::tests::{engine, own};
    use super::*;
    use crate::drawings::{self, Subject};

    fn subject(id: &str, which: Which) -> Subject {
        Subject::Pokemon { id: format!("SPECIES_{id}"), which }
    }

    /// The drawing some rows lower or higher.
    fn moved(pose: &str, side: usize, down: isize) -> String {
        let row = |y: isize| pose.get(y as usize * side..(y as usize + 1) * side).map(str::to_string);
        let of = |y: isize| if y < 0 { None } else { row(y) }.unwrap_or_else(|| "0".repeat(side));
        (0..side as isize).map(|y| of(y - down)).collect()
    }

    /// With `FORGE_TEST_DECOMP`: a Pokémon of the game drawn again keeps its feet on the floor, whoever is like it
    /// follows, and everything goes back to being as it came.
    #[test]
    fn one_of_the_game_is_drawn_again() {
        let Some((root, dir)) = engine() else { return };
        let host = Host::Native;
        let read = |rel: &str| std::fs::read(dir.join(rel)).unwrap();
        let text = |rel: &str| String::from_utf8(read(rel)).unwrap();
        let drawings = ["anim_front.png", "back.png", "normal.pal", "shiny.pal", "icon.png", "footprint.png"]
            .map(|file| format!("graphics/pokemon/treecko/{file}"));
        let rels: Vec<&str> = drawings.iter().map(String::as_str).chain([SPECIES, POKEDEX, INFO, ORDERS]).collect();
        let first: Vec<Vec<u8>> = rels.iter().map(|rel| read(rel)).collect();
        let entry = Reader::new(&host, &root).unwrap().entry("SPECIES_TREECKO").unwrap();
        let r = Reader::new(&host, &root).unwrap();
        let below = r.number(&entry, "frontPicYOffset").unwrap();
        let shadow = entry.iter().find(|p| p.name == "SHADOW").unwrap();
        let shadow: Vec<i64> = shadow_of(shadow).iter().take(2).map(|n| r.defs.number(n).unwrap()).collect();

        // Three rows higher, and nothing else.
        let battle = subject("TREECKO", Which::Battle);
        let mut now = drawings::open(&host, &root, &battle).unwrap();
        assert!(!now.changed && now.same.is_empty() && now.sheet.poses.len() == 3 && now.sheet.shiny.is_some());
        for pose in &mut now.sheet.poses {
            *pose = moved(pose, SIDE, -3);
        }
        let saved = drawings::save(&host, &root, &battle, &now.sheet, false).unwrap();
        assert!(saved.changed && saved.sheet == now.sheet);
        sync(&host, &root).unwrap();
        let table = text(TABLE);
        for line in [
            format!("    [SPECIES_TREECKO].frontPicYOffset = {},\n", below + 3),
            format!("    [SPECIES_TREECKO].enemyShadowYOffset = {},\n", shadow[1] - 3),
        ] {
            assert!(table.contains(&line), "{line}{table}");
        }
        assert!(!table.contains("PicSize") && !table.contains("enemyShadowXOffset") && !table.contains("FORGE"));
        assert!(text(INFO).contains("#include \"forge_species_info.h\"") && !text(INFO).contains("forge_pokemon.h"));
        assert_eq!(text(SPECIES).as_bytes(), first[6]);

        // Somebody like it is where it is now.
        let mut like = own("", 0, "SPECIES_TREECKO");
        like.name = "Igual".into();
        save(&host, &root, like, None, None).unwrap();
        sync(&host, &root).unwrap();
        let value = |id: &str, field: &str| {
            let entry = parts(body_of(&text(TABLE), id).unwrap());
            entry.iter().find(|p| p.name == field).unwrap().text.clone()
        };
        assert_eq!(value("SPECIES_FORGE_IGUAL", "frontPicYOffset"), format!(".frontPicYOffset = {}", below + 3));
        assert!(value("SPECIES_FORGE_IGUAL", "SHADOW").starts_with(&format!(
            "SHADOW({}, {},",
            shadow[0],
            shadow[1] - 3
        )));
        assert!(text(TABLE).contains("    [SPECIES_TREECKO].frontPicYOffset ="));
        remove(&host, &root, "IGUAL").unwrap();

        // The small one with other colours of the ones there are, and the footprint.
        let icon = subject("TREECKO", Which::Icon);
        let small = drawings::small(&host, &root, "SPECIES_TREECKO", Which::Icon).unwrap();
        let was = drawings::open(&host, &root, &icon).unwrap();
        assert!(was.lists.len() == 6 && was.sheet.poses.len() == 2);
        let list = (was.sheet.list.unwrap() + 1) % 6;
        let sheet = Sheet { list: Some(list), colours: was.lists[list].clone(), ..was.sheet.clone() };
        let saved = drawings::save(&host, &root, &icon, &sheet, false).unwrap();
        assert!(saved.changed && saved.sheet == sheet, "{:?}", saved.sheet.list);
        assert_eq!(small.poses.len(), 2);
        let print = subject("TREECKO", Which::Footprint);
        let mut foot = drawings::open(&host, &root, &print).unwrap().sheet;
        foot.poses[0].replace_range(..2, "11");
        assert!(drawings::save(&host, &root, &print, &foot, false).unwrap().changed);
        sync(&host, &root).unwrap();
        assert!(text(TABLE).contains(&format!("    [SPECIES_TREECKO].iconPalIndex = {list},\n")));
        assert!(!icons(&host, &root, &["SPECIES_TREECKO".into()]).unwrap().is_empty());
        assert_eq!(drawings::view_changed(&host, &root).len(), 3);

        for s in [&battle, &icon, &print] {
            assert!(!drawings::give_back(&host, &root, s).unwrap().changed);
        }
        sync(&host, &root).unwrap();
        for (rel, was) in rels.iter().zip(&first) {
            assert!(read(rel) == *was, "{rel}");
        }
        assert!(drawings::fits(&host, &root).unwrap().is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// With `FORGE_TEST_DECOMP`: the male and the female of a Pokémon of the game share their colours until the person
    /// says otherwise, and each goes back on its own.
    #[test]
    fn each_sex_with_its_colours() {
        let Some((root, dir)) = engine() else { return };
        let host = Host::Native;
        let everything = || {
            sync(&host, &root).unwrap();
            let mut out = BTreeMap::new();
            for folder in ["venusaur", "hippowdon", "arceus"] {
                for file in std::fs::read_dir(dir.join("graphics/pokemon").join(folder)).unwrap() {
                    let path = file.unwrap().path();
                    if path.is_file() {
                        out.insert(path.clone(), std::fs::read(&path).unwrap());
                    }
                }
            }
            out.insert(dir.join(INFO), std::fs::read(dir.join(INFO)).unwrap());
            out
        };
        let first = everything();
        let text = |rel: &str| std::fs::read_to_string(dir.join(rel)).unwrap();
        let open = |s: &Subject| drawings::open(&host, &root, s).unwrap();
        let save = |s: &Subject, sheet: &Sheet, apart| drawings::save(&host, &root, s, sheet, apart).unwrap();
        let back = |s: &Subject| assert!(!drawings::give_back(&host, &root, s).unwrap().changed, "{s:?}");
        let (he, she) = (subject("VENUSAUR", Which::Battle), subject("VENUSAUR", Which::Female));
        let (his, hers) = (open(&he), open(&she));
        assert!(his.tinted == ["SPECIES_VENUSAUR"] && his.same.is_empty() && hers.tinted == his.tinted);

        // Only him: she keeps the ones of the game, that nobody has touched.
        let mut red = his.sheet.clone();
        red.colours[3] = [248, 0, 0];
        red.shiny.as_mut().unwrap()[3] = [0, 0, 248];
        let now = save(&he, &red, true);
        assert!(now.changed && now.recoloured && now.sheet == red && now.tinted.is_empty());
        assert!(!open(&she).changed);
        let written = everything();
        assert!(first.iter().all(|(path, was)| path.ends_with("species_info.h") || written[path] == *was));
        for line in [
            "    [SPECIES_VENUSAUR].palette = sForge_palette__VENUSAUR,\n",
            "    [SPECIES_VENUSAUR].paletteFemale = gMonPalette_Venusaur,\n",
            "    [SPECIES_VENUSAUR].shinyPalette = sForge_shinyPalette__VENUSAUR,\n",
            "    [SPECIES_VENUSAUR].shinyPaletteFemale = gMonShinyPalette_Venusaur,\n",
        ] {
            assert!(text(TABLE).contains(line), "{line}{}", text(TABLE));
        }
        let line = "static const u16 sForge_palette__VENUSAUR[] = INCGFX_U16(\"graphics/pokemon/forge/_juego/venusaur/normal.pal\", \".gbapal\");\n";
        assert!(text(CODE).contains(line), "{}", text(CODE));
        assert!(text(INFO).contains("#include \"forge_pokemon.h\""));

        // One of the person's that is like him has them too, besides its own way of saying it.
        for (name, look) in [("Igual", Look::Same), ("Otro", Look::Dyed { turn: 60, shiny: 90 })] {
            let mut like = own("", usize::from(name == "Otro"), "SPECIES_VENUSAUR");
            (like.name, like.look) = (name.into(), look);
            super::super::save(&host, &root, like, None, None).unwrap();
        }
        sync(&host, &root).unwrap();
        let entry = parts(body_of(&text(TABLE), "SPECIES_FORGE_IGUAL").unwrap());
        assert!(entry.iter().any(|p| p.text == ".palette = sForge_palette__VENUSAUR"), "{entry:?}");
        assert!(text(CODE).contains(line) && text(TABLE).contains("    [SPECIES_VENUSAUR].palette = sForge_palette__"));
        assert!(text(CODE).contains("sForge_palette_OTRO[] = INCGFX_U16(\"graphics/pokemon/forge/otro/normal.pal\""));
        for id in ["IGUAL", "OTRO"] {
            remove(&host, &root, id).unwrap();
        }

        // Then her, and each goes back without the other.
        let mut blue = hers.sheet.clone();
        blue.colours[3] = [0, 0, 248];
        save(&she, &blue, true);
        assert!(open(&he).sheet == red && open(&she).sheet == blue);
        back(&he);
        assert_eq!(open(&she).sheet, blue);
        sync(&host, &root).unwrap();
        assert!(
            !text(TABLE).contains(".palette =") && text(TABLE).contains(".paletteFemale = sForge_palette__VENUSAUR")
        );
        back(&she);
        assert_eq!(everything(), first);
        assert!(drawings::fits(&host, &root).unwrap().is_empty());

        // For both: they go together, and hers can be the game's again.
        save(&he, &red, false);
        assert!(open(&she).sheet.colours[3] == [248, 0, 0] && open(&he).tinted == ["SPECIES_VENUSAUR"]);
        back(&she);
        assert_eq!(open(&he).sheet, red);
        back(&he);
        assert_eq!(everything(), first);
        save(&he, &red, false);
        back(&he);
        assert_eq!(everything(), first);
        assert!(drawings::view_changed(&host, &root).is_empty());

        // The same drawing with colours for her: she keeps them, unless it is another drawing.
        let (he, she) = (subject("HIPPOWDON", Which::Battle), subject("HIPPOWDON", Which::Female));
        let (his, hers) = (open(&he), open(&she));
        assert!(his.same == ["SPECIES_HIPPOWDON"] && his.sheet.poses == hers.sheet.poses && !hers.changed);
        assert!(his.sheet.colours != hers.sheet.colours && his.floors.is_empty());
        let mut now = his.sheet.clone();
        now.colours[3] = [248, 0, 0];
        save(&he, &now, true);
        assert_eq!(open(&she).sheet, hers.sheet);
        now.poses = vec!["7".repeat(SIDE * SIDE); now.poses.len()];
        save(&he, &now, true);
        assert_eq!(open(&she).sheet, now);
        back(&he);
        assert_eq!(everything(), first);
        let mut dark = hers.sheet.clone();
        dark.colours[3] = [8, 8, 8];
        save(&she, &dark, true);
        assert!(!open(&he).changed);
        back(&she);

        // Seventeen Arceus with one drawing and the colours of each.
        let (one, other) = (subject("ARCEUS_FIRE", Which::Battle), subject("ARCEUS_WATER", Which::Battle));
        let (fire, water) = (open(&one), open(&other));
        assert!(fire.same.len() >= 17 && fire.sheet.colours != water.sheet.colours);
        let mut now = fire.sheet.clone();
        now.poses = vec!["9".repeat(SIDE * SIDE); now.poses.len()];
        save(&one, &now, true);
        assert!(open(&other).sheet.same(&now));
        back(&one);
        assert_eq!(everything(), first);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// With `FORGE_TEST_DECOMP`: an image brought for one of the sexes has its feet where the other one has them.
    #[test]
    fn both_sexes_stand_on_the_same_floor() {
        let Some((root, dir)) = engine() else { return };
        let host = Host::Native;
        let (he, she) = (subject("PIKACHU", Which::Battle), subject("PIKACHU", Which::Female));
        let open = |s: &Subject| drawings::open(&host, &root, s).unwrap();
        let below = |sheet: &Sheet, pose: usize| {
            pokeart::place(&stacked(&sheet.points().unwrap()[pose..=pose], SIDE, &sheet.colours)).unwrap().1.below
        };
        let (his, hers) = (open(&he), open(&she));
        assert!(below(&his.sheet, 0) > 0 && his.floors.len() == 3);
        assert_eq!([his.floors[0], his.floors[2]], [below(&his.sheet, 0), below(&his.sheet, 2)]);
        assert_eq!([hers.floors[0], hers.floors[2]], [below(&hers.sheet, 0), below(&hers.sheet, 2)]);
        let image = crate::pokeart::tests::image(30, 40, |_, _| [200, 40, 40, 255]);
        let brought = |o: &Opened, pose| {
            drawings::bring(&o.sheet, pose, &image, Colours::Free, &[], Some(o.floors[pose])).unwrap().sheet
        };
        let new = brought(&his, 0);
        assert_eq!(below(&new, 0), below(&his.sheet, 0));
        drawings::save(&host, &root, &he, &new, true).unwrap();
        assert!(!drawings::fits(&host, &root).unwrap()["SPECIES_PIKACHU"].contains_key("frontPicYOffset"));
        // Drawn by hand lower, she goes lower too.
        let mut low = new.clone();
        low.poses[0] = moved(&low.poses[0], SIDE, 4);
        drawings::save(&host, &root, &he, &low, true).unwrap();
        assert_eq!(open(&she).floors[0], hers.floors[0] - 4);
        // The small one of a female comes out of hers.
        let small = |which| drawings::small(&host, &root, "SPECIES_PIKACHU", which).unwrap();
        assert!(small(Which::IconFemale) != small(Which::Icon));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// With `FORGE_TEST_DECOMP`: one of the person's drawn by hand, from another of the game.
    #[test]
    fn one_of_the_persons_is_drawn_by_hand() {
        let Some((root, dir)) = engine() else { return };
        let host = Host::Native;
        let mut m = own("", 0, "SPECIES_VENUSAUR_GMAX");
        m.name = "Rana".into();
        let m = save(&host, &root, m, None, None).unwrap();
        let me = |which| Subject::Pokemon { id: constant(&m.id), which };
        assert_eq!(drawings::parts(&host, &root, &constant("RANA")).unwrap().len(), 3);
        let first = drawings::open(&host, &root, &me(Which::Battle)).unwrap();
        // The one it is like does not move, and this one can.
        assert_eq!((first.sheet.poses.len(), first.changed, first.moves.len()), (3, false, 1));
        assert!(!drawings::save(&host, &root, &me(Which::Battle), &first.sheet, false).unwrap().changed);
        assert!(std::fs::read_to_string(dir.join(FILE)).unwrap().contains("\"format\": 1"));
        let mut sheet = first.sheet.clone();
        sheet.poses[1] = moved(&sheet.poses[1], SIDE, -2);
        sheet.colours[3] = [248, 0, 0];
        let saved = drawings::save(&host, &root, &me(Which::Battle), &sheet, false).unwrap();
        assert!(saved.changed && saved.sheet == sheet);
        assert!(std::fs::read_to_string(dir.join(FILE)).unwrap().contains("\"format\": 2"));
        let mut icon = drawings::small(&host, &root, &constant("RANA"), Which::Icon).unwrap();
        icon.poses.reverse();
        assert!(drawings::save(&host, &root, &me(Which::Icon), &icon, false).unwrap().changed);
        let mut foot = drawings::open(&host, &root, &me(Which::Footprint)).unwrap().sheet;
        foot.poses[0].replace_range(..2, "11");
        assert!(drawings::save(&host, &root, &me(Which::Footprint), &foot, false).unwrap().changed);

        sync(&host, &root).unwrap();
        let read = |rel: &str| std::fs::read_to_string(dir.join(rel)).unwrap();
        let entry = parts(body_of(&read(TABLE), "SPECIES_FORGE_RANA").unwrap());
        let value = |field: &str| entry.iter().filter(|p| p.name == field).map(|p| p.text.as_str()).collect::<Vec<_>>();
        assert_eq!(value("frontPic"), [".frontPic = sForge_frontPic_RANA"]);
        assert_eq!(value("frontAnimFrames"), [".frontAnimFrames = sAnims_TwoFramePlaceHolder"]);
        assert_eq!(value("FOOTPRINT"), ["FOOTPRINT(Forge_RANA)"]);
        assert_eq!(value("iconPalIndex").len(), 1);
        assert!(std::fs::read_to_string(dir.join(FILE)).unwrap().contains("\"format\": 4"));
        let code = read(CODE);
        assert!(code.contains("#if P_FOOTPRINTS\nstatic const u8 gMonFootprint_Forge_RANA[] = INCGFX_U8(\"graphics/pokemon/forge/rana/footprint.png\", \".1bpp\");\n#endif\n"), "{code}");
        let img = read_indexed(&std::fs::read(dir.join(MADE).join("rana/anim_front.png")).unwrap(), "").unwrap();
        assert_eq!((img.w, img.h, img.colours[3]), (64, 128, [248, 0, 0]));

        // What is said of it somewhere else does not undo it, and another look does.
        let mut again = load(&host, &root).unwrap().remove(0);
        assert!(again.hand.battle);
        again.name = "Ranota".into();
        again.hand.icon = None;
        let again = save(&host, &root, again, None, None).unwrap();
        assert!(again.hand.battle && again.hand.icon == Some(OWN_COLOURS) && again.hand.footprint);
        let dyed = Monster { look: Look::Dyed { turn: 60, shiny: 90 }, ..again };
        let dyed = save(&host, &root, Monster { hand: Hand::default(), ..dyed }, None, None).unwrap();
        assert!(!dyed.hand.battle && dyed.hand.footprint);
        for which in [Which::Icon, Which::Footprint] {
            assert!(!drawings::give_back(&host, &root, &me(which)).unwrap().changed);
        }
        assert!(std::fs::read_to_string(dir.join(FILE)).unwrap().contains("\"format\": 1"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// With `FORGE_TEST_DECOMP`: how a Pokémon goes about on the maps is drawn again, with other colours for one of the
    /// sexes or for both, and goes back.
    #[test]
    fn the_one_behind_is_drawn_again() {
        let Some((root, dir)) = engine() else { return };
        let host = Host::Native;
        let everything = || {
            sync(&host, &root).unwrap();
            let mut out = BTreeMap::new();
            for folder in ["treecko", "venusaur"] {
                for file in std::fs::read_dir(dir.join("graphics/pokemon").join(folder)).unwrap() {
                    let path = file.unwrap().path();
                    if path.is_file() {
                        out.insert(path.clone(), std::fs::read(&path).unwrap());
                    }
                }
            }
            out.insert(dir.join(INFO), std::fs::read(dir.join(INFO)).unwrap());
            out
        };
        let first = everything();
        let text = |rel: &str| std::fs::read_to_string(dir.join(rel)).unwrap();
        let open = |s: &Subject| drawings::open(&host, &root, s).unwrap();
        let save = |s: &Subject, sheet: &Sheet, apart| drawings::save(&host, &root, s, sheet, apart).unwrap();
        let back = |s: &Subject| assert!(!drawings::give_back(&host, &root, s).unwrap().changed, "{s:?}");

        let one = subject("TREECKO", Which::Follow);
        let was = open(&one);
        assert!(was.sheet.poses.len() == 6 && was.sheet.width == 32 && was.sheet.shiny.is_some());
        let mut now = was.sheet.clone();
        now.poses.iter_mut().for_each(|p| p.replace_range(..3, "123"));
        now.colours[3] = [248, 0, 0];
        let saved = save(&one, &now, false);
        assert!(saved.changed && saved.recoloured && saved.sheet == now);
        // Nobody else has its colours: they are in the files of the game, and nothing else is said of it.
        assert!(saved.same.is_empty() && saved.tinted.is_empty());
        assert!(everything().iter().filter(|(path, now)| first[*path] != **now).count() == 2);
        back(&one);
        assert_eq!(everything(), first);

        let (he, she) = (subject("VENUSAUR", Which::Follow), subject("VENUSAUR", Which::FollowFemale));
        let (his, hers) = (open(&he), open(&she));
        assert!(his.same.is_empty() && his.tinted == ["SPECIES_VENUSAUR"] && hers.tinted == his.tinted);
        let mut red = his.sheet.clone();
        red.colours[3] = [248, 0, 0];
        save(&he, &red, true);
        assert!(!open(&she).changed);
        sync(&host, &root).unwrap();
        for line in [
            "    [SPECIES_VENUSAUR].overworldPalette = sForge_palette__VENUSAUR,\n",
            "    [SPECIES_VENUSAUR].overworldPaletteFemale = gOverworldPalette_Venusaur,\n",
            "    [SPECIES_VENUSAUR].overworldShinyPalette = sForge_shinyPalette__VENUSAUR,\n",
            "    [SPECIES_VENUSAUR].overworldShinyPaletteFemale = gShinyOverworldPalette_Venusaur,\n",
        ] {
            assert!(text(TABLE).contains(line), "{line}{}", text(TABLE));
        }
        // In a battle it has other lists, that go on their own.
        let battle = subject("VENUSAUR", Which::Battle);
        let mut green = open(&battle).sheet;
        green.colours[3] = [0, 248, 0];
        save(&battle, &green, false);
        assert!(open(&he).sheet == red && open(&battle).sheet == green);
        sync(&host, &root).unwrap();
        assert!(
            text(TABLE).contains("    [SPECIES_VENUSAUR].palette = sForge_palette__VENUSAUR_2,\n"),
            "{}",
            text(TABLE)
        );
        back(&he);
        assert!(!open(&she).changed && open(&battle).sheet == green);
        back(&battle);
        assert_eq!(everything(), first);
        save(&he, &red, false);
        assert_eq!(open(&she).sheet.colours, red.colours);
        back(&she);
        assert_eq!(open(&he).sheet, red);
        back(&he);
        assert_eq!(everything(), first);
        assert!(drawings::view_changed(&host, &root).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// With `FORGE_TEST_DECOMP`: one of the person's own goes about like the one it is like, with its colours if it has
    /// others, or as the person draws it.
    #[test]
    fn one_of_the_persons_goes_behind() {
        let Some((root, dir)) = engine() else { return };
        let host = Host::Native;
        let mut m = own("", 0, "SPECIES_VENUSAUR");
        (m.name, m.look) = ("Rana".into(), Look::Dyed { turn: 60, shiny: 90 });
        let m = save(&host, &root, m, None, None).unwrap();
        let me = Subject::Pokemon { id: constant(&m.id), which: Which::Follow };
        assert!(drawings::parts(&host, &root, &constant("RANA")).unwrap().contains(&Which::Follow));
        let text = |rel: &str| std::fs::read_to_string(dir.join(rel)).unwrap();
        let goes = || {
            sync(&host, &root).unwrap();
            let entry = parts(body_of(&text(TABLE), "SPECIES_FORGE_RANA").unwrap());
            let said: Vec<String> = entry.into_iter().filter(|p| p.name.starts_with(GOES)).map(|p| p.text).collect();
            said
        };
        let game = drawings::open(&host, &root, &subject("VENUSAUR", Which::Follow)).unwrap().sheet;
        let first = drawings::open(&host, &root, &me).unwrap();
        // The ones of the other one, turned.
        assert!(first.sheet.poses == game.poses && first.sheet.colours != game.colours && !first.changed);
        let said = goes();
        assert!(said.len() == 1 && said[0].contains("sPicTable_Venusaur,"), "{said:?}");
        assert!(said[0].ends_with("sForge_overworldPalette_RANA, sForge_overworldShinyPalette_RANA)"), "{said:?}");

        let mut sheet = first.sheet.clone();
        sheet.poses.iter_mut().for_each(|p| p.replace_range(..3, "123"));
        sheet.colours[3] = [248, 0, 0];
        let saved = drawings::save(&host, &root, &me, &sheet, false).unwrap();
        assert!(saved.changed && saved.sheet == sheet);
        assert!(text(FILE).contains("\"format\": 3"));
        let said = goes();
        assert!(said.len() == 1 && said[0].contains("sPicTable_Forge_RANA,"), "{said:?}");
        let code = text(CODE);
        for line in [
            "(\"graphics/pokemon/forge/rana/overworld.png\", \".4bpp",
            "    overworld_ascending_frames(sForge_overworld_RANA, 4, 4),\n",
            "sForge_overworldPalette_RANA[] = INCGFX_U16(\"graphics/pokemon/forge/rana/overworld_normal.pal\", \".gbapal\");",
        ] {
            assert!(code.contains(line), "{line}\n{code}");
        }
        // Like another one that is not as big it is no use, and it is not lost either.
        let mut other = load(&host, &root).unwrap().remove(0);
        other.base = "SPECIES_TREECKO".into();
        save(&host, &root, other.clone(), None, None).unwrap();
        assert!(!drawings::open(&host, &root, &me).unwrap().changed || game.width == 32);
        other.base = "SPECIES_VENUSAUR".into();
        save(&host, &root, other, None, None).unwrap();
        assert_eq!(drawings::open(&host, &root, &me).unwrap().sheet, sheet);
        assert_eq!(drawings::give_back(&host, &root, &me).unwrap().sheet, first.sheet);
        assert!(goes()[0].contains("sPicTable_Venusaur,") && text(FILE).contains("\"format\": 1"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
