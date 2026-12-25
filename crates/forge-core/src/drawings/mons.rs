//! The drawings of the Pokémon: in a battle, in the menus and their footprint.

use super::art::{shrink, Art, Cell, Ink};
use super::people::{Info, People};
use super::tables::{given, inside, steps};
use super::{Body, Move, Pose, Step};
use crate::cover::{read_indexed, Indexed};
use crate::cpre::args;
use crate::error::Result;
use crate::kept::Files;
use crate::pokeart::{place, write_sprite, SIDE, SMALL};
use crate::pokemon::motion::ONE_POSE;
use crate::pokemon::{fitted, icon_files, Fits, Part, Reader, Which};
use crate::trainers::symbols;
use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// The movements that several Pokémon share.
const MOVEMENTS: &str = "src/data/pokemon/species_info/shared_front_pic_anims.h";
const STILL: &str = "sAnims_SingleFramePlaceHolder";
/// One pose after the other, half a second each.
pub(crate) const BOTH: &str = "sAnims_TwoFramePlaceHolder";
/// The field that says how long each pose is seen.
pub(crate) const BEATS: &str = "frontAnimFrames";
/// The fields with a picture or a list of colours.
const FIELDS: [&str; 10] = [
    "frontPic",
    "backPic",
    "palette",
    "shinyPalette",
    "iconSprite",
    "frontPicFemale",
    "backPicFemale",
    "paletteFemale",
    "shinyPaletteFemale",
    "iconSpriteFemale",
];
const LIST: &str = "iconPalIndex";
const LIST_FEMALE: &str = "iconPalIndexFemale";
/// The list of colours of the female, and the one of him she goes by without one.
type Hers = [(&'static str, &'static str); 2];
const HERS: Hers = [("paletteFemale", "palette"), ("shinyPaletteFemale", "shinyPalette")];
const HERS_WALKING: Hers =
    [("overworldPaletteFemale", "overworldPalette"), ("overworldShinyPaletteFemale", "overworldShinyPalette")];
/// How a Pokémon goes about on the maps: the macro its entry says it with, the picture and the two lists of colours.
type Walk = (&'static str, &'static str, [&'static str; 2]);
const WALKS: [Walk; 2] = [
    ("OVERWORLD", "overworld", ["overworldPalette", "overworldShinyPalette"]),
    ("OVERWORLD_FEMALE", "overworldFemale", ["overworldPaletteFemale", "overworldShinyPaletteFemale"]),
];
/// The parts of a picture each one that goes about is made of, and how they all move.
const FRAMES: &str = "src/data/object_events/object_event_pic_tables_followers.h";
const ANIMS: &str = "src/data/object_events/object_event_anims.h";
/// The game shows sixty pictures a second.
const BLINK: u32 = 8 * 1000 / 60;

/// A Pokémon of the game: what its entry says, and the file of each thing it is drawn with.
struct Mon {
    id: String,
    entry: Vec<Part>,
    files: HashMap<&'static str, String>,
    /// How it goes about on the maps, by the picture it does it with.
    walks: HashMap<&'static str, Info>,
}

/// How a Pokémon of the game looks in a battle: whose it is, and whether it is the female's.
pub(crate) type Coat = (String, Which);

/// The ones with two lists of colours of the person's, the usual and the shiny one, by the name of those lists.
pub(crate) type Dyed = BTreeMap<String, BTreeSet<Coat>>;

/// What the code calls each of the two lists. None of the person's own Pokémon has a name that begins with `_`.
const DYES: [&str; 2] = ["sForge_palette__", "sForge_shinyPalette__"];

/// Where the two lists are.
pub(crate) fn dyes(key: &str) -> [String; 2] {
    ["normal", "shiny"].map(|name| format!("graphics/pokemon/forge/_juego/{}/{name}.pal", key.to_lowercase()))
}

/// The file of one of these lists, by what the code calls it.
pub(crate) fn dye_of(symbol: &str) -> Option<String> {
    let of = |n: usize| symbol.strip_prefix(DYES[n]).map(|key| std::mem::take(&mut dyes(key)[n]));
    of(0).or_else(|| of(1))
}

pub(crate) struct Mons<'a> {
    files: Files<'a>,
    reader: Reader<'a>,
    all: Vec<Mon>,
    /// How the ones that go about on the maps move, once it has been asked for.
    walkers: OnceCell<People>,
}

pub(crate) fn poses(keys: &[&str]) -> Vec<Pose> {
    let many = |key: &str| keys.iter().filter(|k| **k == key).count() > 1;
    let n = |at: usize, key: &str| if many(key) { keys[..=at].iter().filter(|k| **k == key).count() } else { 0 };
    keys.iter().enumerate().map(|(at, key)| Pose { key: key.to_string(), side: None, n: n(at, key) }).collect()
}

/// How the front one moves when it comes out, or the small one all the time. None if there is only a pose.
pub(crate) fn moves(key: &str, steps: Option<Vec<Step>>) -> Vec<Move> {
    let one = |pose: usize, ms: u32| Step { pose, flip: false, ms };
    let steps = match (key, steps) {
        ("icon", _) => vec![one(0, BLINK), one(1, BLINK)],
        (_, None) => return Vec::new(),
        (_, Some(mut steps)) => {
            if steps.is_empty() {
                steps = vec![one(0, 500), one(1, 500)];
            }
            // It moves once and stays still.
            steps.push(one(0, 1000));
            steps
        }
    };
    vec![Move { key: key.to_string(), side: None, steps }]
}

/// The movement of an entry, or `None` if it does not move.
pub(crate) fn frames(r: &Reader, entry: &[Part]) -> Result<Option<Vec<Step>>> {
    let said = entry.iter().find(|p| p.name == BEATS).map_or(STILL, |p| p.value());
    if said == STILL {
        return Ok(None);
    }
    if said.contains("ANIMCMD_FRAME") {
        return Ok(Some(steps(&r.defs, said)));
    }
    let text = r.files.maybe(MOVEMENTS)?.map(|bytes| String::from_utf8_lossy(&bytes).into_owned()).unwrap_or_default();
    let body = text.find(&format!(" {said}[]")).map(|at| &text[at..]);
    Ok(Some(body.map_or_else(Vec::new, |b| steps(&r.defs, &b[..b.find("\n};").unwrap_or(b.len())]))))
}

/// The footprint a Pokémon of the game has.
pub(crate) fn footprint(r: &mut Reader, species: &str) -> Result<Option<Indexed>> {
    let all = Mons::of(r.everyone()?.into_iter().filter(|(id, _)| id == species).collect(), r)?;
    let Some(rel) = all.first().and_then(|m| m.files.get("footprint")) else { return Ok(None) };
    Ok(Some(read_indexed(&r.files.bytes(rel)?, rel)?))
}

/// Those who go about on the maps: how they move, and the pieces of their pictures.
fn walkers(r: &Reader) -> Result<People> {
    let mut defs = r.defs.clone();
    let texts = [defs.read(&r.files.text(ANIMS)?), defs.read(&r.files.text(FRAMES)?)];
    Ok(People::of(&defs, &[&texts[0], &texts[1], r.drawn_with()], ""))
}

/// How a Pokémon of the game goes about on the maps, with the colours it has now, and the name of its picture. `None`
/// if it has no drawing for that.
pub(crate) fn going(r: &mut Reader, species: &str) -> Result<Option<(Body, String)>> {
    let all = Mons::of(r.everyone()?.into_iter().filter(|(id, _)| id == species).collect(), r)?;
    let Some(mon) = all.first().filter(|m| m.whole(Which::Follow)) else { return Ok(None) };
    let info = &mon.walks["overworld"];
    let mut lists = mon.colours(Which::Follow).map(|c| c.cloned().unwrap_or_default());
    // The person may have given it others.
    for part in r.entry(species)? {
        if let Some(n) = WALKS[0].2.iter().position(|field| *field == part.name) {
            lists[n] = dye_of(part.value()).unwrap_or(std::mem::take(&mut lists[n]));
        }
    }
    let [normal, shiny] = lists;
    let body = walkers(r)?.drawn(&r.files, info, Ink::Own { normal, shiny: Some(shiny), engine: None })?;
    let picture = framed(r)?.remove(&info.images).unwrap_or_default();
    Ok(Some((body, picture)))
}

impl<'a> Mons<'a> {
    pub(crate) fn read(f: &Files<'a>) -> Result<Mons<'a>> {
        let mut reader = Reader::new(f.host, f.root)?;
        let all = reader.everyone()?;
        Ok(Mons { all: Mons::of(all, &mut reader)?, reader, files: *f, walkers: OnceCell::new() })
    }

    fn of(entries: Vec<(String, Vec<Part>)>, r: &mut Reader) -> Result<Vec<Mon>> {
        let text = r.pictures()?;
        let mut pictures = symbols(text, "gMon");
        for prefix in ["gObjectEventPic_", "gOverworldPalette_", "gShinyOverworldPalette_"] {
            pictures.extend(symbols(text, prefix));
        }
        let prints = r.defs.number("P_FOOTPRINTS") != Some(0);
        let frames = framed(r)?;
        let one = |(id, entry): (String, Vec<Part>)| {
            let mut files: HashMap<&'static str, String> = HashMap::new();
            let mut walks = HashMap::new();
            for part in &entry {
                if let Some((_, picture, colours)) = WALKS.iter().find(|(name, ..)| *name == part.name) {
                    let Some(of) = walk(&part.text) else { continue };
                    let file = |symbol: &str| pictures.get(symbol).cloned();
                    files.extend(frames.get(&of.info.images).and_then(|p| file(p)).map(|rel| (*picture, rel)));
                    files.extend(colours.iter().zip(&of.colours).filter_map(|(field, c)| Some((*field, file(c)?))));
                    walks.insert(*picture, of.info);
                }
                if let Some(field) = FIELDS.iter().find(|f| **f == part.name) {
                    if let Some(file) = pictures.get(part.value()) {
                        files.insert(field, file.clone());
                    }
                } else if part.name == "FOOTPRINT" && prints {
                    let name = part.text.split(['(', ')']).nth(1).unwrap_or_default().trim();
                    if let Some(file) = pictures.get(&format!("{}{name}", crate::pokemon::FOOTPRINT)) {
                        files.insert("footprint", file.clone());
                    }
                }
            }
            Mon { id, entry, files, walks }
        };
        Ok(entries.into_iter().map(one).collect())
    }

    fn one(&self, id: &str) -> Result<&Mon> {
        self.all.iter().find(|m| m.id == id).ok_or_else(|| self.files.bad(id))
    }

    /// Which drawings there are of a Pokémon.
    pub(crate) fn parts(&self, id: &str) -> Result<Vec<Which>> {
        let mon = self.one(id)?;
        Ok(Which::ALL.into_iter().filter(|w| mon.whole(*w)).collect())
    }

    /// The list of colours of the menus one of the game's has.
    fn list(&self, mon: &Mon, which: Which, fits: &Fits) -> (usize, usize) {
        let field = list_field(which);
        let engine = self.reader.number(&mon.entry, field).unwrap_or(0) as usize;
        let now = fits.get(&mon.id).and_then(|fields| fields.get(field)?.parse().ok());
        (now.unwrap_or(engine), engine)
    }

    /// What the entry of one of the game's says of its two poses now.
    fn moving(&self, mon: &Mon, fits: &Fits) -> Vec<Part> {
        let now = self.reader.beats(&mon.id).or_else(|| fits.get(&mon.id)?.get(BEATS));
        now.map(|said| Part::field(BEATS, said)).into_iter().chain(mon.entry.clone()).collect()
    }

    pub(crate) fn body(&self, f: &Files, id: &str, which: Which, fits: &Fits, dyed: &Dyed) -> Result<Body> {
        let mon = self.one(id)?;
        if !mon.whole(which) {
            return Err(f.bad(format!("{id} {which:?}")));
        }
        let files: Vec<String> = mon.pictures(which).into_iter().cloned().collect();
        let coat = |colours: [Option<&String>; 2]| {
            let [normal, shiny] = colours.map(|c| c.cloned().unwrap_or_default());
            match dyed.iter().find(|(_, who)| who.contains(&(id.to_string(), which))) {
                Some((key, _)) => {
                    let [own, other] = dyes(key);
                    Ink::Own { normal: own, shiny: Some(other), engine: Some((normal, Some(shiny))) }
                }
                None => Ink::Own { normal, shiny: Some(shiny), engine: None },
            }
        };
        if let Some(info) = mon.walks.get(mon.fields(which)[0]) {
            return self.walkers()?.drawn(f, info, coat(mon.colours(which)));
        }
        let mut art = Art { size: (SIDE, SIDE), files, cells: Vec::new(), ink: Ink::Print, mine: false, grows: false };
        let read = |rel: &str| read_indexed(&f.bytes(rel)?, rel).map_err(|e| f.bad(e.detail));
        let mut keys = Vec::new();
        let mut steps = None;
        match which {
            Which::Battle | Which::Female => {
                let front = mon.files.get(mon.fields(which)[0]);
                // The same picture from behind, or a second pose that the engine never shows.
                let alone = front == mon.files.get(mon.fields(which)[1]) || id == ONE_POSE;
                for (file, rel) in art.files.iter().enumerate() {
                    let mut poses = 1;
                    if Some(rel) == front {
                        steps = frames(&self.reader, &self.moving(mon, fits))?;
                        let came = read_indexed(&f.original(rel)?, rel).map_err(|e| f.bad(e.detail))?;
                        // One that only has a pose can be given another.
                        art.grows = came.h < 2 * SIDE && !alone;
                        steps = steps.or(art.grows.then(Vec::new)).filter(|_| !alone);
                        poses += usize::from(steps.is_some());
                    }
                    keys.extend(vec![if Some(rel) == front { "front" } else { "back" }; poses]);
                    art.cells.extend((0..poses).map(|n| Cell { file, at: (0, n * SIDE) }));
                }
                art.ink = coat(mon.colours(which));
            }
            Which::Icon | Which::IconFemale => {
                let poses = (read(&art.files[0])?.h / SMALL).clamp(1, 2);
                keys = vec!["icon"; poses];
                art.size = (SMALL, SMALL);
                art.cells = (0..poses).map(|n| Cell { file: 0, at: (0, n * SMALL) }).collect();
                let (now, engine) = self.list(mon, which, fits);
                art.ink = Ink::Lists { files: icon_files(), now, engine };
            }
            Which::Footprint => {
                keys = vec!["footprint"];
                art.size = (crate::pokemon::PRINT, crate::pokemon::PRINT);
                art.cells = vec![Cell { file: 0, at: (0, 0) }];
            }
            Which::Follow | Which::FollowFemale => return Err(f.bad(format!("{id} {which:?}"))),
        }
        let moves = moves(keys[0], steps);
        let moves = if keys.len() > 1 { moves } else { Vec::new() };
        Ok(Body { art, poses: poses(&keys), moves })
    }

    fn walkers(&self) -> Result<&People> {
        if let Some(there) = self.walkers.get() {
            return Ok(there);
        }
        let read = walkers(&self.reader)?;
        Ok(self.walkers.get_or_init(|| read))
    }

    /// Who else has one of the pictures of a drawing, and who only its colours. If it is the same Pokémon, it is the
    /// one of the other sex.
    pub(crate) fn alike(&self, id: &str, which: Which, dyed: &Dyed) -> (Vec<String>, Vec<String>) {
        let (same, tinted) = self.kin(id, which, dyed);
        let once = |all: Vec<Coat>| {
            let mut ids: Vec<String> = all.into_iter().map(|(id, _)| id).collect();
            ids.dedup();
            ids
        };
        let (same, mut tinted) = (once(same), once(tinted));
        tinted.retain(|id| !same.contains(id));
        (same, tinted)
    }

    /// The two lists a drawing of a battle has its colours from.
    pub(crate) fn lists(&self, coat: &Coat, dyed: &Dyed) -> [Option<String>; 2] {
        match dyed.iter().find(|(_, who)| who.contains(coat)) {
            Some((key, _)) => dyes(key).map(Some),
            None => self.engine_lists(coat),
        }
    }

    /// The ones the game gives it.
    pub(crate) fn engine_lists(&self, (id, which): &Coat) -> [Option<String>; 2] {
        self.one(id).map_or([None, None], |mon| mon.colours(*which).map(|c| c.cloned()))
    }

    /// The same as [`Mons::alike`], with which of the drawings of each it is.
    pub(crate) fn kin(&self, id: &str, which: Which, dyed: &Dyed) -> (Vec<Coat>, Vec<Coat>) {
        let Ok(mon) = self.one(id) else { return Default::default() };
        let (pictures, colours) = (mon.pictures(which), self.lists(&(id.to_string(), which), dyed));
        let (mut same, mut tinted) = (Vec::new(), Vec::new());
        let group: &[Which] = match which {
            Which::Battle | Which::Female => &[Which::Battle, Which::Female],
            Which::Icon | Which::IconFemale => &[Which::Icon, Which::IconFemale],
            Which::Footprint => &[Which::Footprint],
            Which::Follow | Which::FollowFemale => &[Which::Follow, Which::FollowFemale],
        };
        for other in &self.all {
            for part in group.iter().filter(|p| !(other.id == id && **p == which) && other.whole(**p)) {
                let coat = (other.id.clone(), *part);
                if other.pictures(*part).iter().any(|p| pictures.contains(p)) {
                    same.push(coat);
                } else if which.coated() {
                    let theirs = match dyed.values().any(|who| who.contains(&coat)) {
                        true => self.lists(&coat, dyed),
                        false => other.colours(*part).map(|c| c.cloned()),
                    };
                    if theirs.iter().any(|c| c.is_some() && colours.contains(c)) {
                        tinted.push(coat);
                    }
                }
            }
        }
        (same, tinted)
    }

    /// How many rows below the feet each pose of a battle has to have, when the Pokémon has a drawing for each sex: the
    /// game puts both at the same height, that is the one of the male. Empty if it is only one.
    pub(crate) fn floors(&self, f: &Files, id: &str, which: Which, poses: &[Pose]) -> Result<Vec<usize>> {
        let mon = self.one(id)?;
        let (his, hers) = (mon.fields(Which::Battle), mon.fields(Which::Female));
        let two = |n: usize| matches!((mon.files.get(his[n]), mon.files.get(hers[n])), (Some(a), Some(b)) if a != b);
        if !matches!(which, Which::Battle | Which::Female) || !(two(0) || two(1)) {
            return Ok(Vec::new());
        }
        let below = |field: &str, engine: bool| -> Result<Option<usize>> {
            let Some(rel) = mon.files.get(field) else { return Ok(None) };
            let bytes = if engine { f.original(rel)? } else { f.bytes(rel)? };
            Ok(place(&read_indexed(&bytes, rel).map_err(|e| f.bad(e.detail))?).map(|(_, p)| p.below))
        };
        let mut out = Vec::new();
        for pose in poses {
            let n = usize::from(pose.key == "back");
            let now = below(his[n], false)?.unwrap_or(0);
            out.push(match which {
                _ if !two(n) => 0,
                Which::Female => {
                    let (was, first) = (below(his[n], true)?.unwrap_or(0), below(hers[n], true)?.unwrap_or(0));
                    (first + now).saturating_sub(was)
                }
                _ => now,
            });
        }
        Ok(out)
    }

    /// The ones a list of colours goes to when it is chosen for the small drawing of one: the ones that have it too.
    pub(crate) fn listed(&self, id: &str, which: Which) -> Result<Vec<(String, &'static str, usize)>> {
        let mon = self.one(id)?;
        let (pictures, engine) = (mon.pictures(which), self.list(mon, which, &Fits::new()).1);
        let mut out = Vec::new();
        for other in &self.all {
            for part in [Which::Icon, Which::IconFemale].into_iter().filter(|p| other.whole(*p)) {
                if other.pictures(part) == pictures && self.list(other, part, &Fits::new()).1 == engine {
                    out.push((other.id.clone(), list_field(part), engine));
                }
            }
        }
        Ok(out)
    }

    /// The game moves the male and the female the same way: if one of the two has been given a second pose, the picture
    /// of the other one needs a place for it too.
    pub(crate) fn even(&self, f: &Files) -> Result<()> {
        for mon in &self.all {
            let (Some(his), Some(hers)) = (mon.files.get("frontPic"), mon.files.get("frontPicFemale")) else {
                continue;
            };
            if his == hers || frames(&self.reader, &mon.entry)?.is_some() || f.kept(his)?.or(f.kept(hers)?).is_none() {
                continue;
            }
            let read = |bytes: Vec<u8>, rel: &str| read_indexed(&bytes, rel).map_err(|e| f.bad(e.detail));
            let both = [read(f.bytes(his)?, his)?, read(f.bytes(hers)?, hers)?];
            for (rel, mut now) in [his, hers].into_iter().zip(both.clone()) {
                let first = read(f.original(rel)?, rel)?;
                let was = now.h;
                if !both.iter().any(two) {
                    shrink(&mut now, first.h);
                } else if now.h < 2 * SIDE {
                    now.px.extend_from_within(..);
                    now.h *= 2;
                }
                if now.h != was {
                    let same = now.px == first.px && now.colours == first.colours;
                    let bytes = write_sprite(&now)?;
                    f.put(rel, (!same).then_some(&bytes[..]))?;
                }
            }
        }
        Ok(())
    }

    /// What the entries have to say again because of these drawings: where they are and how big.
    pub(crate) fn fits<'b>(
        &self,
        f: &Files,
        drawn: impl Iterator<Item = (&'b str, Which)>,
        dyed: &Dyed,
    ) -> Result<Fits> {
        let mut touched: BTreeSet<&String> = BTreeSet::new();
        for (id, which) in drawn.filter(|(_, w)| matches!(w, Which::Battle | Which::Female)) {
            // One the engine no longer has.
            let Some(mon) = self.all.iter().find(|m| m.id == id) else { continue };
            touched.extend(mon.pictures(which));
        }
        let mut seen: BTreeMap<&String, (Indexed, Indexed)> = BTreeMap::new();
        for rel in touched {
            if let Some(first) = f.kept(rel)? {
                let read = |bytes: &[u8]| read_indexed(bytes, rel).map_err(|e| f.bad(e.detail));
                seen.insert(rel, (read(&first)?, read(&f.bytes(rel)?)?));
            }
        }
        let mut out = Fits::new();
        for mon in self.all.iter().filter(|_| !seen.is_empty()) {
            for (field, front) in
                [("frontPic", true), ("backPic", false), ("frontPicFemale", true), ("backPicFemale", false)]
            {
                let Some((first, now)) = mon.files.get(field).and_then(|rel| seen.get(rel)) else { continue };
                if front && first.h < 2 * SIDE && two(now) && frames(&self.reader, &mon.entry)?.is_none() {
                    out.entry(mon.id.clone()).or_default().insert(BEATS.to_string(), BOTH.to_string());
                }
                for (said, value) in fitted(&self.reader, &mon.entry, front, first, now) {
                    // Of the female, the engine only asks how big she is.
                    let said = match field.ends_with("Female") {
                        false => said,
                        true if said.ends_with("PicSize") => format!("{said}Female"),
                        true => continue,
                    };
                    out.entry(mon.id.clone()).or_default().insert(said, value);
                }
            }
        }
        for (key, (id, which)) in dyed.iter().flat_map(|(key, who)| who.iter().map(move |one| (key, one))) {
            let Some(mon) = self.all.iter().find(|m| m.id == *id) else { continue };
            let fields = out.entry(id.clone()).or_default();
            let (lists, her) = match which {
                Which::Follow | Which::FollowFemale => (HERS_WALKING, Which::FollowFemale),
                _ => (HERS, Which::Female),
            };
            for ((hers, his), name) in lists.iter().zip(DYES) {
                fields.insert(if *which == her { hers } else { his }.to_string(), format!("{name}{key}"));
                // She went by his, and keeps the ones there were.
                if *which != her && mon.whole(her) && !mon.files.contains_key(hers) {
                    fields.entry(hers.to_string()).or_insert(mon.said(his));
                }
            }
        }
        Ok(out)
    }
}

/// It has two poses, and they are not the same one.
pub(crate) fn two(img: &Indexed) -> bool {
    let one = img.w * SIDE;
    img.h >= 2 * SIDE && img.px[..one] != img.px[one..2 * one]
}

fn list_field(which: Which) -> &'static str {
    if which == Which::IconFemale {
        LIST_FEMALE
    } else {
        LIST
    }
}

/// A field that says the list of colours of the menus: it is chosen, and does not come out of the drawing.
pub(crate) fn chosen(field: &str) -> bool {
    field == LIST || field == LIST_FEMALE
}

/// What an entry says of how it goes about on the maps.
struct Walking<'a> {
    info: Info,
    /// The list of colours and the one of the shiny one, by their names. The female may have none of her own.
    colours: Vec<&'a str>,
}

/// `OVERWORLD(sPicTable_X, SIZE_32x32, SHADOW_SIZE_M, TRACKS_FOOT, sAnimTable_Following, gOverworldPalette_X, …)`
fn walk(said: &str) -> Option<Walking<'_>> {
    let of = walk_args(said)?;
    let side = if of[1] == "SIZE_32x32" { 32 } else { 64 };
    let info = Info { size: (side, side), images: of[0].into(), anims: of[4].into(), tag: String::new() };
    Some(Walking { info, colours: of[5..].to_vec() })
}

/// What goes between the brackets: five things at least.
pub(crate) fn walk_args(said: &str) -> Option<Vec<&str>> {
    let of = args(said.split_once('(')?.1.trim_end().strip_suffix(')')?);
    (of.len() >= 5).then_some(of)
}

/// The picture of each table of frames of the ones that go about on the maps, by their names.
fn framed(r: &Reader) -> Result<HashMap<String, String>> {
    let Some(text) = r.files.maybe(FRAMES)? else { return Ok(HashMap::new()) };
    let text = r.defs.clone().read(&String::from_utf8_lossy(&text));
    let one = |(name, value): (&str, &str)| {
        let row = *inside(value).first()?;
        let picture = args(row.split_once('(')?.1).first()?.to_string();
        Some((name.to_string(), picture))
    };
    Ok(given(&text).into_iter().filter_map(one).collect())
}

impl Mon {
    /// What its entry says in one of the fields for its colours.
    fn said(&self, field: &str) -> String {
        if let Some(part) = self.entry.iter().find(|p| p.name == field) {
            return part.value().to_string();
        }
        let of = WALKS.iter().find_map(|(name, _, fields)| Some((name, fields.iter().position(|f| *f == field)?)));
        let said = of.and_then(|(name, n)| Some((self.entry.iter().find(|p| p.name == *name)?, n)));
        said.and_then(|(part, n)| Some(walk(&part.text)?.colours.get(n)?.to_string())).unwrap_or_default()
    }

    /// The pictures of a drawing, by what its entry calls them.
    fn fields(&self, which: Which) -> &'static [&'static str] {
        match which {
            Which::Battle => &["frontPic", "backPic"],
            Which::Female if ["frontPicFemale", "backPicFemale"].iter().any(|f| self.files.contains_key(f)) => {
                &["frontPicFemale", "backPicFemale"]
            }
            // Some females, like Hippowdon's, are the same drawing with other colours.
            Which::Female if HERS.iter().any(|(hers, _)| self.files.contains_key(hers)) => &["frontPic", "backPic"],
            Which::Female => &["frontPicFemale", "backPicFemale"],
            Which::Icon => &["iconSprite"],
            Which::IconFemale => &["iconSpriteFemale"],
            Which::Footprint => &["footprint"],
            Which::Follow => &["overworld"],
            Which::FollowFemale => &["overworldFemale"],
        }
    }

    fn pictures(&self, which: Which) -> Vec<&String> {
        let mut out: Vec<&String> = self.fields(which).iter().filter_map(|f| self.files.get(f)).collect();
        // The Egg is the same from the front and from behind.
        out.dedup();
        out
    }

    /// The ones it has always and the ones of the shiny one.
    fn colours(&self, which: Which) -> [Option<&String>; 2] {
        let lists = match which {
            Which::Battle | Which::Female => HERS,
            Which::Follow | Which::FollowFemale => HERS_WALKING,
            _ => return [None, None],
        };
        let female = matches!(which, Which::Female | Which::FollowFemale);
        // Hardly any has colours of her own.
        lists.map(|(hers, his)| self.files.get(hers).filter(|_| female).or_else(|| self.files.get(his)))
    }

    /// There is everything such a drawing needs.
    fn whole(&self, which: Which) -> bool {
        let front = which != Which::Battle || self.files.contains_key("frontPic");
        let coloured = !which.coated() || self.colours(which).iter().all(Option::is_some);
        front && coloured && !self.pictures(which).is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::Host;

    #[test]
    fn poses_and_what_they_do() {
        let all = poses(&["front", "front", "back"]);
        assert_eq!(
            all.iter().map(|p| (p.key.as_str(), p.n)).collect::<Vec<_>>(),
            [("front", 1), ("front", 2), ("back", 0)]
        );
        assert!(moves("front", None).is_empty());
        let one = |pose, ms| Step { pose, flip: false, ms };
        assert_eq!(moves("front", Some(vec![one(1, 80)]))[0].steps, [one(1, 80), one(0, 1000)]);
        assert_eq!(moves("icon", None)[0].steps, [one(0, 133), one(1, 133)]);
    }

    /// With `FORGE_TEST_DECOMP`: every Pokémon of the real engine is found, and whatever it is drawn with opens.
    #[test]
    fn everybody_in_the_real_engine() {
        let Ok(root) = std::env::var("FORGE_TEST_DECOMP") else { return };
        let f = Files::new(&Host::Native, &root, "drawing_file");
        let all = Mons::read(&f).unwrap();
        assert!(all.all.len() > 1500, "{}", all.all.len());
        let (none, plain) = (Fits::new(), Dyed::new());
        let of = |id: &str| all.parts(id).unwrap();
        assert_eq!(of("SPECIES_BULBASAUR"), [Which::Battle, Which::Icon, Which::Footprint, Which::Follow]);
        assert_eq!(
            of("SPECIES_VENUSAUR"),
            [Which::Battle, Which::Female, Which::Icon, Which::Footprint, Which::Follow, Which::FollowFemale]
        );
        assert_eq!(of("SPECIES_UNFEZANT").len(), 7);
        // The ones that only have a macro, or nearly everything in one.
        for id in ["UNOWN_B", "ARCEUS_FIRE", "FLORGES_RED", "VIVILLON_ELEGANT", "ALCREMIE_STRAWBERRY_RUBY_CREAM"] {
            let all = [Which::Battle, Which::Icon, Which::Footprint, Which::Follow];
            assert_eq!(of(&format!("SPECIES_{id}")), all, "{id}");
        }
        let mut drawn = 0;
        for (n, mon) in all.all.iter().enumerate() {
            for which in all.parts(&mon.id).unwrap() {
                if n % 11 != 0 && which != Which::Female {
                    continue;
                }
                let body = all
                    .body(&f, &mon.id, which, &none, &plain)
                    .unwrap_or_else(|e| panic!("{} {which:?}: {e:?}", mon.id));
                let sheet = body.art.sheet(&f, false).unwrap_or_else(|e| panic!("{} {which:?}: {e:?}", mon.id));
                assert_eq!(sheet.poses.len(), body.poses.len(), "{} {which:?}", mon.id);
                assert!(body.moves.iter().flat_map(|m| &m.steps).all(|s| s.pose < sheet.poses.len()), "{}", mon.id);
                drawn += 1;
            }
        }
        assert!(drawn > 400, "{drawn}");
        // Nearly all of them can go behind the hero: the giants cannot.
        let goes: Vec<&Mon> = all.all.iter().filter(|m| m.whole(Which::Follow)).collect();
        let stays: Vec<&str> = all.all.iter().filter(|m| !m.whole(Which::Follow)).map(|m| m.id.as_str()).collect();
        assert!(goes.len() > 1400 && stays.len() < 150, "{}/{}: {stays:?}", goes.len(), all.all.len());
        let mut used = BTreeSet::new();
        for mon in &goes {
            let body = all.body(&f, &mon.id, Which::Follow, &none, &plain).unwrap();
            used.extend(body.art.files.iter().cloned());
            let poses = body.poses.len();
            assert!(poses == 6 || (poses == 8 && body.poses.iter().any(|p| p.side.as_deref() == Some("east"))));
            assert!(body.art.files.len() == 1 && body.moves.len() == 3 + usize::from(poses == 8), "{}", mon.id);
        }
        // Which ones cannot depends on the version of the engine. No picture the game carries is left out, but for the
        // Substitute's: the engine also has some in its folders that it never uses.
        let carried = std::fs::read_to_string(format!("{root}/src/data/graphics/pokemon.h")).unwrap();
        let female: Vec<_> = all.all.iter().filter(|m| m.whole(Which::FollowFemale)).collect();
        for mon in female {
            used.extend(all.body(&f, &mon.id, Which::FollowFemale, &none, &plain).unwrap().art.files);
        }
        let (mut left, mut ahead) = (BTreeSet::new(), vec!["graphics/pokemon".to_string()]);
        while let Some(dir) = ahead.pop() {
            for entry in std::fs::read_dir(format!("{root}/{dir}")).unwrap().map(|e| e.unwrap()) {
                let name = entry.file_name().into_string().unwrap();
                let path = format!("{dir}/{name}");
                if entry.file_type().unwrap().is_dir() {
                    ahead.push(path);
                } else if name.starts_with("overworld") && name.ends_with(".png") && !used.contains(&path) {
                    left.insert(path);
                }
            }
        }
        left.retain(|path| carried.contains(&format!("\"{path}\"")));
        assert_eq!(left, BTreeSet::from(["graphics/pokemon/question_mark/overworld.png".to_string()]));
        let without: Vec<&str> = all.all.iter().filter(|m| !m.whole(Which::Battle)).map(|m| m.id.as_str()).collect();
        assert!(without.is_empty(), "{without:?}");
        let body = all.body(&f, "SPECIES_BULBASAUR", Which::Battle, &none, &plain).unwrap();
        assert_eq!((body.art.files.len(), body.poses.len(), body.moves.len()), (2, 3, 1));
        assert!(body.moves[0].steps.len() > 3, "{:?}", body.moves);
        // The Egg is the same from everywhere, and a giant can be given the second pose the game has not drawn.
        assert_eq!(all.body(&f, "SPECIES_EGG", Which::Battle, &none, &plain).unwrap().poses.len(), 1);
        let giant = all.body(&f, "SPECIES_VENUSAUR_GMAX", Which::Battle, &none, &plain).unwrap();
        assert_eq!((giant.poses.len(), giant.moves.len(), giant.art.grows), (3, 1, true));

        let (same, tinted) = all.alike("SPECIES_VENUSAUR", Which::Battle, &plain);
        assert_eq!((same.len(), tinted), (0, vec!["SPECIES_VENUSAUR".to_string()]));
        let (same, _) = all.alike("SPECIES_SCATTERBUG_FANCY", Which::Battle, &plain);
        assert!(same.len() >= 19, "{same:?}");
        assert!(all.listed("SPECIES_BULBASAUR", Which::Icon).unwrap().len() == 1);
        assert!(all.listed("SPECIES_ALCREMIE_STRAWBERRY_RUBY_CREAM", Which::Icon).unwrap().len() > 5);
    }
}
