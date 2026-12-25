//! What is seen behind the ones who fight. The engine has a dozen of them, by the kind of ground of the battle; the
//! person's own go in files of Forge's, and each says where it comes out: on a kind of ground, in a place, or on a
//! kind of ground of a place.
//!
//! In the game it is a wall of squares of 8×8 points (see [`super::squares`]) of 64×32 of them. The screen shows the
//! first thirty of each row, down to the box where the battle is told; the rest goes past when the battle begins,
//! with the half of above coming from one side and the half of below from the other. The person draws the screen, and
//! what goes past is made from it here.

use super::films::{main_list, of_list, square, walled};
use super::sheet::{five, Colour, Fit, Sheet, COLOURS};
use super::squares::{seen, simpler, turned, Look, Points, Wall, SIDE};
use super::{Brought, Colours, InFilm, Opened, Pose};
use crate::cover::{read_colours, read_indexed, read_picture, write_colours, write_rgba, Indexed};
use crate::error::{ForgeError, Result};
use crate::fsx as fs;
use crate::gamedata::Choice;
use crate::host::Host;
use crate::kept::Files;
use crate::names;
use crate::page::{self, Page};
use crate::pokeart::{write_sprite, Notes};
use crate::project::{kind_of, Game};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const FORMAT: u32 = 1;
pub const FILE: &str = "forge/fondos.json";
/// Every one of them is called like this, and nothing else there is to draw.
const PREFIX: &str = "FONDO_";
const ENGINE: &str = "src/battle_bg.c";
const CODE: &str = "src/forge_fondos.c";
const START: &str =
    "// SeCaVa Forge >>> Los fondos de combate del proyecto. No lo edites a mano: Forge lo rehace cada vez.";
/// What is seen of it: the rest is under the box where the battle is told.
pub const SIZE: (usize, usize) = (240, 112);
/// The same, in squares.
const SEEN: (usize, usize) = (SIZE.0 / SIDE, SIZE.1 / SIDE);
/// The whole wall, that is kept in two blocks of 32×32.
const MAP: (usize, usize) = (64, 32);
/// Different squares that fit where the engine puts them.
const MOST: usize = 512;
/// Its lists of colours, and the number the engine gives the first one.
const LISTS: usize = 3;
const SLOT: u8 = 2;
/// Squares in a row of its picture.
const ACROSS: usize = 16;
/// The rows of the half of above when it all comes in.
const ABOVE: usize = 10;
/// From this row on it is the ground of the one of the person who plays, on the left; over it, the one of the other, on
/// the right. The squares of each where there is nobody.
const MINE: usize = 12;
const FREE_LEFT: std::ops::RangeInclusive<usize> = 0..=12;
const FREE_RIGHT: std::ops::RangeInclusive<usize> = 19..=29;
/// How many there can be.
const ROOM: usize = 60;

// ---------------------------------------------------------------- model

/// A kind of battle, as whoever plays tells it apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ground {
    Grass,
    LongGrass,
    Plain,
    Sand,
    Water,
    Pond,
    Underwater,
    Mountain,
    Cave,
    Building,
    Gym,
    Leader,
    Elite,
    Champion,
    Villains,
    Legends,
}

pub const GROUNDS: [Ground; 16] = [
    Ground::Grass,
    Ground::LongGrass,
    Ground::Plain,
    Ground::Sand,
    Ground::Water,
    Ground::Pond,
    Ground::Underwater,
    Ground::Mountain,
    Ground::Cave,
    Ground::Building,
    Ground::Gym,
    Ground::Leader,
    Ground::Elite,
    Ground::Champion,
    Ground::Villains,
    Ground::Legends,
];

impl Ground {
    /// What the engine calls it, after `BATTLE_ENVIRONMENT_`.
    fn engine(self) -> &'static [&'static str] {
        match self {
            Ground::Grass => &["GRASS"],
            Ground::LongGrass => &["LONG_GRASS"],
            Ground::Plain => &["PLAIN"],
            Ground::Sand => &["SAND"],
            Ground::Water => &["WATER"],
            Ground::Pond => &["POND"],
            Ground::Underwater => &["UNDERWATER"],
            Ground::Mountain => &["MOUNTAIN"],
            Ground::Cave => &["CAVE"],
            Ground::Building => &["BUILDING"],
            Ground::Gym => &["GYM"],
            Ground::Leader => &["LEADER"],
            Ground::Elite => &["SIDNEY", "PHOEBE", "GLACIA", "DRAKE"],
            Ground::Champion => &["CHAMPION"],
            Ground::Villains => &["MAGMA", "AQUA"],
            Ground::Legends => &["GROUDON", "KYOGRE", "RAYQUAZA"],
        }
    }

    /// Where the engine's own is: the folder with its squares and its map, and the file with its colours.
    fn files(self) -> [String; 3] {
        let (dir, colours) = match self {
            Ground::Grass => ("tall_grass", "tall_grass/palette"),
            Ground::LongGrass => ("long_grass", "long_grass/palette"),
            Ground::Plain => ("building", "plain/palette"),
            Ground::Sand => ("sand", "sand/palette"),
            Ground::Water => ("water", "water/palette"),
            Ground::Pond => ("pond_water", "pond_water/palette"),
            Ground::Underwater => ("underwater", "underwater/palette"),
            Ground::Mountain => ("rock", "rock/palette"),
            Ground::Cave => ("cave", "cave/palette"),
            Ground::Building => ("building", "building/palette"),
            Ground::Gym => ("building", "building/gym"),
            Ground::Leader => ("building", "building/leader"),
            Ground::Elite => ("stadium", "stadium/sidney"),
            Ground::Champion => ("stadium", "stadium/wallace"),
            Ground::Villains => ("stadium", "stadium/magma"),
            Ground::Legends => ("sky", "sky/palette"),
        };
        let at = "graphics/battle_environment";
        [format!("{at}/{dir}/tiles.png"), format!("{at}/{dir}/map.bin"), format!("{at}/{colours}.pal")]
    }
}

/// Where one comes out. With both, only there on that ground; with nothing, wherever no other one does.
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spot {
    /// The folder of a map: `PetalburgWoods`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub map: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ground: Option<Ground>,
}

/// One of the person's own.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Backdrop {
    /// `FONDO_*`. Empty in one that is new.
    #[serde(default)]
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub spots: Vec<Spot>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Saved {
    #[serde(default)]
    format: u32,
    #[serde(default)]
    backdrops: Vec<Backdrop>,
}

/// One that has just been kept, and what an image of the person's lost to fit.
#[derive(Debug, Clone, Serialize)]
pub struct Kept {
    pub backdrop: Backdrop,
    pub notes: Notes,
}

#[derive(Debug, Clone, Serialize)]
pub struct View {
    /// This engine has where to put them.
    pub available: bool,
    pub backdrops: Vec<Backdrop>,
    pub grounds: Vec<Ground>,
    /// How many more fit.
    pub room: usize,
}

// ---------------------------------------------------------------- the project

fn files<'a>(host: &'a Host, root: &'a str) -> Files<'a> {
    Files::new(host, root, "backdrop_file")
}

fn load(f: &Files) -> Result<Saved> {
    let saved: Saved = f.own(FILE)?.unwrap_or_default();
    if saved.format > FORMAT {
        return Err(ForgeError::new("project_too_new", FILE));
    }
    Ok(saved)
}

/// Its picture, its map and its colours.
fn own(id: &str) -> [String; 3] {
    folder(id.strip_prefix(PREFIX).unwrap_or(id))
}

fn folder(name: &str) -> [String; 3] {
    let dir = format!("graphics/battle_environment/forge/{}", name.to_lowercase());
    [format!("{dir}/tiles.png"), format!("{dir}/map.bin"), format!("{dir}/palette.pal")]
}

/// Where the first versions kept one called «Fondo…»: with the one called the same without that word.
fn shared(id: &str) -> Option<[String; 3]> {
    let name = id.trim_start_matches(PREFIX);
    (id.strip_prefix(PREFIX) != Some(name)).then(|| folder(name))
}

/// Gives a folder of its own to each one that shared it. With another one's drawing over its own, it has that one.
fn apart(f: &Files, saved: &Saved) -> Result<()> {
    for b in &saved.backdrops {
        let Some(from) = shared(&b.id) else { continue };
        if is_lost(f, &b.id)? && has(f, &from)? {
            for (from, to) in from.iter().zip(own(&b.id)) {
                f.write(&to, &f.bytes(from)?)?;
            }
        }
    }
    let there: Vec<[String; 3]> = saved.backdrops.iter().map(|b| own(&b.id)).collect();
    let old = saved.backdrops.iter().filter_map(|b| shared(&b.id)).filter(|old| !there.contains(old));
    old.flatten().try_for_each(|rel| f.retire(&rel))
}

/// The drawing of one that shared its folder went away with the other one: where it comes out is the game's, until it
/// is drawn again.
fn is_lost(f: &Files, id: &str) -> Result<bool> {
    Ok(shared(id).is_some() && !has(f, &own(id))?)
}

fn has(f: &Files, [png, ..]: &[String; 3]) -> Result<bool> {
    Ok(f.maybe(png)?.is_some_and(|bytes| !bytes.is_empty()))
}

/// It is one of these, by its id.
pub(super) fn is(id: &str) -> bool {
    id.starts_with(PREFIX)
}

pub fn view(host: &Host, root: &str) -> Result<View> {
    let f = files(host, root);
    let backdrops = load(&f)?.backdrops;
    let engine = f.maybe(ENGINE)?.and_then(|b| String::from_utf8(b).ok());
    let emerald = kind_of(host, root).0 == Game::Emerald;
    // In the other game nobody fights in these.
    let only = [Ground::Elite, Ground::Villains, Ground::Legends];
    Ok(View {
        available: engine.is_some_and(|text| patched(&page::without(&text, START)).is_ok()),
        room: ROOM - backdrops.len().min(ROOM),
        backdrops,
        grounds: GROUNDS.into_iter().filter(|g| emerald || !only.contains(g)).collect(),
    })
}

/// Their names, to tell one from another.
pub(super) fn choices(host: &Host, root: &str) -> Result<Vec<Choice>> {
    let all = load(&files(host, root))?.backdrops;
    Ok(all.into_iter().map(|b| Choice { id: b.id, name: b.name, ..Default::default() }).collect())
}

/// Keeps one: a new one if it has no id, that needs its drawing. Where it comes out, no other one does any more.
pub fn save(host: &Host, root: &str, mut one: Backdrop, sheet: Option<&Sheet>) -> Result<Backdrop> {
    fs::together(host, root, || {
        let f = files(host, root);
        let mut saved = load(&f)?;
        apart(&f, &saved)?;
        one.name = super::named(&one.name)?;
        one.spots.sort();
        one.spots.dedup();
        for map in one.spots.iter().filter_map(|s| s.map.as_ref()) {
            f.maybe(&crate::map::map_rel(map))?.ok_or_else(|| ForgeError::new("backdrop_place", map))?;
        }
        if one.id.is_empty() {
            if saved.backdrops.len() >= ROOM {
                return Err(ForgeError::new("backdrop_full", ROOM.to_string()));
            }
            let taken = |id: &str| saved.backdrops.iter().any(|b| b.id == format!("{PREFIX}{id}"));
            one.id = format!("{PREFIX}{}", names::id_of(&one.name, "NUEVO", taken));
            let sheet = sheet.ok_or_else(|| ForgeError::new("backdrop_empty", one.name.clone()))?;
            put(&f, &one.id, sheet)?;
            saved.backdrops.push(one.clone());
        } else {
            let at = saved.backdrops.iter().position(|b| b.id == one.id).ok_or_else(|| f.bad(&one.id))?;
            sheet.map_or(Ok(()), |sheet| put(&f, &one.id, sheet))?;
            saved.backdrops[at] = one.clone();
        }
        for other in saved.backdrops.iter_mut().filter(|b| b.id != one.id) {
            other.spots.retain(|s| !one.spots.contains(s));
        }
        store(&f, &mut saved)?;
        Ok(one)
    })
}

/// The same, with its drawing as it was left in the editor or as an image of any kind.
pub fn keep(host: &Host, root: &str, one: Backdrop, sheet: Option<Sheet>, image: Option<&[u8]>) -> Result<Kept> {
    let (sheet, notes) = match image {
        Some(image) => {
            let brought = bring(image)?;
            (Some(brought.sheet), brought.notes)
        }
        None => (sheet, Notes::default()),
    };
    Ok(Kept { backdrop: save(host, root, one, sheet.as_ref())?, notes })
}

/// Takes one away. Where it came out there is the one of the game again.
pub fn remove(host: &Host, root: &str, id: &str) -> Result<()> {
    fs::together(host, root, || {
        let f = files(host, root);
        let mut saved = load(&f)?;
        let at = saved.backdrops.iter().position(|b| b.id == id).ok_or_else(|| f.bad(id))?;
        apart(&f, &saved)?;
        saved.backdrops.remove(at);
        own(id).iter().try_for_each(|rel| f.retire(rel))?;
        store(&f, &mut saved)
    })
}

fn store(f: &Files, saved: &mut Saved) -> Result<()> {
    if saved.backdrops.is_empty() {
        f.retire(FILE)?;
    } else {
        saved.format = FORMAT;
        f.write_json(FILE, saved)?;
    }
    write(f, saved)
}

/// Leaves the engine as the project says.
pub fn sync(host: &Host, root: &str) -> Result<()> {
    fs::together(host, root, || {
        let f = files(host, root);
        let saved = load(&f)?;
        apart(&f, &saved)?;
        write(&f, &saved)
    })
}

// ---------------------------------------------------------------- in the engine

/// What the engine does before it goes for one of its own.
fn patched(text: &str) -> Result<String> {
    let mut page = Page::new(ENGINE, text, START, "backdrop_engine");
    let line = |s: &str| s.to_string();
    // From below to above, so that the lines that are found stay where they are.
    let load = page.find(0, |l| l.starts_with("bool8 LoadChosenBattleElement("))?;
    for (part, like) in [
        ("COLORES", "LoadPalette(gBattleEnvironmentInfo[GetBattleEnvironmentOverride()].palette, "),
        (
            "MAPA",
            "DecompressDataWithHeaderVram(gBattleEnvironmentInfo[GetBattleEnvironmentOverride()].background.tilemap, ",
        ),
        (
            "CUADRITOS",
            "DecompressDataWithHeaderVram(gBattleEnvironmentInfo[GetBattleEnvironmentOverride()].background.tileset, ",
        ),
    ] {
        let at = page.find(load, |l| l.starts_with(like))?;
        let ask = format!("        if (ForgeFondo(GetBattleEnvironmentOverride(), FORGE_FONDO_{part}))");
        page.put(at, &[ask, line("            break;")]);
    }
    for (name, ask) in [
        ("static void LoadBattleEnvironmentEntryGfx(", "ForgeFondoEntrada(GetBattleEnvironmentOverride())"),
        ("static void LoadBattleEnvironmentGfx(", "ForgeFondo(environment, FORGE_FONDO_ENTERO)"),
    ] {
        let at = page.find(0, |l| l.starts_with(name) && !l.ends_with(';'))?;
        let open = page.find(at, |l| l == "{")?;
        page.put(open + 1, &[format!("    if ({ask})"), line("        return;")]);
    }
    let last = page.lines.iter().rposition(|l| l.starts_with("#include"));
    let last = last.ok_or_else(|| ForgeError::new("backdrop_engine", ENGINE))?;
    let said = [
        "enum { FORGE_FONDO_CUADRITOS = 1, FORGE_FONDO_MAPA = 2, FORGE_FONDO_COLORES = 4, FORGE_FONDO_ENTERO = 7 };",
        "bool32 ForgeFondo(u32 environment, u32 parts);",
        "bool32 ForgeFondoEntrada(u32 environment);",
        "static u8 GetBattleEnvironmentOverride(void);",
    ];
    page.put(last + 1, &said.map(line));
    Ok(page.text())
}

/// The file of the engine with where each one comes out.
fn code(f: &Files, all: &[&Backdrop]) -> Result<String> {
    let mut out = String::from(
        "// Los fondos de combate del proyecto. No lo edites a mano: SeCaVa Forge lo rehace cada vez.\n\
         #include \"global.h\"\n#include \"battle.h\"\n#include \"bg.h\"\n#include \"decompress.h\"\n#include \"gpu_regs.h\"\n\
         #include \"palette.h\"\n#include \"constants/battle.h\"\n#include \"constants/maps.h\"\n\n\
         enum { FORGE_FONDO_CUADRITOS = 1, FORGE_FONDO_MAPA = 2, FORGE_FONDO_COLORES = 4 };\n\
         #define EN_TODOS 0xFFFF\n\n\
         struct ForgeFondo\n{\n    const u32 *cuadritos;\n    const u32 *mapa;\n    const u16 *colores;\n};\n\n\
         struct ForgeSitio\n{\n    u16 mapa;\n    u16 terreno;\n    u16 fondo;\n};\n\n\
         bool32 ForgeFondo(u32 environment, u32 parts);\nbool32 ForgeFondoEntrada(u32 environment);\n\n",
    );
    for (n, b) in all.iter().enumerate() {
        let [png, map, pal] = own(&b.id);
        out += &format!("static const u32 sCuadritos{n}[] = INCGFX_U32(\"{png}\", \".4bpp.smol\");\n");
        out += &format!("static const u32 sMapa{n}[] = INCGFX_U32(\"{map}\", \".smolTM\");\n");
        out += &format!("static const u16 sColores{n}[] = INCGFX_U16(\"{pal}\", \".gbapal\");\n");
    }
    out += "\nstatic const struct ForgeFondo sFondos[] =\n{\n";
    for n in 0..all.len() {
        out += &format!("    {{ sCuadritos{n}, sMapa{n}, sColores{n} }},\n");
    }
    // The most exact first: a ground of a place, then a place, then a ground anywhere, then anything.
    let mut spots: Vec<(u8, String, String, usize)> = Vec::new();
    for (n, b) in all.iter().enumerate() {
        for spot in &b.spots {
            let map = match &spot.map {
                Some(map) => match f.maybe(&crate::map::map_rel(map))? {
                    Some(bytes) => {
                        serde_json::from_slice::<serde_json::Value>(&bytes)?["id"].as_str().map(str::to_string)
                    }
                    None => None,
                },
                None => None,
            };
            // A place that is no longer there is nowhere.
            if map.is_none() && spot.map.is_some() {
                continue;
            }
            let order = match (&map, spot.ground) {
                (Some(_), Some(_)) => 0,
                (Some(_), None) => 1,
                (None, Some(_)) => 2,
                (None, None) => 3,
            };
            let map = map.unwrap_or_else(|| "EN_TODOS".into());
            match spot.ground {
                Some(ground) => spots
                    .extend(ground.engine().iter().map(|g| (order, map.clone(), format!("BATTLE_ENVIRONMENT_{g}"), n))),
                None => spots.push((order, map, "EN_TODOS".into(), n)),
            }
        }
    }
    spots.sort();
    out += "};\n\n// Del sitio más concreto al más general: vale el primero que encaja.\nstatic const struct ForgeSitio sSitios[] =\n{\n";
    for (_, map, ground, n) in &spots {
        out += &format!("    {{ {map}, {ground}, {n} }},\n");
    }
    out += "    { EN_TODOS, BATTLE_ENVIRONMENT_COUNT, 0 },\n};\n\n";
    out += include_str!("backdrops.c");
    Ok(out)
}

fn write(f: &Files, saved: &Saved) -> Result<()> {
    let text = f.maybe(ENGINE)?.map(String::from_utf8).transpose().map_err(|_| f.bad(ENGINE))?;
    let plain = text.as_ref().map(|text| page::without(text, START));
    let mut all: Vec<&Backdrop> = Vec::new();
    for b in &saved.backdrops {
        if !is_lost(f, &b.id)? {
            all.push(b);
        }
    }
    if all.iter().all(|b| b.spots.is_empty()) {
        f.retire(CODE)?;
        return plain.map_or(Ok(()), |plain| f.write(ENGINE, plain.as_bytes()));
    }
    let plain = plain.ok_or_else(|| ForgeError::new("backdrop_engine", ENGINE))?;
    f.write(CODE, code(f, &all)?.as_bytes())?;
    f.write(ENGINE, patched(&plain)?.as_bytes())
}

// ---------------------------------------------------------------- the drawing

/// A sheet that is one of these.
fn points(sheet: &Sheet) -> Result<Vec<u8>> {
    let what = format!("{}×{}×{}", sheet.width, sheet.height, sheet.poses.len());
    let sound = (sheet.width, sheet.height) == SIZE && sheet.poses.len() == 1 && sheet.looks.is_empty();
    if !sound || sheet.colours.len() != LISTS * COLOURS {
        return Err(ForgeError::new("drawing_bad", what));
    }
    Ok(sheet.points()?.swap_remove(0))
}

/// What each square of the screen shows. A square has one list: the one most of its points are of.
fn looks(points: &[u8], colours: &[Colour]) -> Vec<Look> {
    let one = |n: usize| {
        let points = square(points, SIZE.0, n);
        let k = main_list(&points);
        Look::new(points.map(|p| of_list(p, k, colours) % COLOURS as u8), k as u8 + SLOT)
    };
    (0..SEEN.0 * SEEN.1).map(one).collect()
}

fn wall(wanted: Vec<Look>) -> Wall {
    // The first square is the empty one: it is what is behind while the battle comes in.
    let blank = [0; SIDE * SIDE];
    Wall {
        squares: vec![blank],
        across: ACROSS,
        most: MOST,
        deep: false,
        keep: [0].into(),
        held: Vec::new(),
        entries: vec![0; wanted.len()],
        wanted,
    }
}

fn crowded((used, most): (usize, usize)) -> ForgeError {
    ForgeError::new("drawing_squares", format!("{used}/{most}"))
}

fn put(f: &Files, id: &str, sheet: &Sheet) -> Result<()> {
    let points = points(sheet)?;
    let wall = wall(looks(&points, &sheet.colours));
    let built = wall.build().ok_or_else(|| crowded(wall.needed()))?;
    let count = built.count.next_multiple_of(ACROSS);
    let (w, h) = (ACROSS * SIDE, count / ACROSS * SIDE);
    let mut img = Indexed { w, h, px: vec![0; w * h], colours: sheet.colours[..COLOURS].to_vec() };
    for (&n, look) in &built.new {
        for (i, &p) in look.points.iter().enumerate() {
            img.px[(n / ACROSS * SIDE + i / SIDE) * w + n % ACROSS * SIDE + i % SIDE] = p;
        }
    }
    let [png, map, pal] = own(id);
    f.write(&png, &write_sprite(&img)?)?;
    f.write(&map, &in_blocks(&whole(&built.entries, &points, &sheet.colours)))?;
    f.write(&pal, &write_colours(&sheet.colours))
}

const FLIP_ACROSS: u16 = 1 << 10;
const FLIP_DOWN: u16 = 1 << 11;

/// The whole wall from what is seen of it. To the right of the screen goes what comes in with the half of above and,
/// at the end, what comes in with the half of below: more of the ground where there is nobody, back and forth, from
/// the square that goes best with the edge.
fn whole(seen: &[u16], points: &[u8], colours: &[Colour]) -> Vec<u16> {
    let mut out = vec![0; MAP.0 * MAP.1];
    let more = MAP.0 - SEEN.0;
    let above = strip(points, colours, 0..ABOVE, FREE_LEFT, SIZE.0 - 1, 1);
    let between = strip(points, colours, ABOVE..MINE, FREE_LEFT, 0, -1);
    let below = strip(points, colours, MINE..SEEN.1, FREE_RIGHT, 0, -1);
    for row in 0..MAP.1 {
        // Under the box, and over the screen when it shakes: the last row again, and the first one.
        let (from, down) = match row {
            r if r < SEEN.1 => (r, 0),
            r if r < MAP.1 - 2 => (SEEN.1 - 1, if (r - SEEN.1).is_multiple_of(2) { FLIP_DOWN } else { 0 }),
            r => (0, if r == MAP.1 - 1 { FLIP_DOWN } else { 0 }),
        };
        let line = &seen[from * SEEN.0..][..SEEN.0];
        let to = &mut out[row * MAP.0..][..MAP.0];
        for (x, &entry) in line.iter().enumerate() {
            to[x] = entry ^ down;
        }
        for n in 0..more {
            let (at, (x, flip)) = match from {
                r if r < ABOVE => (SEEN.0 + n, above(n)),
                r if r < MINE => (MAP.0 - 1 - n, between(n)),
                _ => (MAP.0 - 1 - n, below(n)),
            };
            to[at] = line[x] ^ down ^ if flip { FLIP_ACROSS } else { 0 };
        }
    }
    out
}

/// Which square goes in each place after the edge of the screen, and whether it is seen in a mirror. `edge`: the
/// column of points it starts from. `way`: to the right, or to the left.
fn strip(
    points: &[u8],
    colours: &[Colour],
    rows: std::ops::Range<usize>,
    free: std::ops::RangeInclusive<usize>,
    edge: usize,
    way: isize,
) -> impl Fn(usize) -> (usize, bool) {
    let apart = |a: usize, b: usize| -> u32 {
        let of = |y: usize, x: usize| five(colours[points[y * SIZE.0 + x] as usize]);
        let one = |y: usize| (0..3).map(|i| (of(y, a)[i] as i32 - of(y, b)[i] as i32).pow(2) as u32).sum::<u32>();
        (rows.start * SIDE..rows.end * SIDE).map(one).sum()
    };
    let (first, last) = (*free.start(), *free.end());
    // Not in a mirror, it goes on the way the strip goes; in a mirror, the other way.
    let touches = |x: usize, flip: bool| if (way > 0) != flip { x * SIDE } else { x * SIDE + SIDE - 1 };
    let all = (first..=last).flat_map(|x| [(x, false), (x, true)]);
    let best = all.min_by_key(|&(x, flip)| apart(edge, touches(x, flip))).unwrap_or((first, false));
    let mut order = vec![best];
    while order.len() < MAP.0 {
        let (x, flip) = order[order.len() - 1];
        let next = x as isize + if flip { -way } else { way };
        // At the end of the free ground, back over it in a mirror.
        let inside = (first as isize..=last as isize).contains(&next);
        order.push(if inside { (next as usize, flip) } else { (x, !flip) });
    }
    move |n| order[n]
}

/// As it is in the file: a block of 32×32, and then the other one.
fn in_blocks(entries: &[u16]) -> Vec<u8> {
    let block = |b: usize| (0..MAP.1 * 32).map(move |i| i / 32 * MAP.0 + b * 32 + i % 32);
    block(0).chain(block(1)).flat_map(|at| entries[at].to_le_bytes()).collect()
}

/// The screen that some files of the game show.
fn read(f: &Files, [png, map, pal]: &[String; 3]) -> Result<Sheet> {
    let img = crate::cover::read_tiles(&f.bytes(png)?, png)?;
    let (bytes, mut colours) = (f.bytes(map)?, read_colours(&f.bytes(pal)?, pal)?);
    colours.resize(LISTS * COLOURS, [0; 3]);
    let across = img.w / SIDE;
    let squares: Vec<Points> = (0..across * (img.h / SIDE))
        .map(|n| {
            std::array::from_fn(|i| {
                img.px[(n / across * SIDE + i / SIDE) * img.w + n % across * SIDE + i % SIDE] % COLOURS as u8
            })
        })
        .collect();
    let mut points = vec![0; SIZE.0 * SIZE.1];
    for n in 0..SEEN.0 * SEEN.1 {
        let (x, y) = (n % SEEN.0, n / SEEN.0);
        let entry = bytes.get((y * 32 + x) * 2..).and_then(|b| b.first_chunk::<2>()).ok_or_else(|| f.bad(map))?;
        let look = seen(&squares, u16::from_le_bytes(*entry), false);
        let k = look.list.saturating_sub(SLOT).min(LISTS as u8 - 1) * COLOURS as u8;
        for (i, &p) in look.points.iter().enumerate() {
            points[(y * SIDE + i / SIDE) * SIZE.0 + x * SIDE + i % SIDE] = if p == 0 { 0 } else { k + p };
        }
    }
    Ok(sheet(&points, colours))
}

fn sheet(points: &[u8], colours: Vec<Colour>) -> Sheet {
    let mut out = Sheet::of(SIZE.0, SIZE.1, &[points.to_vec()], &[]);
    out.colours = colours;
    out
}

pub(super) fn drawn(f: &Files, id: &str) -> Result<Sheet> {
    if !is_lost(f, id)? {
        return read(f, &own(id));
    }
    // Still in the folder it shared, or it starts again from the one of the game that was there.
    let old = shared(id).unwrap_or_default();
    if has(f, &old)? {
        return read(f, &old);
    }
    let all = load(&files(f.host, f.root))?.backdrops;
    let one = all.iter().find(|b| b.id == id).ok_or_else(|| f.bad(id))?;
    from_game(f, one.spots.iter().find_map(|s| s.ground))
}

/// How the game has a ground, or nothing.
fn from_game(f: &Files, ground: Option<Ground>) -> Result<Sheet> {
    match ground {
        Some(ground) => read(f, &ground.files()),
        None => {
            let grey = |i: usize| [(i % COLOURS * 16) as u8; 3];
            Ok(sheet(&vec![15; SIZE.0 * SIZE.1], (0..LISTS * COLOURS).map(grey).collect()))
        }
    }
}

pub(super) fn open(f: &Files, id: &str) -> Result<Opened> {
    opened(drawn(f, id)?)
}

fn opened(sheet: Sheet) -> Result<Opened> {
    let squares = Some(measure(&sheet)?);
    Ok(Opened {
        sheet,
        poses: vec![Pose { key: "whole".into(), ..Pose::default() }],
        moves: Vec::new(),
        colours: Colours::Free,
        lists: Vec::new(),
        same: Vec::new(),
        tinted: Vec::new(),
        changed: false,
        recoloured: false,
        reduced: false,
        floors: Vec::new(),
        film: Some(InFilm { squares, whole: true, ..InFilm::default() }),
    })
}

pub(super) fn draw(f: &Files, id: &str, sheet: &Sheet) -> Result<()> {
    if !load(&files(f.host, f.root))?.backdrops.iter().any(|b| b.id == id) {
        return Err(f.bad(id));
    }
    put(f, id, sheet)
}

/// What a new one starts from: how the game has that ground, or nothing.
pub fn start(host: &Host, root: &str, from: Option<Ground>) -> Result<Opened> {
    opened(from_game(&files(host, root), from)?)
}

/// How many different squares it takes, and how many fit.
pub(super) fn measure(sheet: &Sheet) -> Result<(usize, usize)> {
    Ok(wall(looks(&points(sheet)?, &sheet.colours)).needed())
}

/// Makes squares that look alike the same one until they fit.
pub(super) fn simplify(sheet: &Sheet) -> Result<Sheet> {
    let mut out = sheet.clone();
    let far: Vec<Vec<u32>> = {
        let see = |i: usize| (!i.is_multiple_of(COLOURS)).then(|| five(sheet.colours[i]));
        let apart = |a: Option<Colour>, b: Option<Colour>| match (a, b) {
            (Some(a), Some(b)) => (0..3).map(|i| (a[i] as i32 - b[i] as i32).pow(2) as u32).sum(),
            (None, None) => 0,
            _ => 6000,
        };
        let all: Vec<Option<Colour>> = (0..sheet.colours.len()).map(see).collect();
        all.iter().map(|&a| all.iter().map(|&b| apart(a, b)).collect()).collect()
    };
    // The same one, however it is turned.
    let one = |p: &Points| (0..4).map(|how| (turned(p, how), how)).min().unwrap_or((*p, 0));
    for _ in 0..20 {
        let (used, most) = measure(&out)?;
        if used <= most {
            return Ok(out);
        }
        let mut points = points(&out)?;
        let mut can: BTreeMap<Points, u32> = BTreeMap::new();
        for n in 0..SEEN.0 * SEEN.1 {
            *can.entry(one(&square(&points, SIZE.0, n)).0).or_default() += 1;
        }
        let gone = simpler(&can, &[], &far, true, used - most);
        if gone.is_empty() {
            break;
        }
        for n in 0..SEEN.0 * SEEN.1 {
            let (p, how) = one(&square(&points, SIZE.0, n));
            if let Some(new) = gone.get(&p) {
                for (i, &p) in turned(new, how).iter().enumerate() {
                    points[(n / SEEN.0 * SIDE + i / SIDE) * SIZE.0 + n % SEEN.0 * SIDE + i % SIDE] = p;
                }
            }
        }
        out.put(&[points]);
    }
    let (used, most) = measure(&out)?;
    if used <= most {
        Ok(out)
    } else {
        Err(crowded((used, most)))
    }
}

/// An image of the person's as one of these. One that is already made for the game goes as it is; one with the shape
/// of the whole screen loses what the box of the battle hides; any other is made to fit.
pub fn bring(image: &[u8]) -> Result<Brought> {
    if let Some(sheet) = ready(image) {
        return Ok(Brought { sheet, notes: Notes::default(), all: false });
    }
    let blank = sheet(&vec![0; SIZE.0 * SIZE.1], vec![[0; 3]; LISTS * COLOURS]);
    let cut = match read_picture(image) {
        Ok(pic) if pic.w == SIZE.0 && pic.h > SIZE.1 => {
            let px: Vec<u8> = pic.px[..SIZE.0 * SIZE.1].iter().flatten().copied().collect();
            Some(write_rgba(&px, SIZE.0, SIZE.1)?)
        }
        _ => None,
    };
    let mut out = walled(&blank, 0, cut.as_deref().unwrap_or(image), (&[], &[]), Fit::Cover)?;
    let simple = simplify(&out.sheet)?;
    out.notes.fewer_squares = simple.poses != out.sheet.poses;
    out.sheet = simple;
    out.all = false;
    Ok(out)
}

/// The image, if it is one that the game can have just like that: of its size, with a list of colours whose numbers
/// go by sixteens, a single sixteen in each square, and not too many squares.
fn ready(image: &[u8]) -> Option<Sheet> {
    let mut img = read_indexed(image, "").ok()?;
    let mut colours = std::mem::take(&mut img.colours);
    let most = LISTS * COLOURS;
    if (img.w, img.h) != SIZE || img.px.iter().any(|&p| p as usize >= most || (p as usize).is_multiple_of(COLOURS)) {
        return None;
    }
    colours.truncate(most);
    colours.resize(most, [0; 3]);
    let alone = |n: usize| square(&img.px, SIZE.0, n).iter().map(|p| *p as usize / COLOURS).collect::<BTreeSet<_>>();
    let out = sheet(&img.px, colours);
    let fits =
        (0..SEEN.0 * SEEN.1).all(|n| alone(n).len() == 1) && measure(&out).is_ok_and(|(used, most)| used <= most);
    fits.then_some(out)
}

#[cfg(test)]
mod tests;
