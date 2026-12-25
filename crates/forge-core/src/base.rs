//! What the game comes with, changed by the person: its people, what they say, its signs and scenes, its trainers.
//!
//! Forge has always put its own next to it. Here is where what was already there changes. The choices live in
//! `forge/base.json`, which says only what is not as the game has it, and with each one the stretch of the engine's
//! file it takes the place of: giving something back is putting that stretch where it was, letter by letter. They
//! reach the engine's files as soon as they are made, and again before every build ([`sync`]).
//!
//! Those files are also the person's to change with any other program. What Forge finds changed there since it wrote
//! it is left as it is, and stops being one of the choices of here.

mod fighters;
mod people;
mod scripts;
mod words;

use crate::error::{ForgeError, Result};
use crate::fsx as fs;
use crate::gamedata::GameData;
use crate::host::Host;
use crate::kept::Files;
use crate::project::Game;
use crate::scene::{self, Dir, Font, Npc, Tile};
use crate::trainers;
use fighters::Known;
pub use fighters::{Mon, Trainer};
pub use people::{Change, Way};
use people::{Lists, Place};
pub use scripts::When;
use scripts::{Named, Said, Scripts, Told};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, HashMap};
pub(crate) use words::bytes;
pub use words::Tag;
use words::Words;

pub const FORMAT: u32 = 1;
pub const FILE: &str = "forge/base.json";
const BATTLES: &str = "src/battle_setup.c";

// ---------------------------------------------------------------- what is kept

/// Everything that is not as the game has it.
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
struct Changes {
    #[serde(default)]
    format: u32,
    /// By the folder of the map.
    #[serde(default)]
    places: BTreeMap<String, Place>,
    /// By the label of the text.
    #[serde(default)]
    texts: BTreeMap<String, Text>,
    /// By the constant of the trainer.
    #[serde(default)]
    trainers: BTreeMap<String, Fought>,
}

/// A text of the game that says something else. `was` and `now`: its lines in the file, before and after.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
struct Text {
    file: String,
    was: String,
    now: String,
    /// The way it was typed.
    text: String,
}

/// A trainer of the game who is somebody else.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
struct Fought {
    was: String,
    now: String,
    trainer: Trainer,
}

fn files<'a>(host: &'a Host, root: &'a str) -> Files<'a> {
    Files::new(host, root, "base_file")
}

/// What has been changed; a project where nothing has, has no file. One that is there and cannot be read is a failure:
/// whoever saved from that would lose the way back of everything.
fn load(f: &Files) -> Result<Changes> {
    let Some(bytes) = f.maybe(FILE)?.filter(|bytes| !bytes.is_empty()) else { return Ok(Changes::default()) };
    let all: Changes = serde_json::from_slice(&bytes).map_err(|e| f.bad(format!("{FILE}: {e}")))?;
    // One from a newer Forge may say things this one would lose.
    if all.format > FORMAT {
        return Err(f.bad(format!("{FILE}: {}", all.format)));
    }
    Ok(all)
}

fn store(f: &Files, all: &mut Changes) -> Result<()> {
    all.places.retain(|_, p| !p.is_empty());
    all.format = FORMAT;
    if *all == (Changes { format: FORMAT, ..Default::default() }) {
        return f.retire(FILE);
    }
    f.write_json(FILE, all)
}

/// A stretch of a file: as the game has it, as Forge left it, or as somebody has changed it since.
enum Found {
    Game,
    Ours,
    Theirs,
}

fn found(is: &str, was: &str, now: &str) -> Found {
    match is {
        _ if is == was => Found::Game,
        _ if is == now => Found::Ours,
        _ => Found::Theirs,
    }
}

// ---------------------------------------------------------------- the files of a map

fn map_file(map: &str) -> String {
    format!("data/maps/{map}/map.json")
}

fn scripts_file(map: &str) -> String {
    format!("data/maps/{map}/scripts.inc")
}

/// A map as its files say it, with what is changed of it.
struct Here {
    /// Whose people and whose scenes these are: a few maps of the game have the ones of another.
    map: String,
    scripts: String,
    text: String,
    json: Value,
    /// Its lists as the game has them.
    lists: Lists,
    place: Place,
}

fn here(f: &Files, all: &mut Changes, map: &str) -> Result<Here> {
    let named = !map.is_empty() && map.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
    let read = |map: &str| -> Result<(String, Value)> {
        let bytes = f.maybe(&map_file(map))?.filter(|_| named);
        let bytes = bytes.ok_or_else(|| ForgeError::new("map_file_missing", map))?;
        let text = String::from_utf8(bytes).map_err(|_| f.bad(map_file(map)))?;
        let json = serde_json::from_str(&text).map_err(|e| f.bad(format!("{}: {e}", map_file(map))))?;
        Ok((text, json))
    };
    let (mut text, mut json) = read(map)?;
    let scripts = json["shared_scripts_map"].as_str().unwrap_or(map).to_string();
    let mut owner = map.to_string();
    if let Some(other) = json["shared_events_map"].as_str().map(str::to_string) {
        (text, json) = read(&other)?;
        owner = other;
    }
    let mut place = all.places.remove(&owner).unwrap_or_default();
    // Saving the scenes sees to it (see [`only_with`]), but an older Forge did not.
    if place.people.iter().any(|m| m.change.instead.is_some()) {
        place.only_with(&scene::load_map(f.host, f.root, &owner)?.npcs);
    }
    let lists = place.settle(&text);
    let mut here = Here { map: owner, scripts, text, json, lists, place };
    keep_inside(f, &mut here)?;
    Ok(here)
}

/// The height of the tiles that are crossed swimming.
const SEA: u16 = 1;

/// Whoever of the game would come back to a part of the map that has been cut has another tile to come back to.
fn keep_inside(f: &Files, here: &mut Here) -> Result<()> {
    let c = crate::map::Ctx { host: f.host, root: f.root };
    // Every place is looked at before a build, and hardly ever is there anybody to bring in.
    let all_in = |size| !here.place.anybody_outside(size);
    if here.place.people.is_empty() || size_of(f, word(&here.json, "layout")).is_some_and(all_in) {
        return Ok(());
    }
    // Without its drawing nobody can tell, and that is told elsewhere.
    let Ok((_, layout, blocks)) = crate::map::load_blocks(&c, &here.map) else { return Ok(()) };
    let size = (layout["width"].as_i64().unwrap_or(0), layout["height"].as_i64().unwrap_or(0));
    if !here.place.anybody_outside(size) {
        return Ok(());
    }
    let there = scene::load_map(f.host, f.root, &here.map)?;
    let spots = [people::PEOPLE, "warp_events"].map(|key| here.json[key].as_array().into_iter().flatten());
    let homes: Vec<Value> = here.lists.people.iter().map(|raw| json(raw)).collect();
    let mut taken: Vec<Tile> = spots.into_iter().flatten().chain(&homes).map(tile_of).collect();
    taken.extend(there.npcs.iter().map(|p| Tile { x: p.x, y: p.y }));
    here.place.bring_in(&mut here.lists, size, |was, height| {
        // The nearest tile where somebody can stand and nobody does. The sea is at another height, which is all there
        // is to tell of somebody with none: they take the one of the ground they are on.
        let fits = |b: u16| i64::from(b >> 12) == height || (height == 0 && b >> 12 != SEA);
        let tiles = (0..size.1).flat_map(|y| (0..size.0).map(move |x| Tile { x, y }));
        let free = tiles.zip(&blocks).filter(|(at, b)| *b & 0x0C00 == 0 && !taken.contains(at));
        let far = |at: &Tile| (at.x - was.x).abs() + (at.y - was.y).abs();
        let near = free.min_by_key(|(at, b)| (!fits(**b), far(at)));
        let edge = Tile { x: was.x.clamp(0, size.0 - 1), y: was.y.clamp(0, size.1 - 1) };
        let at = near.map_or(edge, |(at, _)| at);
        taken.push(at);
        at
    });
    Ok(())
}

/// How wide and how tall a drawing is. The list of them is as long as the game: only the stretch of this one is read,
/// and nothing is said if it is not written the way the game does.
fn size_of(f: &Files, layout: &str) -> Option<(i64, i64)> {
    let list = f.text("data/layouts/layouts.json").ok()?;
    let id = list.find(&format!("\"id\": \"{layout}\""))?;
    let own = json(&list[list[..id].rfind('{')?..=id + list[id..].find('}')?]);
    Some((own["width"].as_i64()?, own["height"].as_i64()?))
}

/// How high the ground of a map is, and how wide it is.
fn ground(f: &Files, map: &str) -> Option<(Vec<u8>, i64, i64)> {
    let c = crate::map::Ctx { host: f.host, root: f.root };
    let (_, layout, blocks) = crate::map::load_blocks(&c, map).ok()?;
    let (w, h) = (layout["width"].as_i64()?, layout["height"].as_i64()?);
    Some((blocks.iter().map(|b| (b >> 12) as u8).collect(), w, h))
}

/// Leaves the files of the map with what the person wants, and notes it down.
fn leave(f: &Files, all: &mut Changes, mut here: Here) -> Result<()> {
    let ground = if here.place.people.iter().any(|m| m.change.at.is_some()) { ground(f, &here.map) } else { None };
    let text = here.place.applied(&here.text, &here.lists, ground.as_ref().map(|(g, w, _)| (g.as_slice(), *w)));
    f.write(&map_file(&here.map), text.as_bytes())?;
    // The scenes are always the ones of the map that has them written, which may be another.
    if let Some(scripts) = f.maybe(&scripts_file(&here.scripts))? {
        let scripts = String::from_utf8(scripts).map_err(|_| f.bad(scripts_file(&here.scripts)))?;
        let there: Vec<String> = people::arrivals(&scripts).into_iter().map(|a| a.label).collect();
        here.place.scenes.retain(|s| there.contains(s));
        f.write(&scripts_file(&here.scripts), people::without_arrivals(&scripts, &here.place.scenes).as_bytes())?;
    }
    if !here.place.is_empty() {
        all.places.insert(here.map, here.place);
    }
    Ok(())
}

// ---------------------------------------------------------------- before a build

/// Something of the game's the person has changed and cannot be as it is now.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Issue {
    /// The trainer it is about.
    pub trainer: String,
    /// What they are called.
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name_en: Option<String>,
    /// Translation key under `base.issue.*`.
    pub code: &'static str,
    pub detail: String,
}

/// What stops the game from being made with the trainers of the game the person has changed: a Pokémon or a picture
/// of their own may not be there any more.
pub fn check(host: &Host, root: &str, data: &GameData) -> Result<Vec<Issue>> {
    let f = files(host, root);
    let all = load(&f)?;
    let mut out = Vec::new();
    if all.trainers.is_empty() {
        return Ok(out);
    }
    let shop = Shop::open(host, root)?;
    let known = shop.known(data);
    for (id, t) in &all.trainers {
        let game = fighters::parse(&t.was);
        for (code, detail) in fighters::problems(&t.trainer, &game, fighters::is_double(&t.was), &known)? {
            let (name, name_en) = match data.trainers.iter().find(|c| c.id == *id) {
                Some(c) => (c.name.clone(), c.name_en.clone()),
                None => (t.trainer.name.clone(), None),
            };
            out.push(Issue { trainer: id.clone(), name, name_en, code, detail });
        }
    }
    Ok(out)
}

/// Writes everything to the engine's files again, going by what they say now. Answers whether somebody of the game is
/// taken away, which the engine has to know of (see [`crate::hooks`]).
pub fn sync(host: &Host, root: &str) -> Result<bool> {
    let f = files(host, root);
    fs::together(host, root, || {
        let mut all = load(&f)?;
        let before = all.clone();
        let game = crate::project::game_of(host, root);
        for map in before.places.keys() {
            // A map that is gone takes its people with it.
            if f.maybe(&map_file(map))?.is_none() {
                all.places.remove(map);
                continue;
            }
            let here = here(&f, &mut all, map)?;
            leave(&f, &mut all, here)?;
        }
        write_texts(&f, &mut all, &[])?;
        write_trainers(&f, &mut all, game, &[])?;
        if all != before {
            store(&f, &mut all)?;
        }
        Ok(all.places.values().any(|p| p.people.iter().any(|m| m.change.gone)))
    })
}

/// The files where somebody of the game says something else.
pub(crate) fn told(host: &Host, root: &str) -> Result<BTreeSet<String>> {
    Ok(load(&files(host, root))?.texts.into_values().map(|t| t.file).collect())
}

/// The Pokémon the person has put in the teams of the game's trainers and were not in them, by the trainer.
pub(crate) fn in_teams(host: &Host, root: &str) -> Result<BTreeMap<String, Vec<String>>> {
    let new = |t: Fought| {
        let theirs = fighters::parse(&t.was).team;
        let all = t.trainer.team.into_iter().map(|m| m.species);
        all.filter(|species| !theirs.iter().any(|m| m.species == *species)).collect()
    };
    Ok(load(&files(host, root))?.trainers.into_iter().map(|(id, t)| (id, new(t))).collect())
}

/// What the texts that say something else said before.
pub(crate) fn before(host: &Host, root: &str) -> Result<Vec<String>> {
    Ok(load(&files(host, root))?.texts.into_values().map(|t| t.was).collect())
}

/// Leaves each text as it was chosen. `back`: the ones that are given back.
fn write_texts(f: &Files, all: &mut Changes, back: &[(String, Text)]) -> Result<()> {
    let mut by_file: BTreeMap<String, Vec<(String, Text, bool)>> = BTreeMap::new();
    for (label, t) in std::mem::take(&mut all.texts) {
        by_file.entry(t.file.clone()).or_default().push((label, t, true));
    }
    for (label, t) in back {
        by_file.entry(t.file.clone()).or_default().push((label.clone(), t.clone(), false));
    }
    for (rel, texts) in by_file {
        // Without its file or its place in it, there is nothing to change.
        let Some(bytes) = f.maybe(&rel)? else { continue };
        let mut file = String::from_utf8(bytes).map_err(|_| f.bad(rel.clone()))?;
        for (label, t, on) in texts {
            let Some((at, _)) = words::string_of(&file, &label) else { continue };
            match (found(&file[at.clone()], &t.was, &t.now), on) {
                (Found::Theirs, _) => continue,
                (Found::Game, true) => file.replace_range(at, &t.now),
                (Found::Ours, false) => file.replace_range(at, &t.was),
                _ => {}
            }
            if on {
                all.texts.insert(label, t);
            }
        }
        f.write(&rel, file.as_bytes())?;
    }
    Ok(())
}

/// The same with the trainers.
fn write_trainers(f: &Files, all: &mut Changes, game: Game, back: &[(String, Fought)]) -> Result<()> {
    if all.trainers.is_empty() && back.is_empty() {
        return Ok(());
    }
    let rel = trainers::party_file(game);
    let mut file = f.text(rel)?;
    let on = std::mem::take(&mut all.trainers).into_iter().map(|(id, t)| (id, t, true));
    for (id, t, on) in on.chain(back.iter().map(|(id, t)| (id.clone(), t.clone(), false))) {
        let Some((_, at)) = fighters::blocks(&file).into_iter().find(|(b, _)| *b == id) else { continue };
        match (found(&file[at.clone()], &t.was, &t.now), on) {
            (Found::Theirs, _) => continue,
            (Found::Game, true) => file.replace_range(at, &t.now),
            (Found::Ours, false) => file.replace_range(at, &t.was),
            _ => {}
        }
        if on {
            all.trainers.insert(id, t);
        }
    }
    f.write(rel, file.as_bytes())
}

/// Everything goes with its tile when the map changes size. Part of that change, with the rest of it already written.
pub(crate) fn shifted(host: &Host, root: &str, map: &str, by: (i64, i64), size: (i64, i64)) -> Result<()> {
    let f = files(host, root);
    let mut all = load(&f)?;
    let Some(place) = all.places.get_mut(map) else { return Ok(()) };
    place.shift(by, size);
    let here = here(&f, &mut all, map)?;
    leave(&f, &mut all, here)?;
    store(&f, &mut all)
}

/// The people of Forge of a map are these from now on. Whoever was in the place of one of the game's and is not among
/// them has left it free: the next one with the same name is somebody else. Part of the change that saves them.
pub(crate) fn only_with(host: &Host, root: &str, map: &str, npcs: &[Npc]) -> Result<()> {
    let f = files(host, root);
    // One that cannot be read is told where it is needed, and is no reason to lose what is being saved.
    let Ok(mut all) = load(&f) else { return Ok(()) };
    if all.places.get_mut(map).is_some_and(|place| place.only_with(npcs)) {
        store(&f, &mut all)?;
    }
    Ok(())
}

/// Whether somebody of a map's file is taken away.
pub(crate) fn is_gone(v: &Value) -> bool {
    v["flag"] == people::GONE
}

// ---------------------------------------------------------------- a place

/// What a place of the game has, to look at and to change.
#[derive(Debug, Clone, Serialize)]
pub struct View {
    /// The map these people are written in.
    pub map: String,
    /// The other maps that have the very same ones.
    pub same: Vec<String>,
    pub people: Vec<Person>,
    pub signs: Vec<Sign>,
    pub scenes: Vec<Scene>,
}

/// What somebody or something of the game is.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Person,
    /// Something on the floor to pick up.
    Item,
    /// A tree to cut, a rock to smash or to push.
    Obstacle,
    /// A tree of berries.
    Plant,
}

/// Something a scene of the game does with somebody, that may look odd when they change.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Use {
    /// They walk, or turn, in the middle of a scene.
    Moves,
    /// They are put on a tile, or told how to move, when the player arrives.
    Placed,
    /// They come and go with the story.
    Comes,
    /// What they look like depends on the story.
    Look,
    /// Nobody sees them.
    Unseen,
}

#[derive(Debug, Clone, Serialize)]
pub struct Person {
    /// What number they are in the map: how the rest of the functions ask for them.
    pub n: usize,
    pub kind: Kind,
    /// As they are now.
    pub sprite: String,
    pub x: i64,
    pub y: i64,
    /// `None`: they move in a way of the game's own.
    pub way: Option<Way>,
    pub facing: Dir,
    /// As the game has them.
    pub original: Stance,
    pub change: Change,
    /// What they are called, if somebody of Forge is in their place.
    pub instead: Option<String>,
    /// `false`: from the next map they are seen where they were.
    pub movable: bool,
    pub uses: BTreeSet<Use>,
    pub says: Vec<Line>,
    pub fights: Vec<Fight>,
    /// The things they give or have, by their constants.
    pub gives: Vec<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Stance {
    pub sprite: String,
    pub x: i64,
    pub y: i64,
    pub way: Option<Way>,
    pub facing: Dir,
}

/// Something somebody says.
#[derive(Debug, Clone, Serialize)]
pub struct Line {
    /// How the rest of the functions ask for it.
    pub id: String,
    pub when: Vec<When>,
    /// `None`: the game puts it together from pieces, and it cannot be changed here.
    pub text: Option<Saying>,
    /// How many of this place say the same, this one too.
    pub here: usize,
    /// The other maps where it is also said.
    pub maps: Vec<String>,
}

/// A text and what can be put in it.
#[derive(Debug, Clone, Serialize)]
pub struct Saying {
    pub now: String,
    pub original: String,
    pub changed: bool,
    pub tags: Vec<Tag>,
    /// A word of a list: one short line and no more.
    pub word: bool,
}

/// A battle with a trainer of the game.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Fight {
    pub trainer: String,
    pub when: Vec<When>,
    /// 0 the first time, and then which of the battles after it.
    pub rematch: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct Sign {
    /// How the rest of the functions ask for it.
    pub id: String,
    pub tiles: Vec<Tile>,
    /// A thing hidden there, instead of something to read.
    pub hidden: Option<String>,
    pub gone: bool,
    pub says: Vec<Line>,
}

/// A scene that starts by itself.
#[derive(Debug, Clone, Serialize)]
pub struct Scene {
    pub id: String,
    /// The tiles it starts on. None: on arriving.
    pub tiles: Vec<Tile>,
    pub gone: bool,
    pub says: Vec<Line>,
    pub fights: Vec<Fight>,
    /// Who of this place is in it, by their number.
    pub who: Vec<usize>,
}

/// Everything that is read once to show a place.
struct Book<'a> {
    scripts: &'a Scripts,
    named: &'a Named<'a>,
    font: &'a Font,
    all: &'a Changes,
    rematches: HashMap<String, (String, u32)>,
    /// The scripts of the things of this place, one for each of them.
    from: Vec<String>,
    /// The maps of the game whose things have each script.
    maps: HashMap<String, BTreeSet<String>>,
    /// This one, and the ones that have the same people.
    here: Vec<String>,
}

impl Book<'_> {
    fn words(&self, label: &str) -> Option<Words> {
        words_of(self.scripts, self.named, self.all, label)
    }

    fn line(&self, said: &Said) -> Line {
        let text = self.words(&said.label).map(|w| {
            let original = w.typed(self.font);
            let own = self.all.texts.get(&said.label);
            Saying {
                now: own.map_or_else(|| original.clone(), |t| t.text.clone()),
                original,
                changed: own.is_some(),
                tags: w.tags.clone(),
                word: w.word,
            }
        });
        let reached = self.named.reached(&said.label);
        let here = self.from.iter().filter(|s| reached.contains(s.as_str())).count();
        let maps: BTreeSet<&String> = reached.iter().filter_map(|l| self.maps.get(*l)).flatten().collect();
        let maps = maps.into_iter().filter(|m| !self.here.contains(m)).cloned().collect();
        Line { id: said.label.clone(), when: said.when.clone(), text, here, maps }
    }

    fn lines(&self, told: &Told) -> Vec<Line> {
        told.said.iter().map(|s| self.line(s)).collect()
    }

    fn fights(&self, told: &Told) -> Vec<Fight> {
        let mut out: Vec<Fight> = Vec::new();
        let mut add = |trainer: &str, when: &[When], rematch| {
            if !out.iter().any(|f| f.trainer == trainer) {
                out.push(Fight { trainer: trainer.to_string(), when: when.to_vec(), rematch });
            }
        };
        for f in &told.fights {
            add(&f.label, &f.when, self.rematches.get(&f.label).map_or(0, |r| r.1));
        }
        for f in &told.fights {
            let mut more: Vec<_> = self.rematches.iter().filter(|(_, (first, _))| *first == f.label).collect();
            more.sort_by_key(|(_, (_, n))| *n);
            more.into_iter().for_each(|(id, (_, n))| add(id, &[When::Rematch], *n));
        }
        out
    }
}

/// A text as the game has it, whatever the person has put in its place.
fn words_of(scripts: &Scripts, named: &Named, all: &Changes, label: &str) -> Option<Words> {
    let (source, line) = scripts.place(label)?;
    let (at, body) = source.string(line)?;
    let own = all.texts.get(label).filter(|t| t.now == source.text[at.clone()]);
    let body = match own {
        Some(t) => words::string_at(&t.was, 0)?.1,
        None => body,
    };
    Some(Words::read(scripts, named, label, body))
}

fn tile_of(v: &Value) -> Tile {
    Tile { x: v["x"].as_i64().unwrap_or(0), y: v["y"].as_i64().unwrap_or(0) }
}

fn json(raw: &str) -> Value {
    serde_json::from_str(raw).unwrap_or_default()
}

fn word<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or_default()
}

fn stance(v: &Value) -> Stance {
    let (Tile { x, y }, (way, facing)) = (tile_of(v), people::stands(v));
    Stance { sprite: word(v, "graphics_id").to_string(), x, y, way, facing }
}

/// What somebody or something in the list of people of a map is. `None`: nothing one would call that, like the light
/// of a street lamp, or somebody who is on the map beside.
fn kind_of(v: &Value) -> Option<Kind> {
    let (sprite, script, moves) = (word(v, "graphics_id"), word(v, "script"), word(v, "movement_type"));
    if sprite.contains("LIGHT_SPRITE") || v["type"] == "clone" {
        return None;
    }
    let obstacle = ["CUTTABLE_TREE", "BREAKABLE_ROCK", "PUSHABLE_BOULDER", "_LOG_"].iter().any(|s| sprite.contains(s));
    Some(match () {
        _ if sprite.contains("BERRY_TREE") || moves.contains("BERRY_TREE") => Kind::Plant,
        _ if obstacle => Kind::Obstacle,
        _ if sprite.contains("ITEM_BALL") || script.contains("FindItem") => Kind::Item,
        _ => Kind::Person,
    })
}

/// What the scripts of the game do with somebody.
fn uses(scripts: &Scripts, named: &Named, here: &Here, n: usize, v: &Value) -> BTreeSet<Use> {
    let mut out = BTreeSet::new();
    let id = word(v, "local_id").to_string();
    // Without a name, the scripts of the map call them by their number.
    let number = (n + 1).to_string();
    let names = [Some(id.as_str()).filter(|id| !id.is_empty()), Some(number.as_str())];
    for name in names.into_iter().flatten() {
        for u in named.uses(name) {
            let map = scripts.files[u.file].map.as_deref();
            if name == number && map != Some(&here.scripts) {
                continue;
            }
            match u.command {
                "applymovement" | "turnobject" => _ = out.insert(Use::Moves),
                "setobjectxy" | "setobjectxyperm" | "copyobjectxytoperm" | "setobjectmovementtype" => {
                    out.insert(Use::Placed);
                }
                "addobject" | "removeobject" | "showobjectat" | "hideobjectat" | "showobject" | "hideobject" => {
                    out.insert(Use::Comes);
                }
                _ => {}
            }
        }
    }
    if !matches!(word(v, "flag"), "" | "0") {
        out.insert(Use::Comes);
    }
    if word(v, "graphics_id").contains("_GFX_VAR_") {
        out.insert(Use::Look);
    }
    if word(v, "movement_type").ends_with("_INVISIBLE") {
        out.insert(Use::Unseen);
    }
    out
}

/// Whether what a script does is a scene, and not one of the ways a place works: the doors of a gym, a floor that
/// gives way, a bridge that is up or down.
fn is_scene(told: &Told) -> bool {
    told.acts || !told.said.is_empty() || !told.fights.is_empty()
}

/// Signs and tiles with the same script are one thing: a sign two tiles wide, a road that is crossed.
fn grouped(list: &[String], taken: &[people::Taken]) -> Vec<(String, Vec<Tile>, bool, Value)> {
    let mut out: Vec<(String, Vec<Tile>, bool, Value)> = Vec::new();
    for (n, raw) in list.iter().enumerate() {
        let v = json(raw);
        let Some(id) = event_id(&v) else { continue };
        let gone = taken.iter().any(|t| t.n == n);
        match out.iter_mut().find(|g| g.0 == id) {
            Some(g) => {
                g.1.push(tile_of(&v));
                g.2 &= gone;
            }
            None => out.push((id, vec![tile_of(&v)], gone, v)),
        }
    }
    out
}

/// What a sign or a tile that starts something is asked for by. `None`: the weather, the door of a secret base:
/// that is how the place works.
fn event_id(v: &Value) -> Option<String> {
    match word(v, "type") {
        "hidden_item" => Some(word(v, "flag").to_string()),
        "sign" | "trigger" => Some(word(v, "script")).filter(|s| s.len() > 3).map(str::to_string),
        _ => None,
    }
}

/// What the game has in a place.
pub fn place(host: &Host, root: &str, map: &str) -> Result<View> {
    let f = files(host, root);
    let mut all = load(&f)?;
    let mut here = here(&f, &mut all, map)?;
    let scripts = Scripts::load(host, root)?;
    let named = scripts.named();
    let font = Font::load(host, root)?;
    let there = scene::load_map(host, root, &here.map)?;
    let rematches = fighters::rematches(&battles(&f)?);
    let arrivals = scripts.arrivals(&here.scripts);
    let people = here.lists.people.iter().map(|raw| word(&json(raw), "script").to_string());
    // A sign two tiles wide is one that says it.
    let signs = grouped(&here.lists.signs, &[]).into_iter().chain(grouped(&here.lists.steps, &[])).map(|g| g.0);
    let from = people.chain(signs).chain(arrivals.iter().map(|a| a.label.clone())).collect();
    let every = maps(&f)?;
    let clones = clones(&every, &here);
    // Hardly any map has the people of another.
    let shares = |(name, m): &&(String, Value)| *name == here.map || word(m, "shared_events_map") == here.map;
    let same: Vec<String> = every.iter().filter(shares).map(|(name, _)| name.clone()).collect();
    let book = Book {
        scripts: &scripts,
        named: &named,
        font: &font,
        all: &all,
        rematches,
        from,
        maps: scripts_of(&every, &scripts),
        here: same.clone(),
    };
    let mut out = View { map: here.map.clone(), same, people: Vec::new(), signs: Vec::new(), scenes: Vec::new() };
    out.same.retain(|m| m != map);
    // As the file has them now, whoever is in it, and not only as the game does.
    let now = here.place.applied(&here.text, &here.lists, None);
    let now = Lists::read(&now);
    let mut names: HashMap<String, Vec<usize>> = HashMap::new();
    for (n, raw) in here.lists.people.iter().enumerate() {
        let (was, is) = (json(raw), json(&now.people[n]));
        let Some(kind) = kind_of(&was) else { continue };
        let told = scripts.follow(word(&was, "script"));
        let (stance_now, change) = (stance(&is), here.place.change_of(n));
        for name in [word(&was, "local_id").to_string(), (n + 1).to_string()] {
            names.entry(name).or_default().push(n);
        }
        out.people.push(Person {
            n,
            kind,
            sprite: stance_now.sprite,
            x: stance_now.x,
            y: stance_now.y,
            way: stance_now.way,
            facing: stance_now.facing,
            original: stance(&was),
            instead: change.instead.as_ref().and_then(|id| there.npcs.iter().find(|p| p.id == *id)).map(called),
            change,
            movable: !clones.contains(word(&was, "local_id")),
            uses: uses(&scripts, &named, &here, n, &was),
            says: book.lines(&told),
            fights: book.fights(&told),
            gives: told.gives,
        });
    }
    for (id, tiles, gone, v) in grouped(&here.lists.signs, &here.place.signs) {
        let hidden = (word(&v, "type") == "hidden_item").then(|| word(&v, "item").to_string());
        let told = if hidden.is_some() { Told::default() } else { scripts.follow(&id) };
        out.signs.push(Sign { id, tiles, hidden, gone, says: book.lines(&told) });
    }
    let steps = grouped(&here.lists.steps, &here.place.steps).into_iter().map(|(id, tiles, gone, _)| (id, tiles, gone));
    let arrive = arrivals.into_iter().map(|a| (a.label, Vec::new(), a.off));
    for (id, tiles, gone) in steps.chain(arrive) {
        let told = scripts.follow(&id);
        if !is_scene(&told) || out.scenes.iter().any(|s| s.id == id) {
            continue;
        }
        let who: BTreeSet<usize> = told.moved.iter().filter_map(|name| names.get(name)).flatten().copied().collect();
        let (says, fights) = (book.lines(&told), book.fights(&told));
        out.scenes.push(Scene { id, tiles, gone, says, fights, who: who.into_iter().collect() });
    }
    Ok(out)
}

fn called(npc: &Npc) -> String {
    npc.name.clone().unwrap_or_else(|| npc.id.clone())
}

/// The names of the people of this map that are also seen from the one beside it, where they are written again.
fn clones(every: &[(String, Value)], here: &Here) -> BTreeSet<String> {
    let id = word(&here.json, "id");
    let people = every.iter().flat_map(|(_, m)| m["object_events"].as_array().into_iter().flatten());
    let clones = people.filter(|o| o["type"] == "clone" && word(o, "target_map") == id);
    clones.map(|o| word(o, "target_local_id").to_string()).collect()
}

/// Every map of the game, with its file. The engine carries the ones of the other game too: nobody goes there.
fn maps(f: &Files) -> Result<Vec<(String, Value)>> {
    let game = crate::project::game_of(f.host, f.root);
    let folders = fs::names(f.path("data/maps"))?;
    let _kept = crate::map::warm_maps(f.host, f.root, folders.iter().map(String::as_str));
    let mut out = Vec::new();
    for map in folders.into_iter().filter(|m| !m.contains('.')) {
        let Some(bytes) = f.maybe(&map_file(&map))? else { continue };
        let json: Value = serde_json::from_slice(&bytes).map_err(|e| f.bad(format!("{}: {e}", map_file(&map))))?;
        if game.has(&json) {
            out.push((map, json));
        }
    }
    Ok(out)
}

/// The maps where each script runs: because something of theirs has it, or because it is one of the map's own.
fn scripts_of(every: &[(String, Value)], scripts: &Scripts) -> HashMap<String, BTreeSet<String>> {
    let mut out: HashMap<String, BTreeSet<String>> = HashMap::new();
    for (map, m) in every {
        for key in [people::PEOPLE, people::SIGNS, people::STEPS] {
            for e in m[key].as_array().into_iter().flatten().filter(|e| e["script"].is_string()) {
                out.entry(word(e, "script").to_string()).or_default().insert(map.clone());
            }
        }
        for label in scripts.own_labels(map) {
            out.entry(label.to_string()).or_default().insert(map.clone());
        }
    }
    out
}

// ---------------------------------------------------------------- changing a place

/// Makes a change in a place and leaves everything written.
fn change<T>(host: &Host, root: &str, map: &str, how: impl FnOnce(&mut Here) -> Result<T>) -> Result<T> {
    let f = files(host, root);
    fs::together(host, root, || {
        let mut all = load(&f)?;
        let mut here = here(&f, &mut all, map)?;
        let out = how(&mut here)?;
        leave(&f, &mut all, here)?;
        store(&f, &mut all)?;
        Ok(out)
    })
}

/// Changes somebody of the game: what they look like, how they stand, where, or whether they are there at all.
/// `None`: as the game has them. Whoever of Forge is in their place stays there: see [`give_back`].
pub fn save_person(host: &Host, root: &str, map: &str, n: usize, wanted: Option<Change>) -> Result<()> {
    let f = files(host, root);
    change(host, root, map, |here| {
        let mut wanted = wanted.unwrap_or_default();
        let had = here.place.change_of(n);
        if had.instead.is_some() {
            return Err(ForgeError::new("base_person_taken", n.to_string()));
        }
        wanted.instead = None;
        let own = here.lists.people.get(n).map(|raw| word(&json(raw), "graphics_id").to_string());
        let new = wanted.sprite.as_ref().filter(|s| had.sprite.as_ref() != Some(s) && own.as_ref() != Some(s));
        if let Some(sprite) = new {
            if !crate::gamedata::load(host, root)?.sprites.iter().any(|c| c.id == *sprite) {
                return Err(ForgeError::new("base_sprite", sprite.clone()));
            }
        }
        if let Some(Tile { x, y }) = wanted.at {
            let inside = ground(&f, &here.map).is_some_and(|(_, w, h)| (0..w).contains(&x) && (0..h).contains(&y));
            if !inside {
                return Err(ForgeError::new("base_tile", format!("{x}, {y}")));
            }
        }
        here.place.set(&here.lists, n, wanted)
    })
}

/// Puts a person of Forge in the place of one of the game: they are made with the usual steps from then on. They
/// begin looking the same (or like anybody, if the other one has no look of their own) and saying the first thing the
/// other one said. Answers what they are asked for by.
pub fn take(host: &Host, root: &str, map: &str, n: usize, name: &str) -> Result<Npc> {
    let f = files(host, root);
    let first = {
        let mut all = load(&f)?;
        let here = here(&f, &mut all, map)?;
        let was = here.lists.people.get(n).ok_or_else(|| ForgeError::new("base_person_gone", n.to_string()))?;
        let scripts = Scripts::load(host, root)?;
        let told = scripts.follow(word(&json(was), "script"));
        let named = scripts.named();
        let font = Font::load(host, root)?;
        // One of those with something that is only known in the middle of the game's own script would say nothing.
        let plain = |w: Words| w.tags.iter().all(|t| matches!(t.kind, "player" | "rival")).then(|| w.typed(&font));
        let mut said = told.said.iter().filter_map(|s| {
            let own = all.texts.get(&s.label).map(|t| t.text.clone());
            let typed = plain(words_of(&scripts, &named, &all, &s.label)?)?;
            Some(own.unwrap_or(typed))
        });
        said.next()
    };
    change(host, root, map, |here| {
        let had = here.place.change_of(n);
        if had.instead.is_some() {
            return Err(ForgeError::new("base_person_taken", n.to_string()));
        }
        let now = here.place.applied(&here.text, &here.lists, None);
        let now = Lists::read(&now).people;
        let v = json(now.get(n).ok_or_else(|| ForgeError::new("base_person_gone", n.to_string()))?);
        let Stance { sprite, x, y, way, facing } = stance(&v);
        let mut scenes = scene::load_map(host, root, &here.map)?;
        let name = name.trim();
        let id = crate::names::id_of(name, "persona", |id| scenes.npcs.iter().any(|p| p.id == id.to_lowercase()));
        let movement = match way {
            Some(Way::LookAround) => scene::Movement::LookAround,
            Some(Way::Wander | Way::Sides | Way::Upright) => scene::Movement::Wander,
            _ => scene::Movement::Still,
        };
        let npc: Npc = serde_json::from_value(serde_json::json!({
            "id": id.to_lowercase(), "name": Some(name).filter(|n| !n.is_empty()), "sprite": sprite, "x": x, "y": y,
            "movement": movement, "facing": facing,
            "does": first.map(|text| serde_json::json!({"kind": "say", "texts": [text]})),
        }))?;
        scenes.npcs.push(npc.clone());
        scene::save_map(host, root, &here.map, &scenes)?;
        here.place.set(&here.lists, n, Change { gone: true, instead: Some(npc.id.clone()), ..had })?;
        Ok(npc)
    })
}

/// Brings somebody of the game back as they were before a person of Forge took their place, and takes that one away.
pub fn give_back(host: &Host, root: &str, map: &str, n: usize) -> Result<()> {
    change(host, root, map, |here| {
        let had = here.place.change_of(n);
        if let Some(id) = &had.instead {
            let mut scenes = scene::load_map(host, root, &here.map)?;
            let before = scenes.npcs.len();
            scenes.npcs.retain(|p| p.id != *id);
            if scenes.npcs.len() != before {
                scene::save_map(host, root, &here.map, &scenes)?;
            }
        }
        here.place.set(&here.lists, n, Change { gone: false, instead: None, ..had })
    })
}

/// Takes a sign or a scene that starts by itself out of a place, or puts it back.
pub fn set_gone(host: &Host, root: &str, map: &str, id: &str, gone: bool) -> Result<()> {
    let f = files(host, root);
    change(host, root, map, |here| {
        let mut any = false;
        let place = &mut here.place;
        for (list, taken) in [(&here.lists.signs, &mut place.signs), (&here.lists.steps, &mut place.steps)] {
            for (n, raw) in list.iter().enumerate().filter(|(_, raw)| event_id(&json(raw)).as_deref() == Some(id)) {
                any = true;
                taken.retain(|t| t.n != n);
                if gone {
                    taken.push(people::Taken { n, was: raw.clone() });
                }
            }
        }
        if let Some(bytes) = f.maybe(&scripts_file(&here.scripts))? {
            if people::arrivals(&String::from_utf8_lossy(&bytes)).iter().any(|a| a.label == id) {
                any = true;
                place.scenes.retain(|s| s != id);
                if gone {
                    place.scenes.push(id.to_string());
                }
            }
        }
        any.then_some(()).ok_or_else(|| ForgeError::new("base_thing_gone", id))
    })
}

/// Takes everything the game has in a place out of it: its people, its signs and the scenes that start by
/// themselves. `things`: also what there is on the floor, to pick up or in the way. What makes the place work stays:
/// the weather, the doors, the lamps.
pub fn empty(host: &Host, root: &str, map: &str, things: bool) -> Result<()> {
    let view = place(host, root, map)?;
    fs::together(host, root, || {
        change(host, root, map, |here| {
            for p in view.people.iter().filter(|p| p.change.instead.is_none()) {
                if p.kind == Kind::Person || things {
                    here.place.set(&here.lists, p.n, Change { gone: true, ..p.change.clone() })?;
                }
            }
            Ok(())
        })?;
        let signs = view.signs.iter().filter(|s| !s.gone && (s.hidden.is_none() || things)).map(|s| &s.id);
        for id in signs.chain(view.scenes.iter().filter(|s| !s.gone).map(|s| &s.id)) {
            set_gone(host, root, map, id, true)?;
        }
        Ok(())
    })
}

/// Everything of a place back as the game has it. The people of Forge who are in the place of one of the game's stay
/// there, and the texts say what they said: those have their own way back.
pub fn restore(host: &Host, root: &str, map: &str) -> Result<()> {
    change(host, root, map, |here| {
        here.place.people.retain(|m| m.change.instead.is_some());
        here.place.signs.clear();
        here.place.steps.clear();
        here.place.scenes.clear();
        Ok(())
    })
}

// ---------------------------------------------------------------- texts

/// How a text will look, or why the game cannot take it.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Shown {
    pub boxes: Vec<Vec<String>>,
    /// Translation key under `errors.*`, with what it is about.
    pub problem: Option<(&'static str, String)>,
}

/// The text that is being typed, as the game has it: it is asked for again with each word, and finding it takes
/// reading every script there is.
type Typing = (String, String, std::sync::Arc<(Words, Font)>);
static TYPING: std::sync::Mutex<Option<Typing>> = std::sync::Mutex::new(None);

/// How a text of the game will look with something else typed in it.
pub fn show_text(host: &Host, root: &str, label: &str, text: &str) -> Result<Shown> {
    let f = files(host, root);
    let mut typing = TYPING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let known = typing.as_ref().filter(|(r, l, _)| (r.as_str(), l.as_str()) == (root, label)).map(|t| t.2.clone());
    let it = match known {
        Some(it) => it,
        None => {
            let it = std::sync::Arc::new(text_of(&f, &load(&f)?, label)?);
            *typing = Some((root.to_string(), label.to_string(), it.clone()));
            it
        }
    };
    drop(typing);
    let (words, font) = &*it;
    let said = crate::words::speaker(host, root)?;
    let (boxes, problem) = match words.made(font, text) {
        Ok(made) => {
            let said = said(font, &made);
            let long = crate::words::overflows(&made, &said).map(|detail| ("words_message", detail));
            (words.shown(&said), long)
        }
        Err(e) => (words.typing(font, text), Some((e.code, e.detail))),
    };
    Ok(Shown { boxes, problem })
}

fn text_of(f: &Files, all: &Changes, label: &str) -> Result<(Words, Font)> {
    let scripts = Scripts::load(f.host, f.root)?;
    let words = words_of(&scripts, &scripts.named(), all, label);
    Ok((words.ok_or_else(|| ForgeError::new("base_text_gone", label))?, Font::load(f.host, f.root)?))
}

/// Makes a text of the game say something else. `None`, or what it said: as the game has it.
pub fn save_text(host: &Host, root: &str, label: &str, text: Option<&str>) -> Result<()> {
    let f = files(host, root);
    *TYPING.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = None;
    fs::together(host, root, || {
        let mut all = load(&f)?;
        let before = all.texts.remove(label);
        let wanted = match text {
            Some(text) => {
                if let Some(t) = &before {
                    all.texts.insert(label.to_string(), t.clone());
                }
                let scripts = Scripts::load(host, root)?;
                let words = words_of(&scripts, &scripts.named(), &all, label);
                let words = words.ok_or_else(|| ForgeError::new("base_text_gone", label))?;
                let font = Font::load(host, root)?;
                all.texts.remove(label);
                let (source, line) = scripts.place(label).ok_or_else(|| ForgeError::new("base_text_gone", label))?;
                let (at, _) = source.string(line).ok_or_else(|| ForgeError::new("base_text_gone", label))?;
                let is = &source.text[at];
                let was = before.as_ref().filter(|t| t.now == is).map_or(is, |t| &t.was);
                let made = words.made(&font, text)?;
                let same = words.typed(&font) == text.trim() || made == words.body;
                let now = words::string_lines(&made, if is.contains("\r\n") { "\r\n" } else { "\n" });
                (!same).then(|| Text { file: source.rel.clone(), was: was.to_string(), now, text: text.trim().into() })
            }
            None => None,
        };
        if let Some(t) = before.as_ref().filter(|_| wanted.is_none()) {
            if let Some(detail) = crate::words::too_long_again(host, root, &t.was)? {
                return Err(ForgeError::new("words_message", detail));
            }
        }
        // What it said first, and then what it says now: each step finds in the file what the one before left.
        write_texts(&f, &mut all, &before.map(|t| (label.to_string(), t)).into_iter().collect::<Vec<_>>())?;
        if let Some(t) = wanted {
            all.texts.insert(label.to_string(), t);
            write_texts(&f, &mut all, &[])?;
        }
        store(&f, &mut all)
    })
}

// ---------------------------------------------------------------- trainers

/// A trainer of the game in the list of all of them.
#[derive(Debug, Clone, Serialize)]
pub struct Entry {
    pub id: String,
    /// The kind of trainer and their name, told apart from the ones who read the same.
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub english: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name_en: Option<String>,
    /// What they are called in the game, if they have been given another name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub was: Option<String>,
    pub pic: String,
    pub changed: bool,
    /// 0 the first time, and then which of the battles after it.
    pub rematch: u32,
    /// The maps where they are.
    pub maps: Vec<String>,
    /// Their kind of trainer is there but no scene of the game fights with them.
    pub unused: bool,
}

/// A trainer of the game, to look at and to change.
#[derive(Debug, Clone, Serialize)]
pub struct Shape {
    pub id: String,
    pub now: Trainer,
    pub original: Trainer,
    pub changed: bool,
    /// They fight with two Pokémon out: at least two are needed.
    pub double: bool,
    /// `false`: the player has given them their name.
    pub named: bool,
    pub name_max: usize,
    pub team_max: usize,
    pub items_max: usize,
    pub moves_max: usize,
}

struct Shop {
    font: Font,
    kit: trainers::Kit,
    moves: Vec<String>,
}

impl Shop {
    fn open(host: &Host, root: &str) -> Result<Shop> {
        let kit = trainers::kit(host, root, crate::project::game_of(host, root))?;
        let moves = crate::pokemon::kit(host, root)?.moves.into_iter().map(|m| m.id).collect();
        Ok(Shop { font: Font::load(host, root)?, kit, moves })
    }

    fn known<'a>(&'a self, data: &'a GameData) -> Known<'a> {
        Known { font: &self.font, data, kit: &self.kit, moves: self.moves.iter().map(String::as_str).collect() }
    }
}

fn second_names(f: &Files) -> Result<fighters::Names> {
    let mut out = fighters::Names::new();
    for file in fighters::NAMES {
        let text = f.maybe(file)?.unwrap_or_default();
        out.extend(fighters::second_names(&String::from_utf8_lossy(&text)));
    }
    Ok(out)
}

/// Every trainer of the game, in its own order.
pub fn trainers_list(host: &Host, root: &str) -> Result<Vec<Entry>> {
    let f = files(host, root);
    let all = load(&f)?;
    let data = crate::gamedata::load(host, root)?;
    let party = f.text(trainers::party_file(crate::project::game_of(host, root)))?;
    let scripts = Scripts::load(host, root)?;
    let named = scripts.named();
    let battles = battles(&f)?;
    let rematches = fighters::rematches(&battles);
    let names: HashMap<&str, _> = data.trainers.iter().map(|c| (c.id.as_str(), c)).collect();
    let mut out = Vec::new();
    for (id, at) in fighters::blocks(&party) {
        let Some(name) = names.get(id.as_str()) else { continue };
        let t = fighters::parse(&party[at]);
        let own = all.trainers.get(&id);
        let again = rematches.get(&id);
        let maps = maps_of(&scripts, &named, again.map_or(&id, |(first, _)| first));
        out.push(Entry {
            name: name.name.clone(),
            english: name.english.clone(),
            name_en: name.name_en.clone(),
            was: own.map(|o| fighters::parse(&o.was).name).filter(|was| *was != t.name),
            pic: t.pic,
            changed: own.is_some(),
            rematch: again.map_or(0, |r| r.1),
            unused: maps.is_empty() && !battles.contains(&id),
            maps,
            id,
        });
    }
    Ok(out)
}

/// Where the trainers of the game who have been given one of these pictures are, and which picture it is. One who is in
/// no map goes by their name.
pub(crate) fn pictured(host: &Host, root: &str, pics: &[String]) -> Result<Vec<(String, String)>> {
    let f = files(host, root);
    let all = load(&f)?;
    let theirs: Vec<_> = all.trainers.iter().filter(|(_, t)| pics.contains(&t.trainer.pic)).collect();
    if theirs.is_empty() {
        return Ok(Vec::new());
    }
    let scripts = Scripts::load(host, root)?;
    let named = scripts.named();
    let rematches = fighters::rematches(&battles(&f)?);
    let mut out = Vec::new();
    for (id, t) in theirs {
        let mut maps = maps_of(&scripts, &named, rematches.get(id).map_or(id, |(first, _)| first));
        if maps.is_empty() {
            maps.push(t.trainer.name.clone());
        }
        out.extend(maps.into_iter().map(|map| (map, t.trainer.pic.clone())));
    }
    Ok(out)
}

/// The list of the engine that says who battles again.
fn battles(f: &Files) -> Result<String> {
    Ok(f.maybe(BATTLES)?.map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default())
}

/// The maps where a trainer battles, going by the scripts that call them.
fn maps_of(scripts: &Scripts, named: &Named, id: &str) -> Vec<String> {
    let fights = named.uses(id).iter().filter(|u| u.command.contains("battle"));
    fights.filter_map(|u| scripts.map_of(u.inside)).map(str::to_string).collect::<BTreeSet<_>>().into_iter().collect()
}

pub fn trainer(host: &Host, root: &str, id: &str) -> Result<Shape> {
    let f = files(host, root);
    let all = load(&f)?;
    let party = f.text(trainers::party_file(crate::project::game_of(host, root)))?;
    let (_, at) = fighters::blocks(&party).into_iter().find(|(b, _)| b == id).ok_or_else(|| fighters::gone(id))?;
    let own = all.trainers.get(id).filter(|t| t.now == party[at.clone()] || t.was == party[at.clone()]);
    let was = own.map_or(&party[at], |t| &t.was);
    let original = fighters::known_by(fighters::parse(was), &second_names(&f)?);
    let (name_max, team_max, items_max, moves_max) = fighters::limits();
    let now = own.map_or_else(|| original.clone(), |t| t.trainer.clone());
    Ok(Shape {
        id: id.to_string(),
        double: fighters::is_double(was),
        named: !fighters::named_by_player(&now.class),
        now,
        original,
        changed: own.is_some(),
        name_max,
        team_max,
        items_max,
        moves_max,
    })
}

/// Makes a trainer of the game somebody else. `None`, or what they were: as the game has them.
pub fn save_trainer(host: &Host, root: &str, id: &str, wanted: Option<Trainer>) -> Result<()> {
    let f = files(host, root);
    let game = crate::project::game_of(host, root);
    fs::together(host, root, || {
        let is = trainer(host, root, id)?;
        let mut all = load(&f)?;
        let before = all.trainers.remove(id);
        write_trainers(&f, &mut all, game, &before.map(|t| (id.to_string(), t)).into_iter().collect::<Vec<_>>())?;
        if let Some(mut wanted) = wanted.filter(|w| *w != is.original) {
            wanted.name = wanted.name.trim().to_string();
            let data = crate::gamedata::load(host, root)?;
            let shop = Shop::open(host, root)?;
            let odd = fighters::problems(&wanted, &is.original, is.double, &shop.known(&data))?;
            if let Some((code, detail)) = odd.into_iter().next() {
                return Err(ForgeError::new("base_trainer", format!("{code} {detail}").trim().to_string()));
            }
            let party = f.text(trainers::party_file(game))?;
            let blocks = fighters::blocks(&party);
            let (_, at) = blocks.into_iter().find(|(b, _)| b == id).ok_or_else(|| fighters::gone(id))?;
            let was = party[at].to_string();
            let now = fighters::made(&was, &fighters::as_called(wanted.clone(), &was, &second_names(&f)?), &shop.kit);
            if now != was {
                all.trainers.insert(id.to_string(), Fought { was, now, trainer: wanted });
                write_trainers(&f, &mut all, game, &[])?;
            }
        }
        store(&f, &mut all)
    })
}

#[cfg(test)]
mod tests;
