//! The person's own graphics for maps.
//!
//! An image they give (a house, a tree, a piece of floor) becomes a piece to
//! paint with. The engine draws a map with two sets of tiles: a basic one
//! (grass, trees, the Pokémon Center…) and the one of the place (the houses of
//! a town). The game's sets of a place are nearly full, so the person's images
//! go in a set of their own that takes that second seat: a map drawn with it
//! has the game's basic tiles and the person's. There can be as many as kinds
//! of place («the wood», «the town»), and a group can also have a basic set of
//! the person's: then nothing in the map is the game's, there is twice the
//! room, and the groups that share it can be next to each other.
//!
//! The sets are kept in the engine's own form (`data/tilesets/secondary/forge_*`
//! and their lines in `src/data/tilesets/*.h`), so the game builds them like any
//! other and Porymap opens them. What each image became is written down under
//! `forge/graficos/`, with the image as it was given: the engine's files are
//! made from there (see [`family`]).

use crate::cover::{self, Picture};
use crate::error::{ForgeError, Result};
use crate::fsx as fs;
use crate::host::Host;
use crate::map::{self, Ctx, Limits, Sets, TilesetIndex};
use crate::pieces::Piece;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap};

mod change;
mod colours;
mod does;
mod engine;
mod family;
mod groups;
mod image;
mod moving;
mod painting;
mod sheet;

pub use change::{change, piece, remove, rename, Mine, Used};
pub use does::{all as happens, Happens};
pub use groups::{create as create_group, groups, remove as remove_group, rename as rename_group, Group};
pub use image::SIDE;
pub use moving::POSES;
pub(crate) use painting::told;
pub use painting::{
    border, border_back, paint, paint_map, place_map, set_border, Around, Border, Painted, Plan, Spread, Stroke, Told,
    What, WholeMap,
};

use family::{Art, Book, Family, Is, Kept, Set, Settled};
use sheet::Seat;

/// Start of the name of a set of the person's graphics.
const PREFIX: &str = "gTileset_Forge";
const KEPT: &str = "forge/graficos";
/// What the engine had, kept before Forge writes over it, as for the title screen and the menus.
const ORIGINAL: &str = "forge/original";
/// 2: the books have all it takes to make the engine's files. Before, part of it was only in those.
const FORMAT: u32 = 2;
const LAYOUTS: &str = "data/layouts/layouts.json";
const GRAPHICS: &str = "src/data/tilesets/graphics.h";
const METATILES: &str = "src/data/tilesets/metatiles.h";
const HEADERS: &str = "src/data/tilesets/headers.h";
const BEHAVIOURS: &str = "include/constants/metatile_behaviors.h";

/// How far a colour can be from the one that was drawn (5 bits a channel) and still pass for it.
const CLOSE: u8 = 3;
/// The first square of a basic set of the person's: nothing, and one can walk on it.
const BLANK: u16 = map::GROUND << 10;

/// Whether a set is one of the person's graphics, not one of the game's.
pub(crate) fn is_own(tileset: &str) -> bool {
    tileset.starts_with(PREFIX)
}

fn write(c: &Ctx, rel: &str, contents: &[u8]) -> Result<()> {
    let p = c.path(rel);
    if fs::read(&p).ok().as_deref() == Some(contents) {
        return Ok(()); // unchanged: keep the date so make does not rebuild
    }
    if let Some(dir) = p.parent() {
        fs::create_dir_all(dir)?;
    }
    fs::write(&p, contents).map_err(|e| ForgeError::new("map_write", format!("{rel}: {e}")))
}

/// How a set of the person's is called, and where it is.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Names {
    /// `gTileset_ForgeGeneral`
    sym: String,
    /// `ForgeGeneral`
    tag: String,
    /// `data/tilesets/secondary/forge_general`
    dir: String,
    /// It takes the seat of the basic set.
    basic: bool,
}

impl Names {
    /// The first set that goes with a basic one, which is the one a map takes if nobody says another.
    fn of(idx: &TilesetIndex, primary: &str) -> Names {
        let tag = format!("Forge{}", primary.trim_start_matches("gTileset_").replace('_', ""));
        // `data/tilesets/primary/general/tiles.png` → `general`
        let folder = idx
            .structs
            .get(primary)
            .and_then(|fields| idx.single.get(fields.get("tiles")?))
            .and_then(|path| path.rsplit('/').nth(1))
            .map_or_else(|| tag.to_lowercase(), str::to_string);
        Names {
            sym: format!("gTileset_{tag}"),
            dir: format!("data/tilesets/secondary/forge_{folder}"),
            tag,
            basic: false,
        }
    }
}

/// What the person says of the image. The names are the ones of the app's orders.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Look {
    /// Per square, row by row: 0 it stops the player, 1 the player steps on
    /// it, 2 the player passes behind it. Empty: what happens there says it, or
    /// else everything stops the player.
    #[serde(default, rename = "paso")]
    pub walk: Vec<u8>,
    /// The square that is a door, if it has one.
    #[serde(default, rename = "puerta")]
    pub door: Option<usize>,
    /// Per square: what happens there, one of [`happens`]. Empty: nothing.
    #[serde(default, rename = "hace")]
    pub does: Vec<Option<String>>,
    /// Poses side by side in the image, and the frames each one is seen.
    #[serde(default, rename = "posturas")]
    pub poses: Option<usize>,
    #[serde(default, rename = "fotogramas")]
    pub every: Option<usize>,
    /// The squares are the ones the image has: the empty ones around it stay.
    #[serde(default, rename = "entera")]
    pub whole: bool,
    /// Whether it goes to the basic set of the group, which others can share. If nobody says, where there is room.
    #[serde(default, rename = "comun")]
    pub common: Option<bool>,
    /// If it is a ground with edges: which square of the image goes where.
    #[serde(default, rename = "terreno")]
    pub terrain: Option<Terrain>,
    /// The name another program knows it by.
    #[serde(default, rename = "clave")]
    pub key: Option<String>,
    /// The piece that is under its gaps. If nobody says, the floor of the map.
    #[serde(default, rename = "suelo")]
    pub floor: Option<String>,
}

/// The squares of a ground with edges: its part → the square of the image, across and down.
pub type Terrain = BTreeMap<String, [usize; 2]>;

// ---------------------------------------------------------------- the project

/// A map, its drawing and the sets it is drawn with.
struct Place {
    layout: Value,
    blocks: Vec<u16>,
    limits: Limits,
    wide: bool,
    idx: TilesetIndex,
    /// The set of the person's it would take by itself.
    names: Names,
}

impl Place {
    fn of(c: &Ctx, name: &str) -> Result<Place> {
        let (_, layout, blocks) = map::load_blocks(c, name)?;
        let wide = layout["layout_version"] == "frlg";
        let idx = map::index_tilesets(c)?;
        let names = Names::of(&idx, layout["primary_tileset"].as_str().unwrap_or_default());
        Ok(Place { blocks, limits: if wide { map::FRLG } else { map::EMERALD }, wide, idx, names, layout })
    }

    fn primary(&self) -> &str {
        self.layout["primary_tileset"].as_str().unwrap_or_default()
    }

    fn secondary(&self) -> &str {
        self.layout["secondary_tileset"].as_str().unwrap_or_default()
    }

    fn using(&self) -> bool {
        is_own(self.secondary())
    }

    /// Whether a block is drawn with a tile of the place's set.
    fn of_place(&self, block: u16) -> bool {
        (block & 0x3FF) as usize >= self.limits.metatiles
    }

    /// The map's own floor, only among the basic blocks if `basic`.
    fn floor(&self, sets: &Sets, basic: bool) -> Option<u16> {
        sets.ground(self.blocks.iter().copied().filter(|&b| !(basic && self.of_place(b)))).map(|(b, _)| b)
    }
}

/// What a map has to do with the person's graphics.
#[derive(Debug, Clone, Serialize)]
pub struct State {
    /// The map is drawn with the person's graphics.
    pub using: bool,
    /// The set of the place the map is drawn with now (`Petalburg`).
    pub place: String,
    /// The group of the person's it has, or would have if nobody says another.
    #[serde(rename = "grupo")]
    pub group: String,
    /// The name they gave to it.
    #[serde(rename = "titulo")]
    pub title: Option<String>,
    /// Nothing in it is of the game.
    #[serde(rename = "todo")]
    pub whole: bool,
    /// If it changed to the person's: squares drawn with tiles of the place
    /// that would be left as floor, and how many of them are doors.
    pub lost: usize,
    pub doors: usize,
    /// Other maps that have this same drawing, and change with it.
    pub others: usize,
    /// If it can go back to the graphics of its place: the squares painted since it left them.
    pub back: Option<usize>,
    /// Images the person has already given for this kind of map.
    pub pieces: usize,
}

pub fn state(host: &Host, root: &str, map: &str) -> Result<State> {
    let c = Ctx { host, root };
    let p = Place::of(&c, map)?;
    let using = p.using();
    let width = p.layout["width"].as_u64().unwrap_or(0) as usize;
    let lost: Vec<bool> = p.blocks.iter().map(|&b| !using && p.of_place(b)).collect();
    // The games reuse one drawing for every Pokémon Center: a square is a door if it is one in any of its maps.
    let mut others = 0;
    let mut doors = BTreeSet::new();
    for m in map::list(host, root)?.iter().filter(|m| p.layout["id"] == m.layout.as_str()) {
        others += usize::from(m.name != map);
        let read = c.json(&format!("data/maps/{}/map.json", m.name))?;
        for e in read["warp_events"].as_array().into_iter().flatten() {
            let at = |k: &str| e[k].as_u64().unwrap_or(u64::MAX) as usize;
            let square = at("y").saturating_mul(width).saturating_add(at("x"));
            if at("x") < width && lost.get(square) == Some(&true) {
                doors.insert(square);
            }
        }
    }
    let mut back = if using { before(&c, &p.layout, p.blocks.len()) } else { None };
    let group = if using { p.secondary() } else { &p.names.sym }.trim_start_matches("gTileset_").to_string();
    if let Some(was) = back.as_mut().filter(|was| was.floor == BLANK && is_own(p.primary())) {
        // Its group had nothing then: its first ground is what the map was filled with later.
        let family = Family::load(&c, &p.idx, p.primary(), p.wide)?;
        was.floor = family.find(p.secondary()).and_then(|s| family.default_floor(s)).unwrap_or(BLANK);
    }
    let book = family::read_book(&c, &group)?.unwrap_or_default();
    let common =
        if is_own(p.primary()) { family::read_book(&c, p.primary().trim_start_matches("gTileset_"))? } else { None };
    Ok(State {
        using,
        place: p.secondary().trim_start_matches("gTileset_").to_string(),
        title: book.title.clone(),
        whole: is_own(p.primary()),
        group,
        lost: lost.iter().filter(|&&l| l).count(),
        doors: doors.len(),
        others,
        back: back.map(|was| {
            // What it was left with when it changed.
            let left = was.blocks.iter().map(|&b| if was.filled || p.of_place(b) { was.floor } else { b });
            left.zip(&p.blocks).filter(|(left, now)| left != *now).count()
        }),
        pieces: book.pieces.len() + common.map_or(0, |b| b.pieces.len()),
    })
}

/// A map's drawing before it took the person's graphics. It is kept with its border under `forge/original/`, and
/// next to it what else is needed to go back.
struct Before {
    blocks: Vec<u16>,
    border: Vec<u8>,
    /// The set of the place it was drawn with, and the basic one.
    set: String,
    primary: String,
    size: [Option<Value>; 2],
    /// The block that was left where something of the place was.
    floor: u16,
    /// The basic set changed too, and that block was left everywhere.
    filled: bool,
}

#[derive(Serialize, Deserialize)]
struct BeforeNote {
    format: u32,
    secondary_tileset: String,
    /// The first versions only wrote it down if it was going to change, and then `filled` goes without saying.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    primary_tileset: Option<String>,
    floor: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    filled: Option<bool>,
    /// How big what goes around it was, if its kind of map says it.
    #[serde(default, skip_serializing_if = "is_unsaid")]
    border: [Option<Value>; 2],
}

fn is_unsaid(size: &[Option<Value>; 2]) -> bool {
    size.iter().all(Option::is_none)
}

/// Where the drawing, the border and the note of a layout are kept.
fn before_rels(layout: &Value) -> [String; 3] {
    let kept = |key: &str| format!("{ORIGINAL}/{}", layout[key].as_str().unwrap_or_default());
    [kept("blockdata_filepath"), kept("border_filepath"), kept("blockdata_filepath") + ".json"]
}

/// Forgets what a layout had before the person's graphics and around it. Whatever it is from now on, it never had that.
pub(crate) fn forget_layout(host: &Host, root: &str, layout: &Value) -> Result<()> {
    let c = Ctx { host, root };
    for rel in before_rels(layout) {
        if fs::exists(c.path(&rel)) {
            fs::retire(c.path(&rel), b"").map_err(|e| ForgeError::new("map_write", format!("{rel}: {e}")))?;
        }
    }
    painting::forget_border(&c, layout)
}

/// What a layout of `size` squares had before, if it was kept and still is of that size.
fn before(c: &Ctx, layout: &Value, size: usize) -> Option<Before> {
    let [map, border, note] = before_rels(layout);
    if !fs::exists(c.path(&note)) {
        return None;
    }
    let note: BeforeNote = serde_json::from_slice(&c.read(&note).ok()?).ok()?;
    let blocks: Vec<u16> = c.read(&map).ok()?.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect();
    if note.format > FORMAT || blocks.len() != size {
        return None;
    }
    let now = layout["primary_tileset"].as_str().unwrap_or_default();
    let said = note.primary_tileset.filter(|p| !is_own(p));
    // It says the floor of the first group. The one that covered all of it later was the first ground of the other.
    let later = note.filled.is_none() && said.is_none() && is_own(now);
    Some(Before {
        blocks,
        border: c.read(&border).ok()?,
        filled: note.filled.unwrap_or(said.is_some() || is_own(now)),
        // Nobody wrote it down and it is still the same, or it changed later.
        primary: said
            .or_else(|| (!is_own(now)).then(|| now.to_string()))
            .or_else(|| usual_primary(c, layout, &note.secondary_tileset))?,
        set: note.secondary_tileset,
        size: note.border,
        floor: if later { BLANK } else { note.floor },
    })
}

/// The basic set of the game that goes with one of a place, for a map nobody knows it of any more: the one the other
/// maps have with it. A few go with two: then it is the one of the groups there are, as the map took the person's
/// graphics first with a group that goes with that very one.
fn usual_primary(c: &Ctx, layout: &Value, set: &str) -> Option<String> {
    let mut times: BTreeMap<String, usize> = BTreeMap::new();
    let same = |l: &&Value| l["layout_version"] == layout["layout_version"] && l["secondary_tileset"] == set;
    for primary in map::layouts(c).ok()?.iter().filter(same).filter_map(|l| l["primary_tileset"].as_str()) {
        if !is_own(primary) {
            *times.entry(primary.to_string()).or_default() += 1;
        }
    }
    let wide = layout["layout_version"] == "frlg";
    let of = family::books(c).ok()?.into_iter().filter(|(_, b)| !b.basic && b.format >= 2 && b.wide == wide);
    let of: BTreeSet<String> = of.filter_map(|(_, b)| b.with).filter(|with| !is_own(with)).collect();
    let most = |some: &dyn Fn(&str) -> bool| {
        times.iter().filter(|(p, _)| some(p)).max_by_key(|(_, &n)| n).map(|(p, _)| p.clone())
    };
    most(&|p| of.contains(p)).or_else(|| most(&|_| true)).or_else(|| of.into_iter().next())
}

/// Gives back the game's basic set to the maps that a Forge of before left with one of the person's when they went
/// back to the graphics of their place.
fn mend(c: &Ctx) -> Result<()> {
    let of = |l: &Value, key: &str| l[key].as_str().unwrap_or_default().to_string();
    let mut left = BTreeSet::new();
    for l in map::layouts(c)? {
        let (had, set) = (of(&l, "primary_tileset"), of(&l, "secondary_tileset"));
        if !is_own(&had) || is_own(&set) {
            continue;
        }
        if let Some(primary) = usual_primary(c, &l, &set) {
            draw_with(c, &l, &primary, &set)?;
            left.insert(had);
        }
    }
    if left.is_empty() {
        return Ok(());
    }
    engine::sync(c, None)?;
    // That Forge let its group be taken away too: then nothing else says that these files are there.
    let now = map::layouts(c)?;
    for sym in left.iter().filter(|sym| !now.iter().any(|l| l["primary_tileset"] == sym.as_str())) {
        groups::forgotten(c, sym.trim_start_matches("gTileset_"))?;
    }
    Ok(())
}

/// When a project is opened, and before the game is made: what an older Forge left half way back goes the rest of the
/// way (see [`mend`]).
pub(crate) fn settled(host: &Host, root: &str) -> Result<()> {
    let c = Ctx { host, root: root.trim_end_matches('/') };
    // Nearly always there is nothing to do. Forge's own files do not tell: the last of them may have gone since.
    if !fs::exists(c.path(LAYOUTS)) || !String::from_utf8_lossy(&c.read(LAYOUTS)?).contains(PREFIX) {
        return Ok(());
    }
    fs::together(host, c.root, || {
        mend(&c)?;
        drawn_again(&c)
    })
}

/// Makes again the files of the sets an older Forge made, which had the reflections of the water on the land.
fn drawn_again(c: &Ctx) -> Result<()> {
    let old = |(_, b): (String, Book)| {
        let is = !b.basic && b.format == FORMAT && b.drawn < family::DRAWN;
        Some((b.with.filter(|_| is)?, b.wide))
    };
    let old: BTreeSet<(String, bool)> = family::books(c)?.into_iter().filter_map(old).collect();
    if old.is_empty() {
        return Ok(());
    }
    let idx = map::index_tilesets(c)?;
    for (primary, wide) in old {
        // One that cannot be read goes on as it was: that is told where its graphics are changed.
        let Ok(mut family) = Family::load(c, &idx, &primary, wide) else { continue };
        (0..family.sets.len()).for_each(|s| family.touch(s));
        if family.all_fit() {
            family.write(c)?;
        }
    }
    Ok(())
}

/// What goes around a map when it goes back to the game's graphics, if it is not what it had when it left them.
fn before_around(c: &Ctx, layout: &Value, border: &[u8], size: [Option<Value>; 2]) -> Result<()> {
    let [_, kept, rel] = before_rels(layout);
    if !fs::exists(c.path(&rel)) {
        return Ok(());
    }
    let note: BeforeNote = serde_json::from_slice(&c.read(&rel)?)?;
    write(c, &kept, border)?;
    write_note(c, &rel, &BeforeNote { border: size, ..note })
}

fn write_note(c: &Ctx, rel: &str, note: &BeforeNote) -> Result<()> {
    write(c, rel, (serde_json::to_string_pretty(note)? + "\n").as_bytes())
}

/// A layout copied from another one can go back like it.
pub(crate) fn before_copied(host: &Host, root: &str, from_layout: &Value, to_layout: &Value) -> Result<()> {
    let c = Ctx { host, root };
    for (from, to) in before_rels(from_layout).iter().zip(before_rels(to_layout)) {
        if fs::exists(c.path(from)) {
            write(&c, &to, &c.read(from)?)?;
        }
    }
    painting::border_copied(&c, from_layout, to_layout)
}

/// A layout has changed its size: what it had before changes the same way, so that it can still go back.
/// `resized` gives a drawing its new size, with the block that goes on the new squares.
pub(crate) fn before_resized(
    host: &Host,
    root: &str,
    layout: &Value,
    size: usize,
    floor: u16,
    resized: impl Fn(&[u8], u16) -> Vec<u8>,
) -> Result<()> {
    let c = Ctx { host, root };
    let Some(was) = before(&c, layout, size) else { return Ok(()) };
    let limits = if layout["layout_version"] == "frlg" { map::FRLG } else { map::EMERALD };
    let floor = if was.filled {
        // The floor it has now is a square of other sets: in that drawing it would be any other thing.
        let mut theirs = layout.clone();
        (theirs["primary_tileset"], theirs["secondary_tileset"]) = (json!(was.primary), json!(was.set));
        Sets::load(&c, &theirs)?.floor(&was.blocks).unwrap_or(was.floor)
    } else if ((floor & 0x3FF) as usize) < limits.metatiles {
        floor
    } else {
        was.floor
    };
    let blocks: Vec<u8> = was.blocks.iter().flat_map(|b| b.to_le_bytes()).collect();
    write(&c, &before_rels(layout)[0], &resized(&blocks, floor))
}

/// Says in the engine's list of layouts which sets of tiles a map is drawn with.
fn draw_with(c: &Ctx, layout: &Value, primary: &str, secondary: &str) -> Result<()> {
    painting::change_layout(c, layout, |l| {
        l["primary_tileset"] = json!(primary);
        l["secondary_tileset"] = json!(secondary);
    })
}

/// The floor that takes the place of what goes with the set of a map's place: the map's own basic one, or the
/// one the game's maps have most.
fn basic_floor(c: &Ctx, p: &Place, sets: &Sets) -> Result<u16> {
    if let Some(block) = p.floor(sets, true) {
        return Ok(block);
    }
    if is_own(p.primary()) {
        return Ok(BLANK);
    }
    let known = map::seen(c, p.primary(), p.secondary(), sets)?;
    let basic = known.usage.iter().filter(|(&id, _)| (id as usize) < p.limits.metatiles);
    let used = basic.flat_map(|(&id, ways)| ways.iter().map(move |(&way, &times)| (times, id | way << 10)));
    Ok(used
        .filter(|&(_, block)| sets.is_ground(block))
        .max_by_key(|&(times, block)| (times, std::cmp::Reverse(block)))
        .map_or(1 | map::GROUND << 10, |(_, b)| b))
}

/// Draws a map with the person's graphics from now on: with the ones of a group of theirs, or with the first for
/// its kind of map, which is made the first time. What it had of the place's own set is left as floor; with a group
/// that has nothing of the game's, all of it is. What the map had is kept, for [`give_back`].
pub fn adopt(host: &Host, root: &str, map: &str, group: Option<&str>) -> Result<()> {
    take(host, root, map, group, true)
}

/// [`adopt`] for a map just made, which has nothing to go back to.
pub(crate) fn adopt_new(host: &Host, root: &str, map: &str, group: Option<&str>) -> Result<()> {
    take(host, root, map, group, false)
}

fn take(host: &Host, root: &str, map: &str, group: Option<&str>, keep: bool) -> Result<()> {
    fs::together(host, root, || {
        let c = Ctx { host, root };
        mend(&c)?;
        let p = Place::of(&c, map)?;
        let tag = match group {
            Some(tag) => tag.to_string(),
            None if p.using() => return Ok(()),
            None => p.names.tag.clone(),
        };
        let sym = format!("gTileset_{tag}");
        if p.secondary() == sym {
            return Ok(());
        }
        let book = family::read_book(&c, &tag)?;
        let primary = match &book {
            // The first one of all is said by its name before it is made, as [`groups`] tells it.
            None if group.is_some() && tag != p.names.tag => return Err(ForgeError::new("tiles_group_gone", tag)),
            Some(b) if b.basic => return Err(ForgeError::new("tiles_group_gone", tag)),
            Some(b) => match &b.with {
                Some(with) => with.clone(),
                None if tag == p.names.tag => p.primary().to_string(),
                None => return Err(ForgeError::new("tiles_group_other", tag)),
            },
            None => p.primary().to_string(),
        };
        if book.as_ref().is_some_and(|b| b.format >= 2 && b.wide != p.wide) {
            return Err(ForgeError::new("tiles_group_other", tag));
        }
        // Another basic set: not a single square is the same.
        let all = primary != p.primary();
        let mut family = Family::load(&c, &p.idx, &primary, p.wide)?;
        let sets = Sets::load(&c, &p.layout)?;
        let floor = if !all {
            basic_floor(&c, &p, &sets)?
        } else {
            family.find(&sym).and_then(|s| family.default_floor(s)).unwrap_or(BLANK)
        };
        let s = match family.find(&sym) {
            Some(s) => s,
            None => {
                let names = p.names.clone();
                let dir = Some(names.dir.clone());
                let book =
                    Book { format: FORMAT, dir, with: Some(primary.clone()), wide: p.wide, floor, ..Book::default() };
                family.add_set(Set { names, book, art: Vec::new(), seat: Seat::place(p.limits, !is_own(&primary)) })
            }
        };
        let [kept_map, kept_border, kept_note] = before_rels(&p.layout);
        // A note left by a map that had this name before would speak of its drawing. A map that goes from a group to
        // another still goes back to what the game had.
        if !p.using() && (keep || fs::exists(c.path(&kept_note))) {
            for (key, kept) in [("blockdata_filepath", kept_map), ("border_filepath", kept_border)] {
                write(&c, &kept, &c.read(p.layout[key].as_str().unwrap_or_default())?)?;
            }
            let note = BeforeNote {
                format: 1,
                secondary_tileset: p.secondary().to_string(),
                primary_tileset: Some(p.primary().to_string()),
                floor,
                filled: Some(all),
                border: ["border_width", "border_height"].map(|key| p.layout.get(key).cloned()),
            };
            write_note(&c, &kept_note, &note)?;
        } else if let Some(was) = before(&c, &p.layout, p.blocks.len()).filter(|_| all) {
            // From here on nothing else tells which basic set the game had, nor what the map is left with.
            let note = BeforeNote {
                format: 1,
                secondary_tileset: was.set,
                primary_tileset: Some(was.primary),
                floor,
                filled: Some(true),
                border: was.size,
            };
            write_note(&c, &kept_note, &note)?;
        }
        for key in ["blockdata_filepath", "border_filepath"] {
            let rel = p.layout[key].as_str().unwrap_or_default();
            let blocks: Vec<u8> = c
                .read(rel)?
                .chunks_exact(2)
                .map(|b| u16::from_le_bytes([b[0], b[1]]))
                .flat_map(|b| (if all || p.of_place(b) { floor } else { b }).to_le_bytes())
                .collect();
            write(&c, rel, &blocks)?;
        }
        let was = p.primary().to_string();
        draw_with(&c, &p.layout, &primary, &sym)?;
        family.changed.insert(s);
        family.changed.extend(family.basic());
        family.again(&c)?;
        family.write(&c)?;
        if all && is_own(&was) {
            // The group it leaves may have mixes only this map had.
            settle_engine(&c, &p.idx, &was, p.wide)?;
        }
        Ok(())
    })
}

/// Leaves the sets that go with a basic one as the maps have them now.
fn settle_engine(c: &Ctx, idx: &TilesetIndex, primary: &str, wide: bool) -> Result<()> {
    Family::load(c, idx, primary, wide)?.write(c)
}

/// Undoes [`adopt`]: the map has the graphics of its place again, and its drawing as it was when it left them.
/// The person's images stay in their group for the other maps.
pub fn give_back(host: &Host, root: &str, map: &str) -> Result<()> {
    fs::together(host, root, || {
        let c = Ctx { host, root };
        let p = Place::of(&c, map)?;
        let was = before(&c, &p.layout, p.blocks.len())
            .filter(|was| p.using() && [&was.set, &was.primary].iter().all(|set| p.idx.structs.contains_key(*set)))
            .ok_or_else(|| ForgeError::new("tiles_no_way_back", map.to_string()))?;
        let blocks: Vec<u8> = was.blocks.iter().flat_map(|b| b.to_le_bytes()).collect();
        write(&c, p.layout["blockdata_filepath"].as_str().unwrap_or_default(), &blocks)?;
        write(&c, p.layout["border_filepath"].as_str().unwrap_or_default(), &was.border)?;
        draw_with(&c, &p.layout, &was.primary, &was.set)?;
        if !is_unsaid(&was.size) {
            painting::change_layout(&c, &p.layout, |l| painting::border_was(l, &was.size))?;
        }
        painting::border_with_map(&c, &p.layout)?;
        settle_engine(&c, &p.idx, p.primary(), p.wide)
    })
}

/// A set of the person's ready to be changed, and the map it was asked for, if it was for one.
struct Bench {
    family: Family,
    /// The set of the place.
    s: usize,
    place: Option<Place>,
    /// What is under the gaps of what comes.
    floor: u16,
    /// The game's own floor for the map, if it has one.
    basic_floor: Option<u16>,
}

/// How the orders that take a map say a group instead.
const GROUP: char = '@';

/// `at`: a map drawn with the person's graphics, or `@` and one of their groups.
fn bench(c: &Ctx, at: &str) -> Result<Bench> {
    if let Some(tag) = at.strip_prefix(GROUP) {
        let book = family::read_book(c, tag)?.ok_or_else(|| ForgeError::new("tiles_group_gone", tag.to_string()))?;
        let sym = format!("gTileset_{tag}");
        let idx = map::index_tilesets(c)?;
        let primary = match (&book.with, book.basic) {
            (_, true) => sym.clone(),
            (Some(with), _) => with.clone(),
            // A book of the first versions does not say it: it is in the name.
            (None, _) => idx
                .structs
                .keys()
                .find(|p| !is_own(p) && Names::of(&idx, p).tag == tag)
                .cloned()
                .ok_or_else(|| ForgeError::new("tiles_group_gone", tag.to_string()))?,
        };
        let wide = book.wide || (book.format < 2 && primary.ends_with("Frlg"));
        let family = Family::load(c, &idx, &primary, wide)?;
        let s = family.find(&sym).ok_or_else(|| ForgeError::new("tiles_group_gone", tag.to_string()))?;
        let floor = family.default_floor(s).unwrap_or(family.sets[s].book.floor);
        return Ok(Bench { family, s, place: None, floor, basic_floor: None });
    }
    let place = Place::of(c, at)?;
    if !place.using() {
        return Err(ForgeError::new("tiles_not_own", at.to_string()));
    }
    let family = Family::load(c, &place.idx, place.primary(), place.wide)?;
    let gone = || ForgeError::new("tiles_group_gone", place.secondary().to_string());
    let s = family.find(place.secondary()).ok_or_else(gone)?;
    let sets = Sets::load(c, &place.layout)?;
    // The floor one sees most, or what is under it if it is a thing.
    let seen = place.floor(&sets, false).filter(|&b| b != BLANK || !is_own(place.primary()));
    let floor = seen
        .and_then(|b| family.ground_under(s, b))
        .or_else(|| family.default_floor(s))
        .unwrap_or(family.sets[s].book.floor);
    let basic_floor = if is_own(place.primary()) { None } else { Some(basic_floor(c, &place, &sets)?) };
    Ok(Bench { family, s, place: Some(place), floor, basic_floor })
}

fn picture(image: &[u8]) -> Result<Picture> {
    cover::read_picture(image).map_err(|e| {
        ForgeError::new(if e.code == "logo_big" { "tiles_image_big" } else { "tiles_image_bad" }, e.detail)
    })
}

/// Longest name of a piece, in letters.
const NAME: usize = 40;

/// The name of a piece as it is kept.
fn said(name: &str) -> Result<String> {
    let name: String = name.trim().chars().take(NAME).collect();
    if name.is_empty() {
        return Err(ForgeError::new("tiles_name", ""));
    }
    Ok(name)
}

/// The image on its squares, and what is written down of it: everything but its colours, its numbers and where the
/// image is.
fn drafted(image: &[u8], name: &str, no_background: bool, look: &Look, floor: u16) -> Result<(image::Cut, Kept)> {
    let poses = look.poses.unwrap_or(1);
    if poses > POSES {
        return Err(ForgeError::new("tiles_strip", format!("{poses} > {POSES}")));
    }
    let cut = image::cut(&picture(image)?, poses, no_background, look.whole)?;
    let cells = cut.width * cut.height;
    for len in [look.walk.len(), look.does.len()] {
        if len != 0 && len != cells {
            return Err(ForgeError::new("tiles_look", format!("{len} ≠ {}×{}", cut.width, cut.height)));
        }
    }
    let mut door = look.door;
    let mut happens = Vec::with_capacity(cells);
    for (cell, id) in look.does.iter().enumerate() {
        let id = id.as_deref().unwrap_or_default();
        if id == does::DOOR {
            door = door.or(Some(cell));
            happens.push(String::new());
            continue;
        }
        let known = does::named(id).ok_or_else(|| ForgeError::new("tiles_does", id.to_string()))?;
        happens.push(known.to_string());
    }
    if happens.iter().all(String::is_empty) {
        happens.clear();
    }
    let walk = |cell: usize| {
        let id = happens.get(cell).map_or("", String::as_str);
        if door == Some(cell) || does::stops(id) {
            return 0;
        }
        look.walk.get(cell).copied().or_else(|| does::walk(id)).unwrap_or(0).min(2)
    };
    let art = Art::of(cut.clone());
    if let Some(terrain) = &look.terrain {
        let inside = |[x, y]: &[usize; 2]| *x < cut.width && *y < cut.height && !art.is_empty_at(y * cut.width + x);
        if !terrain.contains_key("c") || !terrain.values().all(inside) {
            return Err(ForgeError::new("tiles_terrain", name.to_string()));
        }
    }
    let kept = Kept {
        name: said(name)?,
        width: cut.width,
        height: cut.height,
        walk: (0..cells).map(walk).collect(),
        does: happens.clone(),
        door_at: door.filter(|&d| d < cells && !art.is_empty_at(d)),
        no_background: Some(no_background),
        poses: if poses > 1 { poses } else { 0 },
        every: if poses > 1 { moving::pace(look.every.unwrap_or(16)) } else { 0 },
        whole: look.whole,
        floor,
        terrain: look.terrain.clone(),
        key: look.key.clone().filter(|k| !k.is_empty()),
        ..Kept::default()
    };
    Ok((cut, kept))
}

/// A piece in a set, in memory.
struct Tried {
    family: Family,
    /// The set it is in, and its place there.
    at: (usize, usize),
    seen: Settled,
    fits: bool,
}

/// Puts a piece in a set, instead of the one that is at `at` there or after all the others. `keep`: the numbers its
/// squares would rather have.
fn tried(from: &Family, s: usize, at: usize, cut: &image::Cut, kept: &Kept, keep: &[Option<u16>]) -> Tried {
    let mut family = from.clone();
    let seen = family.settle(s, cut);
    let art = Art::of(seen.cut.clone());
    let mut kept = kept.clone();
    let numbered = family.number(s, &mut kept, &art, keep).is_some();
    if !numbered {
        // To show it all the same: every square is the last one.
        kept.blocks = vec![-1; kept.width * kept.height];
    }
    let set = &mut family.sets[s];
    set.book.lists = seen.lists.clone();
    let at = at.min(set.book.pieces.len());
    set.book.pieces.insert(at, kept);
    set.art.insert(at, std::rc::Rc::new(art));
    family.touch(s);
    let fits = numbered && family.all_fit();
    Tried { family, at: (s, at), seen, fits }
}

/// Puts a new piece where it looks best: in the basic set of the person's if it is only for this group, or else in the
/// one of the place.
fn placed(bench: &Bench, cut: &image::Cut, kept: &Kept, common: Option<bool>) -> Result<Tried> {
    let family = &bench.family;
    let s = bench.s;
    let mut order: Vec<usize> = match (family.basic(), common) {
        (Some(b), _) if b == s => vec![b],
        (Some(b), Some(true)) => vec![b],
        (Some(b), None) if family.sets.len() == 2 => vec![b, s],
        (Some(b), None) => vec![s, b],
        (None, Some(true)) => return Err(ForgeError::new("tiles_no_common", kept.name.clone())),
        _ => vec![s],
    };
    // The same name can be of a piece of the group and of one it shares: the one of the group is meant.
    let known = |&s: &usize| kept.key.is_some() && family.sets[s].book.pieces.iter().any(|k| k.key == kept.key);
    order.retain(|s| !known(s));
    if order.is_empty() {
        return Err(ForgeError::new("tiles_key_twice", kept.key.clone().unwrap_or_default()));
    }
    let mut best: Option<Tried> = None;
    for s in order {
        // What is in the basic set is for all the groups: it cannot stand on something only one of them has.
        let mut kept = kept.clone();
        if family.sets[s].names.basic && kept.floor & 0x3FF >= family.limits.metatiles as u16 {
            kept.floor = family.default_floor(s).unwrap_or(BLANK);
        }
        let new = tried(family, s, usize::MAX, cut, &kept, &[]);
        let better = |a: &Tried, b: &Tried| {
            (a.fits, !a.seen.off, a.seen.approx == 0) > (b.fits, !b.seen.off, b.seen.approx == 0)
        };
        let done = new.fits && new.seen.approx == 0;
        if best.as_ref().is_none_or(|had| better(&new, had)) {
            best = Some(new);
        }
        if done {
            break;
        }
    }
    best.ok_or_else(|| ForgeError::new("internal", "no set"))
}

/// What an image would be as a piece of a map.
#[derive(Debug, Clone, Serialize)]
pub struct Preview {
    /// As the game will show it, on the map's floor.
    #[serde(rename = "imagen", serialize_with = "crate::picture::as_url")]
    pub png: Vec<u8>,
    /// The same with all its poses, side by side, if it moves.
    #[serde(rename = "tira", serialize_with = "change::maybe_url")]
    pub strip: Option<Vec<u8>>,
    /// Size in squares.
    pub width: usize,
    pub height: usize,
    /// Per square, row by row: 1 where the image has something.
    pub cells: Vec<u8>,
    /// The image has no see-through part and its corners are one colour.
    pub background: bool,
    /// Colours that are shown as a close one: the game cannot hold them all.
    pub approx: usize,
    /// A good part of it is shown in colours that are not like its own: there is no room for them.
    pub off: bool,
    /// Whether there is room for it in the person's set.
    pub fits: bool,
    /// If there is not: it would not fit in an empty one either.
    pub alone: bool,
    /// How full the set would be with it, in hundredths.
    pub full: u8,
}

/// `instead`: the piece ([`Piece::id`]) whose place it would take, if it is not a new one.
pub fn preview(
    host: &Host,
    root: &str,
    map: &str,
    image: &[u8],
    no_background: bool,
    instead: Option<&str>,
    look: &Look,
) -> Result<Preview> {
    let c = Ctx { host, root };
    let mut b = bench(&c, map)?;
    // The answers about the squares come later: here only what changes how it looks.
    let look = Look { walk: Vec::new(), does: Vec::new(), door: None, terrain: None, ..look.clone() };
    let (cut, kept) = drafted(image, "…", no_background, &look, b.floor)?;
    let new = match instead {
        None => placed(&b, &cut, &kept, look.common)?,
        Some(id) => {
            let out = change::take_out(&mut b, id)?;
            tried(&b.family, out.s, out.p, &cut, &Kept { floor: out.floor(&b), ..kept.clone() }, &[])
        }
    };
    let alone = !new.fits && {
        let mut empty = b.family.clone();
        for s in 0..empty.sets.len() {
            (empty.sets[s].book.pieces, empty.sets[s].book.mixes, empty.sets[s].book.lists) = Default::default();
            empty.sets[s].art.clear();
            empty.touch(s);
        }
        !tried(&empty, new.at.0, 0, &cut, &kept, &[]).fits
    };
    let Tried { mut family, at: (s, p), seen, fits } = new;
    let n = cut.poses.len();
    let (pw, ph) = (cut.width * 16, cut.height * 16);
    let art = family.sets[s].art[p].clone();
    let floor = family.sets[s].book.pieces[p].floor;
    let under = family.shown(b.s, floor);
    let mut img = map::canvas(pw * n, ph, [0, 0, 0, 0]);
    for (pose, points) in art.cut.poses.iter().enumerate() {
        for (i, c) in points.iter().enumerate() {
            let (x, y) = (i % pw, i / pw);
            if art.is_empty_at(y / 16 * cut.width + x / 16) {
                continue;
            }
            let colour = c.map_or(under[y % 16 * 16 + x % 16], |c| {
                let [r, g, b] = cover::shown(c);
                [r, g, b, 255]
            });
            let o = (y * pw * n + pose * pw + x) * 4;
            img[o..o + 4].copy_from_slice(&colour);
        }
    }
    let first: Vec<u8> = img.chunks_exact(pw * n * 4).flat_map(|row| &row[..pw * 4]).copied().collect();
    Ok(Preview {
        png: map::encode_png(&first, pw, ph)?,
        strip: if n > 1 { Some(map::encode_png(&img, pw * n, ph)?) } else { None },
        width: cut.width,
        height: cut.height,
        cells: (0..cut.width * cut.height).map(|i| u8::from(!art.is_empty_at(i))).collect(),
        background: has_background(image, look.poses.unwrap_or(1)),
        approx: seen.approx,
        off: seen.off,
        fits,
        alone,
        full: family.full(s),
    })
}

/// Whether there is a background to ask about: a ground of one colour is all background, and it is no question.
fn has_background(image: &[u8], poses: usize) -> bool {
    let is = |pic: Picture| image::plain_background(&pic) && image::cut(&pic, poses, true, false).is_ok();
    picture(image).is_ok_and(is)
}

/// Where the image of a new piece is kept. The image of one that is gone stays where it was.
fn free_name(c: &Ctx, family: &Family, s: usize) -> String {
    let set = &family.sets[s];
    let rel = |n: usize| format!("{KEPT}/{}/{n:02}.png", set.names.tag);
    let taken = |rel: &String| fs::exists(c.path(rel)) || family.pending.contains_key(rel);
    (set.book.pieces.len() + 1..).map(rel).find(|rel| !taken(rel)).unwrap_or_default()
}

/// Leaves the image of a piece that was just put in its set where it goes, and the colours it is shown in if they are
/// not its own.
fn keep_image(family: &mut Family, (s, p): (usize, usize), rel: String, image: &[u8], seen: &Settled) -> Result<()> {
    if seen.approx > 0 {
        let shown = family::shown_rel(&rel);
        family.pending.insert(shown.clone(), seen.cut.png()?);
        family.sets[s].book.pieces[p].shown = Some(shown);
    }
    family.pending.insert(rel.clone(), image.to_vec());
    family.sets[s].book.pieces[p].image = rel;
    Ok(())
}

/// A piece as the painter has it.
fn offered(family: &Family, (s, p): (usize, usize)) -> Piece {
    let k = &family.sets[s].book.pieces[p];
    Piece {
        width: k.width,
        height: k.height,
        blocks: k.blocks.clone(),
        door: k.door,
        local: !family.sets[s].names.basic,
        times: 0,
        mine: Some(k.name.clone()),
        id: Some(k.image.clone()),
    }
}

/// An image to add with what is said of it.
#[derive(Debug, Clone, Deserialize)]
pub struct New {
    #[serde(rename = "imagen", deserialize_with = "uploaded")]
    pub image: Vec<u8>,
    #[serde(default, rename = "nombre")]
    pub name: String,
    #[serde(default, rename = "sinFondo")]
    pub no_background: bool,
    #[serde(flatten)]
    pub look: Look,
}

fn uploaded<'de, D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Vec<u8>, D::Error> {
    // What is no picture is told later, with its own words: here it would be one more error of the program.
    Ok(cover::upload(&String::deserialize(d)?).unwrap_or_default())
}

/// Adds an image to the person's set and returns the piece it makes.
pub fn add(
    host: &Host,
    root: &str,
    map: &str,
    image: &[u8],
    name: &str,
    no_background: bool,
    look: &Look,
) -> Result<Piece> {
    let new = New { image: image.to_vec(), name: name.to_string(), no_background, look: look.clone() };
    Ok(add_all(host, root, map, &[new])?.swap_remove(0).piece)
}

/// A piece that was added, and how much of it is as it was drawn.
#[derive(Debug, Clone, Serialize)]
pub struct Added {
    #[serde(flatten)]
    pub piece: Piece,
    /// Colours that are shown as a close one, and whether a good part of it is not like it was drawn.
    #[serde(rename = "aprox")]
    pub approx: usize,
    #[serde(rename = "lejos")]
    pub off: bool,
}

/// Adds many images in one go: all of them or none. One that is already in the group, with the same answers, is the
/// piece they already have.
pub fn add_all(host: &Host, root: &str, map: &str, all: &[New]) -> Result<Vec<Added>> {
    fs::together(host, root, || {
        let c = Ctx { host, root };
        let mut b = bench(&c, map)?;
        let mut places = Vec::with_capacity(all.len());
        for new in all {
            let floor = match &new.look.floor {
                Some(id) => b.family.ground_named(b.s, id).ok_or_else(|| ForgeError::new("tiles_piece_gone", id))?,
                None => b.floor,
            };
            let (cut, kept) = drafted(&new.image, &new.name, new.no_background, &new.look, floor)?;
            if let Some((s, p)) = twin(&c, &b, &cut, &kept, &new.image) {
                let set = &mut b.family.sets[s];
                places.push((set.book.pieces[p].image.clone(), 0, false));
                if s == b.s {
                    // It takes the new name and comes first again, and nothing is kept twice.
                    let (mut had, art) = (set.book.pieces.remove(p), set.art.remove(p));
                    (had.name, had.key) = (kept.name, kept.key.or(had.key));
                    set.book.pieces.push(had);
                    set.art.push(art);
                    b.family.touch(s);
                }
                continue;
            }
            let Tried { mut family, at, seen, fits } = placed(&b, &cut, &kept, new.look.common)?;
            if !fits {
                return Err(ForgeError::new("tiles_full", kept.name));
            }
            let rel = free_name(&c, &b.family, at.0);
            places.push((rel.clone(), seen.approx, seen.off));
            keep_image(&mut family, at, rel, &new.image, &seen)?;
            b.family = family;
            b.family.new_ground(at);
            b.floor = if b.floor == BLANK { b.family.default_floor(b.s).unwrap_or(BLANK) } else { b.floor };
        }
        b.family.write(&c)?;
        let added = |(id, approx, off): (String, usize, bool)| {
            Some(Added { piece: offered(&b.family, b.family.find_piece(b.s, &id)?), approx, off })
        };
        Ok(places.into_iter().filter_map(added).collect())
    })
}

/// The piece like a new one the group already has, its own or one it shares with others: the same image with the same
/// answers, and not known by another name to the program that adds them.
fn twin(c: &Ctx, b: &Bench, cut: &image::Cut, new: &Kept, image: &[u8]) -> Option<(usize, usize)> {
    let answers = |k: &Kept| (k.width, k.walk.clone(), k.does.clone(), k.door_at, k.every, k.terrain.clone());
    [b.s].into_iter().chain(b.family.basic().filter(|&s| s != b.s)).find_map(|s| {
        let set = &b.family.sets[s];
        let same = |(k, art): (&Kept, &std::rc::Rc<Art>)| {
            answers(k) == answers(new)
                && (k.key == new.key || new.key.is_none() || k.key.is_none())
                && (art.cut.poses == cut.poses || c.read(&k.image).is_ok_and(|had| had == image))
        };
        set.book.pieces.iter().zip(&set.art).position(same).map(|p| (s, p))
    })
}

/// The person's pieces a map can be painted with, the newest first and the ones of the place before the ones it
/// shares, and what the painter needs to know of them.
fn pieces(c: &Ctx, layout: &Value) -> Vec<Piece> {
    let of = |key: &str| layout[key].as_str().unwrap_or_default().to_string();
    let mut out = Vec::new();
    for (key, local) in [("secondary_tileset", true), ("primary_tileset", false)] {
        let Some(tag) = Some(of(key)).filter(|sym| is_own(sym)).map(|s| s.trim_start_matches("gTileset_").to_string())
        else {
            continue;
        };
        let kept = family::read_book(c, &tag).ok().flatten().map(|b| b.pieces).unwrap_or_default();
        out.extend(kept.into_iter().rev().map(|k| Piece {
            width: k.width,
            height: k.height,
            blocks: k.blocks,
            door: k.door,
            local,
            times: 0,
            mine: Some(k.name),
            id: Some(k.image),
        }));
    }
    out
}

#[cfg(test)]
mod proofs;
#[cfg(test)]
mod tests {
    use super::image::game_colour;
    use super::sheet::Sheet;
    use super::*;
    use crate::owntiles::does::{COVERED, NORMAL, SPLIT};

    /// The seat of a set that goes with one of the game's.
    pub(super) fn seat() -> Seat {
        Seat::place(map::EMERALD, true)
    }

    const RED: [u8; 4] = [248, 0, 0, 255];
    const BLUE: [u8; 4] = [0, 0, 248, 255];
    const NONE: [u8; 4] = [0, 0, 0, 0];

    /// A picture drawn with letters, one a point: `.` see-through, `r` red, `b` blue, `w` white.
    pub(super) fn drawn(rows: &[&str]) -> Picture {
        let px = rows
            .iter()
            .flat_map(|r| r.chars())
            .map(|ch| match ch {
                'r' => RED,
                'b' => BLUE,
                'w' => [248, 248, 248, 255],
                _ => NONE,
            })
            .collect();
        Picture { w: rows[0].len(), h: rows.len(), px }
    }

    /// A picture of whole squares: each letter is a square of 16 × 16 of that colour.
    pub(super) fn squares(rows: &[&str]) -> Picture {
        let big: Vec<String> =
            rows.iter().flat_map(|r| vec![r.chars().flat_map(|ch| [ch; 16]).collect::<String>(); 16]).collect();
        drawn(&big.iter().map(String::as_str).collect::<Vec<_>>())
    }

    /// Everything a piece is in the engine's files: its tiles, its colours and its squares, with the ground under it
    /// only where it can be seen.
    #[test]
    fn makes_the_piece_with_the_ground_under_it() {
        let (h, r) = fixture("cuadros");
        adopt(&h, &r, "Aldea", None).unwrap();
        // The first square has a hole.
        let mut pic = squares(&["rr.", "rbr"]);
        pic.px[0] = NONE;
        let look = Look { walk: vec![0, 0, 0, 1, 0, 2], door: Some(4), ..Look::default() };
        let mut b = bench(&Ctx { host: &h, root: &r }, "Aldea").unwrap();
        let (cut, kept) = drafted(&png_of(&pic), "x", false, &look, b.floor).unwrap();
        let mut new = tried(&b.family, b.s, usize::MAX, &cut, &kept, &[]);
        let made = new.family.made(0);
        assert_eq!((made.sheet.tiles.len(), &made.sheet.colours), (4, &vec![vec![[0, 0, 31], [31, 0, 0]]]));
        let red = 0x6000 | 513;
        assert_eq!(made.sheet.tiles[2], [2; 64]);
        assert_eq!(
            made.sheet.squares[1..],
            [
                [1, 1, 1, 1, red, red + 1, red + 1, red + 1],
                [red + 1, red + 1, red + 1, red + 1, 0, 0, 0, 0],
                // The same to see, but one steps on it.
                [red + 1, red + 1, red + 1, red + 1, 0, 0, 0, 0],
                [red + 2, red + 2, red + 2, red + 2, 0, 0, 0, 0],
                // Over the player: what is under it is never seen.
                [0, 0, 0, 0, red + 1, red + 1, red + 1, red + 1],
            ]
        );
        assert_eq!(made.sheet.ways[1..], [(0, COVERED), (0, NORMAL), (0, NORMAL), (0x69, NORMAL), (0, SPLIT)]);
        let (wall, open) = (1 << 10, 3 << 12);
        let blocks = &new.family.sets[0].book.pieces[0].blocks;
        assert_eq!(*blocks, [513 | wall, 514 | wall, -1, 515 | open, 516 | wall, 517 | open]);
        assert_eq!((new.seen.approx, new.fits), (0, true));

        // The same image again adds nothing.
        b.family = new.family;
        let mut again = tried(&b.family, b.s, usize::MAX, &cut, &kept, &[]);
        assert_eq!(again.family.made(0).sheet, made.sheet);
        assert_eq!(again.family.sets[0].book.pieces[1].blocks, b.family.sets[0].book.pieces[0].blocks);
        fs::remove_dir_all(r).unwrap();
    }

    #[test]
    fn a_tile_turned_over_is_not_kept_twice() {
        let (h, r) = fixture("vueltas");
        adopt(&h, &r, "Aldea", None).unwrap();
        // Half red, half blue: the second square is the first one seen in a mirror.
        let row = |a: char, b: char| format!("{}{}", a.to_string().repeat(4), b.to_string().repeat(4));
        let rows: Vec<String> =
            (0..16).map(|_| [row('r', 'b'), row('r', 'b'), row('b', 'r'), row('b', 'r')].concat()).collect();
        let (mut family, _) = with(&h, &r, &[drawn(&rows.iter().map(String::as_str).collect::<Vec<_>>())]);
        let made = family.made(0);
        assert_eq!(made.sheet.tiles.len(), 2);
        let e = made.sheet.squares[1][0];
        assert_eq!(made.sheet.squares[2][..4], [e | 0x400; 4]);
        fs::remove_dir_all(r).unwrap();
    }

    #[test]
    fn says_how_many_colours_it_could_not_keep() {
        let (h, r) = fixture("muchos");
        adopt(&h, &r, "Aldea", None).unwrap();
        // Twenty colours in one tile: five of them have to go.
        let mut pic = squares(&["r"]);
        for (i, p) in pic.px.iter_mut().enumerate().filter(|(i, _)| i % 16 < 8 && i / 16 < 8) {
            *p = [((i % 16 + i / 16 * 8) % 20) as u8 * 8, 0, 0, 255];
        }
        let (mut family, told) = with(&h, &r, &[pic]);
        assert!(told[0].0 > 0 && told[0].0 <= 20, "{told:?}");
        assert!(family.made(0).sheet.colours.iter().all(|l| l.len() <= 15));
        fs::remove_dir_all(r).unwrap();
    }

    /// A picture of 16 × 16 squares where no two tiles are the same, in two colours.
    fn busy(across: usize, down: usize) -> Picture {
        let (w, h) = (across * 16, down * 16);
        let tile = |x: usize, y: usize| (y / 8) * (w / 8) + x / 8 + 1;
        // The number of the tile in its first two rows, and a corner so that none is another one turned over.
        let dot = |x: usize, y: usize| match y % 8 {
            0 | 1 => tile(x, y) >> (y % 8 * 8 + x % 8) & 1 == 1,
            2 => x % 8 < 3,
            _ => false,
        };
        let px = (0..w * h).map(|i| if dot(i % w, i / w) { RED } else { BLUE }).collect();
        Picture { w, h, px }
    }

    /// The first set of a map of the fixture, with these pieces in it.
    fn with(h: &Host, r: &str, pictures: &[Picture]) -> (Family, Vec<(usize, bool, bool)>) {
        let mut b = bench(&Ctx { host: h, root: r }, "Aldea").unwrap();
        let mut told = Vec::new();
        for pic in pictures {
            let (cut, kept) = drafted(&png_of(pic), "x", false, &Look::default(), b.floor).unwrap();
            let new = tried(&b.family, b.s, usize::MAX, &cut, &kept, &[]);
            told.push((new.seen.approx, new.seen.off, new.fits));
            b.family = new.family;
        }
        (b.family, told)
    }

    /// A shading of many colours leaves lists for what comes next; and when there are none left, it is said.
    #[test]
    fn one_image_does_not_take_all_the_colours() {
        let (h, r) = fixture("colores");
        adopt(&h, &r, "Aldea", None).unwrap();
        let shades = |red: u8, blue: u8| Picture {
            w: 64,
            h: 64,
            px: (0..64 * 64).map(|i| [red, (60 + i % 64 * 3) as u8, (i / 64 * 3) as u8 ^ blue, 255]).collect(),
        };
        let (mut family, told) = with(&h, &r, &[shades(20, 0), squares(&["rb", "wr"])]);
        assert!(told[0].0 > 0 && !told[0].1);
        assert_eq!(told[1], (0, false, true));
        let lists = family.made(0).sheet.colours.len();
        assert!((3..=4).contains(&lists), "{lists}");
        assert!(family.full(0) >= 35, "{}", family.full(0));

        let all = [(80, 0), (140, 128), (200, 0), (250, 128), (20, 0), (110, 128), (170, 0), (230, 0)];
        let many: Vec<Picture> = all.into_iter().map(|(red, blue)| shades(red, blue)).collect();
        let (mut family, _) = with(&h, &r, &many);
        assert_eq!(family.made(0).sheet.colours.len(), 7);
        fs::remove_dir_all(r).unwrap();
    }

    /// The last tiles are the ones the game opens the doors with: a set that goes with one of the game's leaves them.
    #[test]
    fn a_set_leaves_the_tiles_of_the_doors() {
        let (h, r) = fixture("sitio");
        adopt(&h, &r, "Aldea", None).unwrap();
        for (limits, games, most) in
            [(map::EMERALD, true, 496), (map::FRLG, true, 368), (map::EMERALD, false, 512), (map::FRLG, false, 384)]
        {
            assert_eq!(Seat::place(limits, games).tiles, most);
        }
        // The empty tile and four a square: 495 / 4 = 123.
        let (mut family, told) = with(&h, &r, &[busy(11, 11), busy(2, 1)]);
        assert!(told.iter().all(|t| t.2));
        assert_eq!(family.made(0).sheet.tiles.len(), 1 + 121 * 4);
        let (mut family, told) = with(&h, &r, &[busy(13, 10)]);
        assert!(!told[0].2 && family.made(0).sheet.tiles.len() > 496);
        fs::remove_dir_all(r).unwrap();
    }

    /// A project with a basic set of one red floor and a town set, like the engine's.
    pub(super) fn fixture(tag: &str) -> (Host, String) {
        let dir = std::env::temp_dir().join(format!("forge_owntiles_{tag}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let w = |rel: &str, c: &[u8]| {
            let p = dir.join(rel);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, c).unwrap();
        };
        let words = |v: &[u16]| v.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>();
        let host = Host::Native;
        let root = dir.to_str().unwrap().to_string();
        let c = Ctx { host: &host, root: &root };
        // Basic: tile 0 empty, tile 1 of colour 1 (green). Squares: 0 empty, 1 green floor.
        let basic = Sheet {
            tiles: vec![[0; 64], [1; 64]],
            colours: Vec::new(),
            squares: vec![[0; 8], [1, 1, 1, 1, 0, 0, 0, 0]],
            ways: vec![(0, 0), (0, 0)],
        };
        basic.write(&c, "data/tilesets/primary/basico", seat(), false).unwrap();
        w("data/tilesets/primary/basico/palettes/00.pal", b"JASC-PAL\r\n0100\r\n16\r\n8 8 8\r\n0 200 0\r\n");
        // Town: one grey wall, number 512.
        let town = Sheet {
            tiles: vec![[0; 64], [1; 64]],
            colours: vec![vec![[10, 10, 10]]],
            squares: vec![[0x6201; 8]],
            ways: vec![(0, 0)],
        };
        town.write(&c, "data/tilesets/secondary/pueblo", seat(), false).unwrap();
        let lists = |dir: &str| -> String {
            (0..16)
                .map(|i| format!("    INCGFX_U16(\"data/tilesets/{dir}/palettes/{i:02}.pal\", \".gbapal\"),\n"))
                .collect()
        };
        w(
            GRAPHICS,
            format!(
                "#if !IS_FRLG\nconst u32 gTilesetTiles_Basico[] = INCGFX_U32(\"data/tilesets/primary/basico/tiles.png\", \".4bpp.fastSmol\");\n\nconst u16 gTilesetPalettes_Basico[][16] =\n{{\n{}}};\n\nconst u32 gTilesetTiles_Pueblo[] = INCGFX_U32(\"data/tilesets/secondary/pueblo/tiles.png\", \".4bpp.fastSmol\", \"-num_tiles 2 -Wnum_tiles\");\n\nconst u16 gTilesetPalettes_Pueblo[][16] =\n{{\n{}}};\n#else\n#endif // IS_FRLG",
                lists("primary/basico"),
                lists("secondary/pueblo")
            )
            .as_bytes(),
        );
        w(
            METATILES,
            b"const u16 gMetatiles_Basico[] = INCBIN_U16(\"data/tilesets/primary/basico/metatiles.bin\");\nconst u16 gMetatileAttributes_Basico[] = INCBIN_U16(\"data/tilesets/primary/basico/metatile_attributes.bin\");\nconst u16 gMetatiles_Pueblo[] = INCBIN_U16(\"data/tilesets/secondary/pueblo/metatiles.bin\");\nconst u16 gMetatileAttributes_Pueblo[] = INCBIN_U16(\"data/tilesets/secondary/pueblo/metatile_attributes.bin\");\n",
        );
        let set = |name: &str| {
            format!("const struct Tileset gTileset_{name} =\n{{\n    .isCompressed = TRUE,\n    .tiles = gTilesetTiles_{name},\n    .palettes = gTilesetPalettes_{name},\n    .metatiles = gMetatiles_{name},\n    .metatileAttributes = gMetatileAttributes_{name},\n    .callback = NULL,\n}};\n\n")
        };
        w(HEADERS, format!("{}{}", set("Basico"), set("Pueblo")).as_bytes());
        w(BEHAVIOURS, b"enum {\n    MB_NORMAL,\n    MB_ANIMATED_DOOR = 0x69,\n};\n");
        w(
            LAYOUTS,
            br#"{"layouts_table_label":"gMapLayouts","layouts":[{"id":"LAYOUT_ALDEA","name":"Aldea_Layout","width":3,"height":2,"primary_tileset":"gTileset_Basico","secondary_tileset":"gTileset_Pueblo","border_filepath":"data/layouts/Aldea/border.bin","blockdata_filepath":"data/layouts/Aldea/map.bin","layout_version":"emerald"}]}"#,
        );
        // Floor, floor, a wall of the town with a door on it; floor below.
        w("data/layouts/Aldea/map.bin", &words(&[0x3001, 0x3001, 0x0600, 0x3001, 0x0600, 0x3001]));
        w("data/layouts/Aldea/border.bin", &words(&[0x0600; 4]));
        w(
            "data/maps/Aldea/map.json",
            br#"{"id":"MAP_ALDEA","name":"Aldea","layout":"LAYOUT_ALDEA","warp_events":[{"x":2,"y":0,"elevation":0,"dest_map":"MAP_ALDEA","dest_warp_id":"0"},{"x":0,"y":1,"elevation":0,"dest_map":"MAP_ALDEA","dest_warp_id":"0"}]}"#,
        );
        w("data/maps/map_groups.json", br#"{"group_order":["gMapGroup_Uno"],"gMapGroup_Uno":["Aldea"]}"#);
        (host, root)
    }

    pub(super) fn png_of(pic: &Picture) -> Vec<u8> {
        let px: Vec<u8> = pic.px.iter().flatten().copied().collect();
        map::encode_png(&px, pic.w, pic.h).unwrap()
    }

    #[test]
    fn a_map_takes_the_persons_images() {
        let (h, r) = fixture("map");
        let c = Ctx { host: &h, root: &r };
        let image = png_of(&squares(&["rb", "r."]));

        let before = state(&h, &r, "Aldea").unwrap();
        assert_eq!(
            (before.using, before.place.as_str(), before.lost, before.doors, before.pieces),
            (false, "Pueblo", 2, 1, 0)
        );
        assert_eq!(preview(&h, &r, "Aldea", &image, false, None, &Look::default()).unwrap_err().code, "tiles_not_own");

        adopt(&h, &r, "Aldea", None).unwrap();
        let after = state(&h, &r, "Aldea").unwrap();
        assert_eq!((after.using, after.place.as_str(), after.lost, after.doors), (true, "ForgeBasico", 0, 0));
        // What was of the town is floor now, also around the map.
        let view = map::render(&h, &r, "Aldea").unwrap();
        assert_eq!(view.blocks, [0x3001; 6]);
        assert_eq!(c.read("data/layouts/Aldea/border.bin").unwrap(), [0x01, 0x30].repeat(4));
        // The engine is told once, in its own words, after everything it had.
        let text = |rel: &str| String::from_utf8(c.read(rel).unwrap()).unwrap();
        assert!(text(GRAPHICS).contains("#endif // IS_FRLG\n// SeCaVa Forge >>> gráficos propios\nconst u32 gTilesetTiles_ForgeBasico[] = INCGFX_U32(\"data/tilesets/secondary/forge_basico/tiles.png\", \".4bpp.fastSmol\");\n\nconst u16 gTilesetPalettes_ForgeBasico[][16] =\n{\n    INCGFX_U16(\"data/tilesets/secondary/forge_basico/palettes/00.pal\", \".gbapal\"),\n"));
        assert!(text(GRAPHICS)
            .ends_with("    INCGFX_U16(\"data/tilesets/secondary/forge_basico/palettes/15.pal\", \".gbapal\"),\n};\n// SeCaVa Forge <<<\n"));
        assert!(text(METATILES).ends_with("const u16 gMetatiles_ForgeBasico[] = INCBIN_U16(\"data/tilesets/secondary/forge_basico/metatiles.bin\");\nconst u16 gMetatileAttributes_ForgeBasico[] = INCBIN_U16(\"data/tilesets/secondary/forge_basico/metatile_attributes.bin\");\n// SeCaVa Forge <<<\n"));
        assert!(text(HEADERS).ends_with("const struct Tileset gTileset_ForgeBasico =\n{\n    .isCompressed = TRUE,\n    .isSecondary = TRUE,\n    .tiles = gTilesetTiles_ForgeBasico,\n    .palettes = gTilesetPalettes_ForgeBasico,\n    .metatiles = gMetatiles_ForgeBasico,\n    .metatileAttributes = gMetatileAttributes_ForgeBasico,\n    .callback = NULL,\n};\n// SeCaVa Forge <<<\n"));
        let told = [text(GRAPHICS), text(METATILES), text(HEADERS)];
        adopt(&h, &r, "Aldea", None).unwrap();
        assert_eq!([text(GRAPHICS), text(METATILES), text(HEADERS)], told);

        // The image as the game will show it: on the green floor where it is see-through.
        let seen = preview(&h, &r, "Aldea", &image, false, None, &Look::default()).unwrap();
        assert_eq!(
            (seen.width, seen.height, seen.cells.as_slice(), seen.fits, seen.approx),
            (2, 2, &[1, 1, 1, 0][..], true, 0)
        );
        assert!(!seen.background);
        let shown = cover::read_picture(&seen.png).unwrap();
        let at = |x: usize, y: usize| shown.px[y * 32 + x];
        assert_eq!(
            (at(0, 0), at(16, 0), at(0, 16), at(16, 16)),
            ([255, 0, 0, 255], [0, 0, 255, 255], [255, 0, 0, 255], NONE)
        );
        // Looking at it writes nothing.
        assert_eq!(state(&h, &r, "Aldea").unwrap().pieces, 0);
        assert_eq!(
            Sheet::read(&c, "data/tilesets/secondary/forge_basico", map::EMERALD).unwrap(),
            Sheet::new([1, 1, 1, 1])
        );

        let look = Look { walk: vec![0, 0, 1, 0], door: Some(2), ..Look::default() };
        assert_eq!(add(&h, &r, "Aldea", &image, "  ", false, &look).unwrap_err().code, "tiles_name");
        let bad = Look { walk: vec![0; 3], door: None, ..Look::default() };
        assert_eq!(add(&h, &r, "Aldea", &image, "Casa", false, &bad).unwrap_err().code, "tiles_look");
        let piece = add(&h, &r, "Aldea", &image, " Casa roja ", false, &look).unwrap();
        let (wall, open) = (1 << 10, 3 << 12);
        assert_eq!(
            piece,
            Piece {
                width: 2,
                height: 2,
                blocks: vec![513 | wall, 514 | wall, 515 | wall, -1],
                door: true,
                local: true,
                times: 0,
                mine: Some("Casa roja".into()),
                id: Some("forge/graficos/ForgeBasico/01.png".into())
            }
        );
        assert_eq!(c.read("forge/graficos/ForgeBasico/01.png").unwrap(), image);

        // It comes back from the files as it went, and the painter offers it first.
        let sheet = Sheet::read(&c, "data/tilesets/secondary/forge_basico", map::EMERALD).unwrap();
        assert_eq!((sheet.tiles.len(), sheet.squares.len()), (3, 4));
        assert_eq!(sheet.colours, vec![vec![[0, 0, 31], [31, 0, 0]]]);
        assert_eq!(sheet.ways, [(0, NORMAL), (0, NORMAL), (0, NORMAL), (0x69, NORMAL)]);
        let p = map::palette(&h, &r, "Aldea").unwrap();
        assert_eq!(p.pieces, [piece.clone()]);
        assert_eq!(p.tilesets[1], "gTileset_ForgeBasico");
        let entry = |id: u16| p.ids.iter().position(|&i| i == id).unwrap();
        assert_eq!(p.door[entry(515)], 1);
        assert_eq!((p.usual[entry(513)], p.usual[entry(515)]), (513 | 1 << 10, 515 | 1 << 10));
        // Its picture: the red square, drawn with the game's own code.
        let sheet_px = cover::read_picture(&p.png).unwrap();
        let (ex, ey) = ((entry(513) % p.columns) * 16, (entry(513) / p.columns) * 16);
        assert_eq!(sheet_px.px[ey * sheet_px.w + ex], [255, 0, 0, 255]);

        // A second image uses what the first left: the tile of its blue square, stepped on this time.
        let second = add(
            &h,
            &r,
            "Aldea",
            &png_of(&squares(&["b"])),
            "Agua",
            false,
            &Look { walk: vec![1], door: None, ..Look::default() },
        )
        .unwrap();
        assert_eq!(second.blocks, [516 | open]);
        let sheet = Sheet::read(&c, "data/tilesets/secondary/forge_basico", map::EMERALD).unwrap();
        assert_eq!((sheet.tiles.len(), sheet.squares.len(), sheet.colours.len()), (3, 5, 1));
        let names: Vec<_> = map::palette(&h, &r, "Aldea").unwrap().pieces.into_iter().map(|p| p.mine).collect();
        assert_eq!(names, [Some("Agua".to_string()), Some("Casa roja".to_string())]);
        assert_eq!(state(&h, &r, "Aldea").unwrap().pieces, 2);

        // The same image with the same answers is not kept twice: it takes the new name and comes first.
        let again = add(&h, &r, "Aldea", &image, "Casa de Ana", false, &look).unwrap();
        assert_eq!((again.blocks, again.mine), (piece.blocks, Some("Casa de Ana".to_string())));
        let names: Vec<_> = map::palette(&h, &r, "Aldea").unwrap().pieces.into_iter().map(|p| p.mine).collect();
        assert_eq!(names, [Some("Casa de Ana".to_string()), Some("Agua".to_string())]);
        assert!(!fs::exists(c.path("forge/graficos/ForgeBasico/03.png")));
    }

    /// The town has more sea than ground, and more tall grass: neither is what takes the place of its houses.
    #[test]
    fn what_goes_is_left_as_ground() {
        let (h, r) = fixture("suelo");
        let c = Ctx { host: &h, root: &r };
        let basic = Sheet {
            tiles: vec![[0; 64], [1; 64]],
            colours: Vec::new(),
            squares: vec![[0; 8], [1, 1, 1, 1, 0, 0, 0, 0], [1; 8], [1; 8]],
            ways: vec![(0, 0), (0, 0), (2, COVERED), (3, COVERED)],
        };
        basic.write(&c, "data/tilesets/primary/basico", seat(), false).unwrap();
        let does =
            "enum {\n    MB_NORMAL,\n    MB_TALL_GRASS = 2,\n    MB_OCEAN_WATER,\n    MB_ANIMATED_DOOR = 0x69,\n};\n";
        std::fs::write(c.path(BEHAVIOURS), does).unwrap();
        let blocks: [u16; 6] = [0x1003, 0x1003, 0x0600, 0x3002, 0x3002, 0x3001];
        let bytes: Vec<u8> = blocks.iter().flat_map(|b| b.to_le_bytes()).collect();
        std::fs::write(c.path("data/layouts/Aldea/map.bin"), &bytes).unwrap();
        assert_eq!(crate::mapedit::floor_of(&h, &r, &Place::of(&c, "Aldea").unwrap().layout, &bytes), 0x3001);
        adopt(&h, &r, "Aldea", None).unwrap();
        assert_eq!(map::render(&h, &r, "Aldea").unwrap().blocks, [0x1003, 0x1003, 0x3001, 0x3002, 0x3002, 0x3001]);
        assert_eq!(c.read("data/layouts/Aldea/border.bin").unwrap(), [0x01, 0x30].repeat(4));
        fs::remove_dir_all(r).unwrap();
    }

    /// A map whose floor is one of the person's: what an image leaves see-through shows that floor.
    #[test]
    fn a_piece_goes_on_the_floor_one_sees() {
        use crate::mapedit::{self, Cell};
        let (h, r) = fixture("rosa");
        adopt(&h, &r, "Aldea", None).unwrap();
        let step = Look { walk: vec![1], door: None, ..Look::default() };
        let floor = add(&h, &r, "Aldea", &png_of(&squares(&["r"])), "Suelo", false, &step).unwrap().blocks[0] as u16;
        let cells: Vec<Cell> = (0..6).map(|i| Cell { x: i % 3, y: i / 3, block: floor }).collect();
        mapedit::paint(&h, &r, "Aldea", &cells).unwrap();
        let mut tree = squares(&["b"]);
        tree.px[0] = NONE;
        let seen =
            cover::read_picture(&preview(&h, &r, "Aldea", &png_of(&tree), false, None, &Look::default()).unwrap().png)
                .unwrap();
        assert_eq!((seen.px[0], seen.px[1]), ([255, 0, 0, 255], [0, 0, 255, 255]));

        // Two that do not fit: one would if there was nothing else, the other never.
        let full = preview(&h, &r, "Aldea", &png_of(&busy(11, 11)), false, None, &Look::default()).unwrap();
        assert_eq!((full.fits, full.alone), (true, false));
        add(&h, &r, "Aldea", &png_of(&busy(4, 4)), "Muro", false, &Look::default()).unwrap();
        let mut other = busy(11, 11);
        other.px.iter_mut().filter(|p| **p == RED).for_each(|p| *p = [248, 248, 248, 255]);
        let full = preview(&h, &r, "Aldea", &png_of(&other), false, None, &Look::default()).unwrap();
        assert_eq!((full.fits, full.alone), (false, false));
        let full = preview(&h, &r, "Aldea", &png_of(&busy(16, 16)), false, None, &Look::default()).unwrap();
        assert_eq!((full.fits, full.alone), (false, true));
        fs::remove_dir_all(r).unwrap();
    }

    /// Three maps with one drawing: what would go is said for all of them, and going back leaves the files as they
    /// were, whatever was painted. A drawing split from it, or of another size, can go back too.
    #[test]
    fn a_map_goes_back_to_the_graphics_of_its_place() {
        use crate::mapedit::{self, Cell, Resize};
        let (h, r) = fixture("vuelta");
        let c = Ctx { host: &h, root: &r };
        let groups = r#"{"group_order":["gMapGroup_Uno"],"gMapGroup_Uno":["Aldea","Bosque","Cala"]}"#;
        std::fs::write(c.path("data/maps/map_groups.json"), groups).unwrap();
        for (name, door) in [("Bosque", (1, 1)), ("Cala", (2, 0))] {
            let door =
                json!([{"x": door.0, "y": door.1, "elevation": 0, "dest_map": "MAP_ALDEA", "dest_warp_id": "0"}]);
            let id = format!("MAP_{}", name.to_uppercase());
            let map = json!({"id": id, "name": name, "layout": "LAYOUT_ALDEA", "warp_events": door});
            std::fs::create_dir_all(c.path(&format!("data/maps/{name}"))).unwrap();
            std::fs::write(c.path(&format!("data/maps/{name}/map.json")), map.to_string()).unwrap();
        }
        let layouts = serde_json::to_string_pretty(&c.json(LAYOUTS).unwrap()).unwrap() + "\n";
        std::fs::write(c.path(LAYOUTS), layouts).unwrap();
        let files =
            || [LAYOUTS, "data/layouts/Aldea/map.bin", "data/layouts/Aldea/border.bin"].map(|rel| c.read(rel).unwrap());
        let first = files();
        let of = |map: &str| state(&h, &r, map).unwrap();

        // Two squares would go: one is a door in Aldea and in Cala, the other in Bosque.
        assert_eq!((of("Aldea").lost, of("Aldea").doors, of("Aldea").others, of("Aldea").back), (2, 2, 2, None));
        assert_eq!(give_back(&h, &r, "Aldea").unwrap_err().code, "tiles_no_way_back");
        adopt(&h, &r, "Aldea", None).unwrap();
        assert_eq!((of("Bosque").using, of("Aldea").back), (true, Some(0)));
        assert_ne!(files(), first);
        mapedit::paint(&h, &r, "Aldea", &[Cell { x: 0, y: 0, block: 0x0400 }, Cell { x: 2, y: 0, block: 0x0400 }])
            .unwrap();
        assert_eq!(of("Aldea").back, Some(2));

        // Cala gets a drawing of its own, one square wider: it goes back by itself, with that square.
        assert_eq!(mapedit::own_layout(&h, &r, "Cala").unwrap(), "LAYOUT_CALA");
        assert_eq!(of("Cala").back, Some(2));
        mapedit::resize(&h, &r, "Cala", &Resize { up: 0, down: 0, left: 1, right: 0 }).unwrap();
        assert_eq!(of("Cala").back, Some(2));
        give_back(&h, &r, "Cala").unwrap();
        assert!(!of("Cala").using && of("Aldea").using);
        let wide = [0x3001, 0x3001, 0x3001, 0x0600, 0x3001, 0x3001, 0x0600, 0x3001];
        assert_eq!(map::render(&h, &r, "Cala").unwrap().blocks, wide);

        // The other two go back together, and can change again.
        give_back(&h, &r, "Bosque").unwrap();
        assert_eq!(files()[1..], first[1..]);
        assert_eq!((of("Aldea").using, of("Aldea").back, of("Aldea").lost), (false, None, 2));
        adopt(&h, &r, "Aldea", None).unwrap();
        assert_eq!(of("Aldea").back, Some(0));
        give_back(&h, &r, "Aldea").unwrap();
        assert_eq!(files()[1..], first[1..]);
        fs::remove_dir_all(r).unwrap();
    }

    /// A little house of nine colours, 48 points wide and 40 tall, with its
    /// corners see-through. Made here: no game's graphics.
    pub(super) fn house() -> Picture {
        let (w, h) = (48usize, 40usize);
        let mut px = vec![NONE; w * h];
        for y in 0..h {
            for x in 0..w {
                let roof = y < 16 && x + y >= 8 && (w - 1 - x) + y >= 8;
                let wall = (16..h).contains(&y) && (2..w - 2).contains(&x);
                let colour = if roof {
                    if y == 15 || x + y == 8 || (w - 1 - x) + y == 8 {
                        [96, 24, 24]
                    } else if (x + y) % 4 == 0 {
                        [216, 72, 56]
                    } else {
                        [184, 48, 40]
                    }
                } else if wall {
                    if x == 2 || x == w - 3 || y == h - 1 {
                        [64, 48, 40]
                    } else if (20..36).contains(&y) && (20..28).contains(&x) && y >= 24 {
                        [120, 80, 40]
                    } else if (20..28).contains(&y) && ((8..16).contains(&x) || (32..40).contains(&x)) {
                        [112, 176, 232]
                    } else if y % 8 == 0 {
                        [216, 200, 160]
                    } else {
                        [240, 224, 184]
                    }
                } else {
                    continue;
                };
                px[y * w + x] = [colour[0], colour[1], colour[2], 255];
            }
        }
        Picture { w, h, px }
    }

    /// A copy of what a real checkout has of maps and tiles, to change at will:
    /// FORGE_TEST_DECOMP=/path/to/pokeemerald-expansion (the checkout itself is only read).
    pub(super) fn real_copy(tag: &str) -> Option<(Host, String, std::path::PathBuf)> {
        let from = std::path::PathBuf::from(std::env::var("FORGE_TEST_DECOMP").ok()?);
        let dir = std::env::temp_dir().join(format!("forge_real_tiles_{tag}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fn copy(from: &std::path::Path, to: &std::path::Path) {
            fs::create_dir_all(to).unwrap();
            for e in std::fs::read_dir(from).unwrap().flatten() {
                let (a, b) = (e.path(), to.join(e.file_name()));
                if a.is_dir() {
                    copy(&a, &b);
                } else {
                    std::fs::copy(&a, &b).unwrap();
                }
            }
        }
        for part in ["data/maps", "data/layouts", "data/tilesets", "src/data/tilesets"] {
            copy(&from.join(part), &dir.join(part));
        }
        for file in [BEHAVIOURS, "src/graphics.c", "data/event_scripts.s"] {
            fs::create_dir_all(dir.join(file).parent().unwrap()).unwrap();
            std::fs::copy(from.join(file), dir.join(file)).unwrap();
        }
        Some((Host::Native, dir.to_str().unwrap().to_string(), from))
    }

    /// With `FORGE_TEST_DECOMP`: a map of the real engine takes an image, in
    /// both games, and the engine is told about the set in its own words.
    #[test]
    fn real_maps_take_an_image() {
        use crate::mapedit::{self, Cell, NewMap};
        let Some((h, r, engine)) = real_copy("image") else { return };
        let c = Ctx { host: &h, root: &r };
        let text = |rel: &str| String::from_utf8(c.read(rel).unwrap()).unwrap();
        let first = |rel: &str| std::fs::read_to_string(engine.join(rel)).unwrap();
        let image = png_of(&house());
        let new = |name: &str, template: &str| NewMap {
            name: name.into(),
            title: None,
            width: 12,
            height: 9,
            template: template.into(),
            group: None,
            copy: false,
            own: true,
            own_group: None,
        };

        // A new town with the person's graphics.
        mapedit::create(&h, &r, &new("PuebloPropio", "PetalburgCity")).unwrap();
        let st = state(&h, &r, "PuebloPropio").unwrap();
        assert_eq!((st.using, st.place.as_str(), st.lost, st.pieces), (true, "ForgeGeneral", 0, 0));
        let empty = map::render(&h, &r, "PuebloPropio").unwrap();
        assert!(empty.blocks.iter().all(|&b| b == empty.blocks[0] && (b & 0x3FF) < 512 && (b >> 10) & 3 == 0));

        // The engine's own words for one of its sets, with the names changed:
        // exactly what was added, after everything the files had.
        let said = |file: &str, from: &str, to: &str| -> String {
            let whole = first(file);
            let start = whole.find(from).unwrap();
            let end = start + whole[start..].find(to).unwrap() + to.len();
            whole[start..end].replace("Fallarbor", "ForgeGeneral").replace("fallarbor", "forge_general")
        };
        let put = |file: &str, block: &str| {
            format!("{}// SeCaVa Forge >>> gráficos propios\n{block}// SeCaVa Forge <<<\n", first(file))
        };
        let graphics = said(GRAPHICS, "const u32 gTilesetTiles_Fallarbor[]", "};\n");
        assert_eq!(text(GRAPHICS), put(GRAPHICS, &graphics));
        let squares = said(METATILES, "const u16 gMetatiles_Fallarbor[]", "metatile_attributes.bin\");\n");
        assert_eq!(text(METATILES), put(METATILES, &squares));
        let set = said(HEADERS, "const struct Tileset gTileset_Fallarbor =", "};\n")
            .replace("InitTilesetAnim_ForgeGeneral", "NULL");
        assert_eq!(text(HEADERS), put(HEADERS, &set));
        // And the code that reads the engine's sets reads this one.
        let idx = map::index_tilesets(&c).unwrap();
        assert_eq!(idx.lists["gTilesetPalettes_ForgeGeneral"].len(), 16);
        assert_eq!(idx.single["gTilesetTiles_ForgeGeneral"], "data/tilesets/secondary/forge_general/tiles.png");

        // The image: three squares by three, on the grass where it is see-through.
        let seen = preview(&h, &r, "PuebloPropio", &image, false, None, &Look::default()).unwrap();
        assert_eq!((seen.width, seen.height, seen.fits, seen.approx, seen.background), (3, 3, true, 0, false));
        assert_eq!(seen.cells, [1; 9]);
        let look = Look { walk: vec![2, 2, 2, 0, 0, 0, 0, 0, 0], door: Some(7), ..Look::default() };
        let piece = add(&h, &r, "PuebloPropio", &image, "Casa", false, &look).unwrap();
        assert!(piece.door && piece.blocks.iter().all(|&b| b >= 512));
        let cells: Vec<Cell> = piece
            .blocks
            .iter()
            .enumerate()
            .map(|(i, &b)| Cell { x: 4 + i % 3, y: 2 + i / 3, block: b as u16 })
            .collect();
        mapedit::paint(&h, &r, "PuebloPropio", &cells).unwrap();
        let painted = map::render(&h, &r, "PuebloPropio").unwrap();
        assert_eq!(painted.door.iter().map(|&d| d as usize).sum::<usize>(), 1);
        assert_eq!(painted.door[(2 + 2) * 12 + 4 + 1], 1);
        let (was, now) = (cover::read_picture(&empty.png).unwrap(), cover::read_picture(&painted.png).unwrap());
        let pic = house();
        for y in 0..48usize {
            for x in 0..48usize {
                // The image stands on the bottom of its squares: 8 points of grass over the roof.
                let drawn = y.checked_sub(8).map(|sy| pic.px[sy * 48 + x]).filter(|p| p[3] >= 128);
                let at = (2 * 16 + y) * now.w + 4 * 16 + x;
                let want = match drawn {
                    Some(p) => {
                        let [r, g, b] = cover::shown(game_colour(&p));
                        [r, g, b, 255]
                    }
                    None => was.px[at],
                };
                assert_eq!(now.px[at], want, "{x},{y}");
            }
        }
        // The painter offers it first, then the game's own things of the basic set.
        let p = map::palette(&h, &r, "PuebloPropio").unwrap();
        assert_eq!(p.pieces[0], piece);
        assert!(p.pieces.len() > 10 && p.pieces[1..].iter().all(|g| g.mine.is_none() && !g.local));
        // The files are the engine's kind: a picture of 4 bits, lists of 16 colours.
        let dir = "data/tilesets/secondary/forge_general";
        let info =
            png::Decoder::new(std::io::Cursor::new(c.read(&format!("{dir}/tiles.png")).unwrap())).read_info().unwrap();
        let info = info.info();
        assert_eq!((info.width, info.bit_depth, info.color_type), (128, png::BitDepth::Four, png::ColorType::Indexed));
        assert_eq!(info.height % 8, 0);
        assert!(text(&format!("{dir}/palettes/06.pal")).starts_with("JASC-PAL\r\n0100\r\n16\r\n0 0 0\r\n"));
        assert_eq!(text(&format!("{dir}/palettes/06.pal")).lines().count(), 19);
        let squares = c.read(&format!("{dir}/metatiles.bin")).unwrap().len() / 16;
        assert_eq!(c.read(&format!("{dir}/metatile_attributes.bin")).unwrap().len(), squares * 2);

        // A town of the game changes to the person's graphics: its own houses go, its doors are told.
        let before = state(&h, &r, "RustboroCity").unwrap();
        assert!(!before.using && before.place == "Rustboro" && before.lost > 100 && before.doors >= 4, "{before:?}");
        adopt(&h, &r, "RustboroCity", None).unwrap();
        let town = map::render(&h, &r, "RustboroCity").unwrap();
        assert!(town.blocks.iter().all(|&b| (b & 0x3FF) < 512));
        let after = state(&h, &r, "RustboroCity").unwrap();
        assert_eq!((after.using, after.lost, after.doors, after.pieces), (true, 0, 0, 1));
        assert_eq!(text(GRAPHICS), put(GRAPHICS, &graphics));

        // And back again: its drawing and the engine's list of maps are byte for byte what they were.
        let kept = |rel: &str| c.read(rel).unwrap();
        let was = |rel: &str| std::fs::read(engine.join(rel)).unwrap();
        let drawing = ["data/layouts/RustboroCity/map.bin", "data/layouts/RustboroCity/border.bin"];
        assert_eq!(after.back, Some(0));
        give_back(&h, &r, "RustboroCity").unwrap();
        assert!(drawing.iter().all(|rel| kept(rel) == was(rel)));
        // One drawing for every Pokémon Center: they all change and they all go back.
        let center = state(&h, &r, "OldaleTown_PokemonCenter_1F").unwrap();
        assert!(center.others > 10 && center.doors > 0, "{center:?}");
        adopt(&h, &r, "OldaleTown_PokemonCenter_1F", None).unwrap();
        assert!(state(&h, &r, "RustboroCity_PokemonCenter_1F").unwrap().using);
        give_back(&h, &r, "RustboroCity_PokemonCenter_1F").unwrap();
        assert_eq!(state(&h, &r, "OldaleTown_PokemonCenter_1F").unwrap().lost, center.lost);
        assert_eq!(state(&h, &r, "PuebloPropio").unwrap().back, None);
        let mut layouts = c.json(LAYOUTS).unwrap();
        layouts["layouts"].as_array_mut().unwrap().retain(|l| l["id"] != "LAYOUT_PUEBLO_PROPIO");
        assert_eq!(serde_json::to_string_pretty(&layouts).unwrap() + "\n", first(LAYOUTS));
        adopt(&h, &r, "RustboroCity", None).unwrap();

        // The inside of a house has its own basic set, and so its own set of the person's.
        mapedit::create(&h, &r, &new("CasaPropia", "LittlerootTown_BrendansHouse_1F")).unwrap();
        let inside = state(&h, &r, "CasaPropia").unwrap();
        assert_eq!((inside.using, inside.place.as_str(), inside.pieces), (true, "ForgeBuilding", 0));
        let room = map::render(&h, &r, "CasaPropia").unwrap();
        assert!(room.blocks.iter().all(|&b| b == room.blocks[0] && (b & 0x3FF) < 512 && (b >> 10) & 3 == 0));
        add(&h, &r, "CasaPropia", &image, "Armario", false, &Look::default()).unwrap();

        // The other game: bigger basic sets, and four bytes for what each square does. Its maps are for a
        // project of that game only.
        assert_eq!(mapedit::create(&h, &r, &new("PuebloRojo", "PalletTown_Frlg")).unwrap_err().code, "map_other_game");
        let manifest = r#"{"format":1,"name":"Prueba","game":"firered","engine":{"repo":"","tag":""}}"#;
        std::fs::create_dir_all(std::path::Path::new(&r).join("forge")).unwrap();
        std::fs::write(std::path::Path::new(&r).join(crate::project::MANIFEST), manifest).unwrap();
        mapedit::create(&h, &r, &new("PuebloRojo", "PalletTown_Frlg")).unwrap();
        let red = state(&h, &r, "PuebloRojo").unwrap();
        assert_eq!((red.using, red.place.as_str()), (true, "ForgeGeneralFrlg"));
        let piece = add(&h, &r, "PuebloRojo", &image, "Casa", false, &look).unwrap();
        assert!(piece.blocks.iter().all(|&b| (b & 0x3FF) >= 640));
        let dir = "data/tilesets/secondary/forge_general_frlg";
        let squares = c.read(&format!("{dir}/metatiles.bin")).unwrap().len() / 16;
        assert_eq!(c.read(&format!("{dir}/metatile_attributes.bin")).unwrap().len(), squares * 4);
        assert!(text(&format!("{dir}/palettes/07.pal")).lines().nth(4).is_some_and(|l| l != "0 0 0"));
        let p = map::palette(&h, &r, "PuebloRojo").unwrap();
        let entry = p.ids.iter().position(|&id| i32::from(id) == piece.blocks[7] & 0x3FF).unwrap();
        assert_eq!((p.door[entry], p.pieces[0].clone()), (1, piece));
        let _ = fs::remove_dir_all(&r);
    }

    /// With `FORGE_TEST_DECOMP`: what fills a new map, and what is left where a place's own things go, is ground
    /// one walks on. For the maps «Mapa nuevo» starts from (`src/lib/mapNames.ts`) and for every map of both games.
    #[test]
    fn real_floors_are_ground() {
        use crate::mapedit::{self, NewMap};
        let Some((h, r, _)) = real_copy("suelos") else { return };
        let c = Ctx { host: &h, root: &r };
        let behaviours = map::parse_behaviors(&String::from_utf8_lossy(&c.read(BEHAVIOURS).unwrap()));
        let names: HashMap<u16, String> = behaviours.into_iter().map(|(k, v)| (v, k)).collect();
        let does = |sets: &Sets, limits: Limits, block: u16| -> String {
            let id = (block & 0x3FF) as usize;
            let of = if id < limits.metatiles { sets.primary.behaviors.get(id) } else { None };
            let of = of.or_else(|| sets.secondary.behaviors.get(id.checked_sub(limits.metatiles)?));
            of.and_then(|b| names.get(b)).cloned().unwrap_or_default()
        };
        let ground = "MB_NORMAL MB_CAVE MB_INDOOR_ENCOUNTER MB_MOUNTAIN_TOP MB_SAND MB_NO_RUNNING MB_SHORT_GRASS";
        let ground: Vec<&str> = ground.split(' ').collect();
        std::fs::create_dir_all(format!("{r}/forge")).unwrap();
        for (game, templates) in [
            ("emerald", ["LittlerootTown", "Route101", "LittlerootTown_BrendansHouse_1F", "GraniteCave_1F"]),
            ("firered", ["PalletTown_Frlg", "Route1_Frlg", "PalletTown_PlayersHouse_1F_Frlg", "MtMoon_1F_Frlg"]),
        ] {
            let manifest = format!(r#"{{"format":1,"name":"Prueba","game":"{game}","engine":{{"repo":"","tag":""}}}}"#);
            std::fs::write(format!("{r}/{}", crate::project::MANIFEST), manifest).unwrap();
            let maps = map::list(&h, &r).unwrap();
            for (n, template) in templates.iter().enumerate() {
                for own in [false, true] {
                    let name = format!("Suelo{n}{game}{own}");
                    let new = NewMap {
                        name: name.clone(),
                        title: None,
                        width: 8,
                        height: 8,
                        template: template.to_string(),
                        group: None,
                        copy: false,
                        own,
                        own_group: None,
                    };
                    mapedit::create(&h, &r, &new).unwrap();
                    let p = Place::of(&c, &name).unwrap();
                    let sets = Sets::load(&c, &p.layout).unwrap();
                    let what = does(&sets, p.limits, p.blocks[0]);
                    assert!(["MB_NORMAL", "MB_CAVE"].contains(&what.as_str()), "{name} ({template}): {what}");
                    assert!(p.blocks.iter().all(|&b| b == p.blocks[0] && (b >> 10) & 3 == 0), "{name}");
                }
            }
            let (mut checked, mut wet) = (BTreeSet::new(), Vec::new());
            for m in maps {
                if !checked.insert(m.layout) {
                    continue; // the same drawing
                }
                let p = Place::of(&c, &m.name).unwrap();
                let sets = Sets::load(&c, &p.layout).unwrap();
                let floor = basic_floor(&c, &p, &sets).unwrap();
                let what = does(&sets, p.limits, floor);
                assert!(ground.contains(&what.as_str()) && (floor >> 10) & 3 == 0, "{}: {what}", m.name);
                assert!(!p.of_place(floor), "{}", m.name);
                let bytes: Vec<u8> = p.blocks.iter().flat_map(|b| b.to_le_bytes()).collect();
                let what = does(&sets, p.limits, mapedit::floor_of(&h, &r, &p.layout, &bytes));
                if !ground.contains(&what.as_str()) {
                    wet.push(format!("{} {what}", m.name));
                }
            }
            // The routes out at sea go on as sea, and a few places have no plain floor at all.
            assert!(checked.len() > 200 && wet.len() < 40, "{game}: {} {wet:#?}", checked.len());
            let town = |m: &String| (m.contains("Town ") || m.contains("City ")) && !m.starts_with("Underwater_");
            assert!(!wet.iter().any(town), "{wet:#?}");
        }
        let _ = fs::remove_dir_all(&r);
    }
}
