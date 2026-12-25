//! Putting things on a map (signs, objects, PCs: see [`crate::scene::Thing`]) and what the screens show to do it.
//!
//! A thing can be drawn where it is put, with a sign or a PC of the game's own graphics. What there was is kept
//! with it, and comes back when it goes away, unless the person has painted there since.

use crate::cpre::Defs;
use crate::error::{ForgeError, Result};
use crate::fsx as fs;
use crate::gamedata::read_text;
use crate::host::Host;
use crate::map::{self, Ctx, Sets};
use crate::mapedit::{self, Cell};
use crate::project::Game;
use crate::scene::{self, Holds, MapScenes, Painted, Thing};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet};

const ITEMS: &str = "src/data/items.h";
/// The settings the price of an object depends on.
const SETTINGS: [&str; 3] = ["include/config/general.h", "include/config/item.h", "include/config/battle.h"];
const FIELD_MOVES: &str = "src/field_move.c";
/// Times the game's maps have to use a tile for a sign to offer it as one.
const USUAL: u32 = 3;
/// Drawings offered of each kind.
const OFFERED: usize = 4;

/// What to do with the drawing of the map where a thing is put.
#[derive(Debug, Clone, Copy, Default, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Drawing {
    /// As it is: what was painted for the thing goes on with it wherever it goes.
    #[default]
    Keep,
    /// Nothing painted for it.
    Bare,
    /// This tile, as [`looks`] gives it.
    Paint { block: u16 },
}

/// The map's things after a change, and which one it was about.
#[derive(Debug, Clone, Serialize)]
pub struct Put {
    pub id: String,
    pub scenes: MapScenes,
}

/// A name for a thing that has none yet, by what it is.
fn new_id(scenes: &MapScenes, thing: &Thing) -> String {
    let kind = match thing.does {
        Some(Holds::Sign { .. }) => "cartel",
        Some(Holds::Item { .. }) => "objeto",
        Some(Holds::Pc) => "pc",
        None => "cosa",
    };
    let free = |id: &String| scenes.things.iter().all(|t| t.id != *id);
    (1..).map(|n| format!("{kind}_{n}")).find(free).unwrap_or_default()
}

/// The blocks of a map as they are now, and how wide it is.
fn blocks_of(host: &Host, root: &str, map: &str) -> Result<(Vec<u16>, i64)> {
    let (_, layout, blocks) = map::load_blocks(&Ctx { host, root }, map)?;
    Ok((blocks, layout["width"].as_i64().unwrap_or(0)))
}

/// Puts a thing on a map, or changes the one with its name. One without a name is given one.
pub fn put(host: &Host, root: &str, map: &str, thing: &Thing, drawing: Drawing) -> Result<Put> {
    fs::together(host, root, || {
        let mut scenes = scene::load_map(host, root, map)?;
        let mut thing = thing.clone();
        if thing.id.is_empty() {
            thing.id = new_id(&scenes, &thing);
        }
        let at = scenes.things.iter().position(|t| t.id == thing.id);
        let old = at.map(|i| scenes.things[i].clone());
        thing.painted = paint(host, root, map, &scenes, old.as_ref(), Some((&thing, drawing)))?;
        match at {
            Some(i) => scenes.things[i] = thing.clone(),
            None => scenes.things.push(thing.clone()),
        }
        undrawn(host, root, map, &scenes, old.and_then(|t| t.painted?.shared))?;
        finish(host, root, map, &scenes)?;
        Ok(Put { id: thing.id, scenes })
    })
}

/// Takes a thing away, with what was painted for it.
pub fn remove(host: &Host, root: &str, map: &str, id: &str) -> Result<MapScenes> {
    fs::together(host, root, || {
        let mut scenes = scene::load_map(host, root, map)?;
        let at = scenes.things.iter().position(|t| t.id == id);
        let old = scenes.things.remove(at.ok_or_else(|| ForgeError::new("thing_unknown", id.to_string()))?);
        paint(host, root, map, &scenes, Some(&old), None)?;
        let shared = match old.painted.and_then(|p| p.shared) {
            Some(from) => Some(from),
            // A thing that lost its drawing before may have left the map with one of its own.
            None => mapedit::copied_from(host, root, map)?,
        };
        undrawn(host, root, map, &scenes, shared)?;
        finish(host, root, map, &scenes)?;
        Ok(scenes)
    })
}

/// The game reuses the drawing of some places: with nothing of the person's on it, this one goes back to the one it
/// had (`shared`).
fn undrawn(host: &Host, root: &str, map: &str, scenes: &MapScenes, shared: Option<String>) -> Result<()> {
    if let Some(from) = shared.filter(|_| scenes.things.iter().all(|t| t.painted.is_none())) {
        mapedit::share_layout(host, root, map, &from)?;
    }
    Ok(())
}

fn finish(host: &Host, root: &str, map: &str, scenes: &MapScenes) -> Result<()> {
    scene::save_map(host, root, map, scenes)
}

/// Paints the map for a thing that is put, changed or taken away (`new` is nothing then), and says what it is to
/// remember of it. Where the drawing is not the one that was painted, somebody has drawn there since: it stays.
fn paint(
    host: &Host,
    root: &str,
    map: &str,
    scenes: &MapScenes,
    old: Option<&Thing>,
    new: Option<(&Thing, Drawing)>,
) -> Result<Option<Painted>> {
    let was = old.and_then(|t| Some(((t.x, t.y), t.painted.clone()?)));
    if was.is_none() && !matches!(new, Some((_, Drawing::Paint { .. }))) {
        return Ok(None);
    }
    let (blocks, width) = blocks_of(host, root, map)?;
    let now = |(x, y): (i64, i64)| {
        let inside = (0..width).contains(&x) && y >= 0;
        blocks.get((y * width + x) as usize).copied().filter(|_| inside)
    };
    let was = was.filter(|(at, p)| now(*at) == Some(p.now));
    let wanted = new.and_then(|(thing, drawing)| {
        let block = match drawing {
            Drawing::Keep => was.as_ref().map(|(_, p)| p.now),
            Drawing::Bare => None,
            Drawing::Paint { block } => Some(block),
        };
        Some(((thing.x, thing.y), block?))
    });
    let mut cells: BTreeMap<(i64, i64), u16> = was.iter().map(|(at, p)| (*at, p.was)).collect();
    let mut painted = None;
    let mut shared = was.as_ref().and_then(|(_, p)| p.shared.clone());
    if let Some((at, block)) = wanted {
        let before = cells.get(&at).copied().or_else(|| now(at));
        let before = before.ok_or_else(|| ForgeError::new("map_cell_outside", format!("{map} {},{}", at.0, at.1)))?;
        shared = shared.or_else(|| scenes.things.iter().find_map(|t| t.painted.as_ref()?.shared.clone()));
        painted = Some((before, block));
        cells.insert(at, block);
    }
    cells.retain(|at, block| now(*at) != Some(*block));
    if !cells.is_empty() {
        // Some places share their drawing with others of the game: this one gets its own.
        let before = mapedit::layout_id(host, root, map)?;
        if mapedit::own_layout(host, root, map)? != before {
            shared = Some(before);
        }
        let cells: Vec<Cell> =
            cells.into_iter().map(|((x, y), block)| Cell { x: x as usize, y: y as usize, block }).collect();
        mapedit::paint(host, root, map, &cells)?;
    }
    Ok(painted.map(|(was, now)| Painted { was, now, shared }))
}

/// A tile to draw a thing with.
#[derive(Debug, Clone, Serialize)]
pub struct Look {
    /// As it is painted (see [`Cell`]).
    pub block: u16,
    #[serde(rename = "imagen", serialize_with = "crate::picture::as_url")]
    pub png: Vec<u8>,
}

/// What a map's graphics have to draw things with. Either can be empty.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Looks {
    pub signs: Vec<Look>,
    pub pcs: Vec<Look>,
}

/// How the game draws its signs and its PCs in the maps that have the same graphics as this one.
///
/// Nothing in the graphics says that a tile is a sign: it is one if the game's maps have something to read on it
/// time after time, with plain ground above it: a shelf or a poster has the wall there, and a tall sign the rest of
/// itself. A PC does say so itself.
pub fn looks(host: &Host, root: &str, map: &str) -> Result<Looks> {
    let c = Ctx { host, root };
    let (_, layout, _) = map::load_blocks(&c, map)?;
    let sets = Sets::load(&c, &layout)?;
    let first = sets.limits.metatiles as u16;
    let pc = map::behaviour(&c, "MB_PC");
    let is_pc = |id: u16| pc.is_some() && sets.behavior(id as usize).copied() == pc;
    let same =
        |l: &Value| ["primary_tileset", "secondary_tileset"].map(|key| l[key].is_string() && l[key] == layout[key]);
    let alike: HashMap<String, Value> = map::layouts(&c)?
        .into_iter()
        .filter(|l| same(l).contains(&true))
        .filter_map(|l| Some((l["id"].as_str()?.to_string(), l)))
        .collect();
    let mine = mapedit::made_with_forge(host, root);
    let maps: Vec<(String, String)> = map::list(host, root)?
        .into_iter()
        .filter(|m| alike.contains_key(&m.layout) && !mine.contains(&m.name))
        .map(|m| (m.name, m.layout))
        .collect();
    let mut files: HashSet<String> = maps.iter().map(|(name, _)| map::map_rel(name)).collect();
    files.extend(alike.values().filter_map(|l| l["blockdata_filepath"].as_str()).map(str::to_string));
    let _kept = fs::warm(host, root, &files.into_iter().collect::<Vec<_>>());

    // Each tile with something to read on it, as it is painted: how many times, and how many with ground above.
    let mut signs: HashMap<u16, (u32, u32)> = HashMap::new();
    let mut pcs: HashMap<u16, u32> = HashMap::new();
    let mut read = HashSet::new();
    for (name, id) in &maps {
        let l = &alike[id];
        let (Ok(m), Ok(blocks)) = (c.json(&map::map_rel(name)), map::read_blocks(&c, l)) else { continue };
        let ([basic, own], w) = (same(l), l["width"].as_i64().unwrap_or(0));
        // Only the tiles of the graphics both maps have.
        let shared = |b: u16| if b & 0x3FF < first { basic } else { own };
        if read.insert(id) {
            for &b in blocks.iter().filter(|&&b| shared(b) && is_pc(b & 0x3FF)) {
                *pcs.entry(b).or_default() += 1;
            }
        }
        for e in m["bg_events"].as_array().into_iter().flatten() {
            let (Some(x), Some(y)) = (e["x"].as_i64(), e["y"].as_i64()) else { continue };
            if e["type"] != "sign" || scene::is_forge(e) || !(0..w).contains(&x) || y < 1 {
                continue;
            }
            let at = |y: i64| blocks.get((y * w + x) as usize).copied();
            let (Some(b), Some(above)) = (at(y), at(y - 1)) else { continue };
            if shared(b) && solid(b) {
                // What a tile of the other graphics is cannot be told here: that it lets the player pass is enough.
                let open = if shared(above) { sets.is_ground(above) } else { !solid(above) };
                let seen = signs.entry(b).or_default();
                *seen = (seen.0 + 1, seen.1 + u32::from(open));
            }
        }
    }
    let signs = signs.into_iter().filter(|(_, (all, open))| *all >= USUAL && open * 2 > *all);
    let drawn = |uses: Vec<(u16, u32)>| -> Result<Vec<Look>> {
        let mut uses = uses;
        uses.sort_by_key(|&(block, times)| (std::cmp::Reverse(times), block));
        // The same tile painted in two ways (at another height) looks the same.
        let mut seen = HashSet::new();
        uses.retain(|(block, _)| seen.insert(block & 0x3FF));
        uses.iter().take(OFFERED).map(|&(block, _)| Ok(Look { block, png: picture(&sets, block)? })).collect()
    };
    Ok(Looks { signs: drawn(signs.map(|(b, (all, _))| (b, all)).collect())?, pcs: drawn(pcs.into_iter().collect())? })
}

fn solid(block: u16) -> bool {
    block & 0x0C00 != 0
}

fn picture(sets: &Sets, block: u16) -> Result<Vec<u8>> {
    let mut img = map::canvas(16, 16, sets.backdrop());
    sets.draw(&mut img, 16, 0, 0, (block & 0x3FF) as usize);
    map::encode_png(&img, 16, 16)
}

/// What each object costs in the game's shops, by its constant. One whose price cannot be told is left out.
pub fn prices(host: &Host, root: &str) -> Result<BTreeMap<String, u32>> {
    let _kept = fs::warm(host, root, &SETTINGS.iter().copied().chain([ITEMS]).collect::<Vec<_>>());
    let mut defs = Defs::default();
    for rel in SETTINGS {
        // A project without one of them does without what it decides.
        defs.read(&read_text(host, root, rel).unwrap_or_default());
    }
    let mut prices = prices_of(&mut defs, &read_text(host, root, ITEMS)?);
    crate::items::price(host, root, &mut prices)?;
    Ok(prices)
}

fn prices_of(defs: &mut Defs, items: &str) -> BTreeMap<String, u32> {
    let text = defs.read(items);
    let mut out = BTreeMap::new();
    let mut id: Option<String> = None;
    for line in text.lines().map(str::trim) {
        if let Some((name, _)) = line.strip_prefix("[ITEM_").and_then(|rest| rest.split_once(']')) {
            id = Some(format!("ITEM_{name}")).filter(|id| id != "ITEM_NONE");
        } else if let Some(value) = line.strip_prefix(".price").and_then(|rest| rest.trim_start().strip_prefix('=')) {
            let value = defs.expand(value.trim().trim_end_matches(','));
            let price = defs.number(&value).or_else(|| defs.number(defs.chosen(&value)));
            if let (Some(id), Some(price)) = (id.take(), price.and_then(|n| u32::try_from(n).ok())) {
                out.insert(id, price);
            }
        }
    }
    out
}

/// One of the eight badges, and what the game lets the player do with it.
#[derive(Debug, Clone, Serialize)]
pub struct Badge {
    /// From 1 to 8.
    pub number: u32,
    /// How the trainer card shows it. Empty if it cannot be read.
    #[serde(rename = "imagen")]
    pub picture: String,
    /// The moves that can be used on the map from then on (`CUT`).
    pub moves: Vec<String>,
}

/// The badges of the project's game, in order.
pub fn badges(host: &Host, root: &str) -> Result<Vec<Badge>> {
    badges_of(host, root, crate::project::game_of(host, root))
}

fn badges_of(host: &Host, root: &str, game: Game) -> Result<Vec<Badge>> {
    let rel = match game {
        Game::Emerald => "graphics/trainer_card/badges.png",
        Game::Firered => "graphics/trainer_card/frlg/badges.png",
    };
    let sheet = fs::read(host.file(root, rel)).ok().and_then(|bytes| crate::cover::read_indexed(&bytes, rel).ok());
    // Eight of them side by side.
    let picture = |n: usize| -> Option<String> {
        let sheet = sheet.as_ref()?;
        let side = sheet.h;
        let px = (0..side * side).map(|i| sheet.px.get((i / side) * sheet.w + n * side + i % side).copied());
        let one = crate::cover::Indexed {
            w: side,
            h: side,
            px: px.collect::<Option<Vec<u8>>>()?,
            colours: sheet.colours.clone(),
        };
        crate::pokeart::whole(&one, &one.colours).ok().map(|png| crate::picture::data_url(&png))
    };
    let moves = field_moves(&read_text(host, root, FIELD_MOVES).unwrap_or_default(), game);
    Ok((1..=8)
        .map(|number| Badge {
            number,
            picture: picture(number as usize - 1).unwrap_or_default(),
            moves: moves.iter().filter(|(_, badge)| *badge == number).map(|(name, _)| name.clone()).collect(),
        })
        .collect())
}

/// The moves the engine lets the player use on the map with a badge, with the number of the badge. Where the two
/// games differ, the engine writes `IS_FRLG ? theirs : Emerald's`.
fn field_moves(code: &str, game: Game) -> Vec<(String, u32)> {
    let mut out = Vec::new();
    let mut name = None;
    for line in code.lines().map(str::trim) {
        if let Some((one, _)) = line.strip_prefix("[FIELD_MOVE_").and_then(|rest| rest.split_once(']')) {
            name = Some(one.to_string());
        } else if line.starts_with(".arg") {
            let badges: Vec<u32> = line.split("FLAG_BADGE").skip(1).filter_map(|t| t.get(..2)?.parse().ok()).collect();
            let badge = match game {
                Game::Firered => badges.first(),
                Game::Emerald => badges.last(),
            };
            if let (Some(name), Some(&badge)) = (name.take(), badge) {
                out.push((name, badge));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mapedit::tests::fixture;
    use serde_json::json;

    fn thing(id: &str, at: (i64, i64), does: Value) -> Thing {
        serde_json::from_value(json!({ "id": id, "x": at.0, "y": at.1, "does": does })).unwrap()
    }

    fn sign(id: &str, at: (i64, i64)) -> Thing {
        thing(id, at, json!({ "kind": "sign", "text": "Hola." }))
    }

    /// The block of a tile of a map, as it is drawn.
    fn block(h: &Host, root: &str, map: &str, (x, y): (i64, i64)) -> u16 {
        let (blocks, width) = blocks_of(h, root, map).unwrap();
        blocks[(y * width + x) as usize]
    }

    #[test]
    fn what_was_under_a_sign_comes_back_when_it_goes() {
        let (h, r) = fixture("cosas_cartel");
        let (post, ground) = (0x0C03, 0x3005);
        let now = |at| block(&h, &r, "Alfa", at);
        let drawing = std::fs::read(format!("{r}/data/layouts/Alfa/map.bin")).unwrap();

        // One with no name gets one, and the next another.
        let paint = Drawing::Paint { block: post };
        assert_eq!(put(&h, &r, "Alfa", &sign("", (1, 1)), paint).unwrap().id, "cartel_1");
        assert_eq!(put(&h, &r, "Alfa", &sign("", (3, 2)), Drawing::Keep).unwrap().id, "cartel_2");
        assert_eq!((now((1, 1)), now((3, 2))), (post, ground));

        // Changing what it says leaves the drawing; moving it takes the drawing along.
        let put_one = |at, drawing| put(&h, &r, "Alfa", &sign("cartel_1", at), drawing).unwrap().scenes;
        let kept = put_one((1, 1), Drawing::Keep);
        assert_eq!(kept.things[0].painted, Some(Painted { was: ground, now: post, shared: None }));
        assert_eq!(now((1, 1)), post);
        // Onto the only wall there is: that is what comes back there.
        put_one((0, 0), Drawing::Keep);
        assert_eq!((now((1, 1)), now((0, 0))), (ground, post));
        put_one((0, 0), Drawing::Bare);
        assert_eq!(now((0, 0)), 0x0C01);
        assert!(scene::load_map(&h, &r, "Alfa").unwrap().things[0].painted.is_none());

        // Somebody draws a wall over it: it is not Forge's any more, neither to move nor to take away.
        put_one((2, 1), paint);
        mapedit::paint(&h, &r, "Alfa", &[Cell { x: 2, y: 1, block: 0x0C09 }]).unwrap();
        assert!(put_one((2, 1), Drawing::Keep).things[0].painted.is_none());
        assert_eq!(now((2, 1)), 0x0C09);
        mapedit::paint(&h, &r, "Alfa", &[Cell { x: 2, y: 1, block: ground }]).unwrap();

        // Everything away: the map is as it was.
        put_one((2, 1), paint);
        for id in ["cartel_1", "cartel_2"] {
            remove(&h, &r, "Alfa", id).unwrap();
        }
        assert_eq!(std::fs::read(format!("{r}/data/layouts/Alfa/map.bin")).unwrap(), drawing);
        assert_eq!(remove(&h, &r, "Alfa", "cartel_1").unwrap_err().code, "thing_unknown");
        assert_eq!(put(&h, &r, "Alfa", &sign("", (4, 0)), paint).unwrap_err().code, "map_cell_outside");
        assert!(scene::load_map(&h, &r, "Alfa").unwrap().things.is_empty());
        let _ = std::fs::remove_dir_all(r);
    }

    #[test]
    fn a_place_that_shares_its_drawing_gets_its_own_and_gives_it_back() {
        let (h, r) = fixture("cosas_comun");
        // Beta is drawn like Alfa, as every Pokémon Center is.
        let file = format!("{r}/data/maps/Beta/map.json");
        let mut m: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
        m["layout"] = json!("LAYOUT_ALFA");
        std::fs::write(&file, serde_json::to_string_pretty(&m).unwrap() + "\n").unwrap();
        let layouts = format!("{r}/data/layouts/layouts.json");
        let text: Value = serde_json::from_slice(&std::fs::read(&layouts).unwrap()).unwrap();
        std::fs::write(&layouts, serde_json::to_string_pretty(&text).unwrap() + "\n").unwrap();
        let read = |rel: &str| std::fs::read(format!("{r}/{rel}")).unwrap();
        let files = ["data/maps/Beta/map.json", "data/layouts/layouts.json", "data/layouts/Alfa/map.bin"];
        let before = files.map(read);

        let paint = Drawing::Paint { block: 0x0C03 };
        put(&h, &r, "Beta", &sign("uno", (1, 1)), paint).unwrap();
        put(&h, &r, "Beta", &sign("dos", (2, 1)), paint).unwrap();
        assert_eq!((block(&h, &r, "Beta", (1, 1)), block(&h, &r, "Alfa", (1, 1))), (0x0C03, 0x3005));
        // With one of them left it goes on having its own; with none it has the one it had.
        remove(&h, &r, "Beta", "uno").unwrap();
        assert_ne!(read(files[0]), before[0]);
        remove(&h, &r, "Beta", "dos").unwrap();
        assert!(files.map(read) == before);
        assert!(!std::path::Path::new(&format!("{r}/data/layouts/Beta2/map.bin")).exists());

        // The same when what goes is only the drawing, and the sign stays.
        put(&h, &r, "Beta", &sign("uno", (1, 1)), paint).unwrap();
        put(&h, &r, "Beta", &sign("dos", (2, 1)), paint).unwrap();
        put(&h, &r, "Beta", &sign("uno", (1, 1)), Drawing::Bare).unwrap();
        assert_ne!(read(files[0]), before[0]);
        put(&h, &r, "Beta", &sign("dos", (2, 1)), Drawing::Bare).unwrap();
        assert!(files.map(read) == before);
        for id in ["uno", "dos"] {
            remove(&h, &r, "Beta", id).unwrap();
        }
        assert!(files.map(read) == before);

        // If the person has painted something else there, the drawing is theirs.
        put(&h, &r, "Beta", &sign("uno", (1, 1)), paint).unwrap();
        mapedit::paint(&h, &r, "Beta", &[Cell { x: 3, y: 2, block: 0x0C09 }]).unwrap();
        remove(&h, &r, "Beta", "uno").unwrap();
        assert_eq!((block(&h, &r, "Beta", (1, 1)), block(&h, &r, "Beta", (3, 2))), (0x3005, 0x0C09));
        assert_ne!(read(files[0]), before[0]);
        let _ = std::fs::remove_dir_all(r);
    }

    /// With `FORGE_TEST_DECOMP`: what a sign of a Pokémon Center changes goes with it, also in a project where an
    /// older Forge forgot which drawing the place had.
    #[test]
    fn a_real_shared_inside_is_drawn_like_the_others_again() {
        let Some((h, r)) = mapedit::tests::real_copy("cosas_comun") else { return };
        for map in ["ViridianCity_PokemonCenter_1F_Frlg", "OldaleTown_PokemonCenter_1F"] {
            let read = |rel: &str| std::fs::read(format!("{r}/{rel}")).unwrap();
            let files = [map::map_rel(map), "data/layouts/layouts.json".to_string()];
            let before = files.each_ref().map(|rel| read(rel));
            let one = |drawing| put(&h, &r, map, &sign("uno", (4, 4)), drawing).unwrap();
            one(Drawing::Paint { block: 0x0C03 });
            assert!(files.each_ref().map(|rel| read(rel)) != before, "{map}");
            one(Drawing::Bare);
            assert!(files.each_ref().map(|rel| read(rel)) == before, "{map}");

            // As it was left before: a drawing of its own that nothing says is one, with the sign without any, or
            // drawn again since.
            for drawing in [Drawing::Bare, Drawing::Paint { block: 0x0C03 }] {
                mapedit::own_layout(&h, &r, map).unwrap();
                assert!(files.each_ref().map(|rel| read(rel)) != before, "{map}");
                one(drawing);
                remove(&h, &r, map, "uno").unwrap();
                assert!(files.each_ref().map(|rel| read(rel)) == before, "{map}: {drawing:?}");
            }
        }
        // A map of the person's own that was made like one of those never shared its drawing.
        let new = serde_json::json!({ "name": "MiCentro", "width": 1, "height": 1, "copy": true,
            "template": "OldaleTown_PokemonCenter_1F" });
        mapedit::create(&h, &r, &serde_json::from_value(new).unwrap()).unwrap();
        put(&h, &r, "MiCentro", &sign("uno", (4, 4)), Drawing::Bare).unwrap();
        remove(&h, &r, "MiCentro", "uno").unwrap();
        assert_eq!(mapedit::layout_id(&h, &r, "MiCentro").unwrap(), "LAYOUT_MI_CENTRO");
        // Some places of the game are drawn alike and each has its own drawing: those are left as they are.
        for (map, _) in mapedit::every_map(&h, &r).unwrap() {
            assert_eq!(mapedit::copied_from(&h, &r, &map).unwrap(), None, "{map}");
        }
        let _ = std::fs::remove_dir_all(r);
    }

    #[test]
    fn prices_are_the_ones_the_game_will_have() {
        let mut defs = Defs::default();
        defs.read("#define GEN_6 3\n#define GEN_7 4\n#define I_PRICE GEN_7\n#define I_SELL 5\n");
        let items = "#define FACTOR ((I_SELL >= 9) ? 2 : 1)\n#define GEM_PRICE ((I_PRICE >= GEN_7) ? 4000 : 200)\n\
            [ITEM_NONE] =\n{\n    .price = 0,\n},\n[ITEM_A] =\n{\n    .price = 200, // cheap\n},\n\
            [ITEM_B] =\n{\n    .price = (I_PRICE >= GEN_7) ? 300 : 700,\n},\n[ITEM_C] =\n{\n    .price = GEM_PRICE,\n},\n\
            [ITEM_D] =\n{\n#if I_PRICE >= GEN_7\n    .price = 500 * FACTOR,\n#else\n    .price = 1,\n#endif\n},\n\
            [ITEM_E] =\n{\n    .price = (I_PRICE >= GEN_7) ? 2000 * FACTOR: 7500,\n},\n[ITEM_F] =\n{\n    .price = QUIEN,\n},\n";
        let prices = prices_of(&mut defs, items);
        let wanted = [("A", 200), ("B", 300), ("C", 4000), ("D", 500), ("E", 2000)];
        assert_eq!(prices, wanted.map(|(id, n)| (format!("ITEM_{id}"), n)).into());
    }

    #[test]
    fn each_game_has_its_moves_for_each_badge() {
        let code = "    [FIELD_MOVE_CUT] =\n    {\n        .arg = IS_FRLG ? FLAG_TO_BADGE(FLAG_BADGE02_GET) : FLAG_TO_BADGE(FLAG_BADGE01_GET),\n    },\n\
            \x20   [FIELD_MOVE_SURF] =\n    {\n        .arg = FLAG_TO_BADGE(FLAG_BADGE05_GET),\n    },\n    [FIELD_MOVE_DIG] =\n    {\n    },\n";
        let of = |game| field_moves(code, game);
        assert_eq!(of(Game::Emerald), [("CUT".to_string(), 1), ("SURF".to_string(), 5)]);
        assert_eq!(of(Game::Firered), [("CUT".to_string(), 2), ("SURF".to_string(), 5)]);
    }

    /// With `FORGE_TEST_DECOMP` (only read): the real engine has signs and PCs to draw with, a price for what its
    /// shops sell and the eight badges, in each of its two games.
    #[cfg(unix)]
    #[test]
    fn the_real_engine_has_something_to_offer() {
        let Ok(root) = std::env::var("FORGE_TEST_DECOMP") else { return };
        let h = Host::Native;
        // The same engine as a project of FireRed's, whose maps are others.
        let firered = std::env::temp_dir().join(format!("forge_cosas_rojo_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&firered);
        std::fs::create_dir_all(firered.join("forge")).unwrap();
        for dir in ["data", "src", "include", "graphics"] {
            std::os::unix::fs::symlink(std::path::Path::new(&root).join(dir), firered.join(dir)).unwrap();
        }
        let manifest = r#"{"format":1,"name":"Prueba","game":"firered","engine":{"repo":"","tag":""}}"#;
        std::fs::write(firered.join(crate::project::MANIFEST), manifest).unwrap();
        let theirs = firered.to_string_lossy().to_string();
        let prices = prices(&h, &root).unwrap();
        assert!(prices.len() > 700, "{}", prices.len());
        assert_eq!((prices["ITEM_POTION"], prices["ITEM_POKE_BALL"], prices["ITEM_MASTER_BALL"]), (200, 200, 0));
        // What the person says of the game's, and their own: with a price, with the one that its item had before the
        // person changed it, with none.
        let said = r#"{"format":1,"changed":{"ITEM_POTION":{"price":15}},"own":[{"id":"CALDO","base":"ITEM_POTION","price":90},
            {"id":"SOPA","slot":1,"base":"ITEM_POTION"},{"id":"CARTA","slot":2,"price":7}]}"#;
        std::fs::write(firered.join("forge/objetos.json"), said).unwrap();
        let theirs_now = super::prices(&h, &theirs).unwrap();
        let of = |id: &str| theirs_now.get(id).copied();
        assert_eq!((of("ITEM_POTION"), of("ITEM_FORGE_CALDO"), of("ITEM_FORGE_SOPA")), (Some(15), Some(90), Some(200)));
        assert_eq!(of("ITEM_FORGE_CARTA"), None);

        for (game, first, last) in [(Game::Emerald, "CUT", "WATERFALL"), (Game::Firered, "FLASH", "")] {
            let badges = badges_of(&h, &root, game).unwrap();
            assert!(badges.iter().all(|b| b.picture.starts_with("data:image/png")) && badges.len() == 8);
            assert_eq!((badges[0].moves.join(" "), badges[7].moves.join(" ")), (first.into(), last.into()));
            assert_eq!(badges.iter().map(|b| b.moves.len()).sum::<usize>(), 8);
        }
        // The towns of the two games have their signs, that nobody walks over; a house has none, and a PC.
        for (root, map, signs, pcs) in [
            (&root, "LittlerootTown", true, false),
            (&root, "LittlerootTown_BrendansHouse_1F", false, true),
            (&root, "OldaleTown_PokemonCenter_1F", false, true),
            (&theirs, "PalletTown_Frlg", true, false),
            (&theirs, "ViridianCity_PokemonCenter_1F_Frlg", false, true),
        ] {
            let found = looks(&h, root, map).unwrap();
            let have = (!found.signs.is_empty(), !found.pcs.is_empty());
            assert_eq!(have, (signs, pcs), "{map}");
            assert!(found.signs.iter().chain(&found.pcs).all(|l| solid(l.block)), "{map}");
        }
        // The links go, not what they lead to.
        for dir in ["data", "src", "include", "graphics"] {
            std::fs::remove_file(firered.join(dir)).unwrap();
        }
        let _ = std::fs::remove_dir_all(firered);
    }
}
