//! The game's own people, signs and scenes that start by themselves, in the files of each map.
//!
//! A person is never taken out of the list of their map: the game's scripts call them by their number in it. One
//! that goes away stays there with a mark that is always up (see [`crate::hooks`]). Signs and the tiles that start a
//! scene have no number, so those do leave their list, and Forge keeps where they were.
//!
//! What the map's file says is looked at every time: another program may have changed it, or put things in the middle.

use super::tile_of;
use crate::error::{ForgeError, Result};
use crate::scene::{self, Dir, Npc, Tile};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::ops::Range;

/// A mark of the game that nothing uses. The engine is told that whoever has it is never there.
pub(super) const GONE: &str = "SPECIAL_FLAGS_END";
pub(super) const PEOPLE: &str = "object_events";
pub(super) const SIGNS: &str = "bg_events";
pub(super) const STEPS: &str = "coord_events";
/// Before a line of the list of scenes that start on arriving, when Forge has taken it away.
const OFF: &str = "@ SeCaVa Forge, escena quitada: ";

/// How somebody of the game moves, of the ways Forge offers.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Way {
    Still,
    LookAround,
    Wander,
    /// From left to right and back.
    Sides,
    /// Up and down.
    Upright,
}

/// What the person has changed of somebody of the game. What is not here is as the game has it.
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct Change {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sprite: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub way: Option<Way>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub facing: Option<Dir>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<Tile>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub gone: bool,
    /// The person of Forge who is in their place.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instead: Option<String>,
}

impl Change {
    pub fn is_none(&self) -> bool {
        *self == Change::default()
    }

    /// Without what is as the game has it.
    fn against(mut self, was: &str) -> Change {
        let v = value(was);
        self.sprite = self.sprite.filter(|s| v["graphics_id"] != s.as_str());
        self.at = self.at.filter(|at| (v["x"].as_i64(), v["y"].as_i64()) != (Some(at.x), Some(at.y)));
        let (way, facing) = stands(&v);
        if way.is_some() && self.way.is_none_or(|w| Some(w) == way) && self.facing.is_none_or(|f| f == facing) {
            (self.way, self.facing) = (None, None);
        }
        self
    }

    /// Gives up on what `field` of the map's file says: somebody has changed it outside.
    fn forget(&mut self, field: &str) {
        match field {
            "graphics_id" => self.sprite = None,
            "x" | "y" | "elevation" => self.at = None,
            "flag" | "trainer_type" => (self.gone, self.instead) = (false, None),
            _ => (self.way, self.facing) = (None, None),
        }
    }
}

/// Somebody of the game who is not as the game has them. `was` and `now`: the way the map's file says it, before and
/// after.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub(super) struct Moved {
    pub n: usize,
    pub was: String,
    pub now: String,
    pub change: Change,
}

/// Something that is not in its list any more, and its place there.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub(super) struct Taken {
    pub n: usize,
    pub was: String,
}

/// What is not as the game has it in a map.
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub(super) struct Place {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub people: Vec<Moved>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub signs: Vec<Taken>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub steps: Vec<Taken>,
    /// The scenes that would start on arriving, by the name of their script.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scenes: Vec<String>,
}

impl Place {
    pub fn is_empty(&self) -> bool {
        *self == Place::default()
    }
}

// ---------------------------------------------------------------- the lists of a map's file

/// Where the list `key` is in a map's file, with its brackets, and each thing of it as it is written.
fn list(text: &str, key: &str) -> Option<(Range<usize>, Vec<String>)> {
    let from = text.find(&format!("\"{key}\":"))?;
    let open = from + text[from..].find('[')?;
    let mut items = Vec::new();
    let (mut depth, mut start, mut quoted, mut escaped) = (0, 0, false, false);
    for (i, b) in text.bytes().enumerate().skip(open + 1) {
        if quoted {
            (quoted, escaped) = (b != b'"' || escaped, b == b'\\' && !escaped);
            continue;
        }
        match b {
            b'"' => quoted = true,
            b'{' | b'[' => {
                if depth == 0 {
                    start = i;
                }
                depth += 1;
            }
            b']' if depth == 0 => return Some((open..i + 1, items)),
            b'}' | b']' => {
                depth -= 1;
                if depth == 0 {
                    items.push(text[start..=i].to_string());
                }
            }
            _ => {}
        }
    }
    None
}

fn inside(size: (i64, i64), at: &Tile) -> bool {
    (0..size.0).contains(&at.x) && (0..size.1).contains(&at.y)
}

fn value(raw: &str) -> Value {
    serde_json::from_str(raw).unwrap_or_default()
}

/// The way the things of a list are written.
fn raw(v: &Value) -> String {
    serde_json::to_string_pretty(v).unwrap_or_default().replace('\n', "\n    ")
}

/// Whether something of a list is Forge's own: those always go after the game's.
fn is_ours(raw: &str) -> bool {
    let v = value(raw);
    scene::is_forge(&v) || v["script"].as_str().is_some_and(|s| s.starts_with("Forge"))
}

/// The three lists of a map, without what Forge adds to them.
#[derive(Debug, Clone, PartialEq, Default)]
pub(super) struct Lists {
    pub people: Vec<String>,
    pub signs: Vec<String>,
    pub steps: Vec<String>,
}

impl Lists {
    pub fn read(text: &str) -> Lists {
        let of = |key| {
            let all = list(text, key).map(|l| l.1).unwrap_or_default();
            all.into_iter().filter(|raw| !is_ours(raw)).collect()
        };
        Lists { people: of(PEOPLE), signs: of(SIGNS), steps: of(STEPS) }
    }

    /// The map's file with these lists. One that says the same is left letter by letter as it is.
    fn write(&self, text: &str) -> String {
        let mut out = text.to_string();
        for (key, wanted) in [(PEOPLE, &self.people), (SIGNS, &self.signs), (STEPS, &self.steps)] {
            let Some((at, all)) = list(&out, key) else { continue };
            let (ours, theirs): (Vec<String>, Vec<String>) = all.into_iter().partition(|raw| is_ours(raw));
            if theirs == *wanted {
                continue;
            }
            let all: Vec<&str> = wanted.iter().chain(&ours).map(String::as_str).collect();
            let list = if all.is_empty() { "[]".into() } else { format!("[\n    {}\n  ]", all.join(",\n    ")) };
            out.replace_range(at, &list);
        }
        out
    }
}

/// Puts back what was taken from a list, each thing where it was.
fn put_back(list: &mut Vec<String>, taken: &mut [Taken]) {
    taken.sort_by_key(|t| t.n);
    for t in taken {
        // It may be there again: somebody has put the file back as it was.
        t.n = match list.iter().position(|raw| *raw == t.was) {
            Some(n) => n,
            None => {
                let n = t.n.min(list.len());
                list.insert(n, t.was.clone());
                n
            }
        };
    }
}

fn take_out(list: &mut Vec<String>, taken: &[Taken]) {
    let mut n = 0;
    list.retain(|_| {
        n += 1;
        !taken.iter().any(|t| t.n == n - 1)
    });
}

/// Which of the list each person that has changed is, whatever has happened to the file since.
fn find(list: &[String], moved: &Moved, taken: &[usize]) -> Option<usize> {
    let free = |i: &usize| !taken.contains(i);
    let same = |i: &usize| list[*i] == moved.now || list[*i] == moved.was;
    if moved.n < list.len() && free(&moved.n) && same(&moved.n) {
        return Some(moved.n);
    }
    if let Some(i) = (0..list.len()).filter(free).find(same) {
        return Some(i);
    }
    let was = value(&moved.was);
    let alike = |i: &usize| {
        let v = value(&list[*i]);
        v["script"] == was["script"] && v["local_id"] == was["local_id"]
    };
    if moved.n < list.len() && free(&moved.n) && alike(&moved.n) {
        return Some(moved.n);
    }
    let mut others = (0..list.len()).filter(free).filter(alike);
    others.next().filter(|_| others.next().is_none())
}

impl Place {
    /// The lists of the map the way the game has them, going by what its file says now. What somebody has changed
    /// outside is theirs: it takes the place of what was chosen in Forge.
    pub fn settle(&mut self, text: &str) -> Lists {
        let mut lists = Lists::read(text);
        let mut taken = Vec::new();
        for mut m in std::mem::take(&mut self.people) {
            let Some(n) = find(&lists.people, &m, &taken) else { continue };
            taken.push(n);
            m.n = n;
            let is = std::mem::take(&mut lists.people[n]);
            if is != m.was && is != m.now {
                let (was, now, mut game) = (value(&m.was), value(&m.now), value(&is));
                let keys: Vec<String> = game.as_object().into_iter().flat_map(|o| o.keys().cloned()).collect();
                for k in keys {
                    if game[&k] == now[&k] {
                        game[&k] = was[&k].clone();
                    } else if game[&k] != was[&k] && now[&k] != was[&k] {
                        m.change.forget(&k);
                    }
                }
                m.was = raw(&game);
            }
            lists.people[n] = m.was.clone();
            if !m.change.is_none() {
                self.people.push(m);
            }
        }
        self.people.sort_by_key(|m| m.n);
        put_back(&mut lists.signs, &mut self.signs);
        put_back(&mut lists.steps, &mut self.steps);
        lists
    }

    /// The map's file with everything as the person wants it. `game`: its lists as the game has them. `ground`: how
    /// high the ground is on each tile, and how wide the map.
    pub fn applied(&mut self, text: &str, game: &Lists, ground: Option<(&[u8], i64)>) -> String {
        let mut lists = game.clone();
        for m in &mut self.people {
            m.now = changed(&m.was, &m.change, ground);
            lists.people[m.n] = m.now.clone();
        }
        take_out(&mut lists.signs, &self.signs);
        take_out(&mut lists.steps, &self.steps);
        lists.write(text)
    }

    /// Everything some tiles further, on a map that is now of `size`. A sign on a part that is cut has nowhere to
    /// go back to.
    pub fn shift(&mut self, (dx, dy): (i64, i64), size: (i64, i64)) {
        let moved = |raw: &str| {
            let mut v = value(raw);
            (v["x"], v["y"]) = ((v["x"].as_i64().unwrap_or(0) + dx).into(), (v["y"].as_i64().unwrap_or(0) + dy).into());
            self::raw(&v)
        };
        for m in &mut self.people {
            (m.was, m.now) = (moved(&m.was), moved(&m.now));
            if let Some(at) = &mut m.change.at {
                (at.x, at.y) = (at.x + dx, at.y + dy);
            }
        }
        for list in [&mut self.signs, &mut self.steps] {
            list.iter_mut().for_each(|t| t.was = moved(&t.was));
            list.retain(|t| inside(size, &tile_of(&value(&t.was))));
        }
    }

    /// Whether anybody would go back to a tile a map of `size` has not.
    pub fn anybody_outside(&self, size: (i64, i64)) -> bool {
        let out = |at: Tile| !inside(size, &at);
        self.people.iter().any(|m| out(tile_of(&value(&m.was))) || m.change.at.is_some_and(out))
    }

    /// Nobody goes back to a tile a map of `size` has not, because it has been cut since. The place of those is the
    /// one they are on now or, if they are on none, the tile `near` says for the one they had and its height.
    pub fn bring_in(&mut self, game: &mut Lists, size: (i64, i64), mut near: impl FnMut(Tile, i64) -> Tile) {
        for m in &mut self.people {
            m.change.at = m.change.at.filter(|at| inside(size, at));
            let mut was = value(&m.was);
            // The copy of a neighbour's person that is seen from here is always outside.
            if inside(size, &tile_of(&was)) || was["type"] == "clone" {
                continue;
            }
            let height = |v: &Value| v["elevation"].as_i64().unwrap_or(3);
            let (at, height) = match m.change.at.take() {
                Some(at) => (at, height(&value(&m.now))),
                None => (near(tile_of(&was), height(&was)), height(&was)),
            };
            (was["x"], was["y"], was["elevation"]) = (at.x.into(), at.y.into(), height.into());
            m.was = raw(&was);
            game.people[m.n] = m.was.clone();
        }
        self.people.retain(|m| !m.change.is_none());
    }

    /// Whoever of Forge was in the place of somebody and is not one of these has left it free. Says whether any was.
    pub fn only_with(&mut self, npcs: &[Npc]) -> bool {
        let gone = |id: &String| !npcs.iter().any(|p| p.id == *id);
        let mut any = false;
        for m in &mut self.people {
            any |= m.change.instead.take_if(|id| gone(id)).is_some();
        }
        any
    }

    pub fn change_of(&self, n: usize) -> Change {
        self.people.iter().find(|m| m.n == n).map(|m| m.change.clone()).unwrap_or_default()
    }

    /// Changes somebody of the game, or gives them back.
    pub fn set(&mut self, game: &Lists, n: usize, change: Change) -> Result<()> {
        let was = game.people.get(n).ok_or_else(|| ForgeError::new("base_person_gone", n.to_string()))?;
        self.people.retain(|m| m.n != n);
        let change = change.against(was);
        if !change.is_none() && changed(was, &change, None) != *was {
            self.people.push(Moved { n, was: was.clone(), now: was.clone(), change });
            self.people.sort_by_key(|m| m.n);
        }
        Ok(())
    }
}

/// Somebody of the game as the map's file says it, with what has been changed of them.
fn changed(was: &str, change: &Change, ground: Option<(&[u8], i64)>) -> String {
    let before = value(was);
    let mut v = before.clone();
    if let Some(sprite) = &change.sprite {
        v["graphics_id"] = sprite.as_str().into();
    }
    if change.way.is_some() || change.facing.is_some() {
        let (way, facing) = stands(&before);
        // Somebody the game moves in a way of its own stands still when told which way to look.
        let way = change.way.or(way).unwrap_or(Way::Still);
        let facing = change.facing.unwrap_or(facing);
        v["movement_type"] = movement(way, facing).into();
        for (key, moves) in [
            ("movement_range_x", matches!(way, Way::Wander | Way::Sides)),
            ("movement_range_y", matches!(way, Way::Wander | Way::Upright)),
        ] {
            if moves && v[key].as_i64().unwrap_or(0) < 1 {
                v[key] = 1.into();
            }
        }
    }
    if let Some(Tile { x, y }) = change.at {
        (v["x"], v["y"]) = (x.into(), y.into());
        let height = ground.and_then(|(g, w)| g.get((y * w + x) as usize)).map_or(0, |b| b & 0xF);
        v["elevation"] = if height == 0 { 3 } else { height }.into();
    }
    if change.gone {
        v["flag"] = GONE.into();
        v["trainer_type"] = "TRAINER_TYPE_NONE".into();
    }
    if v == before {
        was.to_string()
    } else {
        raw(&v)
    }
}

fn movement(way: Way, facing: Dir) -> &'static str {
    match (way, facing) {
        (Way::Still, Dir::Down) => "MOVEMENT_TYPE_FACE_DOWN",
        (Way::Still, Dir::Up) => "MOVEMENT_TYPE_FACE_UP",
        (Way::Still, Dir::Left) => "MOVEMENT_TYPE_FACE_LEFT",
        (Way::Still, Dir::Right) => "MOVEMENT_TYPE_FACE_RIGHT",
        (Way::LookAround, _) => "MOVEMENT_TYPE_LOOK_AROUND",
        (Way::Wander, _) => "MOVEMENT_TYPE_WANDER_AROUND",
        (Way::Sides, _) => "MOVEMENT_TYPE_WANDER_LEFT_AND_RIGHT",
        (Way::Upright, _) => "MOVEMENT_TYPE_WANDER_UP_AND_DOWN",
    }
}

/// How somebody moves and which way they look. `None`: in a way of the game's own that Forge does not offer.
pub(super) fn stands(v: &Value) -> (Option<Way>, Dir) {
    let kind = v["movement_type"].as_str().unwrap_or_default().trim_start_matches("MOVEMENT_TYPE_");
    let facing = ["RIGHT", "LEFT", "UP", "DOWN"].into_iter().filter_map(|d| Some((kind.find(d)?, d))).min();
    let facing = match facing.map(|f| f.1) {
        Some("RIGHT") => Dir::Right,
        Some("LEFT") => Dir::Left,
        Some("UP") => Dir::Up,
        _ => Dir::Down,
    };
    match kind {
        "FACE_DOWN" | "FACE_UP" | "FACE_LEFT" | "FACE_RIGHT" => (Some(Way::Still), facing),
        "LOOK_AROUND" => (Some(Way::LookAround), Dir::Down),
        "WANDER_AROUND" => (Some(Way::Wander), Dir::Down),
        "WANDER_LEFT_AND_RIGHT" => (Some(Way::Sides), Dir::Down),
        "WANDER_UP_AND_DOWN" => (Some(Way::Upright), Dir::Down),
        _ => (None, facing),
    }
}

// ---------------------------------------------------------------- the scenes on arriving

/// A line of the list of scenes that start on arriving, when the story is at the right moment.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Arrival {
    pub label: String,
    pub off: bool,
}

fn arrival(line: &str) -> Option<Arrival> {
    let (line, off) = line.trim_start().strip_prefix(OFF).map_or((line, false), |l| (l, true));
    let (name, args) = super::scripts::command(line)?;
    let label = args.last().filter(|_| name == "map_script_2" && args.len() == 3)?;
    Some(Arrival { label: label.to_string(), off })
}

/// Where the list of what happens on each frame begins, for the map whose scripts these are.
fn frames(text: &str) -> Option<String> {
    text.lines().find_map(|l| {
        let (name, args) = super::scripts::command(l)?;
        (name == "map_script" && args.first() == Some(&"MAP_SCRIPT_ON_FRAME_TABLE"))
            .then(|| args.get(1))?
            .map(|l| l.to_string())
    })
}

/// The lines of that list, by the number of each in the file.
fn frame_lines(text: &str) -> Vec<(usize, Arrival)> {
    let Some(table) = frames(text) else { return Vec::new() };
    let lines = text.lines().enumerate().skip_while(|(_, l)| super::scripts::label_of(l) != Some(&table)).skip(1);
    lines
        .take_while(|(_, l)| !l.trim_start().starts_with(".2byte"))
        .filter_map(|(n, l)| Some((n, arrival(l)?)))
        .collect()
}

pub(super) fn arrivals(text: &str) -> Vec<Arrival> {
    frame_lines(text).into_iter().map(|(_, a)| a).collect()
}

/// The scripts of a map with only these scenes taken away.
pub(super) fn without_arrivals(text: &str, gone: &[String]) -> String {
    let lines = frame_lines(text);
    let mut out = String::with_capacity(text.len() + 200);
    for (n, line) in text.split_inclusive('\n').enumerate() {
        match lines.iter().find(|(at, _)| *at == n) {
            Some((_, a)) if a.off != gone.contains(&a.label) => match line.strip_prefix(OFF) {
                Some(line) => out.push_str(line),
                None => {
                    out.push_str(OFF);
                    out.push_str(line);
                }
            },
            _ => out.push_str(line),
        }
    }
    out
}
