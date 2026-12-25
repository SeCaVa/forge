//! Map editing: new maps, painting, doors (warps) and connections between maps.
//!
//! Works on the same files Porymap uses (`data/maps/<Name>/map.json`,
//! `data/layouts/layouts.json`, `data/maps/map_groups.json`), so the project
//! stays openable with Porymap. The engine's own `mapjson` tool turns them into
//! C at build time; Forge only has to keep them consistent.

use crate::error::{ForgeError, Result};
use crate::fsx as fs;
use crate::host::Host;
use crate::map::TITLE;
use crate::project::Game;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

const GROUPS: &str = "data/maps/map_groups.json";
const LAYOUTS: &str = "data/layouts/layouts.json";
const EVENT_SCRIPTS: &str = "data/event_scripts.s";

struct Files<'a> {
    host: &'a Host,
    root: &'a str,
}

impl Files<'_> {
    fn path(&self, rel: &str) -> PathBuf {
        self.host.file(self.root, rel)
    }
    fn read(&self, rel: &str) -> Result<Vec<u8>> {
        fs::read(self.path(rel)).map_err(|e| ForgeError::new("map_file_missing", format!("{rel}: {e}")))
    }
    fn json(&self, rel: &str) -> Result<Value> {
        Ok(serde_json::from_slice(&self.read(rel)?)?)
    }
    fn write(&self, rel: &str, contents: &[u8]) -> Result<()> {
        let p = self.path(rel);
        if let Some(dir) = p.parent() {
            fs::create_dir_all(dir)?;
        }
        if fs::read(&p).ok().as_deref() == Some(contents) {
            return Ok(()); // unchanged: keep the date so make does not rebuild
        }
        fs::write(&p, contents).map_err(|e| ForgeError::new("map_write", format!("{rel}: {e}")))
    }
    fn write_json(&self, rel: &str, v: &Value) -> Result<()> {
        self.write(rel, (serde_json::to_string_pretty(v)? + "\n").as_bytes())
    }
    fn map_rel(name: &str) -> String {
        format!("data/maps/{name}/map.json")
    }
}

/// `MiPueblo` → `MI_PUEBLO`, the way the games name their own maps: a new
/// word starts at a capital after a small letter, or after a number when a
/// word follows (`Pueblo2Norte` → `PUEBLO2_NORTE`, but `Casa_1F` → `CASA_1F`).
fn upper_snake(name: &str) -> String {
    let chars: Vec<char> = name.chars().collect();
    let mut out = String::new();
    for (i, &c) in chars.iter().enumerate() {
        let prev = i.checked_sub(1).map(|p| chars[p]);
        let word_follows = chars.get(i + 1).is_some_and(|n| n.is_ascii_lowercase());
        let after_number = prev.is_some_and(|p| p.is_ascii_digit()) && word_follows;
        if c.is_ascii_uppercase() && (prev.is_some_and(|p| p.is_ascii_lowercase()) || after_number) {
            out.push('_');
        }
        out.push(c.to_ascii_uppercase());
    }
    out
}

/// Map folder names are C identifiers: ASCII letters and digits, starting with a capital.
pub fn valid_name(name: &str) -> bool {
    name.len() <= 40
        && name.chars().next().is_some_and(|c| c.is_ascii_uppercase())
        && name.chars().all(|c| c.is_ascii_alphanumeric())
}

/// Whether the game can hold a map this big. It keeps the map it is showing in
/// a fixed piece of memory, with a margin of tiles around it for the border
/// (`MAX_MAP_DATA_SIZE` and `MAP_OFFSET` in the engine's `fieldmap.h`): a map
/// that does not fit there is simply not drawn.
pub fn fits(width: usize, height: usize) -> bool {
    (1..=255).contains(&width) && (1..=255).contains(&height) && (width + 15) * (height + 14) <= 0x2800
}

/// A sensible floor for new ground in a drawing: its own, or its most used walkable block if it has none or what
/// its tiles do cannot be read.
pub(crate) fn floor_of(host: &Host, root: &str, layout: &Value, blockdata: &[u8]) -> u16 {
    let blocks: Vec<u16> = blockdata.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect();
    let sets = crate::map::Sets::load(&crate::map::Ctx { host, root }, layout);
    sets.ok()
        .and_then(|sets| sets.floor(&blocks))
        .or_else(|| crate::map::most_used(blocks.iter().copied().filter(|b| (b >> 10) & 3 == 0)).map(|(b, _)| b))
        .unwrap_or(0x3001)
}

fn map_id(f: &Files, name: &str) -> Result<String> {
    let m = f.json(&Files::map_rel(name))?;
    Ok(m["id"].as_str().unwrap_or_default().to_string())
}

/// The `map.json` of a map a door or an edge may lead to: one of the project's game. The engine carries the
/// maps of the two games and builds only those of the one it is making ([`Game::has`]), so the others are
/// not in the ROM and the game stops when it is sent to one of them.
fn in_game(f: &Files, game: Game, name: &str) -> Result<Value> {
    let m = f.json(&Files::map_rel(name))?;
    if !game.has(&m) {
        return Err(ForgeError::new("map_other_game", name.to_string()));
    }
    Ok(m)
}

fn id_of(m: &Value) -> String {
    m["id"].as_str().unwrap_or_default().to_string()
}

/// Folder name of a map from its `MAP_*` id. Finding it means opening every
/// map of the project (more than 900 in the real games, each a slow read from
/// Windows into WSL), so the answers are kept for the rest of the run and
/// looked up again only for an id that is not among them (a map made since).
fn name_of_id(f: &Files, id: &str) -> Option<String> {
    static KEPT: Mutex<Option<HashMap<String, Arc<HashMap<String, String>>>>> = Mutex::new(None);
    let known = KEPT.lock().ok().and_then(|k| k.as_ref()?.get(f.root).cloned());
    if let Some(name) = known.as_ref().and_then(|names| names.get(id)) {
        return Some(name.clone());
    }
    let names: HashMap<String, String> =
        all_maps(f).ok()?.into_iter().filter_map(|(n, m)| Some((m["id"].as_str()?.to_string(), n))).collect();
    let found = names.get(id).cloned();
    if let Ok(mut kept) = KEPT.lock() {
        kept.get_or_insert_with(HashMap::new).insert(f.root.to_string(), Arc::new(names));
    }
    found
}

fn layout_of<'a>(layouts: &'a Value, id: &str) -> Option<&'a Value> {
    layouts["layouts"].as_array()?.iter().find(|l| l["id"] == id)
}

// ------------------------------------------------------------ new map

#[derive(Debug, Clone, Deserialize)]
pub struct NewMap {
    /// Folder name, e.g. `MiPueblo`.
    pub name: String,
    /// The name as its author wrote it, e.g. «Mi pueblo», which is the one shown.
    #[serde(default)]
    pub title: Option<String>,
    pub width: usize,
    pub height: usize,
    /// Existing map whose tilesets, music, weather… the new one starts from.
    pub template: String,
    /// Map group without the `gMapGroup_` prefix; the template's by default.
    pub group: Option<String>,
    /// Start with the template's drawing (and its size) instead of bare floor.
    #[serde(default)]
    pub copy: bool,
    /// Draw it with the game's basic tiles and the person's own images,
    /// instead of the tiles of the template's kind of place.
    #[serde(default)]
    pub own: bool,
    /// Which of the person's groups of images, if it is not the first one for its kind of place.
    #[serde(default)]
    pub own_group: Option<String>,
}

/// A door cannot lead to map number 127 of a group: the game takes that number for a door whose place is
/// decided while playing (`MAP_NUM(MAP_DYNAMIC)`, in the engine's `field_control_avatar.c`). So a group
/// holds 127 maps, numbers 0 to 126.
const MOST_IN_GROUP: usize = 127;
/// The game counts its groups in a signed byte, and keeps the last number for the same use.
const MOST_GROUPS: usize = 127;

/// The group a new map goes in: `wanted` while it has room, and once it is full the first with room of
/// `wanted_2`, `wanted_3`…, which is made here when there is none.
fn group_with_room(groups: &mut Value, wanted: &str) -> Result<String> {
    // A map made from one that is already in `wanted_2` belongs with the rest of `wanted`.
    let base = match wanted.rsplit_once('_') {
        Some((base, n)) if !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) && groups.get(base).is_some() => base,
        _ => wanted,
    };
    let mut i = 1;
    loop {
        let key = if i == 1 { base.to_string() } else { format!("{base}_{i}") };
        i += 1;
        match groups.get(key.as_str()).map(|g| g.as_array().map(Vec::len)) {
            Some(Some(maps)) if maps < MOST_IN_GROUP => return Ok(key),
            Some(_) => continue,
            None => {
                let order = groups["group_order"].as_array_mut().ok_or_else(|| ForgeError::new("json", GROUPS))?;
                if order.len() >= MOST_GROUPS {
                    return Err(ForgeError::new("map_no_room", base.to_string()));
                }
                order.push(json!(key));
                groups[key.as_str()] = json!([]);
                return Ok(key);
            }
        }
    }
}

fn listed(groups: &Value, name: &str) -> bool {
    let group = |k: &str| k != "group_order" && k != crate::map::REMOVED;
    groups.as_object().is_some_and(|o| o.iter().any(|(k, g)| group(k) && exists_in(g, name)))
}

/// Whether the folder of a map that no group lists is what a creation that stopped midway left behind:
/// there is nothing of anyone's in it (no script, or the empty one Forge writes).
fn unfinished(f: &Files, name: &str) -> bool {
    match f.read(&scripts_rel(name)) {
        Ok(b) => {
            let text = String::from_utf8_lossy(&b).replace('\r', "");
            text == stub(name) || text == old_stub(name)
        }
        Err(_) => !fs::exists(f.path(&scripts_rel(name))),
    }
}

/// What a new map called `name` would clash with, if anything: its folder, its `MAP_*` id and its `LAYOUT_*`
/// id have to be new among the maps of the two games the engine carries (`maps`), or the game does not
/// compile. What a creation that stopped midway left behind does not count, nor what is left of a map that was taken
/// away ([`remove`]): it is written over.
fn name_clash(f: &Files, groups: &Value, layouts: &Value, maps: &[(String, Value)], name: &str) -> Option<String> {
    let snake = upper_snake(name);
    let (id, layout_id, label) = (format!("MAP_{snake}"), format!("LAYOUT_{snake}"), format!("{name}_Layout"));
    let gone = crate::map::removed(groups);
    let back = gone.contains(&name);
    if listed(groups, name) && !back {
        return Some(name.to_string());
    }
    if maps.iter().any(|(_, m)| m["id"] == id.as_str()) || gone.iter().any(|n| *n != name && upper_snake(n) == snake) {
        return Some(id);
    }
    if fs::exists(f.path(&format!("data/maps/{name}"))) && !back && !unfinished(f, name) {
        return Some(name.to_string());
    }
    let dir = format!("data/layouts/{name}/");
    let inside = |l: &Value, key: &str| l[key].as_str().is_some_and(|p| p.starts_with(&dir));
    for l in layouts["layouts"].as_array().into_iter().flatten() {
        let same = l["id"] == layout_id.as_str() || l["name"] == label.as_str();
        // The layout of a creation that stopped: the one a new map of this name gets, and no map is drawn from it.
        let left = l["id"] == layout_id.as_str()
            && inside(l, "blockdata_filepath")
            && !maps.iter().any(|(_, m)| m["layout"] == l["id"]);
        if (same || inside(l, "blockdata_filepath") || inside(l, "border_filepath")) && !left {
            return Some(layout_id);
        }
    }
    None
}

/// Whether a new map can be called `name` ([`name_clash`]).
pub fn name_free(host: &Host, root: &str, name: &str) -> Result<bool> {
    let f = Files { host, root };
    Ok(valid_name(name) && name_clash(&f, &f.json(GROUPS)?, &f.json(LAYOUTS)?, &all_maps(&f)?, name).is_none())
}

/// Creates a map that looks like `template`, either bare floor of the asked
/// size or a copy of the template's drawing, and returns its `MAP_*` id.
/// People, doors and signs are never copied.
pub fn create(host: &Host, root: &str, n: &NewMap) -> Result<String> {
    fs::together(host, root, || {
        let f = Files { host, root };
        if !valid_name(&n.name) {
            return Err(ForgeError::new("map_name_invalid", n.name.clone()));
        }
        if !n.copy && !fits(n.width, n.height) {
            return Err(ForgeError::new("map_size_invalid", format!("{}x{}", n.width, n.height)));
        }
        let mut groups = f.json(GROUPS)?;
        let mut layouts = f.json(LAYOUTS)?;
        if let Some(clash) = name_clash(&f, &groups, &layouts, &all_maps(&f)?, &n.name) {
            return Err(ForgeError::new("map_name_taken", clash));
        }

        let template: Value = f.json(&Files::map_rel(&n.template))?;
        // A copy of a map of the other game would be left out of this one like its template.
        if !crate::project::game_of(host, root).has(&template) {
            return Err(ForgeError::new("map_other_game", n.template.clone()));
        }
        let tl = layout_of(&layouts, template["layout"].as_str().unwrap_or_default())
            .cloned()
            .ok_or_else(|| ForgeError::new("map_layout_unknown", n.template.clone()))?;

        let old = f.read(tl["blockdata_filepath"].as_str().unwrap_or_default())?;
        let fill = floor_of(host, root, &tl, &old);
        let border = f.read(tl["border_filepath"].as_str().unwrap_or_default())?;

        // Group: the requested one, else the template's, else the first; and one with room for another map.
        let key =
            n.group.as_ref().map(|g| format!("gMapGroup_{g}")).filter(|k| groups.get(k).is_some()).or_else(|| {
                groups
                    .as_object()?
                    .iter()
                    .find(|(k, v)| k.as_str() != "group_order" && exists_in(v, &n.template))
                    .map(|(k, _)| k.clone())
            });
        let key = key
            .or_else(|| groups["group_order"].get(0).and_then(|g| g.as_str().map(str::to_string)))
            .ok_or_else(|| ForgeError::new("json", GROUPS))?;
        if !groups[key.as_str()].is_array() {
            return Err(ForgeError::new("map_group_unknown", key));
        }
        // One called like another that was taken away has its place, and its number.
        let back = crate::map::removed(&groups).contains(&n.name.as_str());
        let key = if back { key } else { group_with_room(&mut groups, &key)? };

        let snake = upper_snake(&n.name);
        let (layout_id, id) = (format!("LAYOUT_{snake}"), format!("MAP_{snake}"));
        let dir = format!("data/layouts/{}", n.name);
        let mut layout = tl.clone();
        layout["id"] = json!(layout_id);
        layout["name"] = json!(format!("{}_Layout", n.name));
        if !n.copy {
            layout["width"] = json!(n.width);
            layout["height"] = json!(n.height);
        }
        layout["border_filepath"] = json!(format!("{dir}/border.bin"));
        layout["blockdata_filepath"] = json!(format!("{dir}/map.bin"));
        let blocks: Vec<u8> =
            if n.copy { old } else { (0..n.width * n.height).flat_map(|_| fill.to_le_bytes()).collect() };
        f.write(&format!("{dir}/map.bin"), &blocks)?;
        f.write(&format!("{dir}/border.bin"), &border)?;
        let list = layouts["layouts"].as_array_mut().ok_or_else(|| ForgeError::new("json", LAYOUTS))?;
        // What a creation that stopped midway left in the list, or a map that was taken away, is replaced, not repeated.
        match list.iter_mut().find(|l| l["id"] == layout_id.as_str()) {
            Some(left) => *left = layout.clone(),
            None => list.push(layout.clone()),
        }
        f.write_json(LAYOUTS, &layouts)?;
        // Another map may have had this name before: what it can go back to is not of this one.
        crate::owntiles::forget_layout(host, root, &layout)?;

        let mut m = template;
        m["id"] = json!(id);
        m["name"] = json!(n.name);
        m["layout"] = json!(layout_id);
        bare(&mut m);
        let title = n.title.iter().flat_map(|t| t.split_whitespace()).collect::<Vec<_>>().join(" ");
        if !title.is_empty() && title != n.name {
            m[TITLE] = json!(title);
        }
        f.write_json(&Files::map_rel(&n.name), &m)?;
        f.write(&scripts_rel(&n.name), stub(&n.name).as_bytes())?;

        if back {
            mark_removed(&mut groups, &n.name, false);
        } else {
            groups[key.as_str()]
                .as_array_mut()
                .ok_or_else(|| ForgeError::new("map_group_unknown", key.clone()))?
                .push(json!(n.name));
        }
        f.write_json(GROUPS, &groups)?;

        register_scripts(&f, Some(&n.name))?;
        if n.own {
            crate::owntiles::adopt_new(host, root, &n.name, n.own_group.as_deref())?;
        }
        Ok(id)
    })
}

fn exists_in(group: &Value, name: &str) -> bool {
    group.as_array().is_some_and(|a| a.iter().any(|x| x == name))
}

/// Writes a map down among the ones taken away ([`crate::map::REMOVED`]), or no longer.
fn mark_removed(groups: &mut Value, name: &str, gone: bool) {
    let mut list: Vec<String> = crate::map::removed(groups).into_iter().map(str::to_string).collect();
    list.retain(|n| n != name);
    if gone {
        list.push(name.to_string());
    }
    if let Some(o) = groups.as_object_mut() {
        match list.is_empty() {
            true => _ = o.shift_remove(crate::map::REMOVED),
            false => _ = o.insert(crate::map::REMOVED.into(), json!(list)),
        }
    }
}

// ------------------------------------------------------------ map scripts

/// Lists the `scripts.inc` of the maps made with Forge. `data/event_scripts.s`
/// includes it at its very end, where the scene scripts go too: the engine
/// keeps its own map includes inside blocks that are not always assembled, so
/// a line added among them can leave the map without its `_MapScripts`.
const MAP_SCRIPTS: &str = "data/forge/mapas.inc";
const MAP_SCRIPTS_INCLUDE: &str = "\t.include \"data/forge/mapas.inc\"";
/// First line of the `scripts.inc` of a map made with Forge.
const MARK: &str = "@ Mapa creado con SeCaVa Forge";

fn scripts_rel(name: &str) -> String {
    format!("data/maps/{name}/scripts.inc")
}

/// What Forge 0.1 wrote, without the mark.
fn old_stub(name: &str) -> String {
    format!("{name}_MapScripts::\n\t.byte 0\n")
}

fn stub(name: &str) -> String {
    format!("{MARK}\n{}", old_stub(name))
}

/// `.include "data/maps/<Name>/scripts.inc"` → `<Name>`.
fn included_map(line: &str) -> Option<&str> {
    line.trim().strip_prefix(".include \"data/maps/")?.strip_suffix("/scripts.inc\"")
}

/// Names of the maps made with Forge: the ones in its list of map scripts.
pub(crate) fn made_with_forge(host: &Host, root: &str) -> HashSet<String> {
    let f = Files { host, root };
    if !fs::exists(f.path(MAP_SCRIPTS)) {
        return Default::default();
    }
    let text = f.read(MAP_SCRIPTS).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
    text.lines().filter_map(included_map).map(str::to_string).collect()
}

/// Puts the scripts of every map made with Forge in the build. Called before compiling.
pub fn sync_scripts(host: &Host, root: &str) -> Result<()> {
    fs::together(host, root, || {
        let f = Files { host, root };
        ways_out(&f)?;
        register_scripts(&f, None)
    })
}

/// Whether the map was made with Forge, going by its `scripts.inc`.
fn made_here(f: &Files, name: &str) -> bool {
    f.read(&scripts_rel(name)).ok().is_some_and(|b| {
        let t = String::from_utf8_lossy(&b).replace('\r', "");
        // FireRed's maps with no scripts look like the ones the first Forge made, but for how they are called.
        t.starts_with(MARK) || (t == old_stub(name) && !name.ends_with("_Frlg"))
    })
}

fn register_scripts(f: &Files, new: Option<&str>) -> Result<()> {
    let text = String::from_utf8_lossy(&f.read(EVENT_SCRIPTS)?).into_owned();
    let lines: Vec<&str> = text.lines().collect();
    let is_ours = |name: &str| made_here(f, name);
    let mut ours: Vec<String> = if fs::exists(f.path(MAP_SCRIPTS)) {
        String::from_utf8_lossy(&f.read(MAP_SCRIPTS)?).lines().filter_map(included_map).map(str::to_string).collect()
    } else {
        // Forge 0.1 added its maps right after the engine's last one: they
        // are the last map includes of the file, as far back as they are ours.
        let mut found: Vec<String> =
            lines.iter().rev().filter_map(|l| included_map(l)).take_while(|n| is_ours(n)).map(str::to_string).collect();
        found.reverse();
        found
    };
    match new {
        Some(name) => ours.push(name.to_string()),
        // Before compiling: a map of ours that the groups list and nothing includes would leave the game
        // without its scripts, and it would not link. An older Forge could be cut short between the two. The
        // few maps of the games that are not included either have no scripts of their own.
        None => {
            let groups = f.json(GROUPS)?;
            let included: HashSet<&str> = lines.iter().filter_map(|l| included_map(l)).collect();
            let listed = crate::map::in_order(&groups);
            for (_, name) in listed {
                let known = included.contains(name) || ours.iter().any(|o| o == name);
                if !known && fs::exists(f.path(&scripts_rel(name))) && is_ours(name) {
                    ours.push(name.to_string());
                }
            }
        }
    }
    let mut seen = HashSet::new();
    ours.retain(|n| seen.insert(n.clone()) && fs::exists(f.path(&scripts_rel(n))));

    let mut list =
        String::from("@ Scripts de los mapas creados con SeCaVa Forge. Lo escribe Forge: no lo edites a mano.\n");
    for n in &ours {
        list.push_str(&format!("\t.include \"{}\"\n", scripts_rel(n)));
    }
    f.write(MAP_SCRIPTS, list.as_bytes())?;

    let mut out: Vec<&str> =
        lines.into_iter().filter(|l| !included_map(l).is_some_and(|n| ours.iter().any(|o| o == n))).collect();
    if !out.iter().any(|l| l.trim() == MAP_SCRIPTS_INCLUDE.trim()) {
        out.push(MAP_SCRIPTS_INCLUDE);
    }
    f.write(EVENT_SCRIPTS, (out.join("\n") + "\n").as_bytes())
}

// ------------------------------------------------------------ painting

/// Metatile value as stored in `map.bin`: id in bits 0-9, collision 10-11, elevation 12-15.
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct Cell {
    pub x: usize,
    pub y: usize,
    pub block: u16,
}

/// The files of the drawings that have been changed (the `map.bin` that is painted or made bigger) and what each was
/// before, to know which are not as the game came.
const FIRST_DRAWINGS: &str = "forge/mapas_pintados.json";

/// What [`FIRST_DRAWINGS`] says. Earlier versions of Forge did not write it: in a project they had painted, its git is
/// asked once and what it says is written there.
fn first_drawings(f: &Files) -> Result<BTreeMap<String, String>> {
    if fs::exists(f.path(FIRST_DRAWINGS)) {
        return Ok(f.json(FIRST_DRAWINGS).ok().and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default());
    }
    let first = changed_in_git(f).unwrap_or_default();
    if !first.is_empty() {
        f.write_json(FIRST_DRAWINGS, &json!(first))?;
    }
    Ok(first)
}

/// The files of the drawings that are not as in the engine the project was made from, and what each was there. `None`
/// if there is no git that says it.
fn changed_in_git(f: &Files) -> Option<BTreeMap<String, String>> {
    // In one go, whatever they are: from Windows each question is a trip.
    const ASK: &str = "GIT_OPTIONAL_LOCKS=0 git diff --relative --name-only --no-renames --diff-filter=M HEAD -- data/layouts | sed 's|.*|HEAD:./& &|' | git cat-file --batch='%(objectsize) %(rest)'";
    let out = f.host.reader("sh", &["-c", ASK], Some(f.root)).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let mut first = BTreeMap::new();
    let mut rest = out.stdout.as_slice();
    while let Some(end) = rest.iter().position(|b| *b == b'\n') {
        let head = String::from_utf8_lossy(&rest[..end]).into_owned();
        rest = &rest[end + 1..];
        // «<name> missing»: a name that git does not write as it is.
        let Some((Ok(size), rel)) = head.split_once(' ').map(|(size, rel)| (size.parse::<usize>(), rel)) else {
            continue;
        };
        first.insert(rel.to_string(), fs::print(rest.get(..size)?));
        rest = rest.get(size + 1..)?;
    }
    Some(first)
}

/// `data` is what there is in the drawing `rel` of a map that is about to change.
fn note_drawing(f: &Files, rel: &str, data: &[u8]) -> Result<()> {
    let mut first = first_drawings(f)?;
    if !first.contains_key(rel) {
        first.insert(rel.to_string(), fs::print(data));
        f.write_json(FIRST_DRAWINGS, &json!(first))?;
    }
    Ok(())
}

/// Whether there is a map in the game that is not as it came: made here, painted, or with the person's images.
pub(crate) fn not_as_they_came(host: &Host, root: &str) -> Result<bool> {
    let f = Files { host, root };
    let painted = |(rel, was): (&String, &String)| f.read(rel).is_ok_and(|now| fs::print(&now) != *was);
    Ok(!made_with_forge(host, root).is_empty()
        || f.json(LAYOUTS)?["layouts"].as_array().into_iter().flatten().any(own_images)
        || first_drawings(&f)?.iter().any(painted))
}

/// Left in the project when a game is made that guards its saved games ([`guards_saves`]). No copy of the project has it:
/// going back to one leaves the saved games where they are.
pub(crate) const GUARDED: &str = "forge/partidas_vigiladas.txt";
const GUARDED_SAYS: &str = "Este juego se ha hecho alguna vez con mapas cambiados. Mientras haya una partida guardada (.sav) al lado del juego, Forge lo hace de forma que al seguirla se vea el mapa como es ahora. Lo escribe SeCaVa Forge: no lo edites a mano.\n";

/// Whether going on with a saved game has to show the maps as they are now, and then how many of the drawings are the
/// ones the game came with. It has to while some map is not as it came and, once a game has been made that way, as long
/// as there is a saved game beside it: it may have been saved on a map that has been put back since.
pub(crate) fn guards_saves(host: &Host, root: &str) -> Result<Option<usize>> {
    let f = Files { host, root };
    if not_as_they_came(host, root)? {
        f.write(GUARDED, GUARDED_SAYS.as_bytes())?;
    } else if !fs::exists(f.path(GUARDED)) || !fs::names(f.path(""))?.iter().any(|n| n.ends_with(".sav")) {
        return Ok(None);
    }
    Ok(Some(came_with(&f.json(LAYOUTS)?)))
}

/// How many drawings the game came with. The ones added since are the last of the list, where the game gives them the
/// next numbers, and have their files in a folder with their name: the last of the engine's own does not.
fn came_with(layouts: &Value) -> usize {
    let added = |l: &&Value| {
        let name = l["name"].as_str().and_then(|n| n.strip_suffix("_Layout")).unwrap_or_default();
        LAYOUT_FILES
            .iter()
            .zip(["map.bin", "border.bin"])
            .all(|(key, file)| l[*key] == format!("data/layouts/{name}/{file}"))
    };
    let all = layouts["layouts"].as_array().map(Vec::as_slice).unwrap_or_default();
    all.len() - all.iter().rev().take_while(added).count()
}

pub fn paint(host: &Host, root: &str, map: &str, cells: &[Cell]) -> Result<()> {
    fs::together(host, root, || {
        let f = Files { host, root };
        let m = f.json(&Files::map_rel(map))?;
        let layouts = f.json(LAYOUTS)?;
        let l = layout_of(&layouts, m["layout"].as_str().unwrap_or_default())
            .ok_or_else(|| ForgeError::new("map_layout_unknown", map.to_string()))?;
        let (w, h) = (l["width"].as_u64().unwrap_or(0) as usize, l["height"].as_u64().unwrap_or(0) as usize);
        let rel = l["blockdata_filepath"].as_str().unwrap_or_default();
        let mut data = f.read(rel)?;
        if data.len() < w * h * 2 {
            return Err(ForgeError::new("map_blocks_short", rel.to_string()));
        }
        note_drawing(&f, rel, &data)?;
        for c in cells {
            if c.x >= w || c.y >= h {
                return Err(ForgeError::new("map_cell_outside", format!("{map} {},{}", c.x, c.y)));
            }
            let o = (c.y * w + c.x) * 2;
            data[o..o + 2].copy_from_slice(&c.block.to_le_bytes());
        }
        f.write(rel, &data)
    })
}

/// Gives `map` a drawing of its own if other maps are drawn from the same
/// layout (the games reuse one for every Pokémon Center, for example), so
/// that painting it leaves the others alone. Returns the layout it ends with.
pub fn own_layout(host: &Host, root: &str, map: &str) -> Result<String> {
    fs::together(host, root, || {
        let f = Files { host, root };
        own_layout_in(&f, &all_maps(&f)?, map)
    })
}

/// [`own_layout`] with the project's maps already read.
fn own_layout_in(f: &Files, maps: &[(String, Value)], map: &str) -> Result<String> {
    let mut m = f.json(&Files::map_rel(map))?;
    let old_id = m["layout"].as_str().unwrap_or_default().to_string();
    let mut layouts = f.json(LAYOUTS)?;
    let old =
        layout_of(&layouts, &old_id).cloned().ok_or_else(|| ForgeError::new("map_layout_unknown", map.to_string()))?;
    if !maps.iter().any(|(n, other)| n != map && other["layout"] == old_id.as_str()) {
        return Ok(old_id);
    }
    // A name nothing else has: the map's own, or with a number after it.
    let taken = |name: &str, id: &str| {
        let label = format!("{name}_Layout");
        let used = |l: &Value| l["id"] == id || l["name"] == label.as_str();
        layouts["layouts"].as_array().is_some_and(|a| a.iter().any(used))
            || fs::exists(f.path(&format!("data/layouts/{name}")))
    };
    let (name, id) = (1..)
        .map(|i| if i == 1 { map.to_string() } else { format!("{map}{i}") })
        .map(|name| (format!("LAYOUT_{}", upper_snake(&name)), name))
        .find(|(id, name)| !taken(name, id))
        .map(|(id, name)| (name, id))
        .ok_or_else(|| ForgeError::new("internal", "layout name"))?;

    let dir = format!("data/layouts/{name}");
    let mut layout = old.clone();
    layout["id"] = json!(id);
    layout["name"] = json!(format!("{name}_Layout"));
    for (key, file) in [("blockdata_filepath", "map.bin"), ("border_filepath", "border.bin")] {
        let bytes = f.read(old[key].as_str().unwrap_or_default())?;
        f.write(&format!("{dir}/{file}"), &bytes)?;
        layout[key] = json!(format!("{dir}/{file}"));
    }
    crate::owntiles::before_copied(f.host, f.root, &old, &layout)?;
    layouts["layouts"].as_array_mut().ok_or_else(|| ForgeError::new("json", LAYOUTS))?.push(layout);
    f.write_json(LAYOUTS, &layouts)?;
    m["layout"] = json!(id);
    f.write_json(&Files::map_rel(map), &m)?;
    Ok(id)
}

/// The files a layout is drawn in.
const LAYOUT_FILES: [&str; 2] = ["blockdata_filepath", "border_filepath"];

/// The layout `map` is drawn from.
pub(crate) fn layout_id(host: &Host, root: &str, map: &str) -> Result<String> {
    let m = Files { host, root }.json(&Files::map_rel(map))?;
    Ok(m["layout"].as_str().unwrap_or_default().to_string())
}

/// Undoes [`own_layout`]: `map` is drawn again from `from`, the layout it shared with others, if its own is still a
/// copy of that one and nothing else uses it. Its own goes away. Says whether it did.
pub(crate) fn share_layout(host: &Host, root: &str, map: &str, from: &str) -> Result<bool> {
    fs::together(host, root, || {
        let f = Files { host, root };
        let mut layouts = f.json(LAYOUTS)?;
        let id = layout_id(host, root, map)?;
        let (Some(own), Some(theirs)) = (layout_of(&layouts, &id).cloned(), layout_of(&layouts, from).cloned()) else {
            return Ok(false);
        };
        let same = id != from && same_drawing(&f, &own, &theirs)?;
        if !same || all_maps(&f)?.iter().any(|(name, m)| name != map && m["layout"] == id.as_str()) {
            return Ok(false);
        }
        if let Some(list) = layouts["layouts"].as_array_mut() {
            list.retain(|l| l["id"] != id.as_str());
        }
        let mut m = f.json(&Files::map_rel(map))?;
        m["layout"] = json!(from);
        f.write_json(&Files::map_rel(map), &m)?;
        f.write_json(LAYOUTS, &layouts)?;
        for key in LAYOUT_FILES {
            let rel = own[key].as_str().unwrap_or_default();
            fs::retire(f.path(rel), f.read(rel)?)?;
        }
        Ok(true)
    })
}

/// Whether two layouts are the same drawing, tile by tile, whatever they are called.
fn same_drawing(f: &Files, a: &Value, b: &Value) -> Result<bool> {
    let rest = |l: &Value| {
        let mut l = l.clone();
        for key in LAYOUT_FILES.iter().chain(&["id", "name"]) {
            l[key] = Value::Null;
        }
        l
    };
    if rest(a) != rest(b) {
        return Ok(false);
    }
    for key in LAYOUT_FILES {
        let file = |l: &Value| f.read(l[key].as_str().unwrap_or_default());
        if file(a)? != file(b)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// The layout [`own_layout`] made the one of `map` from, if it is still a copy of it: for the maps where nobody noted
/// it down. Two of the game's that are alike by chance are not taken for one: its own copies have the name of their
/// map, and what they come from is what several maps of the game have. A map made with Forge has always had its own.
pub(crate) fn copied_from(host: &Host, root: &str, map: &str) -> Result<Option<String>> {
    let f = Files { host, root };
    let (layouts, id) = (f.json(LAYOUTS)?, layout_id(host, root, map)?);
    let Some(own) = layout_of(&layouts, &id) else { return Ok(None) };
    let name = own["name"].as_str().and_then(|n| n.strip_suffix("_Layout")).unwrap_or_default();
    let number = name.strip_prefix(map).unwrap_or("-");
    let file = format!("data/layouts/{name}/map.bin");
    if made_with_forge(host, root).contains(map)
        || !number.bytes().all(|b| b.is_ascii_digit())
        || id != format!("LAYOUT_{}", upper_snake(name))
        || own["blockdata_filepath"] != file.as_str()
    {
        return Ok(None);
    }
    let mut alike = Vec::new();
    for other in layouts["layouts"].as_array().into_iter().flatten().filter(|l| l["id"] != id.as_str()) {
        // One whose files are not there is not told to be alike.
        if same_drawing(&f, own, other).unwrap_or(false) {
            alike.push(other["id"].as_str().unwrap_or_default().to_string());
        }
    }
    if alike.is_empty() {
        return Ok(None);
    }
    let maps = all_maps(&f)?;
    let shared = |id: &String| maps.iter().filter(|(_, m)| m["layout"] == id.as_str()).count() > 1;
    Ok(alike.into_iter().find(shared))
}

// ------------------------------------------------------------ doors

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Warp {
    pub x: i64,
    pub y: i64,
    pub elevation: i64,
    /// `MAP_*` id of the destination.
    pub dest_map: String,
    pub dest_warp_id: i64,
}

fn num(v: &Value) -> i64 {
    v.as_i64().or_else(|| v.as_str().and_then(|s| s.parse().ok())).unwrap_or(0)
}

fn warp_of(w: &Value) -> Warp {
    Warp {
        x: num(&w["x"]),
        y: num(&w["y"]),
        elevation: num(&w["elevation"]),
        dest_map: w["dest_map"].as_str().unwrap_or_default().to_string(),
        dest_warp_id: num(&w["dest_warp_id"]),
    }
}

pub fn warps(host: &Host, root: &str, map: &str) -> Result<Vec<Warp>> {
    let f = Files { host, root };
    let m = f.json(&Files::map_rel(map))?;
    Ok(m["warp_events"].as_array().into_iter().flatten().map(warp_of).collect())
}

/// Saves the doors of a map. A door that is as [`warps`] read it stays as the game wrote it: some lead to an
/// exit with a name instead of a number (`WARP_ID_DYNAMIC`, for the place decided while playing), which a
/// [`Warp`] does not keep.
pub fn set_warps(host: &Host, root: &str, map: &str, list: &[Warp]) -> Result<()> {
    fs::together(host, root, || {
        let f = Files { host, root };
        let mut m = f.json(&Files::map_rel(map))?;
        let old = m["warp_events"].as_array().cloned().unwrap_or_default();
        let door = |(i, w): (usize, &Warp)| match old.get(i) {
            Some(was) if warp_of(was) == *w => was.clone(),
            _ => json!({
                "x": w.x, "y": w.y, "elevation": w.elevation,
                "dest_map": w.dest_map, "dest_warp_id": w.dest_warp_id.to_string(),
            }),
        };
        m["warp_events"] = Value::Array(list.iter().enumerate().map(door).collect());
        f.write_json(&Files::map_rel(map), &m)
    })
}

/// One end of a door pair.
#[derive(Debug, Clone, Deserialize)]
pub struct DoorEnd {
    pub map: String,
    pub x: i64,
    pub y: i64,
    pub elevation: i64,
}

/// Adds two warps that lead to each other (door and the matching exit).
pub fn link_doors(host: &Host, root: &str, a: &DoorEnd, b: &DoorEnd) -> Result<()> {
    fs::together(host, root, || {
        let f = Files { host, root };
        let game = crate::project::game_of(host, root);
        let (ida, idb) = (id_of(&in_game(&f, game, &a.map)?), id_of(&in_game(&f, game, &b.map)?));
        let mut wa = warps(host, root, &a.map)?;
        let mut wb = if a.map == b.map { wa.clone() } else { warps(host, root, &b.map)? };
        let (ia, ib) = (wa.len() as i64, wb.len() as i64 + i64::from(a.map == b.map));
        let end = |e: &DoorEnd, to: &str, id: i64| Warp {
            x: e.x,
            y: e.y,
            elevation: e.elevation,
            dest_map: to.to_string(),
            dest_warp_id: id,
        };
        if a.map == b.map {
            wa.push(end(a, &idb, ib));
            wa.push(end(b, &ida, ia));
            return set_warps(host, root, &a.map, &wa);
        }
        wa.push(end(a, &idb, ib));
        wb.push(end(b, &ida, ia));
        set_warps(host, root, &a.map, &wa)?;
        set_warps(host, root, &b.map, &wb)
    })
}

/// Every map the groups list, in the game's order: each one that can be read with its `map.json`, and the
/// names of the ones that cannot.
fn listed_maps(f: &Files) -> Result<(Vec<(String, Value)>, Vec<String>)> {
    let groups = f.json(GROUPS)?;
    let names = crate::map::in_order(&groups);
    let _kept = crate::map::warm_maps(f.host, f.root, names.iter().map(|&(_, n)| n));
    let (mut maps, mut broken) = (Vec::new(), Vec::new());
    for (_, n) in names {
        match f.json(&Files::map_rel(n)) {
            Ok(m) => maps.push((n.to_string(), m)),
            Err(_) => broken.push(n.to_string()),
        }
    }
    Ok((maps, broken))
}

/// Every map of the project with its `map.json`, in the game's order: the maps of the two games the engine carries.
fn all_maps(f: &Files) -> Result<Vec<(String, Value)>> {
    Ok(listed_maps(f)?.0)
}

/// The same, for the other modules.
pub(crate) fn every_map(host: &Host, root: &str) -> Result<Vec<(String, Value)>> {
    all_maps(&Files { host, root })
}

/// One door of the project.
#[derive(Debug, Clone, Serialize, PartialEq, Eq, PartialOrd, Ord)]
pub struct DoorRef {
    pub map: String,
    pub index: usize,
    pub x: i64,
    pub y: i64,
}

/// The door and every door that leads to it, directly or through another one
/// of the group: the pair made by [`link_doors`], or a house door with the
/// tiles of its exit mat.
fn group_of(maps: &[(String, Value)], map: &str, index: usize) -> Result<Vec<DoorRef>> {
    let names: HashMap<&str, &str> = maps.iter().filter_map(|(n, m)| Some((m["id"].as_str()?, n.as_str()))).collect();
    let list = |m: &Value| m["warp_events"].as_array().cloned().unwrap_or_default();
    let door =
        |n: &str, i: usize, e: &Value| DoorRef { map: n.to_string(), index: i, x: num(&e["x"]), y: num(&e["y"]) };
    let first = maps
        .iter()
        .find(|(n, _)| n == map)
        .and_then(|(n, m)| list(m).get(index).map(|e| door(n, index, e)))
        .ok_or_else(|| ForgeError::new("map_door_unknown", format!("{map} #{index}")))?;
    let mut group = vec![first];
    loop {
        let before = group.len();
        for (n, m) in maps {
            for (i, e) in list(m).iter().enumerate() {
                let dest = e["dest_map"].as_str().and_then(|id| names.get(id).copied());
                let target = num(&e["dest_warp_id"]);
                let leads_in = group.iter().any(|d| Some(d.map.as_str()) == dest && d.index as i64 == target);
                if leads_in && !group.iter().any(|d| d.map == *n && d.index == i) {
                    group.push(door(n, i, e));
                }
            }
        }
        if group.len() == before {
            break;
        }
    }
    group.sort();
    Ok(group)
}

/// The doors that [`remove_door`] would take away.
pub fn door_group(host: &Host, root: &str, map: &str, index: usize) -> Result<Vec<DoorRef>> {
    group_of(&all_maps(&Files { host, root })?, map, index)
}

/// Removes a door together with the doors that lead to it, and renumbers the
/// exits of every other door so they keep leading to the same place.
pub fn remove_door(host: &Host, root: &str, map: &str, index: usize) -> Result<Vec<DoorRef>> {
    fs::together(host, root, || {
        let f = Files { host, root };
        let before = all_maps(&f)?;
        let gone = group_of(&before, map, index)?;
        let mut maps = before.clone();
        remove_doors_in(&mut maps, &gone);
        write_changed(&f, &before, &maps)?;
        Ok(gone)
    })
}

/// Takes the doors `gone` out of the maps and renumbers the exits of the rest.
fn remove_doors_in(maps: &mut [(String, Value)], gone: &[DoorRef]) {
    let names: HashMap<String, String> =
        maps.iter().filter_map(|(n, m)| Some((m["id"].as_str()?.to_string(), n.clone()))).collect();
    let is_gone = |n: &str, i: usize| gone.iter().any(|d| d.map == n && d.index == i);
    for (n, m) in maps.iter_mut() {
        let Some(old) = m["warp_events"].as_array() else { continue };
        let mut kept = Vec::new();
        for (_, e) in old.iter().enumerate().filter(|(i, _)| !is_gone(n, *i)) {
            let mut e = e.clone();
            if let Some(dest) = e["dest_map"].as_str().and_then(|id| names.get(id)) {
                let target = num(&e["dest_warp_id"]);
                let before = gone.iter().filter(|d| d.map == *dest && (d.index as i64) < target).count() as i64;
                if before > 0 {
                    // keep the way the file wrote it: text in recent engines, a number in old ones
                    e["dest_warp_id"] = if e["dest_warp_id"].is_string() {
                        json!((target - before).to_string())
                    } else {
                        json!(target - before)
                    };
                }
            }
            kept.push(e);
        }
        if kept != *old {
            m["warp_events"] = Value::Array(kept);
        }
    }
}

/// Writes the `map.json` of the maps that are not as they were read.
fn write_changed(f: &Files, before: &[(String, Value)], after: &[(String, Value)]) -> Result<()> {
    for ((n, new), (_, old)) in after.iter().zip(before) {
        if new != old {
            f.write_json(&Files::map_rel(n), new)?;
        }
    }
    Ok(())
}

// ------------------------------------------------------------ taking a map away

/// Somebody or something of another map that takes the player to this one.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Lead {
    pub map: String,
    /// What the author calls the person or the scene. Empty for a thing.
    pub name: String,
}

/// What taking a map away does.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct RemovePlan {
    /// Why it cannot go yet, if so: `start` (a new game starts there), `leads` (scenes of other maps take the player
    /// there: a scene written with Forge is not changed as a side effect) or `fights` (they ask for somebody of there
    /// to fight, or whether they have been beaten).
    pub blocked: Option<&'static str>,
    /// Those scenes.
    pub leads: Vec<Lead>,
    /// The other maps that lose a door, once for each, and the ones it was joined to.
    pub doors: Vec<String>,
    pub neighbours: Vec<String>,
    /// The chapter of the story it was in.
    pub chapter: Option<String>,
}

/// Every door that goes with a map: its own, and the ones of the rest that lead to one of them.
fn doors_with(maps: &[(String, Value)], map: &str, id: &str) -> Result<Vec<DoorRef>> {
    let mut gone: Vec<DoorRef> = Vec::new();
    for (n, m) in maps {
        for (i, e) in m["warp_events"].as_array().into_iter().flatten().enumerate() {
            if (n == map || e["dest_map"] == id) && !gone.iter().any(|d| d.map == *n && d.index == i) {
                gone.extend(group_of(maps, n, i)?);
            }
        }
    }
    gone.sort();
    gone.dedup();
    Ok(gone)
}

fn remove_plan_of(f: &Files, maps: &[(String, Value)], map: &str) -> Result<RemovePlan> {
    let m = maps.iter().find(|(n, _)| n == map).map(|(_, m)| m);
    let m = m.ok_or_else(|| ForgeError::new("map_file_missing", Files::map_rel(map)))?;
    if !made_here(f, map) {
        return Err(ForgeError::new("map_not_own", map.to_string()));
    }
    let id = id_of(m);
    let people = crate::scene::people(f.host, f.root)?;
    let here = people.get(map).map(|s| std::collections::BTreeMap::from([(map.to_string(), s.clone())]));
    let trainers: Vec<String> = here.iter().flat_map(crate::trainers::own).map(|o| o.constant).collect();
    let (mut leads, mut fights) = (Vec::new(), Vec::new());
    for (name, s) in people.iter().filter(|(name, _)| *name != map) {
        // Of whoever does something of the short list, the blocks are not played.
        let people = s.npcs.iter().filter(|n| n.does.is_none()).map(|n| (called(&n.name, &n.id), &n.scene));
        let autos = s.autos.iter().filter(|a| a.does.is_none()).map(|a| (called(&a.name, &a.id), &a.scene));
        let things = s.things.iter().filter(|t| t.does.is_none()).map(|t| (String::new(), &t.scene));
        for (who, steps) in people.chain(autos).chain(things) {
            let (mut comes, mut fought) = (false, false);
            let theirs = |t: &String| trainers.contains(t);
            crate::scene::each_step(steps, &mut |step| match step {
                crate::scene::Step::Warp { map: to, .. } => comes |= to == map,
                crate::scene::Step::TrainerBattle { trainer, .. }
                | crate::scene::Step::If { cond: crate::scene::Cond::Defeated { trainer }, .. } => {
                    fought |= theirs(trainer)
                }
                _ => {}
            });
            let lead = Lead { map: name.clone(), name: who };
            if comes {
                leads.push(lead.clone());
            }
            if fought {
                fights.push(lead);
            }
        }
    }
    let mut doors: Vec<String> = doors_with(maps, map, &id)?.into_iter().map(|d| d.map).filter(|n| n != map).collect();
    doors.dedup();
    let joined = |m: &Value| m["connections"].as_array().into_iter().flatten().any(|c| c["map"] == id.as_str());
    let neighbours = maps.iter().filter(|(n, m)| n != map && joined(m)).map(|(n, _)| n.clone()).collect();
    let chapters = crate::story::load(f.host, f.root)?.chapters;
    let blocked = if crate::newgame::start_on(f.host, f.root, map)?.is_some() {
        Some("start")
    } else if leads.is_empty() && !fights.is_empty() {
        leads = fights;
        Some("fights")
    } else {
        (!leads.is_empty()).then_some("leads")
    };
    Ok(RemovePlan {
        blocked,
        leads,
        doors,
        neighbours,
        chapter: chapters.into_iter().find(|c| c.places.iter().any(|p| p == map)).map(|c| c.name),
    })
}

/// What [`remove`] would do, without touching anything.
pub fn remove_plan(host: &Host, root: &str, map: &str) -> Result<RemovePlan> {
    let f = Files { host, root };
    remove_plan_of(&f, &all_maps(&f)?, map)
}

/// Where whoever goes on with a saved game inside a map that has been taken away comes out: where a new game starts or,
/// if it does as the game came, the first of the places of the game to wake up at. `None` if nothing says one.
fn way_out(f: &Files, maps: &[(String, Value)], game: Game) -> Result<Option<(String, i64, i64)>> {
    let live = |id: &str| maps.iter().any(|(_, m)| m["id"] == id && game.has(m));
    if let Some(s) = crate::newgame::load(f.host, f.root)?.start {
        if let Some((_, m)) = maps.iter().find(|(n, _)| *n == s.map) {
            return Ok(Some((id_of(m), s.x, s.y)));
        }
    }
    let Ok(spots) = f.json(HEAL_LOCATIONS) else { return Ok(None) };
    let mut spots = spots["heal_locations"].as_array().cloned().unwrap_or_default().into_iter();
    let spot = spots.find(|s| s["map"].as_str().is_some_and(live) && s["x"].is_number() && s["y"].is_number());
    Ok(spot.map(|s| (s["map"].as_str().unwrap_or_default().to_string(), num(&s["x"]), num(&s["y"]))))
}

/// The `scripts.inc` of a map that has been taken away: nothing leads there, but a saved game may be inside.
fn way_out_script(name: &str, out: Option<&(String, i64, i64)>) -> String {
    let Some((id, x, y)) = out else { return stub(name) };
    // A counter is always as much as itself: the script starts whatever the saved game says.
    format!(
        "{MARK}\n@ Quitado: a quien siga una partida guardada aqui dentro se le lleva fuera.\n{name}_MapScripts::\n\tmap_script MAP_SCRIPT_ON_FRAME_TABLE, {name}_Quitado\n\t.byte 0\n\n{name}_Quitado:\n\tmap_script_2 VAR_TEMP_0, VAR_TEMP_0, {name}_Fuera\n\t.2byte 0\n\n{name}_Fuera:\n\tlockall\n\twarp {id}, {x}, {y}\n\twaitstate\n\treleaseall\n\tend\n"
    )
}

/// The same for all of them, before compiling: where the game starts may be another place by now.
fn ways_out(f: &Files) -> Result<()> {
    let groups = f.json(GROUPS)?;
    let gone = crate::map::removed(&groups);
    if gone.is_empty() {
        return Ok(());
    }
    let out = way_out(f, &all_maps(f)?, crate::project::game_of(f.host, f.root))?;
    for name in gone.into_iter().filter(|name| made_here(f, name)) {
        f.write(&scripts_rel(name), way_out_script(name, out.as_ref()).as_bytes())?;
    }
    Ok(())
}

/// Takes away a map made with Forge, with everything there is on it, the doors that lead to it and its place in the
/// story. In the game an empty tile of floor stays in its place, where nobody arrives: the maps and the drawings are
/// known by their number, also in the saved games, and the ones after it would change theirs. A new map with the same
/// name takes that place.
pub fn remove(host: &Host, root: &str, map: &str) -> Result<RemovePlan> {
    fs::together(host, root, || {
        let f = Files { host, root };
        let before = all_maps(&f)?;
        let plan = remove_plan_of(&f, &before, map)?;
        if let Some(why) = plan.blocked {
            return Err(ForgeError::new("map_remove_blocked", why));
        }
        let game = crate::project::game_of(host, root);
        let own = made_with_forge(host, root);
        // Another map drawn from the same drawing keeps it.
        let layout_id = own_layout_in(&f, &before, map)?;
        let mut layouts = f.json(LAYOUTS)?;

        // What is left is like a map of the game, for the graphics, the music and the place it has are always there. Not
        // like one the person gave theirs to: they may take them away.
        let mine = |m: &Value| crate::place::has_own(m);
        let of_game = before.iter().filter(|(n, m)| game.has(m) && !own.contains(n) && !mine(m));
        let (model, drawn) = of_game
            .filter_map(|(_, m)| Some((m, layout_of(&layouts, m["layout"].as_str()?)?)))
            .find(|(_, l)| !own_images(l))
            .map(|(m, l)| (m.clone(), l.clone()))
            .ok_or_else(|| ForgeError::new("map_layout_unknown", map.to_string()))?;
        let border = f.read(drawn["border_filepath"].as_str().unwrap_or_default())?;
        let list = layouts["layouts"].as_array_mut().ok_or_else(|| ForgeError::new("json", LAYOUTS))?;
        let layout = list
            .iter_mut()
            .find(|l| l["id"] == layout_id.as_str())
            .ok_or_else(|| ForgeError::new("map_layout_unknown", map.to_string()))?;
        let was = std::mem::replace(layout, drawn);
        for key in ["id", "name"].iter().chain(&LAYOUT_FILES) {
            layout[*key] = was[*key].clone();
        }
        layout["width"] = json!(1);
        layout["height"] = json!(1);
        f.write(was["blockdata_filepath"].as_str().unwrap_or_default(), &[0, 0])?;
        f.write(was["border_filepath"].as_str().unwrap_or_default(), &border)?;
        f.write_json(LAYOUTS, &layouts)?;
        crate::owntiles::forget_layout(host, root, &was)?;

        // The doors and the edges of the rest.
        let mut maps = before.clone();
        let old = before.iter().find(|(n, _)| n == map).map(|(_, m)| m.clone()).unwrap_or_default();
        let id = id_of(&old);
        remove_doors_in(&mut maps, &doors_with(&before, map, &id)?);
        for (_, m) in maps.iter_mut() {
            let Some(list) = m["connections"].as_array_mut() else { continue };
            let had = list.len();
            list.retain(|c| c["map"] != id.as_str());
            if list.is_empty() && had > 0 {
                m["connections"] = Value::Null;
            }
        }
        maps.retain(|(n, _)| n != map);
        let rest: Vec<(String, Value)> = before.into_iter().filter(|(n, _)| n != map).collect();
        write_changed(&f, &rest, &maps)?;

        // And the map itself.
        let mut m = model;
        for key in ["id", "name"] {
            m[key] = old[key].clone();
        }
        m["layout"] = json!(layout_id);
        bare(&mut m);
        f.write_json(&Files::map_rel(map), &m)?;
        f.write(&scripts_rel(map), way_out_script(map, way_out(&f, &maps, game)?.as_ref()).as_bytes())?;
        let mut groups = f.json(GROUPS)?;
        mark_removed(&mut groups, map, true);
        f.write_json(GROUPS, &groups)?;

        // What the rest of Forge keeps of it.
        crate::scene::forget_map(host, root, map)?;
        crate::story::forget_place(host, root, map)?;
        crate::wild::forget_map(host, root, map)?;
        crate::place::forget_map(host, root, map)?;
        Ok(plan)
    })
}

/// Leaves a map that comes from another without its neighbours and without anybody or anything on it.
fn bare(m: &mut Value) {
    m["connections"] = Value::Null;
    // The name sign would show the template's place name.
    if m.get("show_map_name").is_some() {
        m["show_map_name"] = json!(false);
    }
    for (key, _) in EVENT_LISTS {
        m[key] = json!([]);
    }
    // Some maps of the games take their people, doors or scripts from another map, and one has its
    // neighbours left out of the game: this one has its own of everything.
    if let Some(o) = m.as_object_mut() {
        for k in ["shared_events_map", "shared_scripts_map", "connections_no_include", TITLE] {
            o.shift_remove(k);
        }
    }
}

// ------------------------------------------------------------ connections

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Connection {
    /// `up`, `down`, `left` or `right`.
    pub direction: String,
    /// `MAP_*` id of the neighbour.
    pub map: String,
    /// Tiles the neighbour is shifted along the shared edge.
    pub offset: i64,
}

fn opposite(d: &str) -> Option<&'static str> {
    Some(match d {
        "up" => "down",
        "down" => "up",
        "left" => "right",
        "right" => "left",
        _ => return None,
    })
}

/// Whether two maps joined that way share any of the edge: slid too far along it, `b` is past the end of `a`
/// and nobody can walk from one to the other.
fn touching(layouts: &Value, a: &Value, b: &Value, direction: &str, offset: i64) -> bool {
    let along = if matches!(direction, "up" | "down") { "width" } else { "height" };
    let size = |m: &Value| Some(num(&layout_of(layouts, m["layout"].as_str()?)?[along]));
    // A map whose size is not known is not told to be out of place.
    let (Some(a), Some(b)) = (size(a), size(b)) else { return true };
    -b < offset && offset < a
}

pub fn connections(host: &Host, root: &str, map: &str) -> Result<Vec<Connection>> {
    let f = Files { host, root };
    let m = f.json(&Files::map_rel(map))?;
    Ok(m["connections"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|c| opposite(c["direction"].as_str().unwrap_or_default()).is_some())
        .map(|c| Connection {
            direction: c["direction"].as_str().unwrap_or_default().to_string(),
            map: c["map"].as_str().unwrap_or_default().to_string(),
            offset: num(&c["offset"]),
        })
        .collect())
}

fn put_connection(f: &Files, map: &str, c: &Connection) -> Result<()> {
    let rel = Files::map_rel(map);
    let mut m = f.json(&rel)?;
    let mut list: Vec<Value> = m["connections"].as_array().cloned().unwrap_or_default();
    list.retain(|x| x["direction"] != c.direction.as_str());
    list.push(json!({ "map": c.map, "offset": c.offset, "direction": c.direction }));
    m["connections"] = Value::Array(list);
    f.write_json(&rel, &m)
}

/// Joins `map`'s `direction` edge to `other`, on both maps. `offset` moves
/// `other` along the shared edge, in tiles.
pub fn connect(host: &Host, root: &str, map: &str, direction: &str, other: &str, offset: i64) -> Result<()> {
    fs::together(host, root, || {
        let f = Files { host, root };
        let back =
            opposite(direction).ok_or_else(|| ForgeError::new("map_direction_invalid", direction.to_string()))?;
        let game = crate::project::game_of(host, root);
        let (a, b) = (in_game(&f, game, map)?, in_game(&f, game, other)?);
        let (ida, idb) = (id_of(&a), id_of(&b));
        if map == other {
            return Err(ForgeError::new("map_connect_self", map.to_string()));
        }
        // One town of the games is joined to its routes by other means: what its `map.json` says of its
        // edges is left out of the game (`connections_no_include`), and so would this be.
        for (name, m) in [(map, &a), (other, &b)] {
            if m["connections_no_include"] == true || m["connections_no_include"] == "TRUE" {
                return Err(ForgeError::new("map_connect_closed", name.to_string()));
            }
        }
        if !touching(&f.json(LAYOUTS)?, &a, &b, direction, offset) {
            return Err(ForgeError::new("map_connect_apart", format!("{map}, {other}: {offset}")));
        }
        // Replacing an edge frees the neighbours that were on it.
        disconnect(host, root, map, direction, None)?;
        disconnect(host, root, other, back, None)?;
        put_connection(&f, map, &Connection { direction: direction.into(), map: idb, offset })?;
        put_connection(&f, other, &Connection { direction: back.into(), map: ida, offset: -offset })
    })
}

/// Removes the connections on one edge, with their mirror on each neighbour.
/// Some maps of the games have several neighbours along one edge: `other`
/// (a `MAP_*` id) removes only the one with that map.
pub fn disconnect(host: &Host, root: &str, map: &str, direction: &str, other: Option<&str>) -> Result<()> {
    fs::together(host, root, || {
        let f = Files { host, root };
        let back =
            opposite(direction).ok_or_else(|| ForgeError::new("map_direction_invalid", direction.to_string()))?;
        let own = map_id(&f, map)?;
        let rel = Files::map_rel(map);
        let mut m = f.json(&rel)?;
        let Some(list) = m["connections"].as_array().cloned() else { return Ok(()) };
        let (gone, kept): (Vec<_>, Vec<_>) =
            list.into_iter().partition(|c| c["direction"] == direction && other.is_none_or(|o| c["map"] == o));
        m["connections"] = if kept.is_empty() { Value::Null } else { Value::Array(kept) };
        f.write_json(&rel, &m)?;
        for c in gone {
            let Some(n) = c["map"].as_str().and_then(|id| name_of_id(&f, id)) else { continue };
            let rel = Files::map_rel(&n);
            let mut nm = f.json(&rel)?;
            let Some(list) = nm["connections"].as_array().cloned() else { continue };
            let kept: Vec<Value> =
                list.into_iter().filter(|x| !(x["direction"] == back && x["map"] == own.as_str())).collect();
            nm["connections"] = if kept.is_empty() { Value::Null } else { Value::Array(kept) };
            f.write_json(&rel, &nm)?;
        }
        Ok(())
    })
}

// ------------------------------------------------------------ size

/// Rows and columns to add (positive) or cut (negative) on each side of a map.
#[derive(Debug, Clone, Copy, Default, Deserialize)]
pub struct Resize {
    #[serde(default)]
    pub up: i64,
    #[serde(default)]
    pub down: i64,
    #[serde(default)]
    pub left: i64,
    #[serde(default)]
    pub right: i64,
}

/// Something that stands on the part of a map that is cut off.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Cut {
    /// `person` (made with Forge), `scene` (one of Forge's that starts by itself on tiles which are all cut),
    /// `game_person`, `door`, `sign` or `trigger`; and of the person's things, `own_sign`, `own_item`, `own_pc` or
    /// `own_look` (a tile that starts a scene when it is looked at).
    pub kind: &'static str,
    /// Where it is before the change. For a scene, the first of its tiles.
    pub x: i64,
    pub y: i64,
    /// What the author calls the person, or the scene; what a sign of theirs says and the constant of an object
    /// of theirs. Empty for the rest.
    pub name: String,
}

/// What changing the size of a map does.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ResizePlan {
    pub width: i64,
    pub height: i64,
    /// Why it cannot be done, if so: `too_small`, `too_big`, `dive` (the map
    /// is the surface or the bottom of a place to dive: the player is on the
    /// same tile of both, so what is on it cannot change place), `people` or
    /// `start` (a new game starts on the part that is cut).
    pub blocked: Option<&'static str>,
    /// People on the part that is cut, and scenes that only start there. They have to be moved or taken away
    /// first: the game's own scripts count on its people, and a scene written with Forge is not thrown away as a
    /// side effect.
    pub people: Vec<Cut>,
    /// Doors, signs and triggers on the part that is cut: they are removed.
    pub removed: Vec<Cut>,
    /// The map came with the game and what stands on it changes place: the
    /// game's own scripts may still send the player to the old spots.
    pub moves_original: bool,
}

const HEAL_LOCATIONS: &str = "src/data/heal_locations.json";
const EVENT_LISTS: [(&str, &str); 4] =
    [("object_events", "game_person"), ("warp_events", "door"), ("bg_events", "sign"), ("coord_events", "trigger")];

/// A map before and after a [`Resize`].
struct Frame {
    w: i64,
    h: i64,
    new_w: i64,
    new_h: i64,
    dx: i64,
    dy: i64,
}

impl Frame {
    fn new(layouts: &Value, m: &Value, map: &str, r: &Resize) -> Result<Frame> {
        let l = layout_of(layouts, m["layout"].as_str().unwrap_or_default())
            .ok_or_else(|| ForgeError::new("map_layout_unknown", map.to_string()))?;
        let (w, h) = (num(&l["width"]), num(&l["height"]));
        Ok(Frame { w, h, new_w: w + r.left + r.right, new_h: h + r.up + r.down, dx: r.left, dy: r.up })
    }

    /// Whether a tile of the map stops being part of it. What already stood
    /// outside the map is left where it was.
    fn cuts(&self, x: i64, y: i64) -> bool {
        let inside = |x: i64, y: i64, w: i64, h: i64| x >= 0 && y >= 0 && x < w && y < h;
        inside(x, y, self.w, self.h) && !inside(x + self.dx, y + self.dy, self.new_w, self.new_h)
    }

    fn cuts_event(&self, e: &Value) -> bool {
        self.cuts(num(&e["x"]), num(&e["y"]))
    }

    /// Where a spot of the map is afterwards. What stands beyond an edge (in
    /// some games, the copy of a neighbour's person that is seen from here)
    /// keeps its distance to that edge.
    fn moved(&self, x: i64, y: i64) -> (i64, i64) {
        let along = |v: i64, old: i64, new: i64, by: i64| match v {
            v if v < 0 => v,
            v if v >= old => v + new - old,
            v => v + by,
        };
        (along(x, self.w, self.new_w, self.dx), along(y, self.h, self.new_h, self.dy))
    }
}

/// What the author calls someone, or a scene: the name they gave it, or the short one it is known by.
fn called(name: &Option<String>, id: &str) -> String {
    name.as_deref().map(str::trim).filter(|n| !n.is_empty()).unwrap_or(id).to_string()
}

/// A thing of the person's on the part that is cut, with what tells it from the others.
fn cut_thing(t: &crate::scene::Thing) -> Cut {
    use crate::scene::Holds;
    let (kind, name) = match &t.does {
        Some(Holds::Sign { text }) => ("own_sign", text.split_whitespace().collect::<Vec<_>>().join(" ")),
        Some(Holds::Item { item, .. }) => ("own_item", item.clone()),
        Some(Holds::Pc) => ("own_pc", String::new()),
        None => ("own_look", String::new()),
    };
    Cut { kind, x: t.x, y: t.y, name }
}

fn plan_of(f: &Files, map: &str, m: &Value, frame: &Frame) -> Result<ResizePlan> {
    let scenes = crate::scene::load_map(f.host, f.root, map)?;
    let mut people: Vec<Cut> = scenes
        .npcs
        .iter()
        .filter(|n| frame.cuts(n.x, n.y))
        .map(|n| Cut { kind: "person", x: n.x, y: n.y, name: called(&n.name, &n.id) })
        .collect();
    people.extend(scenes.things.iter().filter(|t| frame.cuts(t.x, t.y)).map(cut_thing));
    // A scene that starts on tiles which are all cut would never start again: like a person, it has to be given
    // another place first. One that keeps some of its tiles only loses the others.
    for auto in &scenes.autos {
        if let crate::scene::Trigger::Tiles { tiles } = &auto.when {
            if let Some(first) = tiles.first().filter(|_| tiles.iter().all(|t| frame.cuts(t.x, t.y))) {
                people.push(Cut { kind: "scene", x: first.x, y: first.y, name: called(&auto.name, &auto.id) });
            }
        }
    }
    let mut removed = Vec::new();
    for (key, kind) in EVENT_LISTS {
        for e in m[key].as_array().into_iter().flatten().filter(|e| frame.cuts_event(e)) {
            // Forge's own people and things are in the scenes file; the map only has a copy. Whoever of the game has
            // been taken away is on no tile, and comes back to one of what is left.
            if crate::scene::is_forge(e) || (key == "object_events" && crate::base::is_gone(e)) {
                continue;
            }
            let cut = Cut { kind, x: num(&e["x"]), y: num(&e["y"]), name: String::new() };
            if key == "object_events" {
                people.push(cut);
            } else {
                removed.push(cut);
            }
        }
    }
    let dives = m["connections"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|c| matches!(c["direction"].as_str(), Some("dive" | "emerge")));
    let blocked = if frame.new_w < 1 || frame.new_h < 1 {
        Some("too_small")
    } else if !fits(frame.new_w as usize, frame.new_h as usize) {
        Some("too_big")
    } else if dives && (frame.dx, frame.dy) != (0, 0) {
        Some("dive")
    } else if !people.is_empty() {
        Some("people")
    } else if crate::newgame::start_on(f.host, f.root, map)?.is_some_and(|(x, y)| frame.cuts(x, y)) {
        Some("start")
    } else {
        None
    };
    Ok(ResizePlan {
        width: frame.new_w,
        height: frame.new_h,
        blocked,
        people,
        removed,
        moves_original: (frame.dx, frame.dy) != (0, 0) && !made_here(f, map),
    })
}

/// What [`resize`] would do, without touching anything.
pub fn resize_plan(host: &Host, root: &str, map: &str, r: &Resize) -> Result<ResizePlan> {
    let f = Files { host, root };
    let m = f.json(&Files::map_rel(map))?;
    plan_of(&f, map, &m, &Frame::new(&f.json(LAYOUTS)?, &m, map, r)?)
}

/// Adds `by` to a number of a JSON object, written the way it was (some files keep numbers as text).
fn shift(e: &mut Value, key: &str, by: i64) {
    if by == 0 || e.get(key).is_none() {
        return;
    }
    let v = num(&e[key]) + by;
    e[key] = if e[key].is_string() { json!(v.to_string()) } else { json!(v) };
}

/// The neighbours of a map have a copy of some of its people, beyond their own edge, to show them from there. Whoever
/// of the map `at` is not on the tile `maps` says any more has moved in those too.
fn bring_copies(f: &Files, maps: &mut [(String, Value)], at: usize) -> Result<()> {
    let on = |m: &Value| -> HashMap<String, (i64, i64)> {
        let people = m["object_events"].as_array().into_iter().flatten();
        people.filter_map(|e| Some((e["local_id"].as_str()?.to_string(), (num(&e["x"]), num(&e["y"]))))).collect()
    };
    let (map, id) = (maps[at].0.clone(), maps[at].1["id"].clone());
    let (was, now) = (on(&maps[at].1), on(&f.json(&Files::map_rel(&map))?));
    for (name, m) in maps.iter_mut().filter(|(name, _)| *name != map) {
        let mut any = false;
        let copies = m["object_events"].as_array_mut().into_iter().flatten();
        for e in copies.filter(|e| e["type"] == "clone" && e["target_map"] == id) {
            let who = e["target_local_id"].as_str().unwrap_or_default();
            let (Some(was), Some(now)) = (was.get(who), now.get(who)) else { continue };
            any |= was != now;
            shift(e, "x", now.0 - was.0);
            shift(e, "y", now.1 - was.1);
        }
        if any {
            f.write_json(&Files::map_rel(name), m)?;
        }
    }
    Ok(())
}

/// Moves every spot of `map` in the list of places the player flies to or
/// wakes up at after losing (`{"map": …, "x": …, "y": …}`, and the same with
/// `respawn_` before each name), keeping it on the map.
fn move_spots(v: &mut Value, map_id: &str, frame: &Frame) {
    match v {
        Value::Array(list) => list.iter_mut().for_each(|x| move_spots(x, map_id, frame)),
        Value::Object(o) => {
            for (map, x, y) in [("map", "x", "y"), ("respawn_map", "respawn_x", "respawn_y")] {
                let here = o.get(map).and_then(Value::as_str) == Some(map_id);
                if here && o.get(x).is_some_and(Value::is_number) && o.get(y).is_some_and(Value::is_number) {
                    o[x] = json!((num(&o[x]) + frame.dx).clamp(0, frame.new_w - 1));
                    o[y] = json!((num(&o[y]) + frame.dy).clamp(0, frame.new_h - 1));
                }
            }
            o.values_mut().for_each(|x| move_spots(x, map_id, frame));
        }
        _ => {}
    }
}

/// Makes a map bigger or smaller on any of its sides. New ground is the map's
/// usual floor. People, doors and signs keep standing on the same tiles, and
/// the neighbours joined to the map stay level with it. Doors, signs and
/// triggers on a part that is cut are removed (a door, with the doors that
/// lead to it); people there stop the change (see [`ResizePlan::blocked`]).
/// A map that shares its drawing with others gets its own first.
pub fn resize(host: &Host, root: &str, map: &str, r: &Resize) -> Result<ResizePlan> {
    fs::together(host, root, || {
        let f = Files { host, root };
        let before = all_maps(&f)?;
        let at = before
            .iter()
            .position(|(n, _)| n == map)
            .ok_or_else(|| ForgeError::new("map_file_missing", Files::map_rel(map)))?;
        let frame = Frame::new(&f.json(LAYOUTS)?, &before[at].1, map, r)?;
        let plan = plan_of(&f, map, &before[at].1, &frame)?;
        if let Some(why) = plan.blocked {
            return Err(ForgeError::new("map_resize_blocked", why));
        }
        if (r.up, r.down, r.left, r.right) == (0, 0, 0, 0) {
            return Ok(plan);
        }
        // Read before anything is written: a scenes file that cannot be read stops it here.
        let scenes = crate::scene::shifted(host, root, map, (frame.dx, frame.dy), (frame.new_w, frame.new_h))?;
        let start = crate::newgame::start_on(host, root, map)?.map(|(x, y)| frame.moved(x, y));
        let id = before[at].1["id"].as_str().unwrap_or_default().to_string();
        let mut maps = before.clone();

        let layout_id = own_layout_in(&f, &before, map)?;
        maps[at].1["layout"] = json!(layout_id);

        // The drawing: what stays keeps its place, the rest is floor.
        let mut layouts = f.json(LAYOUTS)?;
        let layout = layouts["layouts"]
            .as_array_mut()
            .and_then(|a| a.iter_mut().find(|l| l["id"] == layout_id.as_str()))
            .ok_or_else(|| ForgeError::new("map_layout_unknown", map.to_string()))?;
        let rel = layout["blockdata_filepath"].as_str().unwrap_or_default().to_string();
        let old = f.read(&rel)?;
        if (old.len() as i64) < frame.w * frame.h * 2 {
            return Err(ForgeError::new("map_blocks_short", rel));
        }
        note_drawing(&f, &rel, &old)?;
        let resized = |old: &[u8], floor: u16| {
            let floor = floor.to_le_bytes();
            let mut blocks = Vec::with_capacity((frame.new_w * frame.new_h * 2) as usize);
            for y in 0..frame.new_h {
                for x in 0..frame.new_w {
                    let (ox, oy) = (x - frame.dx, y - frame.dy);
                    let kept = ox >= 0 && oy >= 0 && ox < frame.w && oy < frame.h;
                    let o = ((oy * frame.w + ox) * 2) as usize;
                    blocks.extend_from_slice(if kept { &old[o..o + 2] } else { &floor });
                }
            }
            blocks
        };
        let floor = floor_of(host, root, layout, &old);
        let blocks = resized(&old, floor);
        crate::owntiles::before_resized(host, root, layout, old.len() / 2, floor, resized)?;
        layout["width"] = json!(frame.new_w);
        layout["height"] = json!(frame.new_h);

        // Doors on the part that is cut go, with the doors that lead to them.
        let mut gone: Vec<DoorRef> = Vec::new();
        for (i, _) in
            maps[at].1["warp_events"].as_array().into_iter().flatten().enumerate().filter(|(_, e)| frame.cuts_event(e))
        {
            for door in group_of(&maps, map, i)? {
                if !gone.contains(&door) {
                    gone.push(door);
                }
            }
        }
        remove_doors_in(&mut maps, &gone);

        // What stands on the map moves with it.
        for (key, _) in EVENT_LISTS {
            let Some(list) = maps[at].1[key].as_array_mut() else { continue };
            list.retain(|e| !frame.cuts_event(e) || (key == "object_events" && !crate::scene::is_forge(e)));
            for e in list {
                let (x, y) = (num(&e["x"]), num(&e["y"]));
                let (new_x, new_y) = frame.moved(x, y);
                shift(e, "x", new_x - x);
                shift(e, "y", new_y - y);
            }
        }
        // And so do the neighbours along its edges, seen from both sides.
        for (n, m) in maps.iter_mut() {
            let own = n == map;
            // Where this map is from a neighbour: the side of the neighbour it is joined to.
            let mut side = None;
            for c in m["connections"].as_array_mut().into_iter().flatten() {
                // A map joined to itself moves at both ends: nothing to change.
                if own == (c["map"] == id.as_str()) {
                    continue;
                }
                let by = match c["direction"].as_str() {
                    Some("up" | "down") => frame.dx,
                    Some("left" | "right") => frame.dy,
                    _ => 0,
                };
                shift(c, "offset", if own { by } else { -by });
                side = side.or(c["direction"].as_str().map(str::to_string));
            }
            // A neighbour may show people of this map beyond its own edge: they
            // get closer or further when this map changes on the side between them.
            let (by_x, by_y) = match side.as_deref() {
                Some("right") if !own => (r.left, 0),
                Some("left") if !own => (-r.right, 0),
                Some("down") if !own => (0, r.up),
                Some("up") if !own => (0, -r.down),
                _ => continue,
            };
            for e in m["object_events"].as_array_mut().into_iter().flatten() {
                if e["type"] == "clone" && e["target_map"] == id.as_str() {
                    shift(e, "x", by_x);
                    shift(e, "y", by_y);
                }
            }
        }

        f.write(&rel, &blocks)?;
        f.write_json(LAYOUTS, &layouts)?;
        write_changed(&f, &before, &maps)?;
        for (name, s) in &scenes {
            crate::scene::save_map(host, root, name, s)?;
        }
        crate::base::shifted(host, root, map, (frame.dx, frame.dy), (frame.new_w, frame.new_h))?;
        bring_copies(&f, &mut maps, at)?;
        if let Some(to) = start {
            crate::newgame::move_start(host, root, map, to)?;
        }
        // Also when nothing moves: a place to wake up on a part that is cut has to come back onto the map.
        if let Ok(mut spots) = f.json(HEAL_LOCATIONS) {
            let was = spots.clone();
            move_spots(&mut spots, &id, &frame);
            if spots != was {
                f.write_json(HEAL_LOCATIONS, &spots)?;
            }
        }
        Ok(plan)
    })
}

// ------------------------------------------------------------ checks

/// Something wrong with the way one map leads to another.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct MapIssue {
    pub map: String,
    /// Translation key under `map_issues.*`.
    pub code: &'static str,
    /// The tile of the door it is about.
    pub x: Option<i64>,
    pub y: Option<i64>,
    /// The side of the map the connection is on.
    pub side: Option<String>,
    /// The map it leads to: its name or, when there is no such map, what the file says.
    pub to: String,
    /// The game cannot be made with it, or it breaks while it is played.
    pub stops: bool,
}

/// The maps of a project by their `MAP_*` id.
type ById<'a> = HashMap<&'a str, &'a (String, Value)>;

/// Whether a piece of ground has the person's own images.
fn own_images(layout: &Value) -> bool {
    crate::owntiles::is_own(layout["secondary_tileset"].as_str().unwrap_or_default())
}

/// Whether one walks in the game between two maps with different tiles that are not both as the game came: with images
/// of the person's, or made here. There the engine has to draw all that is on screen again when one enters the other map.
pub(crate) fn seams(host: &Host, root: &str) -> Result<bool> {
    let f = Files { host, root };
    let layouts = f.json(LAYOUTS)?;
    let mine = made_with_forge(host, root);
    // Many projects have none, and the maps are many files.
    if mine.is_empty() && !layouts["layouts"].as_array().into_iter().flatten().any(own_images) {
        return Ok(false);
    }
    let maps = all_maps(&f)?;
    // Each map with its ground, and whether it is one of the game with the game's images.
    let set: HashMap<&str, (&Value, bool)> = maps
        .iter()
        .filter_map(|(name, m)| {
            let layout = layout_of(&layouts, m["layout"].as_str()?)?;
            Some((m["id"].as_str()?, (layout, !own_images(layout) && !mine.contains(name))))
        })
        .collect();
    Ok(maps.iter().any(|(_, m)| {
        let here = m["id"].as_str().and_then(|id| set.get(id));
        let beside = m["connections"].as_array().into_iter().flatten().filter_map(|c| set.get(c["map"].as_str()?));
        here.is_some_and(|(here, as_it_came)| {
            beside
                .into_iter()
                .any(|(to, too)| !(*as_it_came && *too) && here["secondary_tileset"] != to["secondary_tileset"])
        })
    }))
}

/// Squares of the map beside this one that are seen from its edge, across and up or down.
const SIGHT: (i64, i64) = (7, 5);

/// Whether the edge of the map beside this one, `next`, is seen from here with drawings that are not its own: the
/// game draws all that is on screen with the tiles of the map the player is on. The game's own maps are made with
/// that in mind; it is looked at where one of the two is made here or has the person's graphics.
fn edge_looks_wrong(
    c: &Checked,
    (name, m): (&str, &Value),
    (other, next): (&str, &Value),
    side: &str,
    by: i64,
) -> bool {
    let of = |m: &Value| layout_of(c.layouts, m["layout"].as_str().unwrap_or_default());
    let (Some(here), Some(there)) = (of(m), of(next)) else { return false };
    if other_basics(here, there) {
        return false; // something worse is told of these
    }
    let as_they_came = || [(name, here), (other, there)].iter().all(|(n, l)| !own_images(l) && !c.mine.contains(*n));
    if here["secondary_tileset"] == there["secondary_tileset"] || as_they_came() {
        return false;
    }
    let size = |l: &Value| (num(&l["width"]), num(&l["height"]));
    let ((w, h), (nw, nh)) = (size(here), size(there));
    // The part of it that is seen: along the side they share, what is in front of this map and a bit more.
    let along = |mine: i64, sight: i64| (-by - sight, mine - by + sight);
    let ((x0, x1), (y0, y1)) = match side {
        "up" => (along(w, SIGHT.0), (nh - SIGHT.1, nh)),
        "down" => (along(w, SIGHT.0), (0, SIGHT.1)),
        "left" => ((nw - SIGHT.0, nw), along(h, SIGHT.1)),
        _ => ((0, SIGHT.0), along(h, SIGHT.1)),
    };
    let basic = if there["layout_version"] == "frlg" { crate::map::FRLG } else { crate::map::EMERALD }.metatiles;
    let Ok(blocks) = c.f.read(there["blockdata_filepath"].as_str().unwrap_or_default()) else { return false };
    (y0.max(0)..y1.min(nh)).any(|y| {
        (x0.max(0)..x1.min(nw)).any(|x| {
            let at = ((y * nw + x) * 2) as usize;
            blocks.get(at..at + 2).is_some_and(|b| (u16::from_le_bytes([b[0], b[1]]) & 0x3FF) as usize >= basic)
        })
    })
}

/// Whether two maps joined by an edge have different basic tiles, one of them the person's: the game only changes
/// the other tiles when one walks from map to map, and the new one would be drawn with the ones of the old one.
fn other_basics(here: &Value, there: &Value) -> bool {
    let of = |l: &'_ Value| l["primary_tileset"].as_str().unwrap_or_default().to_string();
    let (here, there) = (of(here), of(there));
    here != there && [here, there].iter().any(|set| crate::owntiles::is_own(set))
}

/// What the maps are looked at with.
struct Checked<'a> {
    f: Files<'a>,
    game: Game,
    layouts: &'a Value,
    /// The maps made here.
    mine: HashSet<String>,
}

/// What is wrong with the doors and connections of one map of the project's game. `by_id` has at least the
/// maps they lead to.
fn issues_of(checked: &Checked, name: &str, m: &Value, by_id: &ById, out: &mut Vec<MapIssue>) {
    let Checked { f, game, layouts, .. } = checked;
    for e in m["warp_events"].as_array().into_iter().flatten() {
        let dest = e["dest_map"].as_str().unwrap_or_default();
        if dest == "MAP_DYNAMIC" || dest == "MAP_UNDEFINED" {
            continue; // the destination is decided while playing (lifts, secret bases…)
        }
        let mut issue = |code, to: &str, stops| {
            let (x, y) = (Some(num(&e["x"])), Some(num(&e["y"])));
            out.push(MapIssue { map: name.to_string(), code, x, y, side: None, to: to.to_string(), stops });
        };
        match by_id.get(dest) {
            None => issue("warp_unknown_map", dest, true),
            Some((other, d)) if !game.has(d) => issue("warp_other_game", other, true),
            Some((other, d)) => {
                let id = num(&e["dest_warp_id"]);
                if id < 0 || id >= d["warp_events"].as_array().map_or(0, |a| a.len() as i64) {
                    // The game leaves the player in the middle of that map.
                    issue("warp_unknown_exit", other, false);
                }
            }
        }
    }
    for c in m["connections"].as_array().into_iter().flatten() {
        let (Some(dir), Some(to)) = (c["direction"].as_str(), c["map"].as_str()) else { continue };
        let Some(back) = opposite(dir) else { continue };
        let mut issue = |code, to: &str, stops| {
            let side = Some(dir.to_string());
            out.push(MapIssue { map: name.to_string(), code, x: None, y: None, side, to: to.to_string(), stops });
        };
        match by_id.get(to) {
            // The engine leaves it out of the list but still counts it, so the game would read past the end.
            None => issue("connection_unknown_map", to, true),
            Some((other, d)) if !game.has(d) => issue("connection_other_game", other, true),
            Some((other, d)) if !touching(layouts, m, d, dir, num(&c["offset"])) => {
                issue("connection_apart", other, false);
            }
            Some((other, d)) => {
                let mirrored =
                    d["connections"].as_array().into_iter().flatten().any(|x| {
                        x["direction"] == back && x["map"] == m["id"] && num(&x["offset"]) == -num(&c["offset"])
                    });
                // The games have a few one-way connections of their own, on
                // purpose: only a map made here is expected to be joined both ways.
                if !mirrored && (made_here(f, name) || made_here(f, other)) {
                    issue("connection_one_way", other, false);
                }
                if edge_looks_wrong(checked, (name, m), (other, d), dir, num(&c["offset"])) {
                    issue("connection_other_tiles", other, false);
                }
                let of = |m: &Value| layout_of(layouts, m["layout"].as_str().unwrap_or_default());
                if of(m).zip(of(d)).is_some_and(|(here, there)| other_basics(here, there)) {
                    issue("connection_other_basics", other, false);
                }
            }
        }
    }
}

/// Looks for broken doors and one-way connections in every map of the project's game. The maps of the other
/// game are not in it, whatever they have; but a map of either that cannot be read stops the game from
/// being made at all.
pub fn check(host: &Host, root: &str) -> Result<Vec<MapIssue>> {
    let f = Files { host, root };
    let game = crate::project::game_of(host, root);
    let (maps, broken) = listed_maps(&f)?;
    let by_id: ById = maps.iter().filter_map(|e| Some((e.1["id"].as_str()?, e))).collect();
    let unreadable = |map| MapIssue { map, code: "map_unreadable", stops: true, ..Default::default() };
    let mut out: Vec<MapIssue> = broken.into_iter().map(unreadable).collect();
    // Without the list of sizes the game is not made either, and that is told elsewhere.
    let layouts = f.json(LAYOUTS).unwrap_or_default();
    let checked = Checked { f, game, layouts: &layouts, mine: made_with_forge(host, root) };
    for (name, m) in maps.iter().filter(|(_, m)| game.has(m)) {
        issues_of(&checked, name, m, &by_id, &mut out);
    }
    Ok(out)
}

/// [`check`] for one map, reading only that map and the ones it leads to.
pub fn check_map(host: &Host, root: &str, map: &str) -> Result<Vec<MapIssue>> {
    let f = Files { host, root };
    let game = crate::project::game_of(host, root);
    let m = f.json(&Files::map_rel(map))?;
    if !game.has(&m) {
        return Ok(Vec::new());
    }
    let ids = ["warp_events", "connections"].into_iter().flat_map(|list| {
        let key = if list == "warp_events" { "dest_map" } else { "map" };
        m[list].as_array().into_iter().flatten().filter_map(move |e| e[key].as_str())
    });
    let mut others: Vec<(String, Value)> = Vec::new();
    for id in ids {
        if others.iter().any(|(_, o)| o["id"] == id) {
            continue;
        }
        let read = name_of_id(&f, id).and_then(|n| Some((f.json(&Files::map_rel(&n)).ok()?, n)));
        if let Some((other, n)) = read {
            others.push((n, other));
        }
    }
    let by_id: ById = others.iter().filter_map(|e| Some((e.1["id"].as_str()?, e))).collect();
    let mut out = Vec::new();
    let layouts = f.json(LAYOUTS).unwrap_or_default();
    issues_of(&Checked { f, game, layouts: &layouts, mine: made_with_forge(host, root) }, map, &m, &by_id, &mut out);
    Ok(out)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn fixture(tag: &str) -> (Host, String) {
        let dir = std::env::temp_dir().join(format!("forge_mapedit_{tag}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let root = dir.to_str().unwrap().to_string();
        let w = |rel: &str, c: &[u8]| {
            let p = dir.join(rel);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, c).unwrap();
        };
        w(GROUPS, br#"{"group_order":["gMapGroup_Towns"],"gMapGroup_Towns":["Alfa","Beta"]}"#);
        let layout = |n: &str| {
            json!({"id": format!("LAYOUT_{}", n.to_uppercase()), "name": format!("{n}_Layout"), "width": 4, "height": 3,
                "primary_tileset": "gTileset_General", "secondary_tileset": "gTileset_X",
                "border_filepath": format!("data/layouts/{n}/border.bin"), "blockdata_filepath": format!("data/layouts/{n}/map.bin")})
        };
        w(
            LAYOUTS,
            json!({"layouts_table_label": "gMapLayouts", "layouts": [layout("Alfa"), layout("Beta")]})
                .to_string()
                .as_bytes(),
        );
        for n in ["Alfa", "Beta"] {
            let blocks: Vec<u8> =
                (0..12u16).flat_map(|i| (if i == 0 { 0x0C01u16 } else { 0x3005 }).to_le_bytes()).collect();
            w(&format!("data/layouts/{n}/map.bin"), &blocks);
            w(&format!("data/layouts/{n}/border.bin"), &[1, 0, 2, 0, 3, 0, 4, 0]);
            let m = json!({"id": format!("MAP_{}", n.to_uppercase()), "name": n, "layout": format!("LAYOUT_{}", n.to_uppercase()),
                "music": "MUS_X", "weather": "WEATHER_SUNNY", "show_map_name": true, "connections": null,
                "object_events": [{"local_id": "FOO"}], "warp_events": [], "coord_events": [], "bg_events": []});
            w(&format!("data/maps/{n}/map.json"), m.to_string().as_bytes());
        }
        w(EVENT_SCRIPTS, b"\t.include \"data/maps/Alfa/scripts.inc\"\n\t.include \"data/maps/Beta/scripts.inc\"\n\t.include \"data/other.inc\"\n");
        (Host::Native, root)
    }

    fn new(name: &str) -> NewMap {
        NewMap {
            own_group: None,
            name: name.into(),
            title: None,
            width: 6,
            height: 5,
            template: "Alfa".into(),
            group: None,
            copy: false,
            own: false,
        }
    }

    /// Makes the project one of `game` (`emerald` or `firered`). Without a manifest it is Emerald.
    fn play(root: &str, game: &str) {
        let manifest = format!(r#"{{"format":1,"name":"Prueba","game":"{game}","engine":{{"repo":"","tag":""}}}}"#);
        Files { host: &Host::Native, root }.write(crate::project::MANIFEST, manifest.as_bytes()).unwrap();
    }

    /// Changes the `map.json` of a map.
    fn change(f: &Files, map: &str, with: impl FnOnce(&mut Value)) {
        let mut m = f.json(&Files::map_rel(map)).unwrap();
        with(&mut m);
        f.write_json(&Files::map_rel(map), &m).unwrap();
    }

    fn codes(issues: &[MapIssue]) -> Vec<(&str, &str)> {
        issues.iter().map(|i| (i.map.as_str(), i.code)).collect()
    }

    #[test]
    fn the_maps_of_the_other_game_are_out_of_reach() {
        let (h, r) = fixture("othergame");
        let f = Files { host: &h, root: &r };
        // The engine carries the maps of two games: Alfa is of Emerald, Beta of FireRed.
        change(&f, "Alfa", |m| m["region"] = json!("REGION_HOENN"));
        change(&f, "Beta", |m| m["region"] = json!("REGION_KANTO"));
        let names = || crate::map::list(&h, &r).unwrap().into_iter().map(|m| m.name).collect::<Vec<_>>();
        let door = |map: &str| DoorEnd { map: map.into(), x: 1, y: 1, elevation: 0 };
        for (game, mine, other) in [("emerald", "Alfa", "Beta"), ("firered", "Beta", "Alfa")] {
            play(&r, game);
            assert_eq!(names(), [mine], "{game}");
            // nothing is made from a map that is not in the game, and nothing leads to it
            let like = NewMap { template: other.into(), ..new("Copia") };
            assert_eq!(create(&h, &r, &like).unwrap_err().code, "map_other_game", "{game}");
            for (a, b) in [(mine, other), (other, mine)] {
                assert_eq!(link_doors(&h, &r, &door(a), &door(b)).unwrap_err().code, "map_other_game", "{game}");
                assert_eq!(connect(&h, &r, a, "up", b, 0).unwrap_err().code, "map_other_game", "{game}");
            }
            assert!(warps(&h, &r, mine).unwrap().is_empty() && connections(&h, &r, other).unwrap().is_empty());
            assert!(!fs::exists(f.path("data/maps/Copia")));
        }
        // What a project already has that way is told, on the map of the game and not on the other
        play(&r, "emerald");
        let there = json!({"x": 1, "y": 1, "elevation": 0, "dest_map": "MAP_BETA", "dest_warp_id": "0"});
        change(&f, "Alfa", |m| {
            m["warp_events"] = json!([there]);
            m["connections"] = json!([{"map": "MAP_BETA", "offset": 0, "direction": "up"}]);
        });
        change(&f, "Beta", |m| {
            m["warp_events"] = json!([{"x": 0, "y": 0, "elevation": 0, "dest_map": "MAP_NADA", "dest_warp_id": "0"}])
        });
        for found in [check(&h, &r).unwrap(), check_map(&h, &r, "Alfa").unwrap()] {
            assert_eq!(codes(&found), [("Alfa", "warp_other_game"), ("Alfa", "connection_other_game")]);
            // each with where it is, what it leads to by its name, and that the game cannot be made with it
            assert_eq!((found[0].x, found[0].y, found[0].side.as_deref()), (Some(1), Some(1), None));
            assert_eq!((found[1].x, found[1].side.as_deref()), (None, Some("up")));
            assert!(found.iter().all(|i| i.to == "Beta" && i.stops));
        }
        assert!(check_map(&h, &r, "Beta").unwrap().is_empty());
        // and the same files are right for the other game, where only Beta's own door is wrong
        play(&r, "firered");
        assert_eq!(codes(&check(&h, &r).unwrap()), [("Beta", "warp_unknown_map")]);
        // a map that says nothing of its region is in both
        change(&f, "Alfa", |m| m["region"] = json!(""));
        assert_eq!(names(), ["Alfa", "Beta"]);
    }

    #[test]
    fn a_new_map_is_called_what_its_author_wrote() {
        let (h, r) = fixture("title");
        let f = Files { host: &h, root: &r };
        let titles = || crate::map::list(&h, &r).unwrap().into_iter().map(|m| (m.name, m.title)).collect::<Vec<_>>();
        let of = |name: &str, title: Option<&str>| (name.to_string(), title.map(str::to_string));
        let titled = |title: &str| Some(title.to_string());
        create(&h, &r, &NewMap { title: titled("  Cañón de   Íñigo "), ..new("CanonDeInigo") }).unwrap();
        // one made from it does not take its name, and a name that is the one of the folder is not kept twice
        create(&h, &r, &NewMap { template: "CanonDeInigo".into(), ..new("Otro") }).unwrap();
        create(&h, &r, &NewMap { title: titled("Plaza"), ..new("Plaza") }).unwrap();
        let made = [of("CanonDeInigo", Some("Cañón de Íñigo")), of("Otro", None), of("Plaza", None)];
        assert_eq!(titles(), [&[of("Alfa", None), of("Beta", None)][..], &made].concat());
        for name in ["Otro", "Plaza"] {
            assert!(f.json(&Files::map_rel(name)).unwrap().get(TITLE).is_none(), "{name}");
        }
        // It stays when the map changes.
        resize(&h, &r, "CanonDeInigo", &Resize { right: 1, ..Default::default() }).unwrap();
        connect(&h, &r, "CanonDeInigo", "up", "Alfa", 0).unwrap();
        assert_eq!(titles()[2], made[0]);
    }

    #[test]
    fn a_new_map_cannot_take_what_another_map_has() {
        let (h, r) = fixture("clash");
        let f = Files { host: &h, root: &r };
        let free = |name: &str| name_free(&h, &r, name).unwrap();
        // another folder, but the same `MAP_ALFA` the game would name it with
        assert!(!free("ALFA") && !free("Alfa") && !free("mal nombre") && free("Gamma"));
        assert_eq!(create(&h, &r, &new("ALFA")).unwrap_err().code, "map_name_taken");
        assert!(!fs::exists(f.path("data/maps/ALFA")) && !fs::exists(f.path("data/layouts/ALFA")));
        // a drawing of the game with that name, which no map is called after
        let mut layouts = f.json(LAYOUTS).unwrap();
        let mut hall = layout_of(&layouts, "LAYOUT_ALFA").unwrap().clone();
        hall["id"] = json!("LAYOUT_SALA");
        hall["name"] = json!("Sala_Layout");
        layouts["layouts"].as_array_mut().unwrap().push(hall);
        f.write_json(LAYOUTS, &layouts).unwrap();
        assert!(!free("Sala"));
        assert_eq!(create(&h, &r, &new("Sala")).unwrap_err().code, "map_name_taken");

        // What a creation that stopped midway left behind is not in the way: it is written over.
        f.write("data/layouts/Roto/map.bin", &[0; 4]).unwrap();
        let mut layouts = f.json(LAYOUTS).unwrap();
        let mut left = layout_of(&layouts, "LAYOUT_ALFA").unwrap().clone();
        left["id"] = json!("LAYOUT_ROTO");
        left["name"] = json!("Roto_Layout");
        left["blockdata_filepath"] = json!("data/layouts/Roto/map.bin");
        layouts["layouts"].as_array_mut().unwrap().push(left);
        f.write_json(LAYOUTS, &layouts).unwrap();
        f.write_json(&Files::map_rel("Roto"), &json!({"id": "MAP_ROTO", "name": "Roto", "layout": "LAYOUT_ROTO"}))
            .unwrap();
        f.write(&scripts_rel("Roto"), stub("Roto").as_bytes()).unwrap();
        assert!(free("Roto"));
        assert_eq!(create(&h, &r, &new("Roto")).unwrap(), "MAP_ROTO");
        let layouts = f.json(LAYOUTS).unwrap();
        let mine: Vec<&Value> =
            layouts["layouts"].as_array().unwrap().iter().filter(|l| l["id"] == "LAYOUT_ROTO").collect();
        assert_eq!(mine.len(), 1);
        assert_eq!(
            (mine[0]["width"].as_i64(), f.read("data/layouts/Roto/map.bin").unwrap().len()),
            (Some(6), 6 * 5 * 2)
        );
        assert_eq!(f.json(&Files::map_rel("Roto")).unwrap()["music"], "MUS_X");
        assert!(check(&h, &r).unwrap().is_empty() && !free("Roto"));
        // but a folder with scripts somebody wrote is somebody's map
        f.write(&scripts_rel("Ajeno"), b"Ajeno_MapScripts::\n\tmap_script 1, Ajeno_OnLoad\n\t.byte 0\n").unwrap();
        assert!(!free("Ajeno"));
        assert_eq!(create(&h, &r, &new("Ajeno")).unwrap_err().code, "map_name_taken");
    }

    #[test]
    fn a_full_group_is_followed_by_another() {
        let (h, r) = fixture("fullgroup");
        let f = Files { host: &h, root: &r };
        // The game cannot be sent through a door to the map number 127 of a group.
        let mut groups = f.json(GROUPS).unwrap();
        let towns = groups["gMapGroup_Towns"].as_array_mut().unwrap();
        towns.extend((towns.len()..MOST_IN_GROUP - 1).map(|i| json!(format!("Relleno{i}"))));
        f.write_json(GROUPS, &groups).unwrap();
        let group = |name: &str| {
            let groups = f.json(GROUPS).unwrap();
            let all = groups.as_object().unwrap();
            let (key, list) = all.iter().find(|(k, g)| k.as_str() != "group_order" && exists_in(g, name)).unwrap();
            (key.clone(), list.as_array().unwrap().iter().position(|n| n == name).unwrap())
        };
        // the last place of the group is taken…
        create(&h, &r, &new("Ultimo")).unwrap();
        assert_eq!(group("Ultimo"), ("gMapGroup_Towns".to_string(), MOST_IN_GROUP - 1));
        // …and the next map opens a group of its own kind, after all the others
        create(&h, &r, &new("Siguiente")).unwrap();
        assert_eq!(group("Siguiente"), ("gMapGroup_Towns_2".to_string(), 0));
        assert_eq!(f.json(GROUPS).unwrap()["group_order"], json!(["gMapGroup_Towns", "gMapGroup_Towns_2"]));
        // where the maps made from it, or asked for the full group, go too
        create(&h, &r, &NewMap { template: "Siguiente".into(), ..new("Otro") }).unwrap();
        create(&h, &r, &NewMap { group: Some("Towns".into()), ..new("Mas") }).unwrap();
        assert_eq!(
            (group("Otro"), group("Mas")),
            (("gMapGroup_Towns_2".to_string(), 1), ("gMapGroup_Towns_2".to_string(), 2))
        );
        assert_eq!(f.json(GROUPS).unwrap()["gMapGroup_Towns"].as_array().unwrap().len(), MOST_IN_GROUP);
        let listed: Vec<String> =
            crate::map::list(&h, &r).unwrap().into_iter().filter(|m| m.own).map(|m| m.group).collect();
        assert_eq!(listed, ["Towns", "Towns_2", "Towns_2", "Towns_2"]);

        // The game has no room for more groups than these.
        let mut groups = json!({"group_order": ["gMapGroup_A"], "gMapGroup_A": (0..MOST_IN_GROUP).collect::<Vec<_>>()});
        assert_eq!(group_with_room(&mut groups, "gMapGroup_A").unwrap(), "gMapGroup_A_2");
        assert_eq!(group_with_room(&mut groups, "gMapGroup_A_2").unwrap(), "gMapGroup_A_2");
        groups["gMapGroup_A_2"] = groups["gMapGroup_A"].clone();
        assert_eq!(group_with_room(&mut groups, "gMapGroup_A_2").unwrap(), "gMapGroup_A_3");
        // a group of the game whose name ends in a number is not the second of another
        groups["gMapGroup_Route_104"] = json!(["Casa"]);
        assert_eq!(group_with_room(&mut groups, "gMapGroup_Route_104").unwrap(), "gMapGroup_Route_104");
        let order = groups["group_order"].as_array_mut().unwrap();
        order.extend((order.len()..MOST_GROUPS).map(|i| json!(format!("gMapGroup_Lleno{i}"))));
        groups["gMapGroup_A_3"] = groups["gMapGroup_A"].clone();
        assert_eq!(group_with_room(&mut groups, "gMapGroup_A").unwrap_err().code, "map_no_room");
    }

    #[test]
    fn a_new_map_has_its_own_people_scripts_and_neighbours() {
        let (h, r) = fixture("ownthings");
        let f = Files { host: &h, root: &r };
        // Some maps of the games take theirs from another map, and one has its edges left out of the game.
        change(&f, "Alfa", |m| {
            m["shared_events_map"] = json!("Beta");
            m["shared_scripts_map"] = json!("Beta");
            m["connections_no_include"] = json!(true);
        });
        create(&h, &r, &new("Mio")).unwrap();
        let m = f.json(&Files::map_rel("Mio")).unwrap();
        for key in ["shared_events_map", "shared_scripts_map", "connections_no_include"] {
            assert!(m.get(key).is_none(), "{key}");
        }
        // the rest of the template, in the order the game writes it
        let keys: Vec<&String> = m.as_object().unwrap().keys().collect();
        assert_eq!(keys[..5], ["id", "name", "layout", "music", "weather"]);
        // and an edge of that map of the game would not be in the game either
        for (a, b) in [("Mio", "Alfa"), ("Alfa", "Mio")] {
            assert_eq!(connect(&h, &r, a, "left", b, 0).unwrap_err().code, "map_connect_closed");
        }
        assert!(connections(&h, &r, "Mio").unwrap().is_empty());
        connect(&h, &r, "Mio", "left", "Beta", 0).unwrap();
    }

    #[test]
    fn doors_decided_while_playing_stay_as_the_game_wrote_them() {
        let (h, r) = fixture("lift");
        let f = Files { host: &h, root: &r };
        let lift =
            json!({"x": 1, "y": 1, "elevation": 3, "dest_map": "MAP_DYNAMIC", "dest_warp_id": "WARP_ID_DYNAMIC"});
        change(&f, "Alfa", |m| m["warp_events"] = json!([lift]));
        let end = |map: &str, x| DoorEnd { map: map.into(), x, y: 2, elevation: 0 };
        link_doors(&h, &r, &end("Alfa", 0), &end("Beta", 0)).unwrap();
        link_doors(&h, &r, &end("Alfa", 2), &end("Alfa", 3)).unwrap();
        let doors = f.json(&Files::map_rel("Alfa")).unwrap()["warp_events"].clone();
        assert_eq!(doors[0], lift);
        assert_eq!(doors.as_array().unwrap().len(), 4);
        assert_eq!((doors[1]["dest_map"].as_str(), doors[1]["dest_warp_id"].as_str()), (Some("MAP_BETA"), Some("0")));
        // a door that does change is written anew
        let mut list = warps(&h, &r, "Alfa").unwrap();
        list[0].x = 3;
        set_warps(&h, &r, "Alfa", &list).unwrap();
        let doors = f.json(&Files::map_rel("Alfa")).unwrap()["warp_events"].clone();
        assert_eq!((doors[0]["x"].as_i64(), doors[0]["dest_warp_id"].as_str()), (Some(3), Some("0")));
        assert!(check(&h, &r).unwrap().is_empty());
    }

    #[test]
    fn a_map_that_cannot_be_read_is_told() {
        let (h, r) = fixture("unreadable");
        let f = Files { host: &h, root: &r };
        f.write(&Files::map_rel("Beta"), b"{ esto no es un mapa").unwrap();
        assert_eq!(codes(&check(&h, &r).unwrap()), [("Beta", "map_unreadable")]);
        // and the rest of the project goes on without it
        create(&h, &r, &new("Mio")).unwrap();
        assert_eq!(crate::map::list(&h, &r).unwrap().len(), 2);
    }

    #[test]
    fn a_map_left_without_its_scripts_gets_them_back_before_compiling() {
        let (h, r) = fixture("sinscripts");
        let f = Files { host: &h, root: &r };
        create(&h, &r, &new("Gamma")).unwrap();
        create(&h, &r, &new("Delta")).unwrap();
        let list = || String::from_utf8(f.read(MAP_SCRIPTS).unwrap()).unwrap();
        let whole = list();
        // An older Forge, cut short after listing the map and before including its scripts.
        f.write(MAP_SCRIPTS, whole.replace("\t.include \"data/maps/Delta/scripts.inc\"\n", "").as_bytes()).unwrap();
        assert!(!list().contains("Delta"));
        sync_scripts(&h, &r).unwrap();
        assert_eq!(list(), whole);
        // A map of the game that nothing includes has no scripts of its own, and one somebody wrote is theirs.
        let mut groups = f.json(GROUPS).unwrap();
        groups["gMapGroup_Towns"].as_array_mut().unwrap().extend([json!("Compartido"), json!("Ajeno")]);
        f.write_json(GROUPS, &groups).unwrap();
        f.write(&scripts_rel("Ajeno"), b"Ajeno_MapScripts::\n\tmap_script 1, Ajeno_OnLoad\n\t.byte 0\n").unwrap();
        sync_scripts(&h, &r).unwrap();
        assert_eq!(list(), whole);
        // and doing it again changes nothing
        let before = fs::cuts::files(std::path::Path::new(&r));
        sync_scripts(&h, &r).unwrap();
        assert!(before == fs::cuts::files(std::path::Path::new(&r)));
    }

    /// Whatever the moment the files stop answering, a change to the maps is made whole or not at all.
    #[test]
    fn a_change_that_is_cut_short_leaves_no_map_half_made() {
        let h = Host::Native;
        let made = std::cell::Cell::new(0);
        let fresh = |busy_one: bool| {
            made.set(made.get() + 1);
            let tag = format!("cut{}", made.get());
            if busy_one {
                busy(&tag).1
            } else {
                fixture(&tag).1
            }
        };
        let end = |map: &str, x, y| DoorEnd { map: map.into(), x, y, elevation: 0 };
        let every =
            |busy_one: bool, change: &dyn Fn(&str) -> Result<()>| fs::cuts::everywhere(|| fresh(busy_one), change);
        // A new map: its two drawings, the list of drawings, the map, its scripts, the groups, the list of
        // scripts and the file that includes it, between the note and its going away.
        assert_eq!(every(false, &|r| create(&h, r, &new("Gamma")).map(drop)), 10);
        // Each of the other things the app does to a map, on one that has a bit of everything.
        assert_eq!(every(false, &|r| link_doors(&h, r, &end("Alfa", 1, 1), &end("Beta", 2, 2))), 4);
        assert_eq!(every(false, &|r| connect(&h, r, "Alfa", "left", "Beta", 0)), 4);
        assert_eq!(every(true, &|r| remove_door(&h, r, "Alfa", 0).map(drop)), 4);
        assert_eq!(every(true, &|r| disconnect(&h, r, "Alfa", "up", None)), 4);
        let grow = Resize { up: 2, left: 1, ..Resize::default() };
        let writes = every(true, &|r| resize(&h, r, "Alfa", &grow).map(drop));
        assert!(writes >= 8, "{writes}");
        let cells = [Cell { x: 1, y: 1, block: 0x3007 }];
        assert_eq!(every(false, &|r| paint(&h, r, "Alfa", &cells)), 4);
        // A drawing of its own for a map that shared one
        let shared = |r: &str| {
            let f = Files { host: &h, root: r };
            change(&f, "Beta", |m| m["layout"] = json!("LAYOUT_ALFA"));
        };
        let made_shared = || {
            let r = fresh(false);
            shared(&r);
            r
        };
        assert_eq!(fs::cuts::everywhere(made_shared, |r| own_layout(&h, r, "Beta").map(drop)), 6);
    }

    #[test]
    fn names() {
        assert_eq!(upper_snake("MiPueblo2Norte"), "MI_PUEBLO2_NORTE");
        // floors keep their number and letter together, as in the games' own names
        assert_eq!(upper_snake("OldaleTown_PokemonCenter_1F"), "OLDALE_TOWN_POKEMON_CENTER_1F");
        assert_eq!(upper_snake("GraniteCave_B1F"), "GRANITE_CAVE_B1F");
        assert_eq!(upper_snake("Route101"), "ROUTE101");
        assert!(valid_name("MiPueblo") && !valid_name("mi pueblo") && !valid_name("Ñu") && !valid_name(""));
    }

    #[test]
    fn creates_a_map_like_the_template() {
        let (h, r) = fixture("create");
        assert_eq!(create(&h, &r, &new("MiPueblo")).unwrap(), "MAP_MI_PUEBLO");
        let f = Files { host: &h, root: &r };
        let m = f.json(&Files::map_rel("MiPueblo")).unwrap();
        assert_eq!(m["layout"], "LAYOUT_MI_PUEBLO");
        assert_eq!(m["music"], "MUS_X");
        assert_eq!(m["show_map_name"], false);
        assert_eq!(m["object_events"], json!([]));
        let l = f.json(LAYOUTS).unwrap();
        let e = layout_of(&l, "LAYOUT_MI_PUEBLO").unwrap();
        assert_eq!((e["width"].as_i64(), e["primary_tileset"].as_str()), (Some(6), Some("gTileset_General")));
        let bin = f.read("data/layouts/MiPueblo/map.bin").unwrap();
        assert_eq!(bin.len(), 6 * 5 * 2);
        // the floor is the template's most common walkable block, not its collision tile
        assert_eq!(u16::from_le_bytes([bin[0], bin[1]]), 0x3005);
        assert_eq!(f.read("data/layouts/MiPueblo/border.bin").unwrap(), [1, 0, 2, 0, 3, 0, 4, 0]);
        assert!(f.json(GROUPS).unwrap()["gMapGroup_Towns"].as_array().unwrap().iter().any(|n| n == "MiPueblo"));
        // its scripts are assembled from Forge's own list, included at the very end
        let ev = String::from_utf8(f.read(EVENT_SCRIPTS).unwrap()).unwrap();
        assert!(!ev.contains("MiPueblo"));
        assert_eq!(ev.lines().last(), Some(MAP_SCRIPTS_INCLUDE));
        let list = String::from_utf8(f.read(MAP_SCRIPTS).unwrap()).unwrap();
        assert_eq!(list.lines().filter_map(included_map).collect::<Vec<_>>(), ["MiPueblo"]);
        let scripts = String::from_utf8(f.read("data/maps/MiPueblo/scripts.inc").unwrap()).unwrap();
        assert!(scripts.starts_with(MARK) && scripts.contains("MiPueblo_MapScripts::\n\t.byte 0\n"));
        assert!(check(&h, &r).unwrap().is_empty());
        // and the list of maps tells it apart from the game's own
        let own: Vec<String> =
            crate::map::list(&h, &r).unwrap().into_iter().filter(|m| m.own).map(|m| m.name).collect();
        assert_eq!(own, ["MiPueblo"]);
        // a second one with the same name, or a bad one, is refused
        assert_eq!(create(&h, &r, &new("MiPueblo")).unwrap_err().code, "map_name_taken");
        assert_eq!(create(&h, &r, &new("mi pueblo")).unwrap_err().code, "map_name_invalid");
        assert_eq!(create(&h, &r, &NewMap { width: 0, ..new("Otro") }).unwrap_err().code, "map_size_invalid");
    }

    #[test]
    fn map_scripts_reach_the_build_once() {
        let (h, r) = fixture("scripts");
        let f = Files { host: &h, root: &r };
        create(&h, &r, &new("Uno")).unwrap();
        create(&h, &r, &new("Dos")).unwrap();
        sync_scripts(&h, &r).unwrap();
        sync_scripts(&h, &r).unwrap();
        let ev = String::from_utf8(f.read(EVENT_SCRIPTS).unwrap()).unwrap();
        assert_eq!(ev.matches("data/forge/mapas.inc").count(), 1);
        // the engine's own maps stay where they were
        assert!(
            ev.contains("data/maps/Alfa/scripts.inc")
                && ev.contains("data/maps/Beta/scripts.inc")
                && ev.contains("data/other.inc")
        );
        let list = String::from_utf8(f.read(MAP_SCRIPTS).unwrap()).unwrap();
        assert_eq!(list.lines().filter_map(included_map).collect::<Vec<_>>(), ["Uno", "Dos"]);
        // a map whose folder is gone leaves the list
        fs::remove_dir_all(f.path("data/maps/Uno")).unwrap();
        sync_scripts(&h, &r).unwrap();
        let list = String::from_utf8(f.read(MAP_SCRIPTS).unwrap()).unwrap();
        assert_eq!(list.lines().filter_map(included_map).collect::<Vec<_>>(), ["Dos"]);
    }

    #[test]
    fn maps_made_by_the_first_version_are_moved_to_the_list() {
        let (h, r) = fixture("oldscripts");
        let f = Files { host: &h, root: &r };
        // Forge 0.1 left its includes among the engine's, inside a block that Esmeralda does not assemble.
        for n in ["Alfa", "Beta"] {
            f.write(&scripts_rel(n), format!("{n}_MapScripts::\n\tmap_script 1, x\n\t.byte 0\n").as_bytes()).unwrap();
        }
        for n in ["PuebloViejo", "OtroViejo"] {
            f.write(&scripts_rel(n), old_stub(n).as_bytes()).unwrap();
        }
        f.write(
            EVENT_SCRIPTS,
            b"\t.include \"data/maps/Alfa/scripts.inc\"\n.if FRLG\n\t.include \"data/maps/Beta/scripts.inc\"\n\t.include \"data/maps/PuebloViejo/scripts.inc\"\n\t.include \"data/maps/OtroViejo/scripts.inc\"\n.endif\n\t.include \"data/other.inc\"\n",
        )
        .unwrap();
        sync_scripts(&h, &r).unwrap();
        let ev = String::from_utf8(f.read(EVENT_SCRIPTS).unwrap()).unwrap();
        assert_eq!(
            ev.lines().collect::<Vec<_>>(),
            [
                "\t.include \"data/maps/Alfa/scripts.inc\"",
                ".if FRLG",
                "\t.include \"data/maps/Beta/scripts.inc\"",
                ".endif",
                "\t.include \"data/other.inc\"",
                MAP_SCRIPTS_INCLUDE
            ]
        );
        let list = String::from_utf8(f.read(MAP_SCRIPTS).unwrap()).unwrap();
        assert_eq!(list.lines().filter_map(included_map).collect::<Vec<_>>(), ["PuebloViejo", "OtroViejo"]);
    }

    #[test]
    fn copies_the_drawing_but_not_the_people() {
        let (h, r) = fixture("copy");
        create(&h, &r, &NewMap { copy: true, width: 0, height: 0, ..new("Copia") }).unwrap();
        let f = Files { host: &h, root: &r };
        assert_eq!(f.read("data/layouts/Copia/map.bin").unwrap(), f.read("data/layouts/Alfa/map.bin").unwrap());
        let l = f.json(LAYOUTS).unwrap();
        let e = layout_of(&l, "LAYOUT_COPIA").unwrap();
        assert_eq!((e["width"].as_i64(), e["height"].as_i64()), (Some(4), Some(3)));
        assert_eq!(f.json(&Files::map_rel("Copia")).unwrap()["object_events"], json!([]));
        // painting the copy leaves the original alone
        paint(&h, &r, "Copia", &[Cell { x: 0, y: 0, block: 0x0042 }]).unwrap();
        assert_eq!(&f.read("data/layouts/Alfa/map.bin").unwrap()[..2], &0x0C01u16.to_le_bytes());
    }

    #[test]
    fn paints_inside_the_map_only() {
        let (h, r) = fixture("paint");
        assert!(!not_as_they_came(&h, &r).unwrap());
        let had = Files { host: &h, root: &r }.read("data/layouts/Alfa/map.bin").unwrap();
        let was = u16::from_le_bytes([had[22], had[23]]);
        paint(&h, &r, "Alfa", &[Cell { x: 3, y: 2, block: 0x1234 }]).unwrap();
        let bin = Files { host: &h, root: &r }.read("data/layouts/Alfa/map.bin").unwrap();
        assert_eq!(u16::from_le_bytes([bin[22], bin[23]]), 0x1234);
        assert_eq!(paint(&h, &r, "Alfa", &[Cell { x: 4, y: 0, block: 1 }]).unwrap_err().code, "map_cell_outside");
        // Whether some map is not the one that came is known, and that it is again.
        assert!(not_as_they_came(&h, &r).unwrap());
        paint(&h, &r, "Alfa", &[Cell { x: 3, y: 2, block: 0x5678 }]).unwrap();
        paint(&h, &r, "Alfa", &[Cell { x: 3, y: 2, block: was }]).unwrap();
        assert!(!not_as_they_came(&h, &r).unwrap());
        resize(&h, &r, "Alfa", &Resize { down: 1, ..Resize::default() }).unwrap();
        assert!(not_as_they_came(&h, &r).unwrap());
        let (h, r) = fixture("paint_new");
        create(&h, &r, &new("Mio")).unwrap();
        assert!(not_as_they_came(&h, &r).unwrap());
    }

    /// Runs git in a folder.
    fn git(dir: &str, args: &[&str]) {
        let who = ["-C", dir, "-c", "user.name=x", "-c", "user.email=x@example.org"];
        let out = std::process::Command::new("git").args(who).args(args).output().unwrap();
        assert!(out.status.success(), "{args:?}: {}", String::from_utf8_lossy(&out.stderr));
    }

    #[test]
    fn a_map_put_back_still_guards_the_games_that_were_saved_on_it() {
        let (h, r) = fixture("guardadas");
        let guarded = || guards_saves(&h, &r).unwrap().is_some();
        let saved = |rel: &str| {
            std::fs::create_dir_all(format!("{r}/build")).unwrap();
            std::fs::write(format!("{r}/{rel}"), "").unwrap();
        };
        let paint = |block| paint(&h, &r, "Alfa", &[Cell { x: 3, y: 2, block }]).unwrap();
        // A game whose maps nobody has changed is the engine's own, played or not.
        assert!(!guarded());
        saved("pokeemerald.sav");
        assert!(!guarded());
        std::fs::remove_file(format!("{r}/pokeemerald.sav")).unwrap();
        paint(0x1234);
        assert!(!fs::exists(format!("{r}/{GUARDED}")), "only a game that is made");
        assert!(guarded());
        // Put back with no saved game beside the game, it is the engine's own again.
        paint(0x3005);
        assert!(!not_as_they_came(&h, &r).unwrap() && !guarded());
        saved("build/pokeemerald.sav");
        assert!(!guarded());
        saved("pokeemerald.sav");
        assert!(guarded());
        std::fs::remove_file(format!("{r}/pokeemerald.sav")).unwrap();
        assert!(!guarded());
    }

    #[test]
    fn a_project_that_an_earlier_forge_painted_guards_its_saved_games() {
        let (h, from) = fixture("antiguo_motor");
        git(&from, &["init", "-q"]);
        git(&from, &["add", "-A"]);
        git(&from, &["commit", "-q", "-m", "uno"]);
        let r = format!("{from}_juego");
        let _ = std::fs::remove_dir_all(&r);
        // The way Forge downloads it: only the last version.
        git(&from, &["clone", "-q", "--depth", "1", &format!("file://{from}"), &r]);
        let f = Files { host: &h, root: &r };
        let guarded = || guards_saves(&h, &r).unwrap().is_some();
        // A new one is the engine's own, and nothing is written down.
        assert!(!guarded() && !fs::exists(f.path(FIRST_DRAWINGS)) && !fs::exists(f.path(GUARDED)));
        // Painted by a Forge that did not note it.
        let rel = "data/layouts/Alfa/map.bin";
        let came = f.read(rel).unwrap();
        f.write(rel, &[&[7, 7], &came[2..]].concat()).unwrap();
        assert_eq!(changed_in_git(&f).unwrap(), BTreeMap::from([(rel.to_string(), fs::print(&came))]));
        assert!(guarded());
        // Git is not asked again, and what it said is what there was: put back, it is the engine's own.
        std::fs::remove_dir_all(format!("{r}/.git")).unwrap();
        assert!(changed_in_git(&f).is_none());
        assert!(guarded());
        f.write(rel, &came).unwrap();
        assert!(!guarded());
        // Painting another one before making the game does not hide the first.
        std::fs::remove_file(f.path(FIRST_DRAWINGS)).unwrap();
        git(&r, &["init", "-q"]);
        git(&r, &["add", "data/layouts"]);
        git(&r, &["commit", "-q", "-m", "uno"]);
        f.write(rel, &[&[7, 7], &came[2..]].concat()).unwrap();
        paint(&h, &r, "Beta", &[Cell { x: 0, y: 0, block: 0x1234 }]).unwrap();
        paint(&h, &r, "Beta", &[Cell { x: 0, y: 0, block: 0x0C01 }]).unwrap();
        assert!(guarded());
        // And with no git at all nothing is known of it, as before.
        for gone in [".git", FIRST_DRAWINGS, GUARDED] {
            let gone = format!("{r}/{gone}");
            std::fs::remove_dir_all(&gone).or_else(|_| std::fs::remove_file(&gone)).unwrap();
        }
        assert!(!guarded());
        for dir in [from, r] {
            std::fs::remove_dir_all(dir).unwrap();
        }
    }

    /// With `FORGE_TEST_DECOMP`: what the change for the saved games counts on is so in the real engine.
    #[test]
    fn the_drawings_of_the_real_engine_are_told_from_the_ones_added() {
        let Ok(decomp) = std::env::var("FORGE_TEST_DECOMP") else { return };
        let f = Files { host: &Host::Native, root: &decomp };
        let mut layouts = f.json(LAYOUTS).unwrap();
        let all = layouts["layouts"].as_array().unwrap().len();
        assert_eq!(came_with(&layouts), all);
        // The ones that Forge adds go after them, called after their map.
        let mut new = layout_of(&layouts, "LAYOUT_POKEMON_CENTER_1F").unwrap().clone();
        new["id"] = json!("LAYOUT_OLDALE_TOWN_POKEMON_CENTER_1F");
        new["name"] = json!("OldaleTown_PokemonCenter_1F_Layout");
        for (key, file) in LAYOUT_FILES.iter().zip(["map.bin", "border.bin"]) {
            new[*key] = json!(format!("data/layouts/OldaleTown_PokemonCenter_1F/{file}"));
        }
        layouts["layouts"].as_array_mut().unwrap().extend([new.clone(), new]);
        assert_eq!(came_with(&layouts), all);
        // The maps whose scripts put another drawing do not share theirs: Forge never gives them one of their own.
        let maps = all_maps(&f).unwrap();
        let mut puts = 0;
        for (name, m) in &maps {
            let scripts = f.read(&scripts_rel(name)).unwrap_or_default();
            if String::from_utf8_lossy(&scripts).contains("setmaplayoutindex") {
                puts += 1;
                assert_eq!(maps.iter().filter(|(_, other)| other["layout"] == m["layout"]).count(), 1, "{name}");
            }
        }
        assert!(puts > 10, "{puts}");
    }

    /// A project somebody else made can say in its files that a drawing, or a map, is anywhere.
    #[test]
    fn nothing_is_read_or_saved_outside_the_project() {
        let (h, r) = fixture("fuera");
        let beside = std::path::PathBuf::from(format!("{r}_fuera"));
        std::fs::create_dir_all(&beside).unwrap();
        let (diary, map) = (beside.join("diario.txt"), beside.join("map.json"));
        std::fs::write(&diary, [7u8; 64]).unwrap();
        std::fs::copy(format!("{r}/data/maps/Beta/map.json"), &map).unwrap();
        let before = std::fs::read(&map).unwrap();
        let name = beside.file_name().unwrap().to_str().unwrap();
        let f = Files { host: &h, root: &r };

        let mut layouts = f.json(LAYOUTS).unwrap();
        let rows = layouts["layouts"].as_array_mut().unwrap();
        rows.iter_mut().find(|l| l["id"] == "LAYOUT_ALFA").unwrap()["blockdata_filepath"] =
            json!(format!("../{name}/diario.txt"));
        std::fs::write(format!("{r}/{LAYOUTS}"), layouts.to_string()).unwrap();
        assert!(paint(&h, &r, "Alfa", &[Cell { x: 1, y: 1, block: 0x3006 }]).is_err());
        let door = |map: &str| DoorEnd { map: map.into(), x: 1, y: 1, elevation: 3 };
        let out = format!("../../../{name}");
        assert!(link_doors(&h, &r, &door(&out), &door("Beta")).is_err());
        assert!(link_doors(&h, &r, &door("Beta"), &door(&out)).is_err());
        assert_eq!(std::fs::read(&diary).unwrap(), [7u8; 64]);
        assert_eq!(std::fs::read(&map).unwrap(), before);
        assert_eq!(std::fs::read_dir(&beside).unwrap().count(), 2);
        std::fs::remove_dir_all(beside).unwrap();
        fs::remove_dir_all(r).unwrap();
    }

    #[test]
    fn a_map_that_shares_its_drawing_gets_its_own() {
        let (h, r) = fixture("own");
        let f = Files { host: &h, root: &r };
        // nothing to do while the drawing is only its own
        assert_eq!(own_layout(&h, &r, "Alfa").unwrap(), "LAYOUT_ALFA");
        assert_eq!(f.json(LAYOUTS).unwrap()["layouts"].as_array().unwrap().len(), 2);
        // Beta drawn from Alfa's layout, as the games do with their Pokémon Centers
        let mut beta = f.json(&Files::map_rel("Beta")).unwrap();
        beta["layout"] = json!("LAYOUT_ALFA");
        f.write_json(&Files::map_rel("Beta"), &beta).unwrap();
        // `LAYOUT_BETA` and its folder are taken by the layout Beta left behind
        assert_eq!(own_layout(&h, &r, "Beta").unwrap(), "LAYOUT_BETA2");
        let l = f.json(LAYOUTS).unwrap();
        let e = layout_of(&l, "LAYOUT_BETA2").unwrap();
        assert_eq!((e["name"].as_str(), e["width"].as_i64()), (Some("Beta2_Layout"), Some(4)));
        assert_eq!(e["blockdata_filepath"], "data/layouts/Beta2/map.bin");
        assert_eq!(f.json(&Files::map_rel("Beta")).unwrap()["layout"], "LAYOUT_BETA2");
        assert_eq!(f.read("data/layouts/Beta2/border.bin").unwrap(), [1, 0, 2, 0, 3, 0, 4, 0]);
        // painting Beta now leaves Alfa as it was
        paint(&h, &r, "Beta", &[Cell { x: 1, y: 0, block: 0x0042 }]).unwrap();
        assert_eq!(&f.read("data/layouts/Beta2/map.bin").unwrap()[2..4], &0x0042u16.to_le_bytes());
        assert_eq!(&f.read("data/layouts/Alfa/map.bin").unwrap()[2..4], &0x3005u16.to_le_bytes());
        // and asking again changes nothing
        assert_eq!(own_layout(&h, &r, "Beta").unwrap(), "LAYOUT_BETA2");
        assert_eq!(own_layout(&h, &r, "Alfa").unwrap(), "LAYOUT_ALFA");
    }

    #[test]
    fn doors_lead_to_each_other() {
        let (h, r) = fixture("doors");
        let a = DoorEnd { map: "Alfa".into(), x: 1, y: 1, elevation: 3 };
        let b = DoorEnd { map: "Beta".into(), x: 2, y: 2, elevation: 3 };
        link_doors(&h, &r, &a, &b).unwrap();
        link_doors(&h, &r, &a, &b).unwrap();
        let wa = warps(&h, &r, "Alfa").unwrap();
        let wb = warps(&h, &r, "Beta").unwrap();
        assert_eq!((wa[1].dest_map.as_str(), wa[1].dest_warp_id), ("MAP_BETA", 1));
        assert_eq!((wb[0].dest_map.as_str(), wb[0].dest_warp_id), ("MAP_ALFA", 0));
        assert!(check(&h, &r).unwrap().is_empty());
        set_warps(&h, &r, "Beta", &[]).unwrap();
        let codes: Vec<_> = check(&h, &r).unwrap().iter().map(|i| i.code).collect();
        assert_eq!(codes, ["warp_unknown_exit", "warp_unknown_exit"]);
        // seen from one map alone, reading only the maps its doors lead to
        let codes: Vec<_> = check_map(&h, &r, "Alfa").unwrap().iter().map(|i| i.code).collect();
        assert_eq!(codes, ["warp_unknown_exit", "warp_unknown_exit"]);
        assert!(check_map(&h, &r, "Beta").unwrap().is_empty());
        // a door standing outside the map is not a problem (the games have some, to arrive by)
        let bad = Warp { x: 9, y: 0, elevation: 3, dest_map: "MAP_NADA".into(), dest_warp_id: 0 };
        set_warps(&h, &r, "Beta", &[bad]).unwrap();
        let codes: Vec<_> = check_map(&h, &r, "Beta").unwrap().iter().map(|i| i.code).collect();
        assert_eq!(codes, ["warp_unknown_map"]);
    }

    #[test]
    fn removing_a_door_takes_its_pair_and_renumbers_the_rest() {
        let (h, r) = fixture("remove");
        let end = |map: &str, x| DoorEnd { map: map.into(), x, y: 1, elevation: 0 };
        link_doors(&h, &r, &end("Alfa", 0), &end("Beta", 0)).unwrap(); // Alfa#0 ⇄ Beta#0
        link_doors(&h, &r, &end("Alfa", 1), &end("Beta", 1)).unwrap(); // Alfa#1 ⇄ Beta#1
        link_doors(&h, &r, &end("Alfa", 2), &end("Alfa", 3)).unwrap(); // Alfa#2 ⇄ Alfa#3
                                                                       // a second mat tile that also leads to the first door
        let mut wb = warps(&h, &r, "Beta").unwrap();
        wb.push(Warp { x: 3, y: 2, elevation: 0, dest_map: "MAP_ALFA".into(), dest_warp_id: 0 });
        set_warps(&h, &r, "Beta", &wb).unwrap();

        let group = door_group(&h, &r, "Alfa", 0).unwrap();
        assert_eq!(
            group.iter().map(|d| (d.map.as_str(), d.index)).collect::<Vec<_>>(),
            [("Alfa", 0), ("Beta", 0), ("Beta", 2)]
        );
        assert_eq!(remove_door(&h, &r, "Alfa", 0).unwrap(), group);

        let (wa, wb) = (warps(&h, &r, "Alfa").unwrap(), warps(&h, &r, "Beta").unwrap());
        assert_eq!(
            wa.iter().map(|w| (w.x, w.dest_map.as_str(), w.dest_warp_id)).collect::<Vec<_>>(),
            [(1, "MAP_BETA", 0), (2, "MAP_ALFA", 2), (3, "MAP_ALFA", 1)]
        );
        assert_eq!(wb.iter().map(|w| (w.x, w.dest_warp_id)).collect::<Vec<_>>(), [(1, 0)]);
        assert!(check(&h, &r).unwrap().is_empty());
        assert_eq!(remove_door(&h, &r, "Alfa", 9).unwrap_err().code, "map_door_unknown");
    }

    #[test]
    fn a_map_taken_away_leaves_its_place_empty_and_nothing_leading_to_it() {
        let (h, r) = busy("remove");
        let f = Files { host: &h, root: &r };
        let names = || crate::map::list(&h, &r).unwrap().into_iter().map(|m| m.name).collect::<Vec<_>>();
        let end = |map: &str, x, y| DoorEnd { map: map.into(), x, y, elevation: 0 };
        let first = |map: &str| f.json(&Files::map_rel(map)).unwrap();
        let (alfa, beta) = (first("Alfa"), first("Beta"));
        create(&h, &r, &new("Aldea")).unwrap();
        create(&h, &r, &NewMap { title: Some("Casa de Íñigo".into()), ..new("Casa") }).unwrap();
        disconnect(&h, &r, "Beta", "right", None).unwrap();
        connect(&h, &r, "Beta", "right", "Aldea", 0).unwrap();
        link_doors(&h, &r, &end("Alfa", 0, 0), &end("Aldea", 1, 1)).unwrap();
        link_doors(&h, &r, &end("Aldea", 2, 2), &end("Casa", 1, 1)).unwrap();
        let go = |map: &str| json!({"type": "warp", "map": map, "x": 1, "y": 1});
        let person = |scene: Value| json!({"id": "eva", "name": "Eva", "sprite": "OBJ_EVENT_GFX_BOY_1", "x": 1, "y": 1, "scene": scene});
        f.write_json("forge/mapas/Aldea.json", &json!({"format": 1, "npcs": [person(json!([go("Aldea")]))]})).unwrap();
        f.write_json("forge/mapas/Casa.json", &json!({"format": 1, "npcs": [person(json!([go("Aldea")]))]})).unwrap();
        f.write_json(
            "forge/historia.json",
            &json!({"format": 1, "chapters": [{"id": "c1", "name": "Uno", "places": ["Aldea", "Casa"]}]}),
        )
        .unwrap();
        f.write(crate::newgame::FILE, br#"{"format":1,"start":{"map":"Aldea","x":3,"y":2}}"#).unwrap();

        // What the game brought is not taken away.
        assert_eq!(remove(&h, &r, "Alfa").unwrap_err().code, "map_not_own");
        // While a new game starts there, or a scene leads there, it stays.
        let plan = |map: &str| remove_plan(&h, &r, map).unwrap();
        assert_eq!(plan("Aldea").blocked, Some("start"));
        f.write(crate::newgame::FILE, br#"{"format":1,"start":{"map":"Casa","x":3,"y":2}}"#).unwrap();
        assert_eq!(plan("Aldea").blocked, Some("leads"));
        assert_eq!(plan("Aldea").leads, [Lead { map: "Casa".into(), name: "Eva".into() }]);
        let kept = first("Beta");
        assert_eq!(remove(&h, &r, "Aldea").unwrap_err().detail, "leads");
        assert_eq!((first("Beta"), names().len()), (kept, 4));
        // Nor while a scene of another needs a trainer of there.
        let team = json!([{"species": "SPECIES_TREECKO", "level": 5}]);
        let fighter =
            json!({"name": "EVA", "pic": "TRAINER_PIC_WALKER", "class": "TRAINER_CLASS_WALKER", "team": team});
        let mut eva = person(json!([go("Aldea")]));
        eva["does"] =
            json!({"kind": "battle", "fighter": fighter, "sight": 0, "intro": "a", "defeat": "b", "after": "c"});
        f.write_json("forge/mapas/Aldea.json", &json!({"format": 1, "npcs": [eva]})).unwrap();
        let won = |who: &str| json!({"type": "if", "cond": {"type": "defeated", "trainer": who}, "then": [], "otherwise": []});
        let asks = |who: &str| json!({"format": 1, "npcs": [person(json!([won(who)]))]});
        f.write_json("forge/mapas/Casa.json", &asks("TRAINER_FORGE_ALDEA_EVA")).unwrap();
        assert_eq!((plan("Aldea").blocked, plan("Aldea").leads.len()), (Some("fights"), 1));
        f.write_json("forge/mapas/Casa.json", &asks("TRAINER_ROXANNE_1")).unwrap();

        // The first map of the game has a song and a name of the person's, and Aldea its own graphics and border.
        let mut sung = first("Alfa");
        sung["music"] = json!("MUS_FORGE_1");
        f.write_json(&Files::map_rel("Alfa"), &sung).unwrap();
        let kept = ["map.bin", "map.bin.json", "border.bin"].map(|n| format!("forge/original/data/layouts/Aldea/{n}"));
        let around = ["border.bin", "border.bin.json"].map(|n| format!("forge/original/bordes/data/layouts/Aldea/{n}"));
        kept.iter().chain(&around).for_each(|rel| f.write(rel, b"{}").unwrap());

        let done = remove(&h, &r, "Aldea").unwrap();
        assert!(first("Alfa")["music"] == "MUS_FORGE_1" && first("Aldea")["music"] != "MUS_FORGE_1");
        assert!(!kept.iter().chain(&around).any(|rel| fs::exists(f.path(rel))));
        assert_eq!((done.blocked, done.chapter.as_deref()), (None, Some("Uno")));
        assert_eq!(
            (done.doors, done.neighbours),
            (vec!["Alfa".to_string(), "Casa".to_string()], vec!["Beta".to_string()])
        );
        assert_eq!(names(), ["Alfa", "Beta", "Casa"]);
        // The rest has what it had before that map, and nothing is wrong in it.
        assert_eq!(first("Alfa")["warp_events"], alfa["warp_events"]);
        assert_eq!(warps(&h, &r, "Casa").unwrap(), []);
        assert!(check(&h, &r).unwrap().is_empty());
        let joined = |m: &Value| m["connections"].as_array().map_or(0, Vec::len);
        assert_eq!(joined(&first("Beta")), joined(&beta));
        let story = crate::story::load(&h, &r).unwrap();
        assert_eq!(story.chapters[0].places, ["Casa"]);
        assert!(crate::scene::people(&h, &r).unwrap().keys().eq(["Alfa", "Beta", "Casa"].iter()));
        assert!(!fs::exists(f.path("forge/mapas/Aldea.json")));

        // The numbers of the rest do not move: it is still in its group and in the list of drawings, as an empty tile.
        let groups = f.json(GROUPS).unwrap();
        assert_eq!(groups["gMapGroup_Towns"], json!(["Alfa", "Beta", "Aldea", "Casa"]));
        let layouts = f.json(LAYOUTS).unwrap();
        assert_eq!(layouts["layouts"][2]["id"], "LAYOUT_ALDEA");
        assert_eq!((size_of(&f, "LAYOUT_ALDEA"), f.read("data/layouts/Aldea/map.bin").unwrap()), ((1, 1), vec![0, 0]));
        assert_eq!((came_with(&layouts), guards_saves(&h, &r).unwrap()), (0, Some(0)));
        let left = first("Aldea");
        assert_eq!((id_of(&left), &left["layout"]), ("MAP_ALDEA".into(), &json!("LAYOUT_ALDEA")));
        for (key, _) in EVENT_LISTS {
            assert_eq!(left[key], json!([]), "{key}");
        }
        assert!(left["connections"].is_null());
        // Whoever has a saved game inside comes out where the game starts, and the script is in the build.
        let script = || String::from_utf8(f.read(&scripts_rel("Aldea")).unwrap()).unwrap();
        assert!(script().contains("Aldea_MapScripts::\n") && script().contains("\twarp MAP_CASA, 3, 2\n"));
        f.write(crate::newgame::FILE, br#"{"format":1,"start":{"map":"Beta","x":1,"y":1}}"#).unwrap();
        sync_scripts(&h, &r).unwrap();
        assert!(script().contains("\twarp MAP_BETA, 1, 1\n"));
        let list = String::from_utf8(f.read(MAP_SCRIPTS).unwrap()).unwrap();
        assert_eq!(list.lines().filter_map(included_map).collect::<Vec<_>>(), ["Aldea", "Casa"]);

        // Its name is free again, and the new one has its place; one that would be called the same in the game is not.
        assert!(name_free(&h, &r, "Aldea").unwrap() && !name_free(&h, &r, "ALDEA").unwrap());
        assert_eq!(remove_plan(&h, &r, "Aldea").unwrap_err().code, "map_file_missing");
        create(&h, &r, &new("Aldea")).unwrap();
        assert_eq!(names(), ["Alfa", "Beta", "Aldea", "Casa"]);
        assert_eq!(
            f.json(GROUPS).unwrap(),
            json!({"group_order": ["gMapGroup_Towns"], "gMapGroup_Towns": ["Alfa", "Beta", "Aldea", "Casa"]})
        );
        assert_eq!(f.json(LAYOUTS).unwrap()["layouts"].as_array().unwrap().len(), 4);
        assert_eq!((size_of(&f, "LAYOUT_ALDEA"), script()), ((6, 5), stub("Aldea")));
        assert!(warps(&h, &r, "Aldea").unwrap().is_empty() && first("Aldea").get(TITLE).is_none());
    }

    #[test]
    fn dynamic_doors_are_not_a_problem() {
        let (h, r) = fixture("dynamic");
        let lift = Warp { x: 1, y: 1, elevation: 0, dest_map: "MAP_DYNAMIC".into(), dest_warp_id: 0 };
        set_warps(&h, &r, "Alfa", &[lift]).unwrap();
        assert!(check(&h, &r).unwrap().is_empty());
    }

    #[test]
    fn same_map_door_pair() {
        let (h, r) = fixture("same");
        let a = DoorEnd { map: "Alfa".into(), x: 0, y: 0, elevation: 3 };
        let b = DoorEnd { map: "Alfa".into(), x: 3, y: 2, elevation: 3 };
        link_doors(&h, &r, &a, &b).unwrap();
        let w = warps(&h, &r, "Alfa").unwrap();
        assert_eq!((w[0].dest_warp_id, w[1].dest_warp_id), (1, 0));
        assert!(check(&h, &r).unwrap().is_empty());
    }

    #[test]
    fn connections_are_mirrored_and_replaced() {
        let (h, r) = fixture("conn");
        connect(&h, &r, "Alfa", "right", "Beta", 2).unwrap();
        assert_eq!(
            connections(&h, &r, "Alfa").unwrap(),
            [Connection { direction: "right".into(), map: "MAP_BETA".into(), offset: 2 }]
        );
        assert_eq!(
            connections(&h, &r, "Beta").unwrap(),
            [Connection { direction: "left".into(), map: "MAP_ALFA".into(), offset: -2 }]
        );
        assert!(check(&h, &r).unwrap().is_empty());
        // moving the neighbour on that edge keeps a single pair
        connect(&h, &r, "Alfa", "right", "Beta", 0).unwrap();
        assert_eq!(connections(&h, &r, "Beta").unwrap().len(), 1);
        assert_eq!(connect(&h, &r, "Alfa", "diagonal", "Beta", 0).unwrap_err().code, "map_direction_invalid");
        assert_eq!(connect(&h, &r, "Alfa", "up", "Alfa", 0).unwrap_err().code, "map_connect_self");
        disconnect(&h, &r, "Alfa", "right", None).unwrap();
        assert!(connections(&h, &r, "Alfa").unwrap().is_empty() && connections(&h, &r, "Beta").unwrap().is_empty());
        let f = Files { host: &h, root: &r };
        assert!(f.json(&Files::map_rel("Beta")).unwrap()["connections"].is_null());

        // some maps of the games have two neighbours along one edge: each can go on its own
        create(&h, &r, &new("Uno")).unwrap();
        connect(&h, &r, "Alfa", "right", "Beta", 0).unwrap();
        let link = |way: &str, map: &str, by: i64| json!({"map": map, "offset": by, "direction": way});
        for (map, c) in [("Alfa", link("right", "MAP_UNO", 3)), ("Uno", link("left", "MAP_ALFA", -3))] {
            let mut m = f.json(&Files::map_rel(map)).unwrap();
            let mut list = m["connections"].as_array().cloned().unwrap_or_default();
            list.push(c);
            m["connections"] = json!(list);
            f.write_json(&Files::map_rel(map), &m).unwrap();
        }
        let sides = |map: &str| connections(&h, &r, map).unwrap().into_iter().map(|c| c.map).collect::<Vec<_>>();
        assert_eq!(sides("Alfa"), ["MAP_BETA", "MAP_UNO"]);
        disconnect(&h, &r, "Alfa", "right", Some("MAP_UNO")).unwrap();
        assert_eq!(
            (sides("Alfa"), sides("Beta"), sides("Uno")),
            (vec!["MAP_BETA".to_string()], vec!["MAP_ALFA".to_string()], vec![])
        );
    }

    /// Beta, with the person's graphics, on the right of Alfa: what it has by that edge is seen from Alfa with
    /// Alfa's tiles.
    #[test]
    fn own_graphics_seen_from_the_map_beside_are_reported() {
        let (h, r) = fixture("vecino");
        let f = Files { host: &h, root: &r };
        connect(&h, &r, "Alfa", "right", "Beta", 1).unwrap();
        assert!(!seams(&h, &r).unwrap());
        let mut layouts = f.json(LAYOUTS).unwrap();
        let rows = layouts["layouts"].as_array_mut().unwrap();
        rows.iter_mut().for_each(|l| (l["width"], l["height"]) = (json!(20), json!(12)));
        rows[1]["secondary_tileset"] = json!("gTileset_ForgeGeneral");
        f.write_json(LAYOUTS, &layouts).unwrap();
        for n in ["Alfa", "Beta"] {
            f.write(&format!("data/layouts/{n}/map.bin"), &[1, 0x30].repeat(240)).unwrap();
        }
        assert_eq!(check(&h, &r).unwrap(), []);
        assert!(seams(&h, &r).unwrap());
        // Nine squares away nobody sees it.
        let own = 520 | 0x3000;
        paint(&h, &r, "Beta", &[Cell { x: 9, y: 4, block: own }]).unwrap();
        assert_eq!(check(&h, &r).unwrap(), []);
        paint(&h, &r, "Beta", &[Cell { x: 6, y: 4, block: own }]).unwrap();
        let seen = MapIssue {
            map: "Alfa".into(),
            code: "connection_other_tiles",
            side: Some("right".into()),
            to: "Beta".into(),
            ..Default::default()
        };
        assert_eq!(check(&h, &r).unwrap(), [seen.clone()]);
        assert_eq!(check_map(&h, &r, "Alfa").unwrap(), [seen]);
        assert_eq!(check_map(&h, &r, "Beta").unwrap(), []);
        // With the same graphics on both sides there is nothing to say.
        layouts["layouts"][0]["secondary_tileset"] = json!("gTileset_ForgeGeneral");
        f.write_json(LAYOUTS, &layouts).unwrap();
        assert_eq!(check(&h, &r).unwrap(), []);
        assert!(!seams(&h, &r).unwrap());
        // Two of the game's graphics that never met: the game's own maps are left alone, and one made here is not.
        for (at, set) in ["gTileset_Petalburg", "gTileset_Mauville"].iter().enumerate() {
            layouts["layouts"][at]["secondary_tileset"] = json!(set);
        }
        f.write_json(LAYOUTS, &layouts).unwrap();
        assert_eq!(check(&h, &r).unwrap(), []);
        assert!(!seams(&h, &r).unwrap());
        f.write(&scripts_rel("Beta"), MARK.as_bytes()).unwrap();
        register_scripts(&f, Some("Beta")).unwrap();
        assert_eq!(check(&h, &r).unwrap().iter().map(|i| i.code).collect::<Vec<_>>(), ["connection_other_tiles"]);
        assert!(seams(&h, &r).unwrap());
        fs::remove_dir_all(r).unwrap();
    }

    #[test]
    fn maps_that_do_not_touch_are_not_joined() {
        let (h, r) = fixture("apart");
        let f = Files { host: &h, root: &r };
        // 4×3 both: along the top they can slide 3 either way, and down the side only 2
        for (side, far) in [("up", 4), ("down", -4), ("left", 3), ("right", -3)] {
            assert_eq!(connect(&h, &r, "Alfa", side, "Beta", far).unwrap_err().code, "map_connect_apart", "{side}");
            assert!(connections(&h, &r, "Alfa").unwrap().is_empty(), "{side}");
            connect(&h, &r, "Alfa", side, "Beta", far - far.signum()).unwrap();
            assert!(check(&h, &r).unwrap().is_empty(), "{side}");
            disconnect(&h, &r, "Alfa", side, None).unwrap();
        }
        // a project that has it already is told, once for each of the two maps
        for (map, direction, to, offset) in [("Alfa", "left", "MAP_BETA", 27), ("Beta", "right", "MAP_ALFA", -27)] {
            put_connection(&f, map, &Connection { direction: direction.into(), map: to.into(), offset }).unwrap();
        }
        let found = check(&h, &r).unwrap();
        assert_eq!(codes(&found), [("Alfa", "connection_apart"), ("Beta", "connection_apart")]);
        assert!(found[0].side.as_deref() == Some("left") && found[0].to == "Beta" && !found[0].stops);
        assert_eq!(check_map(&h, &r, "Alfa").unwrap(), found[..1]);
    }

    #[test]
    fn one_way_connection_is_reported() {
        let (h, r) = fixture("oneway");
        let f = Files { host: &h, root: &r };
        // between two maps of the game it is left alone: the games have a few on purpose
        put_connection(&f, "Alfa", &Connection { direction: "up".into(), map: "MAP_BETA".into(), offset: 0 }).unwrap();
        assert!(check(&h, &r).unwrap().is_empty() && check_map(&h, &r, "Alfa").unwrap().is_empty());
        // towards or from a map made here, it is a mistake
        create(&h, &r, &new("Mio")).unwrap();
        put_connection(&f, "Alfa", &Connection { direction: "down".into(), map: "MAP_MIO".into(), offset: 0 }).unwrap();
        for i in [check(&h, &r).unwrap(), check_map(&h, &r, "Alfa").unwrap()] {
            let (side, to) = (Some("down".into()), "Mio".into());
            let told = MapIssue {
                map: "Alfa".into(),
                code: "connection_one_way",
                side,
                to,
                stops: false,
                ..Default::default()
            };
            assert_eq!(i, [told]);
        }
        assert!(check_map(&h, &r, "Mio").unwrap().is_empty());
    }

    /// Alfa (4×3) with two doors to Beta, a sign, a trigger, two neighbours, a
    /// person made with Forge and scenes that take the player to it.
    fn busy(tag: &str) -> (Host, String) {
        let (h, r) = fixture(tag);
        let f = Files { host: &h, root: &r };
        let end = |map: &str, x, y| DoorEnd { map: map.into(), x, y, elevation: 0 };
        link_doors(&h, &r, &end("Alfa", 1, 1), &end("Beta", 2, 2)).unwrap(); // Alfa#0 ⇄ Beta#0
        link_doors(&h, &r, &end("Alfa", 3, 2), &end("Beta", 0, 0)).unwrap(); // Alfa#1 ⇄ Beta#1
        let mut m = f.json(&Files::map_rel("Alfa")).unwrap();
        m["bg_events"] = json!([{"type": "sign", "x": 3, "y": 0, "script": "Cartel"}]);
        m["coord_events"] = json!([{"type": "trigger", "x": 2, "y": 2, "script": "Zona"}]);
        m["object_events"] = json!([{"local_id": "FOO", "x": 0, "y": 2}]);
        f.write_json(&Files::map_rel("Alfa"), &m).unwrap();
        connect(&h, &r, "Alfa", "right", "Beta", 1).unwrap();
        connect(&h, &r, "Alfa", "up", "Beta", 2).unwrap();
        let spots = json!({"heal_locations": [
            {"id": "A", "map": "MAP_ALFA", "x": 3, "y": 1, "respawn_map": "MAP_ALFA", "respawn_x": 2, "respawn_y": 2},
            {"id": "B", "map": "MAP_BETA", "x": 1, "y": 1},
        ]});
        f.write_json(HEAL_LOCATIONS, &spots).unwrap();
        let go = |x, y| json!({"type": "warp", "map": "Alfa", "x": x, "y": y});
        let person = |id: &str, x, y, scene: Value| json!({"id": id, "sprite": "OBJ_EVENT_GFX_BOY_1", "x": x, "y": y, "scene": scene});
        let ask = json!([{"type": "ask", "text": "¿Vamos?", "yes": [go(1, 2)], "no": []}]);
        f.write_json("forge/mapas/Alfa.json", &json!({"format": 1, "npcs": [person("ana", 2, 1, ask)]})).unwrap();
        f.write_json("forge/mapas/Beta.json", &json!({"format": 1, "npcs": [person("luis", 1, 1, json!([go(3, 1)]))]}))
            .unwrap();
        (h, r)
    }

    fn size_of(f: &Files, layout: &str) -> (i64, i64) {
        let l = f.json(LAYOUTS).unwrap();
        let e = layout_of(&l, layout).unwrap();
        (num(&e["width"]), num(&e["height"]))
    }

    fn spots_of(v: &Value) -> Vec<(i64, i64)> {
        v.as_array().unwrap().iter().map(|e| (num(&e["x"]), num(&e["y"]))).collect()
    }

    #[test]
    fn a_map_grows_and_everything_on_it_stays_in_place() {
        let (h, r) = busy("grow");
        let f = Files { host: &h, root: &r };
        let grow = Resize { up: 2, left: 1, right: 1, down: 0 };
        let plan = resize_plan(&h, &r, "Alfa", &grow).unwrap();
        assert_eq!((plan.width, plan.height, plan.blocked), (6, 5, None));
        assert!(plan.people.is_empty() && plan.removed.is_empty());
        // a map of the game whose things change place
        assert!(plan.moves_original);
        assert!(
            !resize_plan(&h, &r, "Alfa", &Resize { right: 3, down: 1, ..Resize::default() }).unwrap().moves_original
        );
        // asking changes nothing
        assert_eq!(size_of(&f, "LAYOUT_ALFA"), (4, 3));
        assert_eq!(resize(&h, &r, "Alfa", &grow).unwrap(), plan);

        assert_eq!(size_of(&f, "LAYOUT_ALFA"), (6, 5));
        let bin = f.read("data/layouts/Alfa/map.bin").unwrap();
        let block = |x: usize, y: usize| u16::from_le_bytes([bin[(y * 6 + x) * 2], bin[(y * 6 + x) * 2 + 1]]);
        assert_eq!(bin.len(), 6 * 5 * 2);
        // the old corner is where it was, two rows down and one column right; around it, floor
        assert_eq!(
            (block(1, 2), block(2, 2), block(0, 0), block(5, 4), block(0, 2)),
            (0x0C01, 0x3005, 0x3005, 0x3005, 0x3005)
        );

        let m = f.json(&Files::map_rel("Alfa")).unwrap();
        assert_eq!(spots_of(&m["warp_events"]), [(2, 3), (4, 4)]);
        assert_eq!(spots_of(&m["bg_events"]), [(4, 2)]);
        assert_eq!(spots_of(&m["coord_events"]), [(3, 4)]);
        assert_eq!(spots_of(&m["object_events"]), [(1, 4)]);
        // the doors of the other map still lead to the same doors
        assert_eq!(
            warps(&h, &r, "Beta").unwrap().iter().map(|w| (w.x, w.dest_warp_id)).collect::<Vec<_>>(),
            [(2, 0), (0, 1)]
        );
        // the neighbours stay level with the old part of the map, seen from both sides
        let side = |map: &str, d: &str| {
            connections(&h, &r, map).unwrap().into_iter().find(|c| c.direction == d).unwrap().offset
        };
        assert_eq!((side("Alfa", "right"), side("Beta", "left")), (3, -3));
        assert_eq!((side("Alfa", "up"), side("Beta", "down")), (3, -3));
        assert!(check(&h, &r).unwrap().is_empty());
        // where the player wakes up, and where the scenes take them
        let spots = f.json(HEAL_LOCATIONS).unwrap();
        let a = &spots["heal_locations"][0];
        assert_eq!((num(&a["x"]), num(&a["y"]), num(&a["respawn_x"]), num(&a["respawn_y"])), (4, 3, 3, 4));
        assert_eq!(spots_of(&spots["heal_locations"])[1], (1, 1));
        let alfa = f.json("forge/mapas/Alfa.json").unwrap();
        assert_eq!(spots_of(&alfa["npcs"]), [(3, 3)]);
        assert_eq!(spots_of(&alfa["npcs"][0]["scene"][0]["yes"]), [(2, 4)]);
        let beta = f.json("forge/mapas/Beta.json").unwrap();
        assert_eq!((spots_of(&beta["npcs"]), spots_of(&beta["npcs"][0]["scene"])), (vec![(1, 1)], vec![(4, 3)]));
    }

    #[test]
    fn cutting_a_map_removes_doors_and_signs_but_never_people() {
        let (h, r) = busy("cut");
        let f = Files { host: &h, root: &r };
        // the last column has a door and a sign
        let cut = Resize { right: -1, ..Resize::default() };
        let plan = resize(&h, &r, "Alfa", &cut).unwrap();
        assert_eq!((plan.width, plan.height, plan.moves_original), (3, 3, false));
        let lost: Vec<_> = plan.removed.iter().map(|c| (c.kind, c.x, c.y)).collect();
        assert_eq!(lost, [("door", 3, 2), ("sign", 3, 0)]);
        assert_eq!(size_of(&f, "LAYOUT_ALFA"), (3, 3));
        assert_eq!(f.read("data/layouts/Alfa/map.bin").unwrap().len(), 3 * 3 * 2);
        let m = f.json(&Files::map_rel("Alfa")).unwrap();
        assert_eq!(
            (spots_of(&m["warp_events"]), spots_of(&m["bg_events"]), spots_of(&m["coord_events"])),
            (vec![(1, 1)], vec![], vec![(2, 2)])
        );
        // the door went with its pair, and the one that stays still leads to its own
        let (wa, wb) = (warps(&h, &r, "Alfa").unwrap(), warps(&h, &r, "Beta").unwrap());
        assert_eq!((wa[0].dest_warp_id, wb.len(), wb[0].x, wb[0].dest_warp_id), (0, 1, 2, 0));
        assert!(check(&h, &r).unwrap().is_empty());
        // nobody wakes up on the part that is gone: the place comes onto the map, and the others stay
        let spots = f.json(HEAL_LOCATIONS).unwrap();
        let a = &spots["heal_locations"][0];
        assert_eq!((num(&a["x"]), num(&a["y"]), num(&a["respawn_x"]), num(&a["respawn_y"])), (2, 1, 2, 2));
        assert_eq!(spots_of(&spots["heal_locations"])[1], (1, 1));

        // people are in the way: ana (made with Forge) in the last column now, the game's own in the first
        for (cut, kind, name) in [
            (Resize { right: -1, ..Resize::default() }, "person", "ana"),
            (Resize { left: -1, ..Resize::default() }, "game_person", ""),
        ] {
            let plan = resize_plan(&h, &r, "Alfa", &cut).unwrap();
            assert_eq!(plan.blocked, Some("people"));
            assert_eq!(plan.people.iter().map(|c| (c.kind, c.name.as_str())).collect::<Vec<_>>(), [(kind, name)]);
            let e = resize(&h, &r, "Alfa", &cut).unwrap_err();
            assert_eq!((e.code, e.detail.as_str()), ("map_resize_blocked", "people"));
        }
        assert_eq!(size_of(&f, "LAYOUT_ALFA"), (3, 3));
        // and the game cannot hold a map of any size
        let plan = |r2: Resize| resize_plan(&h, &r, "Alfa", &r2).unwrap().blocked;
        assert_eq!(plan(Resize { down: -3, ..Resize::default() }), Some("too_small"));
        assert_eq!(plan(Resize { down: 300, ..Resize::default() }), Some("too_big"));
        assert_eq!(plan(Resize { right: 97, down: 72, ..Resize::default() }), None); // 100×75
        assert_eq!(plan(Resize { right: 97, down: 73, ..Resize::default() }), Some("too_big"));
        assert!(fits(100, 75) && !fits(100, 76) && !fits(0, 5) && fits(1, 1));
    }

    #[test]
    fn resizing_a_map_that_shares_its_drawing_leaves_the_others_alone() {
        let (h, r) = fixture("resizeshared");
        let f = Files { host: &h, root: &r };
        let mut beta = f.json(&Files::map_rel("Beta")).unwrap();
        beta["layout"] = json!("LAYOUT_ALFA");
        beta["object_events"] = json!([]);
        f.write_json(&Files::map_rel("Beta"), &beta).unwrap();
        resize(&h, &r, "Beta", &Resize { down: 2, ..Resize::default() }).unwrap();
        assert_eq!(f.json(&Files::map_rel("Beta")).unwrap()["layout"], "LAYOUT_BETA2");
        assert_eq!((size_of(&f, "LAYOUT_ALFA"), size_of(&f, "LAYOUT_BETA2")), ((4, 3), (4, 5)));
        assert_eq!(f.read("data/layouts/Alfa/map.bin").unwrap().len(), 4 * 3 * 2);
        assert_eq!(f.read("data/layouts/Beta2/map.bin").unwrap().len(), 4 * 5 * 2);
        // nothing asked, nothing done
        resize(&h, &r, "Alfa", &Resize::default()).unwrap();
        assert_eq!(size_of(&f, "LAYOUT_ALFA"), (4, 3));
    }

    /// Where every copy of a neighbour's person should be and is not: beyond
    /// the edge joined to that neighbour, as far in as the person is in its map.
    fn stray_copies(f: &Files) -> Vec<String> {
        let maps = all_maps(f).unwrap();
        let layouts = f.json(LAYOUTS).unwrap();
        let size = |m: &Value| {
            let l = layout_of(&layouts, m["layout"].as_str().unwrap()).unwrap();
            (num(&l["width"]), num(&l["height"]))
        };
        let mut out = Vec::new();
        for (name, m) in &maps {
            for e in m["object_events"].as_array().into_iter().flatten().filter(|e| e["type"] == "clone") {
                let (_, there) = maps.iter().find(|(_, t)| t["id"] == e["target_map"]).unwrap();
                let person = there["object_events"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|o| o["local_id"] == e["target_local_id"])
                    .unwrap();
                let c = m["connections"].as_array().unwrap().iter().find(|c| c["map"] == e["target_map"]).unwrap();
                let ((w, h), (tw, th), by) = (size(m), size(there), num(&c["offset"]));
                let (x, y) = (num(&person["x"]), num(&person["y"]));
                let wanted = match c["direction"].as_str().unwrap() {
                    "up" => (x + by, y - th),
                    "down" => (x + by, y + h),
                    "left" => (x - tw, y + by),
                    _ => (x + w, y + by),
                };
                if wanted != (num(&e["x"]), num(&e["y"])) {
                    out.push(format!(
                        "{name}: {} at {:?}, not {wanted:?}",
                        e["target_local_id"],
                        (num(&e["x"]), num(&e["y"]))
                    ));
                }
            }
        }
        out
    }

    #[test]
    fn the_start_of_the_game_moves_with_its_map_and_is_never_cut() {
        let (h, r) = fixture("start");
        let f = Files { host: &h, root: &r };
        f.write(crate::newgame::FILE, br#"{"format":1,"start":{"map":"Alfa","x":3,"y":2},"money":10}"#).unwrap();
        let start = || crate::newgame::load(&h, &r).unwrap().start.map(|s| (s.map, s.x, s.y));
        // cutting the column the game starts on is refused, and nothing changes
        let cut = Resize { right: -1, ..Default::default() };
        assert_eq!(resize_plan(&h, &r, "Alfa", &cut).unwrap().blocked, Some("start"));
        assert_eq!(resize(&h, &r, "Alfa", &cut).unwrap_err().detail, "start");
        assert_eq!(start(), Some(("Alfa".to_string(), 3, 2)));
        // growing up and to the left moves it with the drawing; the rest of the choices stay
        assert_eq!(
            resize_plan(&h, &r, "Alfa", &Resize { left: 2, up: 1, ..Default::default() }).unwrap().blocked,
            None
        );
        resize(&h, &r, "Alfa", &Resize { left: 2, up: 1, ..Default::default() }).unwrap();
        assert_eq!(start(), Some(("Alfa".to_string(), 5, 3)));
        assert_eq!(crate::newgame::load(&h, &r).unwrap().money, Some(10));
        // another map changing does not touch it
        resize(&h, &r, "Beta", &Resize { left: 1, ..Default::default() }).unwrap();
        assert_eq!(start(), Some(("Alfa".to_string(), 5, 3)));
    }

    #[test]
    fn people_seen_from_the_neighbour_stay_with_their_map() {
        let (h, r) = fixture("copies");
        let f = Files { host: &h, root: &r };
        // Beta is to the right of Alfa, one tile lower; each shows one person of the other
        connect(&h, &r, "Alfa", "right", "Beta", 1).unwrap();
        let copy = |of: &str, id: &str, x: i64, y: i64| json!({"type": "clone", "target_map": of, "target_local_id": id, "x": x, "y": y});
        let mut alfa = f.json(&Files::map_rel("Alfa")).unwrap();
        alfa["object_events"] = json!([{"local_id": "FOO", "x": 3, "y": 1}, copy("MAP_BETA", "BAR", 4, 1)]);
        f.write_json(&Files::map_rel("Alfa"), &alfa).unwrap();
        let mut beta = f.json(&Files::map_rel("Beta")).unwrap();
        beta["object_events"] = json!([{"local_id": "BAR", "x": 0, "y": 0}, copy("MAP_ALFA", "FOO", -1, 0)]);
        f.write_json(&Files::map_rel("Beta"), &beta).unwrap();
        assert_eq!(stray_copies(&f), Vec::<String>::new());

        let spots = |map: &str| spots_of(&f.json(&Files::map_rel(map)).unwrap()["object_events"]);
        // nobody is cut: a copy stands outside the map
        let plan = resize(&h, &r, "Alfa", &Resize { left: 2, right: 3, up: 1, down: 0 }).unwrap();
        assert!(plan.people.is_empty());
        // Alfa's own person moves with the drawing; Beta's copy stays just beyond the new right edge
        assert_eq!(spots("Alfa"), [(5, 2), (9, 2)]);
        // and in Beta, the copy of Alfa's person is three columns further away
        assert_eq!(spots("Beta"), [(0, 0), (-4, 0)]);
        assert_eq!(stray_copies(&f), Vec::<String>::new());

        resize(&h, &r, "Beta", &Resize { left: 1, down: 2, ..Resize::default() }).unwrap();
        assert_eq!((spots("Alfa"), spots("Beta")), (vec![(5, 2), (10, 2)], vec![(1, 0), (-4, 0)]));
        assert_eq!(stray_copies(&f), Vec::<String>::new());
        resize(&h, &r, "Alfa", &Resize { left: -2, right: -3, up: -1, down: 0 }).unwrap();
        resize(&h, &r, "Beta", &Resize { left: -1, down: -2, ..Resize::default() }).unwrap();
        assert_eq!((spots("Alfa"), spots("Beta")), (vec![(3, 1), (4, 1)], vec![(0, 0), (-1, 0)]));
    }

    /// A copy of the maps of a real checkout, to change it at will:
    /// FORGE_TEST_DECOMP=/path/to/pokeemerald-expansion (the checkout itself is only read).
    pub(crate) fn real_copy(tag: &str) -> Option<(Host, String)> {
        let from = std::path::PathBuf::from(std::env::var("FORGE_TEST_DECOMP").ok()?);
        let dir = std::env::temp_dir().join(format!("forge_real_{tag}_{}", std::process::id()));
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
        for part in ["data/maps", "data/layouts"] {
            copy(&from.join(part), &dir.join(part));
        }
        for file in [HEAL_LOCATIONS, EVENT_SCRIPTS] {
            fs::create_dir_all(dir.join(file).parent().unwrap()).unwrap();
            std::fs::copy(from.join(file), dir.join(file)).unwrap();
        }
        Some((Host::Native, dir.to_str().unwrap().to_string()))
    }

    #[test]
    fn real_maps_change_size_and_come_back() {
        let Some((h, r)) = real_copy("resize") else { return };
        let f = Files { host: &h, root: &r };
        let start = all_maps(&f).unwrap();
        let layouts = f.json(LAYOUTS).unwrap();
        assert_eq!(stray_copies(&f), Vec::<String>::new());
        let shared = |m: &Value| start.iter().filter(|(_, o)| o["layout"] == m["layout"]).count() > 1;
        // towns, routes and insides of both games, every map that shows a neighbour's
        // person or has one of its own shown, and one map of every forty
        let mut names: Vec<String> = [
            "LittlerootTown",
            "Route101",
            "PetalburgCity",
            "Route119",
            "PalletTown_Frlg",
            "Route1_Frlg",
            "LittlerootTown_BrendansHouse_1F",
        ]
        .map(String::from)
        .to_vec();
        for (n, m) in &start {
            for e in m["object_events"].as_array().into_iter().flatten().filter(|e| e["type"] == "clone") {
                let there = &start.iter().find(|(_, t)| t["id"] == e["target_map"]).unwrap().0;
                names.extend([n.clone(), there.clone()]);
            }
        }
        names.extend(start.iter().step_by(40).map(|(n, _)| n.clone()));
        names.sort();
        names.dedup();
        names.retain(|n| !shared(&start.iter().find(|(m, _)| m == n).unwrap().1));
        assert!(names.len() > 25, "{names:?}");

        let grow = Resize { up: 2, left: 3, right: 1, down: 2 };
        let back = Resize { up: -2, left: -3, right: -1, down: -2 };
        let spots = f.json(HEAL_LOCATIONS).unwrap();
        let mut done = 0;
        for name in &names {
            let m = &start.iter().find(|(n, _)| n == name).unwrap().1;
            let l = layout_of(&layouts, m["layout"].as_str().unwrap()).unwrap();
            let (w, ht) = (num(&l["width"]) as usize, num(&l["height"]) as usize);
            let rel = l["blockdata_filepath"].as_str().unwrap();
            let (bin, issues) = (f.read(rel).unwrap(), check_map(&h, &r, name).unwrap());
            let plan = resize_plan(&h, &r, name, &grow).unwrap();
            if matches!(plan.blocked, Some("too_big" | "dive")) {
                continue;
            }
            assert_eq!((plan.blocked, plan.people.len(), plan.removed.len()), (None, 0, 0), "{name}");
            resize(&h, &r, name, &grow).unwrap();
            done += 1;

            assert_eq!(size_of(&f, m["layout"].as_str().unwrap()), (w as i64 + 4, ht as i64 + 4), "{name}");
            let now = f.read(rel).unwrap();
            assert_eq!(now.len(), (w + 4) * (ht + 4) * 2, "{name}");
            for y in 0..ht {
                let (a, b) = (y * w * 2, ((y + 2) * (w + 4) + 3) * 2);
                assert_eq!(bin[a..a + w * 2], now[b..b + w * 2], "{name}, row {y}");
            }
            let after = f.json(&Files::map_rel(name)).unwrap();
            for (key, _) in EVENT_LISTS {
                let (was, is) =
                    (m[key].as_array().map_or(&[][..], |a| &a[..]), after[key].as_array().map_or(&[][..], |a| &a[..]));
                assert_eq!(was.len(), is.len(), "{name} {key}");
                for (a, b) in was.iter().zip(is) {
                    let (x, y) = (num(&a["x"]), num(&a["y"]));
                    if x >= 0 && y >= 0 && x < w as i64 && y < ht as i64 {
                        assert_eq!((num(&b["x"]), num(&b["y"])), (x + 3, y + 2), "{name} {key}");
                    }
                }
            }
            // doors, connections and the people seen from next door are as right as they were
            assert_eq!(check_map(&h, &r, name).unwrap(), issues, "{name}");
            assert_eq!(stray_copies(&f), Vec::<String>::new(), "{name}");
            let links = |v: &Value| v["connections"].as_array().cloned().unwrap_or_default();
            let turn = |c: &Value| if matches!(c["direction"].as_str(), Some("up" | "down")) { 3 } else { 2 };
            for (c, was) in links(&after).iter().zip(&links(m)).filter(|(c, _)| c["map"] != m["id"]) {
                assert_eq!(num(&c["offset"]) - num(&was["offset"]), turn(c), "{name}");
            }
            for (other, was_there) in
                start.iter().filter(|(n, o)| n != name && links(o).iter().any(|c| c["map"] == m["id"]))
            {
                let there = f.json(&Files::map_rel(other)).unwrap();
                for (c, was) in links(&there).iter().zip(&links(was_there)).filter(|(c, _)| c["map"] == m["id"]) {
                    assert_eq!(num(&c["offset"]) - num(&was["offset"]), -turn(c), "{name} from {other}");
                }
            }

            // and back: not one file is different from the game's
            resize(&h, &r, name, &back).unwrap();
            assert_eq!(f.read(rel).unwrap(), bin, "{name}");
        }
        assert!(done > 25, "{done}");
        // the sea over a place to dive only changes where nothing has to move
        let sea = |r2: Resize| resize_plan(&h, &r, "Route125", &r2).unwrap().blocked;
        assert_eq!(sea(Resize { left: 1, ..Resize::default() }), Some("dive"));
        assert_eq!(sea(Resize { up: -1, ..Resize::default() }), Some("dive"));
        assert_eq!(sea(Resize { right: 2, down: 1, ..Resize::default() }), None);
        assert_eq!(resize_plan(&h, &r, "Underwater_Route125", &grow).unwrap().blocked, Some("dive"));
        let end = all_maps(&f).unwrap();
        for ((name, a), (_, b)) in start.iter().zip(&end) {
            assert_eq!(a, b, "{name}");
        }
        assert_eq!((f.json(LAYOUTS).unwrap(), f.json(HEAL_LOCATIONS).unwrap()), (layouts, spots));
        println!("real maps resized and restored: {done}");
        let _ = fs::remove_dir_all(&r);
    }

    /// With `FORGE_TEST_DECOMP`: the engine carries the maps of two games, and a project has those of its own.
    #[test]
    fn a_real_project_has_the_maps_of_its_game_only() {
        let Some((h, r)) = real_copy("games") else { return };
        let f = Files { host: &h, root: &r };
        let every = all_maps(&f).unwrap().len();
        let list = || crate::map::list(&h, &r).unwrap();
        let of = |region: &str| list().iter().filter(|m| m.region.as_deref() == Some(region)).count();
        let free = |name: &str| name_free(&h, &r, name).unwrap();
        let like = |name: &str, template: &str| NewMap { template: template.into(), ..new(name) };
        let door = |map: &str| DoorEnd { map: map.into(), x: 1, y: 1, elevation: 0 };

        // Emerald, as a project without a manifest is.
        let hoenn = list().len();
        assert!(hoenn > 400 && of("REGION_HOENN") == hoenn, "{hoenn}");
        // Of the ways between the maps the game comes with, not one is told as wrong: every build looks at them all.
        assert_eq!(check(&h, &r).unwrap(), []);
        // A name that reads as a map of the game does, of either game, would give two maps the same `MAP_*`.
        assert!(free("PuebloAzahar") && !free("OldaleTownMart") && !free("PalletTown") && !free("Route101"));
        assert_eq!(create(&h, &r, &like("PalletTown", "LittlerootTown")).unwrap_err().code, "map_name_taken");
        // Kanto is not in this game: nothing is made from it, and nothing leads to it.
        assert_eq!(create(&h, &r, &like("PuebloRojo", "PalletTown_Frlg")).unwrap_err().code, "map_other_game");
        let (here, there) = (door("LittlerootTown"), door("PalletTown_Frlg"));
        assert_eq!(link_doors(&h, &r, &here, &there).unwrap_err().code, "map_other_game");
        assert_eq!(connect(&h, &r, "Route101", "left", "Route1_Frlg", 0).unwrap_err().code, "map_other_game");
        assert_eq!(all_maps(&f).unwrap().len(), every);

        // FireRed: the other half, and not one map is in both or in neither.
        play(&r, "firered");
        let kanto = list().len();
        assert!(kanto > 400 && of("REGION_KANTO") == kanto, "{kanto}");
        assert_eq!(hoenn + kanto, every);
        assert_eq!(check(&h, &r).unwrap(), []);
        assert_eq!(create(&h, &r, &like("PuebloVerde", "LittlerootTown")).unwrap_err().code, "map_other_game");
        // Its caves nearly fill their group: the maps that do not fit go to the next one, and can be walked into.
        let groups = f.json(GROUPS).unwrap();
        let group = |groups: &Value, name: &str| {
            let all = groups.as_object().unwrap();
            all.iter().find(|(k, g)| k.as_str() != "group_order" && exists_in(g, name)).map(|(k, _)| k.clone()).unwrap()
        };
        let caves = group(&groups, "MtMoon_1F_Frlg");
        let room = MOST_IN_GROUP - groups[caves.as_str()].as_array().unwrap().len();
        assert!(room < 10, "{caves}: {room}");
        for i in 0..=room {
            create(&h, &r, &like(&format!("CuevaNueva{i}"), "MtMoon_1F_Frlg")).unwrap();
        }
        let groups = f.json(GROUPS).unwrap();
        let last = format!("CuevaNueva{room}");
        assert_eq!(groups[caves.as_str()].as_array().unwrap().len(), MOST_IN_GROUP);
        assert_eq!(group(&groups, &last), format!("{caves}_2"));
        assert_eq!(groups["group_order"].as_array().unwrap().last(), Some(&json!(format!("{caves}_2"))));
        link_doors(&h, &r, &door("MtMoon_1F_Frlg"), &door(&last)).unwrap();
        connect(&h, &r, &last, "up", "CuevaNueva0", 0).unwrap();
        assert!(check_map(&h, &r, &last).unwrap().is_empty());
        assert_eq!(list().len(), kanto + room + 1);
        assert_eq!(check(&h, &r).unwrap(), []);
        let _ = fs::remove_dir_all(&r);
    }

    #[test]
    fn the_tiles_a_scene_starts_on_move_with_the_map_and_no_scene_is_cut_whole() {
        let (h, r) = fixture("scenetiles");
        let f = Files { host: &h, root: &r };
        let on = |tiles: &[(i64, i64)]| json!({ "kind": "tiles", "tiles": tiles.iter().map(|(x, y)| json!({ "x": x, "y": y })).collect::<Vec<_>>() });
        let tell = json!({ "kind": "tell", "texts": ["ab"] });
        // Alfa is 4×3: a line down its third column, a corner, and a scene on arriving. Beta has one that takes
        // the player to Alfa.
        let alfa = |corner: &[(i64, i64)], line: &[(i64, i64)]| {
            let scenes = json!({ "format": 1, "autos": [
                { "id": "linea", "when": on(line), "does": tell },
                { "id": "rincon", "name": "El rincón", "when": on(corner), "once": false, "does": tell },
                { "id": "llegada", "when": { "kind": "arrive" }, "does": tell },
            ]});
            f.write_json("forge/mapas/Alfa.json", &scenes).unwrap();
        };
        alfa(&[(3, 2)], &[(2, 0), (2, 1), (2, 2)]);
        let trip = json!({ "type": "warp", "map": "Alfa", "x": 1, "y": 1 });
        let beta = json!({ "format": 1, "autos": [{ "id": "viaje", "when": { "kind": "arrive" }, "scene": [trip] }] });
        f.write_json("forge/mapas/Beta.json", &beta).unwrap();
        let autos = |map: &str| f.json(&format!("forge/mapas/{map}.json")).unwrap()["autos"].clone();
        let starts = |n: usize| spots_of(&autos("Alfa")[n]["when"]["tiles"]);

        // The corner is all there is of «rincon»: cut, it would never start again. It is in the way, like a person,
        // and it is told by what its author calls it.
        for cut in [Resize { down: -1, ..Default::default() }, Resize { right: -1, ..Default::default() }] {
            let plan = resize_plan(&h, &r, "Alfa", &cut).unwrap();
            assert_eq!(plan.blocked, Some("people"));
            assert_eq!(plan.people, [Cut { kind: "scene", x: 3, y: 2, name: "El rincón".into() }]);
            assert_eq!(resize(&h, &r, "Alfa", &cut).unwrap_err().detail, "people");
        }
        assert_eq!((starts(0), starts(1)), (vec![(2, 0), (2, 1), (2, 2)], vec![(3, 2)]));

        // Growing to the left and up, every tile moves with the drawing, and so does the spot Beta's scene leads to.
        resize(&h, &r, "Alfa", &Resize { left: 2, up: 1, ..Default::default() }).unwrap();
        assert_eq!((starts(0), starts(1)), (vec![(4, 1), (4, 2), (4, 3)], vec![(5, 3)]));
        assert_eq!(spots_of(&autos("Beta")[0]["scene"]), [(3, 2)]);
        assert_eq!(
            autos("Alfa")[2],
            json!({ "id": "llegada", "when": { "kind": "arrive" }, "once": true, "does": tell, "scene": [] })
        );

        // A scene that keeps a tile only loses the others: the last row takes one of the line and one of the
        // corner's two, and nothing else changes place.
        alfa(&[(5, 3), (5, 0)], &[(4, 1), (4, 2), (4, 3)]);
        let cut = Resize { down: -1, ..Default::default() };
        let plan = resize_plan(&h, &r, "Alfa", &cut).unwrap();
        assert_eq!((plan.blocked, plan.people.len()), (None, 0));
        resize(&h, &r, "Alfa", &cut).unwrap();
        assert_eq!((starts(0), starts(1)), (vec![(4, 1), (4, 2)], vec![(5, 0)]));
        assert_eq!(spots_of(&autos("Beta")[0]["scene"]), [(3, 2)]);
    }

    #[test]
    fn a_real_shared_inside_gets_its_own_drawing_when_resized() {
        let Some((h, r)) = real_copy("resizeshared") else { return };
        let f = Files { host: &h, root: &r };
        let name = "OldaleTown_PokemonCenter_1F";
        let shared = f.read("data/layouts/PokemonCenter_1F/map.bin").unwrap();
        let others = all_maps(&f).unwrap();
        // its people are in the middle: the right side can grow, and the top row can go
        let plan = resize(&h, &r, name, &Resize { right: 3, down: 1, ..Resize::default() }).unwrap();
        assert_eq!((plan.width, plan.height, plan.moves_original), (17, 10, false));
        let m = f.json(&Files::map_rel(name)).unwrap();
        assert_ne!(m["layout"], "LAYOUT_POKEMON_CENTER_1F");
        assert_eq!(size_of(&f, m["layout"].as_str().unwrap()), (17, 10));
        assert_eq!(
            (size_of(&f, "LAYOUT_POKEMON_CENTER_1F"), f.read("data/layouts/PokemonCenter_1F/map.bin").unwrap()),
            ((14, 9), shared)
        );
        for ((n, a), (_, b)) in others.iter().zip(&all_maps(&f).unwrap()) {
            assert!(n == name || a == b, "{n}");
        }
        assert!(check_map(&h, &r, name).unwrap().is_empty());
        // cutting where the nurse stands is refused, and says who is there
        let cut = resize_plan(&h, &r, name, &Resize { up: -3, ..Resize::default() }).unwrap();
        assert_eq!(cut.blocked, Some("people"));
        assert!(cut.people.iter().all(|c| c.kind == "game_person") && !cut.people.is_empty());
        let _ = fs::remove_dir_all(&r);
    }
}
