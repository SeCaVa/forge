//! What a place is like: its name and the sign that says it on arriving, its music, its weather and what the player
//! can do there.
//!
//! All of it lives where the engine and Porymap keep it. A map says in its `map.json` which music and weather it has
//! and which place of the region it belongs to; the names of those places are a list of their own
//! (`src/data/region_map/region_map_sections.json`), shared by every map of the same town. So giving a map a name is
//! either writing over the one of its place, for all of its maps, or adding a place to the list for this one alone.
//! The picture of the sign goes by the place too, in a table of `src/map_name_popup.c`.
//!
//! What a map of the game had is kept the first time it is changed, so that it can go back to it ([`reset`]).

use crate::cover;
use crate::error::{ForgeError, Result};
use crate::fsx as fs;
use crate::host::Host;
use crate::map::{self, map_rel};
use crate::mapedit;
use crate::project::{game_of, Game};
use crate::scene::{self, Font};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashSet};
use std::ops::Range;

pub const FORMAT: u32 = 1;
const SECTIONS: &str = "src/data/region_map/region_map_sections.json";
const POPUP: &str = "src/map_name_popup.c";
const POPUP_CONFIG: &str = "include/config/overworld.h";
const PICTURES: &str = "graphics/map_popup";
/// What the maps and the places of the game had before Forge changed them.
const BEFORE: &str = "forge/lugares_original.json";
/// The places Forge adds to the list: `MAPSEC_FORGE_1`…
const OWN: &str = "MAPSEC_FORGE_";
/// Letters of the name of a place: the game keeps that much room for it (`MAP_NAME_LENGTH`).
pub const NAME_LENGTH: usize = 16;
/// Places the list can hold: a caught Pokémon keeps its own in one byte, whose last three values mean something
/// else, and the game counts one more, for no place at all.
const MOST: usize = 252;
/// The last place of FireRed's region: the engine tells the two regions apart by where a place is in the list.
const END_OF_KANTO: &str = "MAPSEC_SPECIAL_AREA";
/// Places whose name is not theirs: rooms to play with others, a boat, the secret bases.
const NAMELESS: [&str; 3] = ["MAPSEC_SECRET_BASE", "MAPSEC_DYNAMIC", END_OF_KANTO];
/// The weathers a person can choose. The engine has others for its own story.
const WEATHERS: [&str; 11] = [
    "WEATHER_SUNNY",
    "WEATHER_SHADE",
    "WEATHER_RAIN",
    "WEATHER_RAIN_THUNDERSTORM",
    "WEATHER_DOWNPOUR",
    "WEATHER_SNOW",
    "WEATHER_FOG_HORIZONTAL",
    "WEATHER_SANDSTORM",
    "WEATHER_VOLCANIC_ASH",
    "WEATHER_DROUGHT",
    "WEATHER_NONE",
];
/// What Forge changes of a `map.json`.
const SECTION: &str = "region_map_section";
const SIGN: &str = "show_map_name";
const MUSIC: &str = "music";
const WEATHER: &str = "weather";
const BIKE: &str = "allow_cycling";
const ESCAPE: &str = "allow_escaping";
const DARK: &str = "requires_flash";
const KEYS: [&str; 7] = [SECTION, SIGN, MUSIC, WEATHER, BIKE, ESCAPE, DARK];

/// Whether a map has the name or the music of the person's own, that may be taken away.
pub(crate) fn has_own(m: &Value) -> bool {
    let own = |key: &str, prefix: &str| m[key].as_str().is_some_and(|v| v.starts_with(prefix));
    own(SECTION, OWN) || own(MUSIC, crate::sound::own::PREFIX)
}

// ---------------------------------------------------------------- model

/// A name the person can choose for a map: the one of a place there is already.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Named {
    pub id: String,
    /// In Spanish also when the game is in English, like the rest of the interface.
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name_en: Option<String>,
    pub own: bool,
    /// The picture of its sign, when it is one of its own.
    pub frame: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct View {
    /// The name the sign says, as it is written in the game. Empty: the place has none of its own.
    pub name: String,
    /// The place the map belongs to.
    pub place: String,
    /// The other maps of the same place, by the name of their folder: they share its name and its sign.
    pub same: Vec<String>,
    /// The name comes out on arriving.
    pub sign: bool,
    /// The picture behind the name, and the ones there are. `None`: in this place the game always uses the same one.
    pub frame: Option<String>,
    pub frames: Vec<String>,
    /// The one a name of the person's starts with. `None`: it could not be chosen either.
    pub new_frame: Option<String>,
    /// The place of the game it stands at in the map of the region, for a place of the person's.
    pub near: Option<String>,
    pub music: String,
    pub weather: String,
    pub weathers: Vec<&'static str>,
    pub bike: bool,
    pub escape: bool,
    pub dark: bool,
    /// Something is not as the game had it.
    pub changed: bool,
    /// And that is the name of the place or its sign, that go back for all of its maps.
    pub place_changed: bool,
    pub places: Vec<Named>,
    /// Names of their own that still fit in the game.
    pub free: usize,
    pub name_length: usize,
}

/// How a place gets its name.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum NewName {
    /// The person writes it.
    Written {
        text: String,
        /// For all the maps of the same place. Otherwise only for this one, that becomes a place of its own.
        #[serde(default)]
        everywhere: bool,
    },
    /// The one of another place: the map becomes part of it.
    Of { place: String },
}

/// What to change. What is not said stays as it is.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Change {
    pub name: Option<NewName>,
    /// Where it stands in the map of the region: at this place of the game. Only for places of the person's.
    pub near: Option<String>,
    pub sign: Option<bool>,
    pub frame: Option<String>,
    pub music: Option<String>,
    pub weather: Option<String>,
    pub bike: Option<bool>,
    pub escape: Option<bool>,
    pub dark: Option<bool>,
}

/// What the game had before.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    format: u32,
    /// By the folder of the map, the values of its `map.json`. `null`: it did not say.
    maps: BTreeMap<String, BTreeMap<String, Value>>,
    /// By the place, the name it had and the picture of its sign.
    names: BTreeMap<String, String>,
    frames: BTreeMap<String, String>,
}

impl Kept {
    fn nothing(&self) -> bool {
        self.maps.is_empty() && self.names.is_empty() && self.frames.is_empty()
    }
}

fn bad(rel: &str, e: impl std::fmt::Display) -> ForgeError {
    ForgeError::new("place_file", format!("{rel}: {e}"))
}

// ---------------------------------------------------------------- the engine's files

/// The parts of the engine that say what the places are like.
struct Book<'a> {
    host: &'a Host,
    root: &'a str,
    game: Game,
    /// The list of places.
    list: Value,
    /// The code that draws the sign, where the table of its pictures is. `None`: this engine draws it another way.
    popup: Option<String>,
    kept: Kept,
}

impl<'a> Book<'a> {
    fn open(host: &'a Host, root: &'a str) -> Result<Book<'a>> {
        let read = |rel: &str| fs::read(host.file(root, rel)).map_err(|e| bad(rel, e));
        let list: Value = serde_json::from_slice(&read(SECTIONS)?).map_err(|e| bad(SECTIONS, e))?;
        if !list["map_sections"].is_array() {
            return Err(bad(SECTIONS, "map_sections"));
        }
        let text = |rel: &str| fs::read_to_string(host.file(root, rel)).ok();
        // The other signs the engine can draw, wide and with the hour, have one picture for every place.
        let of_places = text(POPUP_CONFIG).is_some_and(|t| {
            t.lines().any(|l| l.split_whitespace().take(3).eq(["#define", "OW_POPUP_GENERATION", "GEN_3"]))
        });
        let popup = text(POPUP).filter(|t| of_places && table(t).is_some());
        let kept = match fs::read(host.file(root, BEFORE)) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(|e| bad(BEFORE, e))?,
            Err(e) if fs::absent(&e) => Kept::default(),
            Err(e) => return Err(bad(BEFORE, e)),
        };
        Ok(Book { host, root, game: game_of(host, root), list, popup, kept })
    }

    fn write(&self, rel: &str, text: &str) -> Result<()> {
        let path = self.host.file(self.root, rel);
        // An unchanged file keeps its date, and `make` does not do again what comes out of it.
        if fs::read_to_string(&path).ok().as_deref() == Some(text) {
            return Ok(());
        }
        fs::write(path, text).map_err(|e| bad(rel, e))
    }

    fn write_json(&self, rel: &str, v: &impl Serialize) -> Result<()> {
        self.write(rel, &(serde_json::to_string_pretty(v)? + "\n"))
    }

    fn map(&self, name: &str) -> Result<Value> {
        let rel = map_rel(name);
        let bytes = fs::read(self.host.file(self.root, &rel)).map_err(|e| bad(&rel, e))?;
        serde_json::from_slice(&bytes).map_err(|e| bad(&rel, e))
    }

    fn all(&self) -> &[Value] {
        self.list["map_sections"].as_array().map_or(&[], Vec::as_slice)
    }

    fn all_mut(&mut self) -> &mut Vec<Value> {
        self.list["map_sections"].as_array_mut().expect("looked at when it was opened")
    }

    fn find(&self, place: &str) -> Option<&Value> {
        self.all().iter().find(|s| s["id"] == place)
    }

    /// The name of a place, if it is one the person can change or choose.
    fn name(&self, place: &str) -> Option<&str> {
        let name = self.find(place)?["name"].as_str()?;
        (!NAMELESS.contains(&place) && !name.contains(['{', '\\'])).then_some(name)
    }

    /// The picture of the sign of a place, if it can have one of its own.
    fn frame(&self, place: &str) -> Option<String> {
        let popup = self.popup.as_deref()?;
        match line(popup, place) {
            Some(at) => popup[at].split_once(THEME)?.1.split(',').next().map(|t| t.trim().to_lowercase()),
            None => self.framed(place).then(|| self.frames().swap_remove(0)),
        }
    }

    /// Whether the table of pictures has a place for this one: Kanto's are not in it.
    fn framed(&self, place: &str) -> bool {
        self.popup.as_deref().is_some_and(|p| line(p, place).is_some())
            || (self.popup.is_some() && self.game == Game::Emerald && place.starts_with(OWN))
    }

    /// The pictures there are, in the engine's order: the first one is the one of whoever says nothing.
    fn frames(&self) -> Vec<String> {
        let popup = self.popup.as_deref().unwrap_or_default();
        let body = popup.split_once("enum MapPopUp_Themes\n{").and_then(|(_, rest)| rest.split_once('}'));
        let named = body.map_or("", |(body, _)| body).split(',').filter_map(|w| w.trim().strip_prefix(THEME));
        named.map(str::to_lowercase).collect()
    }

    fn set_frame(&mut self, place: &str, frame: &str) -> Result<()> {
        let had = self.frame(place);
        if had.as_deref() == Some(frame) {
            return Ok(());
        }
        let (Some(had), true) = (had, self.frames().iter().any(|f| f == frame)) else {
            return Err(ForgeError::new("place_bad", format!("{place}: {frame}")));
        };
        if !place.starts_with(OWN) {
            if self.kept.frames.get(place).is_some_and(|before| before == frame) {
                self.kept.frames.remove(place);
            } else {
                self.kept.frames.entry(place.to_string()).or_insert(had);
            }
        }
        self.write_frame(place, Some(frame));
        Ok(())
    }

    /// Writes the line of a place in the table of pictures, or takes away the one of a place of the person's.
    fn write_frame(&mut self, place: &str, frame: Option<&str>) {
        let Some(popup) = &mut self.popup else { return };
        let new = |label: &str, frame: &str| format!("    [{label}] = {THEME}{},\n", frame.to_uppercase());
        match (line(popup, place), frame) {
            (Some(at), Some(frame)) => {
                let label = popup[at.clone()].trim_start().trim_start_matches('[').split(']').next().unwrap_or(place);
                let new = new(label, frame);
                popup.replace_range(at, &new);
            }
            (Some(at), None) => popup.replace_range(at, ""),
            (None, Some(frame)) => {
                if let Some(at) = table(popup) {
                    popup.insert_str(at.end, &new(&format!("{place} - KANTO_MAPSEC_COUNT"), frame));
                }
            }
            (None, None) => {}
        }
    }

    /// The place of the person's for a new name: one that no map uses any more, or one more at the end of its
    /// region. The ones there are never move: a caught Pokémon remembers its place by the number.
    fn add(&mut self, name: &str, at: &Value, used: &HashSet<String>) -> Result<String> {
        let idle = self.all().iter().filter_map(|s| s["id"].as_str());
        let idle = idle.filter(|id| id.starts_with(OWN) && !used.contains(*id)).map(str::to_string).next();
        let id = match idle {
            Some(id) => {
                // The picture of the name it had is not the one of the new name.
                self.write_frame(&id, None);
                id
            }
            None => {
                if self.all().len() >= MOST {
                    return Err(ForgeError::new("place_full", MOST.to_string()));
                }
                let taken = self.all().iter().filter_map(|s| s["id"].as_str()?.strip_prefix(OWN)?.parse::<u32>().ok());
                let id = format!("{OWN}{}", taken.max().unwrap_or(0) + 1);
                let end = match self.game {
                    Game::Firered => self.all().iter().position(|s| s["id"] == END_OF_KANTO),
                    Game::Emerald => None,
                };
                let end = end.unwrap_or(self.all().len());
                self.all_mut().insert(end, json!({ "id": id }));
                id
            }
        };
        self.stand(&id, name, at);
        Ok(id)
    }

    /// Writes a place of the person's: its name and where it stands in the map of the region.
    fn stand(&mut self, id: &str, name: &str, at: &Value) {
        let mut new = json!({ "id": id, "name": name });
        for key in ["x", "y", "width", "height"] {
            if let Some(n) = at.get(key) {
                new[key] = n.clone();
            }
        }
        if let Some(s) = self.all_mut().iter_mut().find(|s| s["id"] == id) {
            *s = new;
        }
    }

    fn rename(&mut self, place: &str, name: &str) {
        let had = self.name(place).unwrap_or_default().to_string();
        if !place.starts_with(OWN) {
            if self.kept.names.get(place).is_some_and(|before| before == name) {
                self.kept.names.remove(place);
            } else if had != name {
                self.kept.names.entry(place.to_string()).or_insert(had);
            }
        }
        if let Some(s) = self.all_mut().iter_mut().find(|s| s["id"] == place) {
            s["name"] = json!(name);
        }
    }

    /// Takes away the last places of the person's that no map uses. One in the middle stays, for the numbers of the
    /// rest, until it gets another name.
    fn tidy(&mut self, used: &HashSet<String>) {
        loop {
            let last = self.all().iter().rposition(|s| s["id"].as_str().is_some_and(|id| id.starts_with(OWN)));
            let Some(last) = last else { return };
            let id = self.all()[last]["id"].as_str().unwrap_or_default().to_string();
            if used.contains(&id) {
                return;
            }
            self.write_frame(&id, None);
            self.all_mut().remove(last);
        }
    }

    fn save(&self) -> Result<()> {
        if !self.kept.nothing() || fs::exists(self.host.file(self.root, BEFORE)) {
            // First what was there, so it is never lost.
            self.write_json(BEFORE, &Kept { format: FORMAT, ..self.kept.clone() })?;
        }
        self.write_json(SECTIONS, &self.list)?;
        match &self.popup {
            Some(popup) => self.write(POPUP, popup),
            None => Ok(()),
        }
    }
}

const THEME: &str = "MAPPOPUP_THEME_";

/// The lines of the table that says the picture of each place, without its braces.
fn table(popup: &str) -> Option<Range<usize>> {
    let start = popup.find("static const u8 sMapSectionToThemeId[")?;
    let start = start + popup[start..].find("\n{\n")? + "\n{\n".len();
    Some(start..start + popup[start..].find("\n};")? + 1)
}

/// The line of a place in that table.
fn line(popup: &str, place: &str) -> Option<Range<usize>> {
    let table = table(popup)?;
    let mut at = table.start;
    for l in popup[table].split_inclusive('\n') {
        let label = l.trim_start().strip_prefix('[').and_then(|l| l.split([' ', ']']).next());
        if label == Some(place) && l.contains(THEME) {
            return Some(at..at + l.len());
        }
        at += l.len();
    }
    None
}

/// The places the maps belong to, with `map` as it is going to be.
fn used(maps: &[(String, Value)], map: &str, place: &str) -> HashSet<String> {
    let others = maps.iter().filter(|(n, _)| n != map).filter_map(|(_, m)| m[SECTION].as_str());
    others.chain([place]).map(str::to_string).collect()
}

// ---------------------------------------------------------------- the calls

pub fn view(host: &Host, root: &str, map: &str) -> Result<View> {
    let b = Book::open(host, root)?;
    let m = b.map(map)?;
    let place = m[SECTION].as_str().unwrap_or_default().to_string();
    let named = b.name(&place).is_some();
    let maps = mapedit::every_map(host, root)?;
    let same = maps.iter().filter(|(n, other)| named && n != map && other[SECTION] == place.as_str());
    let same = same.filter(|(_, other)| b.game.has(other)).map(|(n, _)| n.clone()).collect();
    let shown = map::place_names(host, root)?;
    let places = b.all().iter().filter_map(|s| s["id"].as_str()).filter(|id| b.name(id).is_some());
    // The other region's places are of no use here, as its maps are not.
    let kanto = b.all().iter().position(|s| s["id"] == "MAPSEC_PALLET_TOWN");
    let kanto = kanto.zip(b.all().iter().position(|s| s["id"] == END_OF_KANTO)).map(|(a, z)| a..z);
    let here = |id: &str| {
        let at = b.all().iter().position(|s| s["id"] == id);
        kanto.as_ref().zip(at).is_none_or(|(k, at)| k.contains(&at) == (b.game == Game::Firered))
    };
    let places = places.filter(|id| here(id)).map(|id| {
        let [name, name_en] = shown.get(id).cloned().unwrap_or_default();
        Named {
            id: id.to_string(),
            name_en: Some(name_en).filter(|en| *en != name),
            name,
            own: id.starts_with(OWN),
            frame: b.frame(id),
        }
    });
    let stands = |s: &Value| ["x", "y", "width", "height"].map(|k| s[k].as_i64());
    let near = b.find(&place).filter(|_| place.starts_with(OWN)).map(stands).and_then(|at| {
        let mut game = b.all().iter().filter(|s| s["id"].as_str().is_some_and(|id| !id.starts_with(OWN) && here(id)));
        game.find(|s| at[0].is_some() && stands(s) == at).and_then(|s| Some(s["id"].as_str()?.to_string()))
    });
    let flag = |key: &str| m[key].as_bool().unwrap_or(false);
    let text = |key: &str| m[key].as_str().unwrap_or_default().to_string();
    let place_changed = b.kept.names.contains_key(&place) || b.kept.frames.contains_key(&place);
    Ok(View {
        name: b.name(&place).unwrap_or_default().to_string(),
        same,
        sign: flag(SIGN),
        frame: b.frame(&place),
        frames: b.frames(),
        new_frame: if b.framed(OWN) { b.frames().into_iter().next() } else { None },
        near,
        music: text(MUSIC),
        weather: text(WEATHER),
        weathers: WEATHERS.to_vec(),
        bike: flag(BIKE),
        escape: flag(ESCAPE),
        dark: flag(DARK),
        changed: b.kept.maps.contains_key(map) || place_changed,
        place_changed,
        places: places.collect(),
        free: MOST - b.all().len().min(MOST),
        name_length: NAME_LENGTH,
        place,
    })
}

/// The name as it goes in the engine's list, if the game can write it.
fn written(host: &Host, root: &str, text: &str) -> Result<String> {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let wrong = |what: String| Err(ForgeError::new("place_name", what));
    if text.is_empty() || text.chars().count() > NAME_LENGTH {
        return wrong(format!("{}/{NAME_LENGTH}", text.chars().count()));
    }
    let made = scene::escape(&text);
    if let Some(c) = Font::load(host, root)?.unsupported(&text).or(made.chars().find(|c| "{}\\$\"".contains(*c))) {
        return wrong(format!("«{c}»"));
    }
    Ok(made)
}

/// Changes what a place is like, and nothing that is not said.
pub fn save(host: &Host, root: &str, map: &str, change: &Change) -> Result<()> {
    fs::together(host, root, || {
        let mut b = Book::open(host, root)?;
        let mut m = b.map(map)?;
        let before = m.clone();
        let maps = mapedit::every_map(host, root)?;
        let mut place = m[SECTION].as_str().unwrap_or_default().to_string();
        let wrong = |what: &str| Err(ForgeError::new("place_bad", what.to_string()));

        match &change.name {
            Some(NewName::Of { place: other }) => {
                if b.name(other).is_none() {
                    return wrong(other);
                }
                place = other.clone();
            }
            Some(NewName::Written { text, everywhere }) => {
                let text = written(host, root, text)?;
                let mut others = maps.iter().filter(|(n, other)| n != map && b.game.has(other));
                let shared = others.any(|(_, other)| other[SECTION] == place.as_str());
                if b.name(&place) == Some(&text) {
                    // As it was.
                } else if b.name(&place).is_some() && (*everywhere || !shared) {
                    b.rename(&place, &text);
                } else {
                    let at = b.find(&place).cloned().unwrap_or_default();
                    place = b.add(&text, &at, &used(&maps, map, &place))?;
                }
            }
            None => {}
        }
        if let Some(near) = &change.near {
            let (Some(at), true) = (b.find(near).cloned(), place.starts_with(OWN)) else { return wrong(near) };
            let name = b.name(&place).unwrap_or_default().to_string();
            b.stand(&place, &name, &at);
        }
        if let Some(frame) = &change.frame {
            b.set_frame(&place, frame)?;
        }
        if place != before[SECTION].as_str().unwrap_or_default() {
            m[SECTION] = json!(place);
        }
        let constant = |s: &str, prefix: &str| {
            s.starts_with(prefix) && s.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
        };
        if let Some(music) = &change.music {
            if !constant(music, "MUS_") {
                return wrong(music);
            }
            m[MUSIC] = json!(music);
        }
        if let Some(weather) = &change.weather {
            if !WEATHERS.contains(&weather.as_str()) && before[WEATHER] != weather.as_str() {
                return wrong(weather);
            }
            m[WEATHER] = json!(weather);
        }
        for (key, value) in [(SIGN, change.sign), (BIKE, change.bike), (ESCAPE, change.escape), (DARK, change.dark)] {
            if let Some(value) = value {
                m[key] = json!(value);
            }
        }

        // A map of the person's has nothing to go back to.
        if !mapedit::made_with_forge(host, root).contains(map) {
            let kept = b.kept.maps.entry(map.to_string()).or_default();
            for key in KEYS {
                if m[key] != before[key] {
                    kept.entry(key.to_string()).or_insert(before[key].clone());
                }
                if kept.get(key).is_some_and(|had| *had == m[key]) {
                    kept.remove(key);
                }
            }
            if kept.is_empty() {
                b.kept.maps.remove(map);
            }
        }
        b.tidy(&used(&maps, map, &place));
        b.save()?;
        b.write_json(&map_rel(map), &m)
    })
}

/// Leaves a map of the game, and the place it belongs to, as they came.
pub fn reset(host: &Host, root: &str, map: &str) -> Result<()> {
    fs::together(host, root, || {
        let mut b = Book::open(host, root)?;
        let mut m = b.map(map)?;
        for (key, had) in b.kept.maps.remove(map).unwrap_or_default() {
            match had {
                Value::Null => {
                    m.as_object_mut().and_then(|o| o.shift_remove(&key));
                }
                had => m[key.as_str()] = had,
            }
        }
        let place = m[SECTION].as_str().unwrap_or_default().to_string();
        if let Some(name) = b.kept.names.get(&place).cloned() {
            b.rename(&place, &name);
        }
        if let Some(frame) = b.kept.frames.get(&place).cloned() {
            b.set_frame(&place, &frame)?;
        }
        b.tidy(&used(&mapedit::every_map(host, root)?, map, &place));
        b.save()?;
        b.write_json(&map_rel(map), &m)
    })
}

/// A map of the person's that has been taken away: the name it had for itself alone is nobody's.
pub(crate) fn forget_map(host: &Host, root: &str, map: &str) -> Result<()> {
    if !fs::exists(host.file(root, SECTIONS)) {
        return Ok(());
    }
    fs::together(host, root, || {
        let mut b = Book::open(host, root)?;
        b.kept.maps.remove(map);
        let maps = mapedit::every_map(host, root)?;
        b.tidy(&maps.iter().filter_map(|(_, m)| m[SECTION].as_str()).map(str::to_string).collect());
        b.save()
    })
}

/// A song of the person's that is no longer there. The places that had it get back the one they came with, and the
/// person's own, that came with none, are left in silence.
pub(crate) fn forget_song(host: &Host, root: &str, song: &str) -> Result<()> {
    let maps = mapedit::every_map(host, root)?;
    let mut asking = maps.into_iter().filter(|(_, m)| m[MUSIC] == song).peekable();
    if asking.peek().is_none() {
        return Ok(());
    }
    let mut b = Book::open(host, root)?;
    for (map, mut m) in asking {
        let kept = b.kept.maps.get_mut(&map);
        m[MUSIC] = kept.and_then(|k| k.remove(MUSIC)).filter(|had| !had.is_null()).unwrap_or(json!("MUS_NONE"));
        b.write_json(&map_rel(&map), &m)?;
    }
    b.kept.maps.retain(|_, kept| !kept.is_empty());
    b.save()
}

// ---------------------------------------------------------------- the sign

/// Room of the sign for the name, and the frame around it, in tiles of eight pixels.
const INSIDE: (usize, usize) = (80, 24);
const AROUND: (usize, usize) = (96, 40);
/// The letters the game tries, from the widest: the first ones the name fits in with.
const LETTERS: [(&str, &str); 3] = [
    ("Normal", "graphics/fonts/latin_normal.png"),
    ("Narrow", "graphics/fonts/latin_narrow.png"),
    ("Narrower", "graphics/fonts/latin_narrower.png"),
];

/// Where each tile of the picture of the frame goes, the way the engine places them: the row above, the two sides
/// from top to bottom, and the row below.
fn around(tile: usize) -> (usize, usize) {
    match tile {
        0..=11 => (tile, 0),
        12..=17 => ((tile - 12) % 2 * 11, 1 + (tile - 12) / 2),
        _ => (tile - 18, 4),
    }
}

/// The sign that says a name, drawn with the project's own pictures and letters. An error if the game cannot write it.
pub fn sign(host: &Host, root: &str, text: &str, frame: &str) -> Result<Vec<u8>> {
    let read = |rel: &str| fs::read(host.file(root, rel)).map_err(|e| bad(rel, e));
    let picture = |rel: String| cover::read_indexed(&read(&rel)?, &rel).map_err(|e| bad(&rel, e.detail));
    if !frame.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()) {
        return Err(ForgeError::new("place_bad", frame));
    }
    written(host, root, text)?;
    let inside = picture(format!("{PICTURES}/{frame}.png"))?;
    let outline = picture(format!("{PICTURES}/{frame}_outline.png"))?;
    let mut px = vec![0u8; AROUND.0 * AROUND.1];
    for (i, &n) in outline.px.iter().enumerate() {
        let (x, y) = (i % outline.w, i / outline.w);
        let (left, top) = around(y / 8 * (outline.w / 8) + x / 8);
        if let Some(p) = px.get_mut((top * 8 + y % 8) * AROUND.0 + left * 8 + x % 8) {
            *p = n;
        }
    }
    for y in 0..INSIDE.1 {
        for x in 0..INSIDE.0 {
            px[(y + 8) * AROUND.0 + x + 8] = inside.px.get(y * inside.w + x).copied().unwrap_or(0);
        }
    }
    let mut letters = None;
    for (kind, sheet) in LETTERS {
        let font = Font::of(host, root, kind)?;
        let width = font.measure(text) as usize;
        letters = Some((font, sheet, width));
        if width <= INSIDE.0 {
            break;
        }
    }
    if let Some((font, sheet, width)) = letters {
        let sheet = picture(sheet.to_string())?;
        let mut x = INSIDE.0.saturating_sub(width) / 2;
        for (code, wide) in text.chars().filter_map(|c| font.glyph(c)) {
            let (cx, cy) = (usize::from(code % 16) * 16, usize::from(code / 16) * 16);
            for (gx, gy) in (0..16).flat_map(|gy| (0..(wide as usize).min(16)).map(move |gx| (gx, gy))) {
                // The colours of the letters in the list of the sign: the second one, and the third for the shadow.
                let ink = match sheet.px.get((cy + gy) * sheet.w + cx + gx) {
                    Some(1) => 2,
                    Some(2) => 3,
                    _ => continue,
                };
                if x + gx < INSIDE.0 {
                    px[(gy + 3 + 8) * AROUND.0 + x + gx + 8] = ink;
                }
            }
            x += wide as usize;
        }
    }
    let rgba = px.iter().flat_map(|&n| {
        let c = outline.colours.get(usize::from(n)).copied().unwrap_or_default().map(|v| v >> 3);
        let [r, g, b] = cover::shown(c);
        // The first colour of the list is the see-through one.
        [r, g, b, if n == 0 { 0 } else { 255 }]
    });
    cover::write_rgba(&rgba.collect::<Vec<_>>(), AROUND.0, AROUND.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::{Path, PathBuf};

    fn engine() -> Option<PathBuf> {
        std::env::var("FORGE_TEST_DECOMP").ok().map(PathBuf::from)
    }

    /// The parts of the real engine this module reads and writes, as a project of `game`.
    fn project(game: Game) -> Option<(Host, String)> {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let from = engine()?;
        let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let to = std::env::temp_dir().join(format!("forge-lugares-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&to);
        let copy = |rel: &str| {
            std::fs::create_dir_all(to.join(rel).parent().unwrap()).unwrap();
            std::fs::copy(from.join(rel), to.join(rel)).unwrap();
        };
        for rel in [SECTIONS, POPUP, POPUP_CONFIG, "data/maps/map_groups.json", "charmap.txt", "src/fonts.c"] {
            copy(rel);
        }
        for map in std::fs::read_dir(from.join("data/maps")).unwrap() {
            let rel = map_rel(&map.unwrap().file_name().to_string_lossy());
            if from.join(&rel).exists() {
                copy(&rel);
            }
        }
        let manifest = json!({ "format": 1, "name": "Prueba", "game": game, "engine": { "repo": "", "tag": "" } });
        std::fs::create_dir_all(to.join("forge")).unwrap();
        std::fs::write(to.join("forge/proyecto.json"), manifest.to_string()).unwrap();
        Some((Host::Native, to.to_string_lossy().to_string()))
    }

    fn text(root: &str, rel: &str) -> String {
        std::fs::read_to_string(Path::new(root).join(rel)).unwrap()
    }

    fn ids(root: &str) -> Vec<String> {
        let list: Value = serde_json::from_str(&text(root, SECTIONS)).unwrap();
        list["map_sections"].as_array().unwrap().iter().map(|s| s["id"].as_str().unwrap().to_string()).collect()
    }

    fn write(text: &str, everywhere: bool) -> Option<NewName> {
        Some(NewName::Written { text: text.into(), everywhere })
    }

    #[test]
    fn the_table_of_pictures_is_read_and_written_line_by_line() {
        let popup = "static const u8 sMapSectionToThemeId[N] =\n{\n    [MAPSEC_A] = MAPPOPUP_THEME_WOOD,\n    [MAPSEC_AB - KANTO_MAPSEC_COUNT] = MAPPOPUP_THEME_STONE,\n};\nstatic const u8 other[] =\n{\n    [MAPSEC_A] = MAPPOPUP_THEME_BW_DEFAULT,\n};\n";
        assert_eq!(&popup[line(popup, "MAPSEC_A").unwrap()], "    [MAPSEC_A] = MAPPOPUP_THEME_WOOD,\n");
        assert!(popup[line(popup, "MAPSEC_AB").unwrap()].ends_with("_STONE,\n"));
        assert!(line(popup, "MAPSEC_B").is_none() && line("nada", "MAPSEC_A").is_none());
    }

    /// The tiles of the frame go round the sign once and leave no hole.
    #[test]
    fn the_frame_goes_all_the_way_round() {
        let places: HashSet<_> = (0..30).map(around).collect();
        let border = (0..5).flat_map(|y| (0..12).map(move |x| (x, y)));
        assert_eq!(places, border.filter(|&(x, y)| x == 0 || x == 11 || y == 0 || y == 4).collect());
    }

    #[test]
    fn a_name_for_all_the_maps_of_a_place_or_for_one() {
        let Some((host, root)) = project(Game::Emerald) else { return };
        let see = |map: &str| view(&host, &root, map).unwrap();
        let change = |map: &str, c: Change| save(&host, &root, map, &c).unwrap();
        let files = [SECTIONS, POPUP, "data/maps/LittlerootTown/map.json", "data/maps/Route101/map.json"];
        let first = files.map(|rel| text(&root, rel));
        let came = |root: &str| files.map(|rel| text(root, rel)) == first;

        let v = see("LittlerootTown");
        assert!(v.sign && !v.changed && v.same.iter().any(|m| m == "LittlerootTown_BrendansHouse_1F"));
        assert_eq!((v.place.as_str(), v.frame.as_deref(), v.free), ("MAPSEC_LITTLEROOT_TOWN", Some("wood"), 43));
        assert_eq!(v.frames, ["wood", "marble", "stone", "brick", "underwater", "stone2"]);
        assert!(v.places.iter().any(|p| p.id == "MAPSEC_LITTLEROOT_TOWN" && p.name == "Villa Raíz" && !p.own));
        assert!(v.places.iter().all(|p| !p.name.is_empty() && p.id != "MAPSEC_PALLET_TOWN"));
        let (game_name, near) = (v.name.clone(), v.near);
        assert!(near.is_none());

        // For everybody: the place gets the name, and no other is made.
        change("LittlerootTown", Change { name: write("Pueblo Ascua", true), ..Default::default() });
        assert_eq!((see("LittlerootTown").name.as_str(), ids(&root).len()), ("Pueblo Ascua", 209));
        assert_eq!(see("LittlerootTown_BrendansHouse_1F").name, "Pueblo Ascua");
        assert!(see("LittlerootTown").changed && text(&root, files[2]) == first[2]);
        // The same name again changes nothing, and the one of the game leaves no trace.
        change("LittlerootTown", Change { name: write(" Pueblo  Ascua ", false), ..Default::default() });
        assert_eq!(ids(&root).len(), 209);
        change("LittlerootTown", Change { name: write(&game_name, true), ..Default::default() });
        assert!(came(&root) && !see("LittlerootTown").changed);

        // For the town alone: a place of its own, that stands where the town did.
        let marble = Some("marble".to_string());
        change(
            "LittlerootTown",
            Change { name: write("Pueblo Ñandú", false), frame: marble.clone(), ..Default::default() },
        );
        let v = see("LittlerootTown");
        assert_eq!((v.name.as_str(), v.frame, v.free), ("Pueblo Ñandú", marble, 42));
        assert_eq!(v.near.as_deref(), Some("MAPSEC_LITTLEROOT_TOWN"));
        assert!(v.same.is_empty() && v.places.iter().any(|p| p.own && p.name == "Pueblo Ñandú"));
        assert_eq!(ids(&root).last().unwrap(), "MAPSEC_FORGE_1");
        assert!(text(&root, POPUP).contains(
            "    [MAPSEC_TRAINER_HILL - KANTO_MAPSEC_COUNT] = MAPPOPUP_THEME_MARBLE,\n    [MAPSEC_FORGE_1 - KANTO_MAPSEC_COUNT] = MAPPOPUP_THEME_MARBLE,\n};"
        ));
        let house = see("LittlerootTown_BrendansHouse_1F");
        assert_eq!((house.name.as_str(), house.frame.as_deref()), (game_name.as_str(), Some("wood")));
        // The house joins it, and the name changes for both.
        change(
            "LittlerootTown_BrendansHouse_1F",
            Change { name: Some(NewName::Of { place: "MAPSEC_FORGE_1".into() }), ..Default::default() },
        );
        change("LittlerootTown", Change { name: write("Pueblo Roca", true), ..Default::default() });
        assert_eq!(see("LittlerootTown_BrendansHouse_1F").name, "Pueblo Roca");
        // It can stand somewhere else in the region.
        let near = Some("MAPSEC_PETALBURG_CITY".to_string());
        change("LittlerootTown", Change { near: near.clone(), ..Default::default() });
        assert_eq!((see("LittlerootTown").near, see("LittlerootTown").name.as_str()), (near, "Pueblo Roca"));

        // Another one more. The one nobody uses in the middle keeps its number until there is a name for it.
        change("Route101", Change { name: write("Senda Uno", false), ..Default::default() });
        assert_eq!(see("Route101").name, "Senda Uno");
        change("Route102", Change { name: write("Senda Dos", false), ..Default::default() });
        for map in ["LittlerootTown", "LittlerootTown_BrendansHouse_1F"] {
            reset(&host, &root, map).unwrap();
        }
        assert_eq!(ids(&root).len(), 209 + see("Route102").places.iter().filter(|p| p.own).count());
        change("OldaleTown_Mart", Change { name: write("Bazar", false), ..Default::default() });
        assert_eq!(
            (see("OldaleTown_Mart").place.as_str(), see("OldaleTown_Mart").frame),
            ("MAPSEC_FORGE_1", Some("wood".into()))
        );
        for map in ["Route101", "Route102", "OldaleTown_Mart"] {
            reset(&host, &root, map).unwrap();
        }
        assert!(came(&root));
        assert!(serde_json::from_str::<Kept>(&text(&root, BEFORE)).unwrap().nothing());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn the_sign_the_music_the_weather_and_the_rest() {
        let Some((host, root)) = project(Game::Emerald) else { return };
        let rel = "data/maps/Route102/map.json";
        let first = text(&root, rel);
        let was = view(&host, &root, "Route102").unwrap();
        let all = Change {
            sign: Some(!was.sign),
            frame: Some("brick".into()),
            music: Some("MUS_ROUTE119".into()),
            weather: Some("WEATHER_SNOW".into()),
            bike: Some(!was.bike),
            escape: Some(!was.escape),
            dark: Some(true),
            ..Default::default()
        };
        save(&host, &root, "Route102", &all).unwrap();
        let v = view(&host, &root, "Route102").unwrap();
        assert_eq!(
            (v.music.as_str(), v.weather.as_str(), v.frame.as_deref()),
            ("MUS_ROUTE119", "WEATHER_SNOW", Some("brick"))
        );
        assert_eq!((v.sign, v.bike, v.escape, v.dark, v.changed), (!was.sign, !was.bike, !was.escape, true, true));
        assert!(v.weathers.contains(&"WEATHER_SNOW"));
        // Only those lines of the map change.
        let now = text(&root, rel);
        let other = first.lines().zip(now.lines()).filter(|(a, b)| a != b).count();
        assert_eq!((other, now.lines().count()), (6, first.lines().count()));
        reset(&host, &root, "Route102").unwrap();
        assert_eq!(text(&root, rel), first);
        assert!(!view(&host, &root, "Route102").unwrap().changed);
        // Every song and every weather of the engine that can be chosen is one the engine has.
        let has = std::fs::read_to_string(engine().unwrap().join("include/constants/weather.h")).unwrap();
        for w in WEATHERS {
            assert!(has.lines().any(|l| l.trim().starts_with(&format!("{w},"))), "{w}");
        }

        let code = |c: Change| save(&host, &root, "Route102", &c).unwrap_err().code;
        for bad in ["", "Un nombre larguísimo", "Raro ☺", "Llave {A}", "Barra \\n"] {
            assert_eq!(code(Change { name: write(bad, false), ..Default::default() }), "place_name", "{bad}");
        }
        assert_eq!(code(Change { music: Some("MUS_X\"".into()), ..Default::default() }), "place_bad");
        assert_eq!(code(Change { weather: Some("WEATHER_ABNORMAL".into()), ..Default::default() }), "place_bad");
        assert_eq!(code(Change { frame: Some("oro".into()), ..Default::default() }), "place_bad");
        // The places of the game do not move.
        assert_eq!(code(Change { near: Some("MAPSEC_PETALBURG_CITY".into()), ..Default::default() }), "place_bad");
        let boat = Some(NewName::Of { place: "MAPSEC_DYNAMIC".into() });
        assert_eq!(code(Change { name: boat, ..Default::default() }), "place_bad");
        assert_eq!(text(&root, rel), first);
        std::fs::remove_dir_all(root).unwrap();
    }

    /// FireRed's places go inside its region, or the game would show the map of the other one.
    #[test]
    fn a_place_of_firered_stays_in_its_region() {
        let Some((host, root)) = project(Game::Firered) else { return };
        let first = text(&root, SECTIONS);
        let v = view(&host, &root, "PalletTown_Frlg").unwrap();
        assert_eq!((v.place.as_str(), v.frame), ("MAPSEC_PALLET_TOWN", None));
        assert!(v.places.iter().all(|p| p.id != "MAPSEC_LITTLEROOT_TOWN") && v.places.len() > 50);
        for (map, name) in [("PalletTown_Frlg", "Pueblo Uno"), ("ViridianCity_Frlg", "Pueblo Dos")] {
            save(&host, &root, map, &Change { name: write(name, false), ..Default::default() }).unwrap();
        }
        let now = ids(&root);
        let at = now.iter().position(|id| id == END_OF_KANTO).unwrap();
        assert_eq!(now[at - 2..at], ["MAPSEC_FORGE_1", "MAPSEC_FORGE_2"]);
        assert_eq!(view(&host, &root, "PalletTown_Frlg").unwrap().frame, None);
        for map in ["PalletTown_Frlg", "ViridianCity_Frlg"] {
            reset(&host, &root, map).unwrap();
        }
        assert_eq!(text(&root, SECTIONS), first);
        std::fs::remove_dir_all(root).unwrap();
    }

    /// What this module takes for granted of the engine.
    #[test]
    fn the_engine_names_its_places_as_expected() {
        let Some(from) = engine() else { return };
        let read = |rel: &str| std::fs::read_to_string(from.join(rel)).unwrap();
        for (rel, has) in [
            ("include/region_map.h", "#define MAP_NAME_LENGTH 16\n"),
            ("include/gametypes.h", "typedef u8  mapsec_u8_t;\n"),
            ("include/regions.h", "if (sectionId >= KANTO_MAPSEC_START && sectionId < MAPSEC_SPECIAL_AREA)\n        return REGION_KANTO;"),
            ("src/data/region_map/region_map_sections.constants.json.txt", "    MAPSEC_NONE,\n    MAPSEC_COUNT\n};"),
            ("src/data/region_map/region_map_sections.constants.json.txt", "#define METLOC_SPECIAL_EGG         0xFD\n"),
            (POPUP, "static const u8 sMapSectionToThemeId[MAPSEC_COUNT - KANTO_MAPSEC_COUNT - 1] =\n{\n"),
            (POPUP, "        if (regionMapSectionId > KANTO_MAPSEC_END)\n            regionMapSectionId -= KANTO_MAPSEC_COUNT;\n        else\n            regionMapSectionId = 0;"),
        ] {
            assert!(read(rel).contains(has), "{rel}: {has}");
        }
    }

    /// The signs as they are drawn, to be looked at: `FORGE_TEST_SEE=<folder>`.
    #[test]
    fn draws_the_sign_with_the_games_own_pictures() {
        let Some(from) = engine() else { return };
        let root = from.to_string_lossy().to_string();
        for frame in ["wood", "marble", "stone", "brick", "underwater", "stone2"] {
            for (n, text) in ["Raíz", "Pueblo Ñandú", "WWWWWWWWWWWWWWWW"].into_iter().enumerate() {
                let png = sign(&Host::Native, &root, text, frame).unwrap();
                let pic = cover::read_picture(&png).unwrap();
                assert_eq!((pic.w, pic.h), AROUND);
                // Nothing of the sign is see-through, and it says something.
                assert!((8..88).all(|x| pic.px[20 * AROUND.0 + x][3] == 255));
                if let Ok(dir) = std::env::var("FORGE_TEST_SEE") {
                    std::fs::write(Path::new(&dir).join(format!("{frame}-{n}.png")), png).unwrap();
                }
            }
        }
        assert_eq!(sign(&Host::Native, &root, "X", "../x").unwrap_err().code, "place_bad");
    }
}
