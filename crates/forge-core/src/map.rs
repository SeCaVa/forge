//! Reads maps straight from the decomp files (same format Porymap uses) and
//! renders them to an image, and the tiles a map can be painted with. Changes
//! to the files are made in `mapedit`.

use crate::error::{ForgeError, Result};
use crate::fsx as fs;
use crate::host::Host;
use crate::pieces::{self, Grid, Piece};
use serde::Serialize;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, Serialize)]
pub struct MapEntry {
    pub group: String,
    /// Folder name under `data/maps/`, e.g. `LittlerootTown`.
    pub name: String,
    pub id: String,
    pub layout: String,
    pub region: Option<String>,
    /// What the game calls the place on its map and signs, e.g. `Villa Raíz`: a town and the houses inside it have
    /// the same one. Empty when the game gives it none.
    pub place: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub place_en: Option<String>,
    /// Made with Forge, not one of the game's own.
    pub own: bool,
    /// What its author called it, when that is not the name of its folder.
    pub title: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct MapEvent {
    /// `npc`, `warp`, `trigger` or `sign`.
    pub kind: &'static str,
    pub x: i64,
    pub y: i64,
    /// Sprite for NPCs, destination for warps, script otherwise.
    pub label: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct MapView {
    pub name: String,
    pub id: String,
    /// Size in metatiles (16×16 px each).
    pub width: usize,
    pub height: usize,
    #[serde(rename = "imagen", serialize_with = "crate::picture::as_url")]
    pub png: Vec<u8>,
    pub events: Vec<MapEvent>,
    /// Per metatile, row by row: `collision << 4 | elevation` (collision 0 = walkable).
    pub walk: Vec<u8>,
    /// Per metatile, row by row: 1 where the tile can take the player to
    /// another map (door, stairs, ladder, exit mat). The game ignores a warp
    /// placed on any other tile. Empty when the engine files could not be read.
    pub door: Vec<u8>,
    /// Per metatile, row by row: 1 where it is water one surfs or dives in. Empty in a map with none.
    pub water: Vec<u8>,
    /// Per metatile, row by row, as stored in the map: tile id in bits 0-9,
    /// collision in 10-11, elevation in 12-15.
    pub blocks: Vec<u16>,
}

/// The tiles a map can be painted with: every metatile of its two tilesets.
#[derive(Debug, Clone, Serialize)]
pub struct Palette {
    /// One 16×16 picture per entry, `columns` per row, in the order of `ids`.
    #[serde(rename = "imagen", serialize_with = "crate::picture::as_url")]
    pub png: Vec<u8>,
    pub columns: usize,
    /// Tile id of each entry (the low 10 bits of a block).
    pub ids: Vec<u16>,
    /// Per entry: 1 if the tile can take the player to another map.
    pub door: Vec<u8>,
    /// Per entry: the whole block to paint (id, collision and elevation), the
    /// way the project's maps most often have that tile.
    pub usual: Vec<u16>,
    /// Per entry: the block to paint when the tile must be walkable.
    pub open: Vec<u16>,
    /// Per entry: the block to paint when the tile must stop the player.
    pub solid: Vec<u16>,
    /// Per entry: how many times the project's maps use the tile.
    pub used: Vec<u32>,
    /// The two tilesets. A piece copied from a map only fits maps with the same pair.
    pub tilesets: [String; 2],
    /// Whole things to paint in one go (a house, a tree), as the game's maps have them.
    pub pieces: Vec<Piece>,
    /// What else is known of the person's own pieces, if the map has them.
    #[serde(rename = "propias")]
    pub told: Option<crate::owntiles::Told>,
}

pub(crate) struct Ctx<'a> {
    pub(crate) host: &'a Host,
    pub(crate) root: &'a str,
}

impl Ctx<'_> {
    pub(crate) fn path(&self, rel: &str) -> PathBuf {
        self.host.file(self.root, rel)
    }
    pub(crate) fn read(&self, rel: &str) -> Result<Vec<u8>> {
        fs::read(self.path(rel)).map_err(|e| ForgeError::new("map_file_missing", format!("{rel}: {e}")))
    }
    pub(crate) fn json(&self, rel: &str) -> Result<Value> {
        Ok(serde_json::from_slice(&self.read(rel)?)?)
    }
}

/// Where `map_groups.json` says which of the maps made with Forge have been taken away: their folders. They keep their
/// place in their group, for the numbers a saved game remembers of the rest, and nobody sees them any more. The
/// engine's tool reads from that file only the groups `group_order` names.
pub(crate) const REMOVED: &str = "forge_removed";

/// The folders of the maps that have been taken away ([`REMOVED`]).
pub(crate) fn removed(groups: &Value) -> Vec<&str> {
    groups[REMOVED].as_array().into_iter().flatten().filter_map(Value::as_str).collect()
}

/// Group and folder of every map named in `data/maps/map_groups.json`, in the game's own order, but the ones taken away.
pub(crate) fn in_order(groups: &Value) -> Vec<(&str, &str)> {
    let gone = removed(groups);
    let mut out = Vec::new();
    for g in groups["group_order"].as_array().into_iter().flatten() {
        let g = g.as_str().unwrap_or_default();
        for name in groups[g].as_array().into_iter().flatten() {
            let name = name.as_str().unwrap_or_default();
            if !gone.contains(&name) {
                out.push((g, name));
            }
        }
    }
    out
}

pub(crate) fn map_rel(name: &str) -> String {
    format!("data/maps/{name}/map.json")
}

/// Reads the `map.json` of all these maps in one go (see [`fs::warm`]): there are more than 900 in the real games.
pub(crate) fn warm_maps<'a>(host: &Host, root: &str, names: impl IntoIterator<Item = &'a str>) -> fs::Warm {
    fs::warm(host, root, &names.into_iter().map(map_rel).collect::<Vec<_>>())
}

/// The game's own names of its places.
const PLACES: &str = "src/data/region_map/region_map_sections.json";

/// What each place of an engine in English is called in Spanish, with the English name it has there:
/// `tools/nombres_es/lugares.py`.
fn spanish_places() -> &'static HashMap<String, [String; 2]> {
    static NAMES: std::sync::OnceLock<HashMap<String, [String; 2]>> = std::sync::OnceLock::new();
    NAMES.get_or_init(|| serde_json::from_str(include_str!("../data/lugares_es.json")).unwrap_or_default())
}

/// Names of the places of the game by their `MAPSEC_*`, in Spanish and in English. A name the person has not touched
/// is told in both whatever the language of the game, as those of the items are.
fn places(c: &Ctx) -> Result<HashMap<String, [String; 2]>> {
    let text = match fs::read(c.path(PLACES)) {
        Ok(text) => text,
        Err(e) if fs::absent(&e) => return Ok(HashMap::new()),
        Err(e) => return Err(e.into()),
    };
    let all: Value = serde_json::from_slice(&text)?;
    // `{AQUA} HIDEOUT`: a word the game takes from somewhere else.
    let whole = |name: &str| name.replace(['{', '}'], "");
    let named = all["map_sections"].as_array().into_iter().flatten().filter_map(|s| {
        let (id, name) = (s["id"].as_str()?, s["name"].as_str()?);
        // The rooms to play with others are in no place of the region.
        if id == "MAPSEC_SPECIAL_AREA" {
            return None;
        }
        let shown = match spanish_places().get(id) {
            Some([english, spanish]) if [english, spanish].iter().any(|n| *n == name) => {
                [spanish.clone(), crate::names::titled(&whole(english))]
            }
            _ => [whole(name), whole(name)],
        };
        Some((id.to_string(), shown))
    });
    Ok(named.collect())
}

/// The same, for the other modules.
pub(crate) fn place_names(host: &Host, root: &str) -> Result<HashMap<String, [String; 2]>> {
    places(&Ctx { host, root })
}

/// Where a map made with Forge keeps the name its author gave it, in its `map.json`: its folder and its `MAP_*`
/// cannot have accents or spaces. The engine reads from there only what it knows.
pub(crate) const TITLE: &str = "forge_title";

/// Every map of the project's game, in the game's own group order. The engine also carries the maps of the
/// other game, which are not built into this one: they are left out.
pub fn list(host: &Host, root: &str) -> Result<Vec<MapEntry>> {
    let c = Ctx { host, root };
    let groups = c.json("data/maps/map_groups.json")?;
    let own = crate::mapedit::made_with_forge(host, root);
    let game = crate::project::game_of(host, root);
    let names = in_order(&groups);
    let _kept = warm_maps(host, root, names.iter().map(|&(_, name)| name));
    let places = places(&c)?;
    let mut out = Vec::new();
    for (g, name) in names {
        let Ok(m) = c.json(&map_rel(name)) else { continue };
        if !game.has(&m) {
            continue;
        }
        let [place, place_en] =
            m["region_map_section"].as_str().and_then(|s| places.get(s)).cloned().unwrap_or_default();
        out.push(MapEntry {
            group: g.trim_start_matches("gMapGroup_").to_string(),
            name: name.to_string(),
            id: m["id"].as_str().unwrap_or_default().to_string(),
            layout: m["layout"].as_str().unwrap_or_default().to_string(),
            region: m["region"].as_str().map(str::to_string),
            place_en: Some(place_en).filter(|en| *en != place),
            place,
            own: own.contains(name),
            title: m[TITLE].as_str().filter(|_| own.contains(name)).map(str::to_string),
        });
    }
    Ok(out)
}

#[derive(Clone, Copy)]
pub(crate) struct Limits {
    pub(crate) tiles: usize,
    pub(crate) metatiles: usize,
    pub(crate) pals: usize,
}

pub(crate) const EMERALD: Limits = Limits { tiles: 512, metatiles: 512, pals: 6 };
pub(crate) const FRLG: Limits = Limits { tiles: 640, metatiles: 640, pals: 7 };

/// `name[] = MACRO("path", ...)` declarations and tileset structs found in the
/// tileset headers.
#[derive(Default)]
pub(crate) struct TilesetIndex {
    /// symbol → first quoted path (tiles, metatiles)
    pub(crate) single: HashMap<String, String>,
    /// symbol → every quoted path in its braces (palettes)
    pub(crate) lists: HashMap<String, Vec<String>>,
    /// Tileset symbol → field → symbol
    pub(crate) structs: HashMap<String, HashMap<String, String>>,
}

fn quoted(s: &str) -> Option<&str> {
    let a = s.find('"')? + 1;
    let b = a + s[a..].find('"')?;
    Some(&s[a..b])
}

pub(crate) fn index_tilesets(c: &Ctx) -> Result<TilesetIndex> {
    let mut idx = TilesetIndex::default();
    let dir = c.path("src/data/tilesets");
    let mut files: Vec<_> =
        fs::names(&dir)?.iter().filter(|name| name.ends_with(".h")).map(|name| dir.join(name)).collect();
    // Vanilla primary tilesets (General, Building...) are declared in src/graphics.c.
    files.push(c.path("src/graphics.c"));
    for f in files {
        let text = match fs::read_to_string(&f) {
            Err(e) if fs::absent(&e) => continue,
            read => read?,
        };
        let mut lines = text.lines().peekable();
        while let Some(line) = lines.next() {
            let l = line.trim();
            // `const struct Tileset gTileset_X =` (not the `*const` pointers next to them)
            if let Some(rest) =
                l.strip_prefix("const struct Tileset ").filter(|r| !r.starts_with('*') && r.ends_with('='))
            {
                let sym = rest.trim_end_matches('=').trim().to_string();
                let mut fields = HashMap::new();
                for body in lines.by_ref() {
                    let b = body.trim();
                    if b.starts_with("};") {
                        break;
                    }
                    if let Some((k, v)) = b.trim_start_matches('.').split_once('=') {
                        fields.insert(k.trim().to_string(), v.trim().trim_end_matches(',').to_string());
                    }
                }
                idx.structs.insert(sym, fields);
            } else if l.starts_with("const u") {
                let Some(name_end) = l.find('[') else { continue };
                let sym = l[..name_end].split_whitespace().last().unwrap_or_default().to_string();
                if let Some(p) = quoted(l) {
                    idx.single.insert(sym, p.to_string());
                } else if l.contains("[][16]") {
                    let mut paths = Vec::new();
                    for body in lines.by_ref() {
                        if body.trim().starts_with("};") {
                            break;
                        }
                        if let Some(p) = quoted(body) {
                            paths.push(p.to_string());
                        }
                    }
                    idx.lists.insert(sym, paths);
                }
            }
        }
    }
    Ok(idx)
}

pub(crate) struct Tileset {
    /// One byte per pixel (palette index), tiles of 8×8 in reading order.
    pub(crate) tiles: Vec<[u8; 64]>,
    pub(crate) palettes: Vec<[[u8; 4]; 16]>,
    pub(crate) metatiles: Vec<u16>,
    /// Behaviour of each metatile (`MB_*` value). Empty if it could not be read.
    pub(crate) behaviors: Vec<u16>,
    /// Which layers each metatile is drawn on (`METATILE_LAYER_TYPE_*`). Empty if it could not be read.
    pub(crate) layers: Vec<u8>,
}

pub(crate) fn png_path(p: &str) -> String {
    // INCBIN of the built file → the source PNG next to it.
    match p.find(".4bpp") {
        Some(i) => format!("{}.png", &p[..i]),
        None => p.to_string(),
    }
}

fn pal_path(p: &str) -> String {
    match p.find(".gbapal") {
        Some(i) => format!("{}.pal", &p[..i]),
        None => p.to_string(),
    }
}

pub(crate) fn read_tiles(c: &Ctx, rel: &str) -> Result<Vec<[u8; 64]>> {
    let bad = |e: String| ForgeError::new("map_tiles_unreadable", format!("{rel}: {e}"));
    let mut dec = png::Decoder::new(std::io::Cursor::new(c.read(rel)?));
    dec.set_transformations(png::Transformations::IDENTITY);
    let mut reader = dec.read_info().map_err(|e| bad(e.to_string()))?;
    let mut buf = vec![0; reader.output_buffer_size().ok_or_else(|| bad("size".into()))?];
    let info = reader.next_frame(&mut buf).map_err(|e| bad(e.to_string()))?;
    let (w, h) = (info.width as usize, info.height as usize);
    let depth = info.bit_depth as usize;
    if !matches!(depth, 4 | 8) {
        return Err(bad(format!("bit depth {depth}")));
    }
    let px = |x: usize, y: usize| -> u8 {
        let row = &buf[y * info.line_size..];
        if depth == 8 {
            row[x] & 0xF
        } else if x % 2 == 0 {
            row[x / 2] >> 4
        } else {
            row[x / 2] & 0xF
        }
    };
    let mut tiles = Vec::with_capacity((w / 8) * (h / 8));
    for ty in 0..h / 8 {
        for tx in 0..w / 8 {
            let mut t = [0u8; 64];
            for y in 0..8 {
                for x in 0..8 {
                    t[y * 8 + x] = px(tx * 8 + x, ty * 8 + y);
                }
            }
            tiles.push(t);
        }
    }
    Ok(tiles)
}

pub(crate) fn read_jasc(c: &Ctx, rel: &str) -> Result<[[u8; 4]; 16]> {
    let text = String::from_utf8_lossy(&c.read(rel)?).into_owned();
    let mut pal = [[0, 0, 0, 255]; 16];
    let colours = text.lines().skip(3).filter_map(|l| {
        let v: Vec<u8> = l.split_whitespace().filter_map(|n| n.parse().ok()).collect();
        (v.len() >= 3).then(|| [v[0], v[1], v[2], 255])
    });
    for (slot, col) in pal.iter_mut().zip(colours) {
        *slot = col;
    }
    Ok(pal)
}

/// Where a tileset keeps what it is drawn with.
struct TilesetFiles<'a> {
    tiles: String,
    palettes: Vec<String>,
    metatiles: &'a str,
    attributes: Option<&'a str>,
}

impl TilesetFiles<'_> {
    fn all(&self) -> impl Iterator<Item = &str> {
        let one = [self.tiles.as_str(), self.metatiles];
        one.into_iter().chain(self.attributes).chain(self.palettes.iter().map(String::as_str))
    }
}

fn tileset_files<'a>(idx: &'a TilesetIndex, sym: &str) -> Result<TilesetFiles<'a>> {
    let missing = |what: &str| ForgeError::new("map_tileset_unknown", format!("{sym}: {what}"));
    let fields = idx.structs.get(sym).ok_or_else(|| missing("struct"))?;
    let field = |k: &str| fields.get(k).ok_or_else(|| missing(k));
    let tiles_rel = idx.single.get(field("tiles")?).ok_or_else(|| missing("tiles"))?;
    let meta_rel = idx.single.get(field("metatiles")?).ok_or_else(|| missing("metatiles"))?;
    let pal_list = idx.lists.get(field("palettes")?).ok_or_else(|| missing("palettes"))?;
    Ok(TilesetFiles {
        tiles: png_path(tiles_rel),
        palettes: pal_list.iter().map(|p| pal_path(p)).collect(),
        metatiles: meta_rel,
        attributes: fields.get("metatileAttributes").and_then(|sym| idx.single.get(sym)).map(String::as_str),
    })
}

/// Reads in one go what these tilesets are drawn with (see [`fs::warm`]): about twenty small files each. The
/// ones that are not known are left for [`load_tileset`] to say.
pub(crate) fn warm_tilesets(c: &Ctx, idx: &TilesetIndex, syms: &[&str]) -> fs::Warm {
    let known: Vec<TilesetFiles> = syms.iter().filter_map(|sym| tileset_files(idx, sym).ok()).collect();
    let files: Vec<&str> = known.iter().flat_map(|f| f.all()).chain([BEHAVIORS]).collect();
    fs::warm(c.host, c.root, &files)
}

pub(crate) fn load_tileset(c: &Ctx, idx: &TilesetIndex, sym: &str) -> Result<Tileset> {
    let files = tileset_files(idx, sym)?;
    let tiles = read_tiles(c, &files.tiles)?;
    let palettes = files.palettes.iter().map(|p| read_jasc(c, p)).collect::<Result<Vec<_>>>()?;
    let metatiles: Vec<u16> =
        c.read(files.metatiles)?.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect();
    // Attributes are u16 (behaviour in the low byte, layers in bits 12-15)
    // or, in the Rojo Fuego format, u32 (behaviour in the low 9 bits, layers
    // in bits 29-30). The engine declares both as u16, so the format is told
    // by the size of the file: one attribute per metatile.
    let count = metatiles.len() / 8;
    let (behaviors, layers) = files
        .attributes
        .and_then(|rel| c.read(rel).ok())
        .map(|bytes| {
            let width = if count > 0 && bytes.len() >= count * 4 { 4 } else { 2 };
            bytes
                .chunks_exact(width)
                .map(|a| {
                    let low = u16::from_le_bytes([a[0], a[1]]);
                    if width == 4 {
                        (low & 0x1FF, (a[3] >> 5) & 3)
                    } else {
                        (low & 0xFF, a[1] >> 4)
                    }
                })
                .unzip()
        })
        .unwrap_or_default();
    Ok(Tileset { tiles, palettes, metatiles, behaviors, layers })
}

/// `MB_*` names and values from `include/constants/metatile_behaviors.h`,
/// written either as an enum or as `#define`s.
pub(crate) fn parse_behaviors(text: &str) -> HashMap<String, u16> {
    let number = |v: &str| -> Option<u16> {
        let v = v.trim();
        match v.strip_prefix("0x").or_else(|| v.strip_prefix("0X")) {
            Some(hex) => u16::from_str_radix(hex, 16).ok(),
            None => v.parse().ok(),
        }
    };
    let mut out = HashMap::new();
    let mut next: Option<u16> = None; // inside an enum: value of the next name
    for line in text.lines() {
        let l = line.split("//").next().unwrap_or_default();
        let l = l.split("/*").next().unwrap_or_default().trim();
        if let Some(rest) = l.strip_prefix("#define ") {
            let mut parts = rest.split_whitespace();
            if let (Some(name), Some(v)) = (parts.next(), parts.next().and_then(number)) {
                if name.starts_with("MB_") {
                    out.insert(name.to_string(), v);
                }
            }
        } else if l.starts_with('#') {
            // #if / #endif around some names: they do not count
        } else if l.starts_with("enum") {
            next = Some(0);
        } else if l.starts_with('}') {
            next = None;
        } else if let Some(mut n) = next {
            for part in l.split(',').map(str::trim).filter(|p| !p.is_empty() && *p != "{") {
                let (name, value) = match part.split_once('=') {
                    Some((name, v)) => (name.trim(), number(v)),
                    None => (part, None),
                };
                n = value.unwrap_or(n);
                if name.starts_with("MB_") {
                    out.insert(name.to_string(), n);
                }
                n += 1;
            }
            next = Some(n);
        }
    }
    out
}

/// Whether the game warps the player from a tile with this behaviour.
fn is_warp_behavior(name: &str) -> bool {
    const WORDS: [&str; 7] =
        ["WARP", "LADDER", "ESCALATOR", "MT_PYRE_HOLE", "STAIRS_OUTSIDE_ABANDONED_SHIP", "SHOAL_CAVE_ENTRANCE", "DOOR"];
    !name.contains("CLOSED") && !name.contains("PUZZLE") && WORDS.iter().any(|w| name.contains(w))
}

const BEHAVIORS: &str = "include/constants/metatile_behaviors.h";

/// The tiles where the game has the player surf or dive: the ones `src/metatile_behavior.c` marks with
/// `TILE_FLAG_SURFABLE`.
const WATER: [&str; 18] = [
    "MB_POND_WATER",
    "MB_INTERIOR_DEEP_WATER",
    "MB_DEEP_WATER",
    "MB_WATERFALL",
    "MB_SOOTOPOLIS_DEEP_WATER",
    "MB_OCEAN_WATER",
    "MB_NO_SURFACING",
    "MB_SEAWEED",
    "MB_SEAWEED_NO_SURFACING",
    "MB_EASTWARD_CURRENT",
    "MB_WESTWARD_CURRENT",
    "MB_NORTHWARD_CURRENT",
    "MB_SOUTHWARD_CURRENT",
    "MB_WATER_DOOR",
    "MB_WATER_SOUTH_ARROW_WARP",
    "MB_UNUSED_6F",
    "MB_FAST_WATER",
    "MB_CYCLING_ROAD_WATER",
];

/// The ground wild Pokémon come out of: what `src/metatile_behavior.c` marks with `TILE_FLAG_HAS_ENCOUNTERS`,
/// less the water.
const GRASS: [&str; 5] =
    ["MB_TALL_GRASS", "MB_LONG_GRASS", "MB_ASHGRASS", "MB_CYCLING_ROAD_PULL_DOWN_GRASS", "MB_UNUSED_05"];
const FLOOR: [&str; 4] = ["MB_CAVE", "MB_INDOOR_ENCOUNTER", "MB_DEEP_SAND", "MB_FOOTPRINTS"];
/// The water they come out of.
const WILD_WATER: [&str; 6] = [
    "MB_POND_WATER",
    "MB_INTERIOR_DEEP_WATER",
    "MB_DEEP_WATER",
    "MB_OCEAN_WATER",
    "MB_SEAWEED",
    "MB_SEAWEED_NO_SURFACING",
];
/// The water one can fish in: the one of `MetatileBehavior_IsSurfableFishableWater`.
const FISHING: [&str; 9] = [
    "MB_POND_WATER",
    "MB_OCEAN_WATER",
    "MB_INTERIOR_DEEP_WATER",
    "MB_DEEP_WATER",
    "MB_SOOTOPOLIS_DEEP_WATER",
    "MB_EASTWARD_CURRENT",
    "MB_WESTWARD_CURRENT",
    "MB_NORTHWARD_CURRENT",
    "MB_SOUTHWARD_CURRENT",
];

/// The tiles that are ground and nothing else: the player walks on them as on any floor. Water, doormats, tall
/// grass and slopes let the player pass too, but nobody wants a map full of them.
const PLAIN: [&str; 8] = [
    "MB_NORMAL",
    "MB_CAVE",
    "MB_INDOOR_ENCOUNTER",
    "MB_MOUNTAIN_TOP",
    "MB_SHORT_GRASS",
    "MB_NO_RUNNING",
    "MB_SAND",
    "MB_FOOTPRINTS",
];

/// The numbers of the behaviours that warp the player, of the ones that are water and of the plain ground.
fn told_behaviors(c: &Ctx) -> [HashSet<u16>; 3] {
    let text = c.read(BEHAVIORS).unwrap_or_default();
    let all = parse_behaviors(&String::from_utf8_lossy(&text));
    let which = |is: fn(&str) -> bool| all.iter().filter(|(k, _)| is(k)).map(|(_, v)| *v).collect();
    [which(is_warp_behavior), which(|k| WATER.contains(&k)), which(|k| PLAIN.contains(&k))]
}

/// The number of one of the behaviours, by its name.
pub(crate) fn behaviour(c: &Ctx, name: &str) -> Option<u16> {
    parse_behaviors(&String::from_utf8_lossy(&c.read(BEHAVIORS).ok()?)).get(name).copied()
}

fn events(m: &Value) -> Vec<MapEvent> {
    let s = |v: &Value, k: &str| v[k].as_str().unwrap_or_default().to_string();
    let mut out = Vec::new();
    let list = |k: &str| m[k].as_array().cloned().unwrap_or_default();
    for e in list("object_events") {
        // Forge's own people and objects are drawn from the scene files instead.
        if crate::scene::is_forge(&e) || crate::base::is_gone(&e) {
            continue;
        }
        out.push(MapEvent {
            kind: "npc",
            x: e["x"].as_i64().unwrap_or(0),
            y: e["y"].as_i64().unwrap_or(0),
            label: s(&e, "graphics_id"),
        });
    }
    for e in list("warp_events") {
        out.push(MapEvent {
            kind: "warp",
            x: e["x"].as_i64().unwrap_or(0),
            y: e["y"].as_i64().unwrap_or(0),
            label: s(&e, "dest_map"),
        });
    }
    for e in list("coord_events") {
        out.push(MapEvent {
            kind: "trigger",
            x: e["x"].as_i64().unwrap_or(0),
            y: e["y"].as_i64().unwrap_or(0),
            label: s(&e, "script"),
        });
    }
    for e in list("bg_events") {
        if crate::scene::is_forge(&e) {
            continue;
        }
        out.push(MapEvent {
            kind: "sign",
            x: e["x"].as_i64().unwrap_or(0),
            y: e["y"].as_i64().unwrap_or(0),
            label: s(&e, "script"),
        });
    }
    out
}

/// The entries of `data/layouts/layouts.json`.
pub(crate) fn layouts(c: &Ctx) -> Result<Vec<Value>> {
    Ok(c.json("data/layouts/layouts.json")?["layouts"].as_array().cloned().unwrap_or_default())
}

/// A layout's drawing: one u16 per metatile (id in bits 0-9, collision in
/// 10-11, elevation in 12-15).
pub(crate) fn read_blocks(c: &Ctx, layout: &Value) -> Result<Vec<u16>> {
    let bytes = c.read(layout["blockdata_filepath"].as_str().unwrap_or_default())?;
    Ok(bytes.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect())
}

/// The map's json, its layout entry and its block data.
pub(crate) fn load_blocks(c: &Ctx, name: &str) -> Result<(Value, Value, Vec<u16>)> {
    let m = c.json(&format!("data/maps/{name}/map.json"))?;
    let layout_id = m["layout"].as_str().unwrap_or_default();
    let layout = layouts(c)?
        .into_iter()
        .find(|l| l["id"] == layout_id)
        .ok_or_else(|| ForgeError::new("map_layout_unknown", layout_id.to_string()))?;
    let blocks = read_blocks(c, &layout)?;
    Ok((m, layout, blocks))
}

/// The tiles of a map where the player can come across a wild Pokémon.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct WildTiles {
    pub(crate) grass: usize,
    /// The floor of a cave, of a tower, the sand of a desert.
    pub(crate) floor: usize,
    pub(crate) water: usize,
    pub(crate) fishing: usize,
}

/// Counts them. The ones nobody can step on do not count.
pub(crate) fn wild_tiles(c: &Ctx, layout: &Value, blocks: &[u16]) -> Result<WildTiles> {
    let sets = Sets::load(c, layout)?;
    let numbers = parse_behaviors(&String::from_utf8_lossy(&c.read(BEHAVIORS)?));
    let count = |names: &[&str]| {
        let which: HashSet<u16> = names.iter().filter_map(|n| numbers.get(*n).copied()).collect();
        let free = blocks.iter().filter(|&&b| (b >> 10) & 3 == 0);
        free.filter(|&&b| sets.behavior((b & 0x3FF) as usize).is_some_and(|b| which.contains(b))).count()
    };
    Ok(WildTiles { grass: count(&GRASS), floor: count(&FLOOR), water: count(&WILD_WATER), fishing: count(&FISHING) })
}

fn walk_bytes(blocks: &[u16]) -> Vec<u8> {
    blocks.iter().map(|b| ((((b >> 10) & 3) << 4) | ((b >> 12) & 0xF)) as u8).collect()
}

/// Collision and elevation of every metatile: `collision << 4 | elevation`.
pub fn walk_info(host: &Host, root: &str, name: &str) -> Result<Vec<u8>> {
    let (_, _, blocks) = load_blocks(&Ctx { host, root }, name)?;
    Ok(walk_bytes(&blocks))
}

/// The two tilesets a layout is drawn with.
pub(crate) struct Sets {
    pub(crate) primary: Tileset,
    pub(crate) secondary: Tileset,
    pub(crate) limits: Limits,
    /// Behaviours from which the game warps the player.
    pub(crate) warp: HashSet<u16>,
    /// Behaviours of water one surfs or dives in.
    water: HashSet<u16>,
    /// Behaviours of plain ground.
    plain: HashSet<u16>,
}

impl Sets {
    pub(crate) fn load(c: &Ctx, layout: &Value) -> Result<Sets> {
        let idx = index_tilesets(c)?;
        let [primary, secondary] =
            ["primary_tileset", "secondary_tileset"].map(|k| layout[k].as_str().unwrap_or_default());
        let _kept = warm_tilesets(c, &idx, &[primary, secondary]);
        let [warp, water, plain] = told_behaviors(c);
        Ok(Sets {
            primary: load_tileset(c, &idx, primary)?,
            secondary: load_tileset(c, &idx, secondary)?,
            limits: if layout["layout_version"] == "frlg" { FRLG } else { EMERALD },
            warp,
            water,
            plain,
        })
    }

    /// GBA layout: the first palettes come from the primary tileset, the rest from the secondary.
    fn palette(&self, i: usize) -> [[u8; 4]; 16] {
        let set = if i < self.limits.pals { &self.primary.palettes } else { &self.secondary.palettes };
        set.get(i).copied().unwrap_or([[255, 0, 255, 255]; 16])
    }

    /// Colour shown where a metatile draws nothing.
    pub(crate) fn backdrop(&self) -> [u8; 4] {
        self.palette(0)[0]
    }

    fn tile(&self, t: usize) -> Option<&[u8; 64]> {
        if t < self.limits.tiles {
            self.primary.tiles.get(t)
        } else {
            self.secondary.tiles.get(t - self.limits.tiles)
        }
    }

    /// The eight tiles of a metatile: 0-3 bottom layer, 4-7 top layer.
    pub(crate) fn metatile(&self, id: usize) -> Option<&[u16]> {
        let (set, i) = if id < self.limits.metatiles {
            (&self.primary.metatiles, id)
        } else {
            (&self.secondary.metatiles, id - self.limits.metatiles)
        };
        set.get(i * 8..i * 8 + 8)
    }

    /// The four tiles one sees on a metatile: the upper ones where they leave nothing to see under them.
    pub(crate) fn surface(&self, id: usize) -> [u16; 4] {
        let Some(all) = self.metatile(id) else { return [0; 4] };
        let whole = |e: u16| self.tile((e & 0x3FF) as usize).is_some_and(|t| t.iter().all(|&px| px != 0));
        [0, 1, 2, 3].map(|q| if whole(all[q + 4]) { all[q + 4] } else { all[q] })
    }

    pub(crate) fn behavior(&self, id: usize) -> Option<&u16> {
        if id < self.limits.metatiles {
            self.primary.behaviors.get(id)
        } else {
            self.secondary.behaviors.get(id - self.limits.metatiles)
        }
    }

    /// Whether the game can warp the player from this metatile.
    fn is_door(&self, id: usize) -> bool {
        self.behavior(id).is_some_and(|b| self.warp.contains(b))
    }

    fn is_water(&self, id: usize) -> bool {
        self.behavior(id).is_some_and(|b| self.water.contains(b))
    }

    /// Whether a block is ground to walk on, with nothing in it that does something to the player or covers them.
    pub(crate) fn is_ground(&self, block: u16) -> bool {
        let id = (block & 0x3FF) as usize;
        (block >> 10) & 3 == 0 && self.behavior(id).is_some_and(|b| self.plain.contains(b)) && !self.is_over(id)
    }

    /// The ground there is most of among some blocks, and how many times.
    pub(crate) fn ground(&self, blocks: impl Iterator<Item = u16>) -> Option<(u16, usize)> {
        most_used(blocks.filter(|&b| self.is_ground(b)))
    }

    /// The floor to lay where a drawing grows, or in one made new after it: its own ground, not the sea beside a
    /// town. One that is nearly all sea goes on as sea.
    pub(crate) fn floor(&self, blocks: &[u16]) -> Option<u16> {
        let sea = blocks.iter().filter(|&&b| self.is_water((b & 0x3FF) as usize)).count();
        let land = blocks.iter().filter(|&&b| self.is_ground(b)).count();
        self.ground(blocks.iter().copied()).filter(|_| sea <= land * 10).map(|(b, _)| b)
    }

    /// Whether the metatile is drawn over the player: a roof, the top of a tree.
    fn is_over(&self, id: usize) -> bool {
        /// `METATILE_LAYER_TYPE_COVERED`: both halves under the player.
        const COVERED: u8 = 1;
        let layers = if id < self.limits.metatiles {
            self.primary.layers.get(id)
        } else {
            self.secondary.layers.get(id - self.limits.metatiles)
        };
        if layers.is_none_or(|&l| l == COVERED) {
            return false;
        }
        let top = self.metatile(id).map(|entries| &entries[4..]).unwrap_or_default();
        top.iter().any(|&e| self.tile((e & 0x3FF) as usize).is_some_and(|t| t.iter().any(|&px| px != 0)))
    }

    /// Draws metatile `id` on an RGBA image `stride` pixels wide, with its
    /// top-left corner at (`ox`, `oy`).
    pub(crate) fn draw(&self, img: &mut [u8], stride: usize, ox: usize, oy: usize, id: usize) {
        let Some(entries) = self.metatile(id) else { return };
        for (n, &e) in entries.iter().enumerate() {
            let Some(t) = self.tile((e & 0x3FF) as usize) else { continue };
            let (hflip, vflip) = (e & 0x400 != 0, e & 0x800 != 0);
            let pal = self.palette((e >> 12) as usize);
            let quad = n % 4; // 0 TL, 1 TR, 2 BL, 3 BR
            let (qx, qy) = (ox + (quad % 2) * 8, oy + (quad / 2) * 8);
            for y in 0..8 {
                for x in 0..8 {
                    let (sx, sy) = (if hflip { 7 - x } else { x }, if vflip { 7 - y } else { y });
                    let ci = t[sy * 8 + sx] as usize;
                    if ci == 0 {
                        continue;
                    }
                    let o = ((qy + y) * stride + qx + x) * 4;
                    img[o..o + 4].copy_from_slice(&pal[ci]);
                }
            }
        }
    }
}

/// The block there is most of among some, and how many times.
pub(crate) fn most_used(blocks: impl Iterator<Item = u16>) -> Option<(u16, usize)> {
    let mut count: HashMap<u16, usize> = HashMap::new();
    for b in blocks {
        *count.entry(b).or_default() += 1;
    }
    count.into_iter().max_by_key(|&(b, n)| (n, std::cmp::Reverse(b)))
}

/// An RGBA image of one colour.
pub(crate) fn canvas(w: usize, h: usize, colour: [u8; 4]) -> Vec<u8> {
    let mut img = vec![0u8; w * h * 4];
    for px in img.chunks_exact_mut(4) {
        px.copy_from_slice(&colour);
    }
    img
}

pub(crate) fn encode_png(img: &[u8], w: usize, h: usize) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut bytes, w as u32, h as u32);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let err = |e: png::EncodingError| ForgeError::new("map_render", e.to_string());
        let mut wr = enc.write_header().map_err(err)?;
        wr.write_image_data(img).map_err(err)?;
    }
    Ok(bytes)
}

/// Renders `data/maps/<name>` to a PNG (16 px per metatile).
pub fn render(host: &Host, root: &str, name: &str) -> Result<MapView> {
    let c = Ctx { host, root };
    let (m, layout, blocks) = load_blocks(&c, name)?;
    let (w, h) = (layout["width"].as_u64().unwrap_or(0) as usize, layout["height"].as_u64().unwrap_or(0) as usize);
    let sets = Sets::load(&c, &layout)?;
    let (pw, ph) = (w * 16, h * 16);
    let mut img = canvas(pw, ph, sets.backdrop());
    for my in 0..h {
        for mx in 0..w {
            if let Some(&block) = blocks.get(my * w + mx) {
                sets.draw(&mut img, pw, mx * 16, my * 16, (block & 0x3FF) as usize);
            }
        }
    }
    let door = blocks.iter().map(|b| u8::from(sets.is_door((b & 0x3FF) as usize))).collect();
    let mut water: Vec<u8> = blocks.iter().map(|b| u8::from(sets.is_water((b & 0x3FF) as usize))).collect();
    if !water.contains(&1) {
        water.clear();
    }
    Ok(MapView {
        name: name.to_string(),
        id: m["id"].as_str().unwrap_or_default().to_string(),
        width: w,
        height: h,
        png: encode_png(&img, pw, ph)?,
        events: events(&m),
        walk: walk_bytes(&blocks),
        door,
        water,
        blocks,
    })
}

// ------------------------------------------------------------ tiles to paint with

/// Tiles per row in the palette picture, as in Porymap: the tilesets are laid
/// out for this width, so the pieces of a house or a tree stay together.
const COLUMNS: usize = 8;
/// Collision and elevation bits (`block >> 10`) of plain ground: walkable, elevation 3.
pub(crate) const GROUND: u16 = 3 << 2;
/// Those of a wall the way the games write it: collision 1, elevation 0.
pub(crate) const WALL: u16 = 1;

/// How the project's maps use each tile: tile id → collision and elevation
/// bits (`block >> 10`) → times.
pub(crate) type Usage = HashMap<u16, HashMap<u16, u32>>;

/// What the game's maps tell about a pair of tilesets.
pub(crate) struct Seen {
    pub(crate) usage: Usage,
    pieces: Vec<Piece>,
}

/// How the tiles of a pair of tilesets are used and which ones go together.
/// It means reading every layout that has one of them, so the answer is kept
/// for the rest of the run.
pub(crate) fn seen(c: &Ctx, primary: &str, secondary: &str, sets: &Sets) -> Result<Arc<Seen>> {
    static KEPT: Mutex<Option<HashMap<String, Arc<Seen>>>> = Mutex::new(None);
    let key = format!("{}\n{primary}\n{secondary}", c.root);
    if let Some(known) = KEPT.lock().ok().and_then(|k| k.as_ref()?.get(&key).cloned()) {
        return Ok(known);
    }
    // The maps made here are being drawn: a half-painted house is not a thing to offer.
    let own: HashSet<String> = crate::mapedit::made_with_forge(c.host, c.root)
        .iter()
        .filter_map(|name| Some(c.json(&format!("data/maps/{name}/map.json")).ok()?["layout"].as_str()?.to_string()))
        .collect();
    let first = sets.limits.metatiles;
    let [basic, mine] = [primary, secondary].map(crate::owntiles::is_own);
    let mut usage = Usage::new();
    let mut grids = Vec::new();
    let with = |l: &Value| (l["primary_tileset"] == primary, l["secondary_tileset"] == secondary);
    let layouts: Vec<Value> = layouts(c)?.into_iter().filter(|l| with(l) != (false, false)).collect();
    // Hundreds of drawings for the tilesets every town has: all of them in one go.
    let drawings: Vec<&str> = layouts.iter().filter_map(|l| l["blockdata_filepath"].as_str()).collect();
    let _kept = fs::warm(c.host, c.root, &drawings);
    for l in layouts {
        let (p, s) = with(&l);
        // A layout without its file breaks the game's build, not the palette.
        let Ok(blocks) = read_blocks(c, &l) else { continue };
        // Only the tiles that come from the tileset this layout shares with the map.
        let shared = |b: u16| if ((b & 0x3FF) as usize) < first { p } else { s };
        for &b in blocks.iter().filter(|&&b| shared(b)) {
            *usage.entry(b & 0x3FF).or_default().entry(b >> 10).or_default() += 1;
        }
        let (width, height) = (l["width"].as_u64().unwrap_or(0) as usize, l["height"].as_u64().unwrap_or(0) as usize);
        let game = !l["id"].as_str().is_some_and(|id| own.contains(id));
        if game && width > 0 && blocks.len() == width * height {
            // What the person made with their own images is offered as they made it, not found here.
            let whole = |b: u16| shared(b) && !(if ((b & 0x3FF) as usize) < first { basic } else { mine });
            grids.push(Grid { width, height, cells: blocks.iter().map(|&b| whole(b).then_some(b)).collect() });
        }
    }
    // Asked of every cell of every map: worked out once per tile.
    let door: Vec<bool> = (0..=0x3FF).map(|id| sets.is_door(id)).collect();
    let over: Vec<bool> = (0..=0x3FF).map(|id| sets.is_over(id)).collect();
    let tiles = pieces::Tiles { door: &|t| door[t as usize], over: &|t| over[t as usize], first_local: first as u16 };
    let pieces = pieces::find(&grids, &tiles);
    let out = Arc::new(Seen { usage, pieces });
    if let Ok(mut kept) = KEPT.lock() {
        kept.get_or_insert_with(HashMap::new).insert(key, out.clone());
    }
    Ok(out)
}

/// The tiles `data/maps/<name>` can be painted with, and how to paint each
/// one so that walls stop the player and floors do not: the collision and
/// elevation the project's own maps give that tile most often.
pub fn palette(host: &Host, root: &str, name: &str) -> Result<Palette> {
    let c = Ctx { host, root };
    let (_, layout, _) = load_blocks(&c, name)?;
    let sets = Sets::load(&c, &layout)?;
    let tilesets = ["primary_tileset", "secondary_tileset"].map(|k| layout[k].as_str().unwrap_or_default().to_string());
    let known = seen(&c, &tilesets[0], &tilesets[1], &sets)?;
    let uses = &known.usage;

    let first = sets.limits.metatiles;
    let count = |set: &Tileset, room: usize| (set.metatiles.len() / 8).min(room);
    let ids: Vec<u16> = (0..count(&sets.primary, first))
        .chain((0..count(&sets.secondary, 1024 - first)).map(|i| i + first))
        .map(|i| i as u16)
        .collect();
    let (pw, ph) = (COLUMNS * 16, ids.len().div_ceil(COLUMNS).max(1) * 16);
    let mut img = canvas(pw, ph, sets.backdrop());
    let mut p = Palette {
        png: Vec::new(),
        columns: COLUMNS,
        ids: Vec::new(),
        door: Vec::new(),
        usual: Vec::new(),
        open: Vec::new(),
        solid: Vec::new(),
        used: Vec::new(),
        tilesets,
        pieces: known.pieces.clone(),
        told: None,
    };
    for (n, &id) in ids.iter().enumerate() {
        sets.draw(&mut img, pw, (n % COLUMNS) * 16, (n / COLUMNS) * 16, id as usize);
        let seen = uses.get(&id);
        // The most common way among those that pass; the lowest value on a tie.
        let most = |keep: fn(u16) -> bool| {
            let ways = seen.into_iter().flatten().filter(|(&way, _)| keep(way));
            ways.max_by_key(|(&way, &times)| (times, std::cmp::Reverse(way))).map(|(&way, _)| way)
        };
        p.usual.push(id | most(|_| true).unwrap_or(GROUND) << 10);
        p.open.push(id | most(|way| way & 3 == 0).unwrap_or(GROUND) << 10);
        p.solid.push(id | most(|way| way & 3 != 0).unwrap_or(WALL) << 10);
        p.used.push(seen.map_or(0, |ways| ways.values().sum()));
        p.door.push(u8::from(sets.is_door(id as usize)));
    }
    p.png = encode_png(&img, pw, ph)?;
    // The person's own pieces go first, and their tiles are painted the way they said.
    let (mine, told) = crate::owntiles::told(&c, &layout);
    p.told = told;
    for &block in mine.iter().rev().flat_map(|piece| &piece.blocks).filter(|&&b| b >= 0) {
        if let Some(n) = ids.iter().position(|&id| i32::from(id) == block & 0x3FF) {
            p.usual[n] = block as u16;
        }
    }
    p.pieces.splice(0..0, mine);
    p.ids = ids;
    Ok(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_behaviours_as_enum_or_defines() {
        let e = parse_behaviors("enum {\n    MB_NORMAL,\n    MB_TALL_GRASS, // grass\n#if SOMETHING\n#endif\n    MB_ANIMATED_DOOR = 0x69,\n    MB_UP_ESCALATOR,\n    NUM_METATILE_BEHAVIORS\n};\n#define MB_INVALID 0xFF\n");
        assert_eq!(
            (e["MB_NORMAL"], e["MB_TALL_GRASS"], e["MB_ANIMATED_DOOR"], e["MB_UP_ESCALATOR"], e["MB_INVALID"]),
            (0, 1, 0x69, 0x6A, 0xFF)
        );
        assert!(!e.contains_key("NUM_METATILE_BEHAVIORS"));
        let d = parse_behaviors("#define MB_LADDER 0x61\n#define MB_SOUTH_ARROW_WARP 101\n");
        assert_eq!((d["MB_LADDER"], d["MB_SOUTH_ARROW_WARP"]), (0x61, 101));
    }

    #[test]
    fn knows_which_behaviours_warp() {
        for yes in [
            "MB_ANIMATED_DOOR",
            "MB_NON_ANIMATED_DOOR",
            "MB_SOUTH_ARROW_WARP",
            "MB_LADDER",
            "MB_DOWN_ESCALATOR",
            "MB_PETALBURG_GYM_DOOR",
        ] {
            assert!(is_warp_behavior(yes), "{yes}");
        }
        for no in [
            "MB_NORMAL",
            "MB_TALL_GRASS",
            "MB_CLOSED_SOOTOPOLIS_DOOR",
            "MB_TRICK_HOUSE_PUZZLE_DOOR",
            "MB_CRACKED_FLOOR_HOLE",
        ] {
            assert!(!is_warp_behavior(no), "{no}");
        }
    }

    /// A project with two tiny tilesets drawn in plain colours, laid out like
    /// the engine's own, and two maps that use them.
    fn fixture(tag: &str) -> (Host, String) {
        let dir = std::env::temp_dir().join(format!("forge_map_{tag}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let w = |rel: &str, c: &[u8]| {
            let p = dir.join(rel);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, c).unwrap();
        };
        // One 8×8 tile per colour index given, 4 bits per pixel like the game's.
        let tiles = |indices: &[u8]| {
            let mut bytes = Vec::new();
            {
                let mut enc = png::Encoder::new(&mut bytes, 8 * indices.len() as u32, 8);
                enc.set_color(png::ColorType::Indexed);
                enc.set_depth(png::BitDepth::Four);
                enc.set_palette(vec![0u8; 48]);
                let row: Vec<u8> = indices.iter().flat_map(|i| [i << 4 | i; 4]).collect();
                enc.write_header().unwrap().write_image_data(&row.repeat(8)).unwrap();
            }
            bytes
        };
        let pal = |colours: &[[u8; 3]]| {
            let mut text = String::from("JASC-PAL\r\n0100\r\n16\r\n");
            for i in 0..16 {
                let [r, g, b] = colours.get(i).copied().unwrap_or([0, 0, 0]);
                text.push_str(&format!("{r} {g} {b}\r\n"));
            }
            text.into_bytes()
        };
        let words = |v: &[u16]| v.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>();

        // Primary: tile 0 draws nothing, tile 1 is red. Metatiles: 0 empty, 1 red floor, 2 red door.
        w("data/tilesets/primary/uno/tiles.png", &tiles(&[0, 1]));
        w("data/tilesets/primary/uno/palettes/00.pal", &pal(&[[10, 20, 30], [200, 0, 0]]));
        w("data/tilesets/primary/uno/metatiles.bin", &words(&[[0u16; 8], [1; 8], [1; 8]].concat()));
        w("data/tilesets/primary/uno/metatile_attributes.bin", &words(&[0, 0, 0x69]));
        // Secondary: its first tile is number 512 and blue, with palette 6. One metatile: 512.
        w("data/tilesets/secondary/dos/tiles.png", &tiles(&[2]));
        for i in 0..7 {
            w(&format!("data/tilesets/secondary/dos/palettes/{i:02}.pal"), &pal(&[[0, 0, 0], [0, 0, 0], [0, 0, 200]]));
        }
        w("data/tilesets/secondary/dos/metatiles.bin", &words(&[0x6200; 8]));
        w("data/tilesets/secondary/dos/metatile_attributes.bin", &words(&[0]));
        w(
            "src/data/tilesets/graphics.h",
            br#"const u32 gTilesetTiles_Uno[] = INCBIN_U32("data/tilesets/primary/uno/tiles.4bpp.lz");
const u16 gTilesetPalettes_Uno[][16] =
{
    INCBIN_U16("data/tilesets/primary/uno/palettes/00.gbapal"),
};
const u32 gTilesetTiles_Dos[] = INCBIN_U32("data/tilesets/secondary/dos/tiles.4bpp.lz");
const u16 gTilesetPalettes_Dos[][16] =
{
    INCBIN_U16("data/tilesets/secondary/dos/palettes/00.gbapal"),
    INCBIN_U16("data/tilesets/secondary/dos/palettes/01.gbapal"),
    INCBIN_U16("data/tilesets/secondary/dos/palettes/02.gbapal"),
    INCBIN_U16("data/tilesets/secondary/dos/palettes/03.gbapal"),
    INCBIN_U16("data/tilesets/secondary/dos/palettes/04.gbapal"),
    INCBIN_U16("data/tilesets/secondary/dos/palettes/05.gbapal"),
    INCBIN_U16("data/tilesets/secondary/dos/palettes/06.gbapal"),
};
"#,
        );
        w(
            "src/data/tilesets/metatiles.h",
            br#"const u16 gMetatiles_Uno[] = INCBIN_U16("data/tilesets/primary/uno/metatiles.bin");
const u16 gMetatileAttributes_Uno[] = INCBIN_U16("data/tilesets/primary/uno/metatile_attributes.bin");
const u16 gMetatiles_Dos[] = INCBIN_U16("data/tilesets/secondary/dos/metatiles.bin");
const u16 gMetatileAttributes_Dos[] = INCBIN_U16("data/tilesets/secondary/dos/metatile_attributes.bin");
"#,
        );
        let header = |n: &str| {
            format!("const struct Tileset gTileset_{n} =\n{{\n    .isCompressed = TRUE,\n    .tiles = gTilesetTiles_{n},\n    .palettes = gTilesetPalettes_{n},\n    .metatiles = gMetatiles_{n},\n    .metatileAttributes = gMetatileAttributes_{n},\n    .callback = NULL,\n}};\n\n")
        };
        w("src/data/tilesets/headers.h", (header("Uno") + &header("Dos")).as_bytes());
        w("include/constants/metatile_behaviors.h", b"enum {\n    MB_NORMAL,\n    MB_ANIMATED_DOOR = 0x69,\n};\n");

        w("data/maps/map_groups.json", br#"{"group_order":["gMapGroup_Towns"],"gMapGroup_Towns":["Alfa","Beta"]}"#);
        let layout = |n: &str, width: usize, height: usize| {
            serde_json::json!({"id": format!("LAYOUT_{}", n.to_uppercase()), "name": format!("{n}_Layout"),
                "width": width, "height": height, "primary_tileset": "gTileset_Uno", "secondary_tileset": "gTileset_Dos",
                "border_filepath": format!("data/layouts/{n}/border.bin"), "blockdata_filepath": format!("data/layouts/{n}/map.bin")})
        };
        let all = serde_json::json!({"layouts_table_label": "gMapLayouts", "layouts": [layout("Alfa", 2, 2), layout("Beta", 2, 1)]});
        w("data/layouts/layouts.json", all.to_string().as_bytes());
        // Alfa: red floor, the same tile as a wall, the door, and the blue tile.
        w("data/layouts/Alfa/map.bin", &words(&[0x3001, 0x0401, 0x3002, 0x3200]));
        w("data/layouts/Beta/map.bin", &words(&[0x3001, 0x3001]));
        for n in ["Alfa", "Beta"] {
            let m = serde_json::json!({"id": format!("MAP_{}", n.to_uppercase()), "name": n, "layout": format!("LAYOUT_{}", n.to_uppercase()),
                "object_events": [], "warp_events": [{"x": 0, "y": 1, "elevation": 0, "dest_map": "MAP_BETA", "dest_warp_id": "0"}],
                "coord_events": [], "bg_events": []});
            w(&format!("data/maps/{n}/map.json"), m.to_string().as_bytes());
        }
        (Host::Native, dir.to_str().unwrap().to_string())
    }

    /// Size and colour of each 16×16 cell of a PNG made here (its top-left pixel).
    fn cells(png_bytes: &[u8]) -> (usize, usize, Vec<[u8; 3]>) {
        let mut reader = png::Decoder::new(std::io::Cursor::new(png_bytes)).read_info().unwrap();
        let mut buf = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut buf).unwrap();
        let (w, h) = (info.width as usize / 16, info.height as usize / 16);
        let at = |x: usize, y: usize| {
            let o = (y * 16 * info.width as usize + x * 16) * 4;
            [buf[o], buf[o + 1], buf[o + 2]]
        };
        (w, h, (0..w * h).map(|i| at(i % w, i / w)).collect())
    }

    const BACK: [u8; 3] = [10, 20, 30];
    const RED: [u8; 3] = [200, 0, 0];
    const BLUE: [u8; 3] = [0, 0, 200];

    #[test]
    fn draws_a_map_with_its_two_tilesets() {
        let (h, r) = fixture("render");
        let v = render(&h, &r, "Alfa").unwrap();
        assert_eq!((v.width, v.height, v.id.as_str()), (2, 2, "MAP_ALFA"));
        assert_eq!(cells(&v.png), (2, 2, vec![RED, RED, RED, BLUE]));
        assert_eq!(v.blocks, [0x3001, 0x0401, 0x3002, 0x3200]);
        assert_eq!(v.walk, [0x03, 0x10, 0x03, 0x03]);
        // only the door tile can take a warp
        assert_eq!(v.door, [0, 0, 1, 0]);
        assert_eq!((v.events.len(), v.events[0].kind), (1, "warp"));
        assert_eq!(list(&h, &r).unwrap().iter().map(|m| m.name.as_str()).collect::<Vec<_>>(), ["Alfa", "Beta"]);
    }

    #[test]
    fn offers_every_tile_and_how_to_paint_it() {
        let (h, r) = fixture("palette");
        let p = palette(&h, &r, "Beta").unwrap();
        assert_eq!((p.columns, p.ids.as_slice()), (8, &[0u16, 1, 2, 512][..]));
        assert_eq!(p.tilesets, ["gTileset_Uno", "gTileset_Dos"]);
        // one picture per tile, in order, on a row of eight
        let (w, rows, colours) = cells(&p.png);
        assert_eq!((w, rows), (8, 1));
        assert_eq!(colours[..5], [BACK, RED, RED, BLUE, BACK]);
        assert_eq!(p.door, [0, 0, 1, 0]);
        // two tiny maps have no whole things to offer
        assert!(p.pieces.is_empty());
        // tile 1 is floor three times and wall once in the project's maps: floor by default
        assert_eq!(p.used, [0, 4, 1, 1]);
        assert_eq!(p.usual, [0x3000, 0x3001, 0x3002, 0x3200]);
        assert_eq!(p.open, [0x3000, 0x3001, 0x3002, 0x3200]);
        // …and as a wall it is painted the way a map already has it, or the games' usual way
        assert_eq!(p.solid, [0x0400, 0x0401, 0x0402, 0x0600]);
    }

    /// Runs against a real checkout: FORGE_TEST_DECOMP=/path/to/pokeemerald-expansion
    fn decomp() -> Option<String> {
        std::env::var("FORGE_TEST_DECOMP").ok()
    }

    #[test]
    fn lists_and_renders_real_maps() {
        let Some(root) = decomp() else { return };
        let host = Host::Native;
        let maps = list(&host, &root).unwrap();
        // the town and the houses in it are told by the name the player reads, in Spanish whatever the engine's language
        for name in ["LittlerootTown", "LittlerootTown_BrendansHouse_1F"] {
            assert_eq!(maps.iter().find(|m| m.name == name).unwrap().place, "Villa Raíz");
        }
        let unnamed = maps.iter().filter(|m| m.place.is_empty()).count();
        assert!(unnamed < 40, "{unnamed}");
        let v = render(&host, &root, "LittlerootTown").unwrap();
        assert_eq!((v.width, v.height), (20, 20));
        assert!(v.events.iter().any(|e| e.kind == "npc"));
        // the house doors can take a warp; most of the town cannot
        let doors = v.door.iter().filter(|&&d| d == 1).count();
        assert!(doors > 0 && doors < 20, "{doors}");
        if let Ok(out) = std::env::var("FORGE_TEST_OUT") {
            fs::write(format!("{out}/LittlerootTown.png"), &v.png).unwrap();
            let fr = maps.iter().find(|m| m.name == "PalletTown_Frlg").unwrap();
            fs::write(format!("{out}/{}.png", fr.name), render(&host, &root, &fr.name).unwrap().png).unwrap();
        }
    }

    /// What Forge takes for water is what the engine marks as such, and it is found in its maps.
    #[test]
    fn knows_the_real_water() {
        let Some(root) = decomp() else { return };
        let code = fs::read_to_string(format!("{root}/src/metatile_behavior.c")).unwrap();
        let mut told: Vec<&str> = code
            .lines()
            .filter(|l| l.contains("TILE_FLAG_SURFABLE") && l.contains("[MB_"))
            .map(|l| l.split(['[', ']']).nth(1).unwrap())
            .collect();
        let mut mine = WATER.to_vec();
        told.sort_unstable();
        mine.sort_unstable();
        assert_eq!(told, mine);
        let behaviors = fs::read(format!("{root}/{BEHAVIORS}")).unwrap();
        let known = parse_behaviors(&String::from_utf8_lossy(&behaviors));
        assert_eq!(WATER.iter().filter(|w| !known.contains_key(**w)).count(), 0);

        let host = Host::Native;
        let wet = |map: &str| {
            let v = render(&host, &root, map).unwrap();
            let all = (v.width * v.height) as usize;
            assert!(v.water.is_empty() || v.water.len() == all, "{map}");
            v.water.iter().filter(|&&w| w == 1).count() * 100 / all
        };
        // a route of sea of each game, a town with a pond in a corner, and the inside of a house
        assert!(wet("Route124") > 60 && wet("Route19_Frlg") > 50, "{} {}", wet("Route124"), wet("Route19_Frlg"));
        assert!((1..30).contains(&wet("PalletTown_Frlg")), "{}", wet("PalletTown_Frlg"));
        assert!(render(&host, &root, "LittlerootTown_BrendansHouse_1F").unwrap().water.is_empty());
    }

    /// Where Forge says wild Pokémon come out is where the engine has them come out.
    #[test]
    fn knows_where_wild_pokemon_come_out() {
        let Some(root) = decomp() else { return };
        let code = fs::read_to_string(format!("{root}/src/metatile_behavior.c")).unwrap();
        let mut told: Vec<&str> = code
            .lines()
            .filter(|l| l.contains("TILE_FLAG_HAS_ENCOUNTERS") && l.contains("[MB_"))
            .map(|l| l.split(['[', ']']).nth(1).unwrap())
            .collect();
        let mut mine: Vec<&str> = GRASS.iter().chain(&FLOOR).chain(&WILD_WATER).copied().collect();
        told.sort_unstable();
        mine.sort_unstable();
        assert_eq!(told, mine);
        assert!(WILD_WATER.iter().all(|w| WATER.contains(w)) && !GRASS.iter().chain(&FLOOR).any(|w| WATER.contains(w)));
        let from = code.find("MetatileBehavior_IsSurfableFishableWater(u8").unwrap();
        let body = &code[from..from + code[from..].find("\n}").unwrap()];
        let mut fished: Vec<&str> =
            body.split("== ").skip(1).map(|t| t.split([')', '\n', ' ']).next().unwrap()).collect();
        let mut mine = FISHING.to_vec();
        fished.sort_unstable();
        mine.sort_unstable();
        assert_eq!(fished, mine);

        let host = Host::Native;
        let c = Ctx { host: &host, root: &root };
        let of = |map: &str| {
            let (_, layout, blocks) = load_blocks(&c, map).unwrap();
            wild_tiles(&c, &layout, &blocks).unwrap()
        };
        // grass, a cave, the sea and a house, in the two games
        for map in ["Route101", "Route1_Frlg"] {
            let w = of(map);
            assert!(w.grass > 20 && w.floor == 0 && w.water == 0, "{map}: {w:?}");
        }
        for map in ["GraniteCave_1F", "MtMoon_1F_Frlg"] {
            let w = of(map);
            assert!(w.floor > 100 && w.grass == 0, "{map}: {w:?}");
        }
        for map in ["Route124", "Route19_Frlg"] {
            let w = of(map);
            assert!(w.water > 500 && w.fishing > 500 && w.grass + w.floor == 0, "{map}: {w:?}");
        }
        assert_eq!(of("LittlerootTown_BrendansHouse_1F"), WildTiles::default());
    }

    /// The brush with the engine's own tilesets (tile numbers from its `metatile_labels.h`).
    #[test]
    fn offers_the_real_tiles_of_a_town() {
        let Some(root) = decomp() else { return };
        let host = Host::Native;
        let started = std::time::Instant::now();
        let p = palette(&host, &root, "LittlerootTown").unwrap();
        let first = started.elapsed();
        assert_eq!(p.tilesets, ["gTileset_General", "gTileset_Petalburg"]);
        // 512 tiles of the shared tileset, then the town's own from number 512
        assert_eq!((p.ids.len(), p.ids[0], p.ids[511], p.ids[512], p.ids[655]), (656, 0, 511, 512, 655));
        assert_eq!(p.png[..8], [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
        let (grass, tall_grass, tree, water) = (0x001, 0x00D, 0x00E, 0x170);
        let (house_door, center_door, lab_door) = (0x248, 0x061, 0x249);
        // grass and tall grass let the player through; rock walls do not
        for open in [grass, tall_grass] {
            assert!(p.used[open] > 100 && (p.usual[open] >> 10) & 3 == 0, "{open:#x} {:#x}", p.usual[open]);
            assert_eq!(p.usual[open] & 0x3FF, open as u16);
        }
        for solid in [0x079, 0x07C] {
            assert!(p.used[solid] > 100 && (p.usual[solid] >> 10) & 3 != 0, "{solid:#x} {:#x}", p.usual[solid]);
        }
        // whatever the tile, it can be painted to stop the player or to let them through
        assert!(p.solid.iter().all(|b| (b >> 10) & 3 != 0) && p.open.iter().all(|b| (b >> 10) & 3 == 0));
        // the doors of houses, Pokémon Centers and the lab are doors; the ground is not
        for door in [house_door, center_door, lab_door] {
            assert_eq!(p.door[door], 1, "{door:#x}");
        }
        assert_eq!((p.door[grass], p.door[tree], p.door[water]), (0, 0, 0));
        let doors = p.door.iter().filter(|&&d| d == 1).count();
        assert!((5..120).contains(&doors), "{doors}");
        // the second time it does not read every map again
        let started = std::time::Instant::now();
        let again = palette(&host, &root, "LittlerootTown").unwrap();
        assert_eq!(again.used, p.used);
        println!("tiles: {} · doors: {doors} · first {first:?}, then {:?}", p.ids.len(), started.elapsed());

        // an inside and a FireRed town, with their own tilesets and limits
        let house = palette(&host, &root, "LittlerootTown_BrendansHouse_1F").unwrap();
        assert_eq!(house.tilesets, ["gTileset_Building", "gTileset_BrendansMaysHouse"]);
        assert!(house.door.iter().any(|&d| d == 1));
        let pallet = palette(&host, &root, "PalletTown_Frlg").unwrap();
        assert_eq!(pallet.ids[640], 640);
        assert!(pallet.door.iter().any(|&d| d == 1));
        if let Ok(out) = std::env::var("FORGE_TEST_OUT") {
            for (name, p) in [("LittlerootTown", &p), ("BrendansHouse", &house), ("PalletTown_Frlg", &pallet)] {
                fs::write(format!("{out}/tiles_{name}.png"), &p.png).unwrap();
            }
        }
    }

    /// The whole things found in the engine's own maps (tile numbers from its `metatile_labels.h`).
    #[test]
    fn offers_the_real_buildings_whole() {
        let Some(root) = decomp() else { return };
        let host = Host::Native;
        let p = palette(&host, &root, "LittlerootTown").unwrap();
        let with = |tile: i32| {
            p.pieces.iter().filter(|x| x.blocks.iter().any(|&b| b >= 0 && b & 0x3FF == tile)).collect::<Vec<_>>()
        };
        let (house_door, center_door, lab_door) = (0x248, 0x061, 0x249);
        // the Pokémon Center: one piece, whole, the same in many towns
        let center = with(center_door);
        assert_eq!(center.len(), 1, "{center:?}");
        assert_eq!((center[0].width, center[0].height, center[0].door, center[0].local), (4, 4, true, false));
        assert!(center[0].times >= 5 && center[0].blocks.iter().all(|&b| b >= 0), "{:?}", center[0]);
        // the lab and the two houses of the town are drawn with the town's own tiles
        let lab = with(lab_door);
        assert_eq!(lab.len(), 1, "{lab:?}");
        assert_eq!((lab[0].width, lab[0].height, lab[0].door, lab[0].local), (7, 5, true, true));
        let houses = with(house_door);
        assert!(houses.len() >= 2 && houses.iter().all(|h| h.door && h.local), "{houses:?}");
        assert!(houses.iter().filter(|h| (h.width, h.height) == (5, 5)).count() >= 2, "{houses:?}");
        // the gym every town shares: six tiles wide, five tall, roof included
        assert!(p.pieces.iter().any(|x| x.door && !x.local && (x.width, x.height) == (6, 5) && x.times >= 3));
        // buildings first, then the rest
        let loose = p.pieces.iter().position(|x| !x.door).unwrap();
        assert!(loose >= 8 && p.pieces[loose..].iter().all(|x| !x.door), "{loose}");
        // every piece is made of tiles this map has, of more than one kind
        for piece in &p.pieces {
            assert_eq!(piece.blocks.len(), piece.width * piece.height);
            let kinds: HashSet<i32> = piece.blocks.iter().filter(|&&b| b >= 0).map(|b| b & 0x3FF).collect();
            assert!(kinds.len() >= 2 && kinds.iter().all(|&t| p.ids.contains(&(t as u16))), "{piece:?}");
        }
        assert!((30..=90).contains(&p.pieces.len()), "{}", p.pieces.len());

        // Rojo Fuego: its attributes are four bytes long, and the door of Centers and shops is a door
        let pallet = palette(&host, &root, "PalletTown_Frlg").unwrap();
        assert_eq!(pallet.door[0x62], 1);
        assert!(pallet.pieces.iter().filter(|x| x.door).count() >= 5);
        // an inside has few things that stand alone, and that is fine
        let house = palette(&host, &root, "LittlerootTown_BrendansHouse_1F").unwrap();
        assert!(house.pieces.len() < 30);
        println!(
            "pieces: Littleroot {} · Pallet {} · house {}",
            p.pieces.len(),
            pallet.pieces.len(),
            house.pieces.len()
        );
    }
}
