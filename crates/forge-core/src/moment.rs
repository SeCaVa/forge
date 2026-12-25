//! «Probar aquí» from any moment of the game: with this team, these badges, this money and things in the bag, and with
//! the first chapters of the story already played. None of it is in the game that is exported: it lives in the build of
//! the test, and the next one of another kind takes it away (see [`crate::hooks`]).

use crate::error::{ForgeError, Result};
use crate::fsx as fs;
use crate::gamedata::GameData;
use crate::hooks::{Hooks, MAX_MONEY, ORIGINAL_MONEY};
use crate::host::Host;
use crate::kept::Files;
use crate::project::Project;
use crate::scene::{self, Cond, MapScenes, Step};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub mod engine;
mod played;
#[cfg(test)]
mod tests;

use engine::{Companion, Situation};
pub use played::Played;

pub const FORMAT: u32 = 1;
pub const FILE: &str = "forge/situaciones.json";
/// Letters of the name of a situation.
pub const NAME_MAX: usize = 40;
pub const TEAM_MAX: usize = 6;
pub const MOVES_MAX: usize = 4;
pub const BADGES: u8 = 8;
/// How many of one thing a place of the bag holds.
pub const AMOUNT_MAX: u32 = 999;
/// Different things that fit: far less than the bag has room for, whatever they are.
pub const ITEMS_MAX: usize = 30;

/// A moment of the game. What is left out is as the game has it.
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct Moment {
    #[serde(default)]
    pub team: Team,
    /// How many badges the player has. `None`: the ones the chapters give.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub badges: Option<u8>,
    /// `None`: what a new game starts with and what the chapters give.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub money: Option<u32>,
    /// Besides what the chapters give.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<Stack>,
    /// The last chapter already played, by its `id`. `None`: the story has not begun.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<String>,
    /// Marks and counters of the author's put by hand, over what the chapters leave.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub flags: BTreeMap<String, bool>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub vars: BTreeMap<String, u16>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Team {
    /// The one the player would have: the Pokémon a new game starts with and the ones the chapters give.
    #[default]
    Usual,
    None,
    Own {
        mons: Vec<Mate>,
    },
}

/// A Pokémon of the team. Without moves it knows the ones of its level.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Mate {
    pub species: String,
    pub level: u32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub moves: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Stack {
    pub item: String,
    pub amount: u32,
}

/// A situation kept with a name («Antes del gimnasio»).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Named {
    /// Empty in one that is being added.
    #[serde(default)]
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub moment: Moment,
}

/// What is kept in [`FILE`].
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
struct Kept {
    #[serde(default)]
    format: u32,
    /// The last one played.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    last: Option<Moment>,
    #[serde(default)]
    saved: Vec<Named>,
}

/// A chapter, and how the game is once it and the ones before are played.
#[derive(Debug, Clone, Serialize)]
pub struct Reached {
    pub id: String,
    pub name: String,
    pub played: Played,
}

/// What there is to choose from.
#[derive(Debug, Clone, Serialize)]
pub struct View {
    pub last: Option<Moment>,
    pub saved: Vec<Named>,
    pub chapters: Vec<Reached>,
    /// The marks and counters the scenes of the project use, by the name the author gave them.
    pub flags: Vec<String>,
    pub vars: Vec<String>,
    /// Money a new game starts with.
    pub money: u32,
    /// The Pokémon it starts with.
    pub first: Option<Mate>,
    /// When the player last saved inside the game (milliseconds), if the emulator keeps the saved game next to it.
    pub game_saved: Option<u64>,
}

fn files<'a>(host: &'a Host, root: &'a str) -> Files<'a> {
    Files::new(host, root, "moment_file")
}

fn load(host: &Host, root: &str) -> Result<Kept> {
    let kept: Kept = files(host, root).own(FILE)?.unwrap_or_default();
    if kept.format > FORMAT {
        return Err(ForgeError::new("project_too_new", FILE));
    }
    Ok(kept)
}

fn store(host: &Host, root: &str, kept: &Kept) -> Result<()> {
    // With nothing to keep there is no file.
    if kept.last.is_none() && kept.saved.is_empty() {
        return files(host, root).retire(FILE);
    }
    let kept = Kept { format: FORMAT, ..kept.clone() };
    files(host, root).write(FILE, (serde_json::to_string_pretty(&kept)? + "\n").as_bytes())
}

/// The situations kept and what a new one can be made with.
pub fn view(host: &Host, project: &Project) -> Result<View> {
    let root = &project.root;
    let kept = load(host, root)?;
    let all = scene::people(host, root)?;
    let story = crate::story::load(host, root)?;
    let game = crate::newgame::load(host, root)?;
    let places: Vec<&[String]> = story.chapters.iter().map(|c| c.places.as_slice()).collect();
    let chapters = story.chapters.iter().zip(played::each(&all, &places));
    let (flags, vars) = names(&all);
    Ok(View {
        last: kept.last,
        saved: kept.saved,
        chapters: chapters.map(|(c, played)| Reached { id: c.id.clone(), name: c.name.clone(), played }).collect(),
        flags,
        vars,
        money: game.money.unwrap_or(ORIGINAL_MONEY),
        first: game.first_mon.map(|m| Mate { species: m.species, level: m.level.into(), moves: Vec::new() }),
        game_saved: game_saved(host, project),
    })
}

/// Emulators keep the saved game next to the game, with its name. No answer is as good as none: it is only offered.
fn game_saved(host: &Host, project: &Project) -> Option<u64> {
    let file = host.host_path(&project.rom_path()).with_extension("sav");
    let date = std::fs::metadata(file).ok()?.modified().ok()?;
    Some(date.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis() as u64)
}

/// The names the author's scenes use for marks and for counters.
fn names(all: &BTreeMap<String, MapScenes>) -> (Vec<String>, Vec<String>) {
    let (mut flags, mut vars) = (std::collections::BTreeSet::new(), std::collections::BTreeSet::new());
    let mut note = |step: &Step| match step {
        Step::SetFlag { flag, .. } | Step::If { cond: Cond::Flag { flag, .. }, .. } => {
            flags.insert(flag.trim().to_string());
        }
        Step::SetVar { var, .. } | Step::If { cond: Cond::Var { var, .. }, .. } => {
            vars.insert(var.trim().to_string());
        }
        _ => {}
    };
    for steps in all.values().flat_map(played::blocks) {
        played::each_step(steps, &mut note);
    }
    let named = |set: std::collections::BTreeSet<String>| set.into_iter().filter(|n| !n.is_empty()).collect();
    (named(flags), named(vars))
}

/// Keeps a situation with its name. One with that name is changed for it; with an `id`, that one is.
pub fn save(host: &Host, root: &str, named: &Named) -> Result<Vec<Named>> {
    fs::together(host, root, || {
        let name = named.name.split_whitespace().collect::<Vec<_>>().join(" ");
        if name.is_empty() || name.chars().count() > NAME_MAX {
            return Err(ForgeError::new("moment_name", name));
        }
        check(&named.moment)?;
        let mut kept = load(host, root)?;
        let same = |n: &Named| n.name.to_lowercase() == name.to_lowercase();
        let at = kept.saved.iter().position(|n| n.id == named.id).or_else(|| kept.saved.iter().position(same));
        let id = match at {
            Some(at) => kept.saved[at].id.clone(),
            None => {
                (1..).map(|n| format!("s{n}")).find(|id| kept.saved.iter().all(|n| n.id != *id)).unwrap_or_default()
            }
        };
        let new = Named { id, name: name.clone(), moment: named.moment.clone() };
        // One renamed to the name of another takes its place.
        kept.saved.retain(|n| n.id == new.id || !same(n));
        match kept.saved.iter_mut().find(|n| n.id == new.id) {
            Some(old) => *old = new,
            None => kept.saved.push(new),
        }
        store(host, root, &kept)?;
        Ok(kept.saved)
    })
}

pub fn remove(host: &Host, root: &str, id: &str) -> Result<Vec<Named>> {
    fs::together(host, root, || {
        let mut kept = load(host, root)?;
        kept.saved.retain(|n| n.id != id);
        store(host, root, &kept)?;
        Ok(kept.saved)
    })
}

/// The one that is about to be played is the one offered first the next time.
pub fn remember(host: &Host, root: &str, moment: &Moment) -> Result<()> {
    fs::together(host, root, || {
        check(moment)?;
        let kept = load(host, root)?;
        // The game as it is needs no remembering.
        let last = (*moment != Moment::default()).then(|| moment.clone());
        if kept.last == last {
            return Ok(());
        }
        store(host, root, &Kept { last, ..kept })
    })
}

/// Refuses what no game can hold, whatever is in this one.
fn check(m: &Moment) -> Result<()> {
    let bad = |what: String| Err(ForgeError::new("moment_bad", what));
    if m.badges.is_some_and(|n| n > BADGES) {
        return bad(format!("badges {:?}", m.badges));
    }
    if m.money.is_some_and(|n| n > MAX_MONEY) {
        return bad(format!("money {:?}", m.money));
    }
    if m.items.len() > ITEMS_MAX {
        return bad(format!("items {}/{ITEMS_MAX}", m.items.len()));
    }
    if let Some(i) = m.items.iter().find(|i| !(1..=AMOUNT_MAX).contains(&i.amount)) {
        return bad(format!("{} {}", i.item, i.amount));
    }
    if let Team::Own { mons } = &m.team {
        if mons.is_empty() || mons.len() > TEAM_MAX {
            return bad(format!("team {}/{TEAM_MAX}", mons.len()));
        }
        if let Some(mate) = mons.iter().find(|m| !(1..=100).contains(&m.level) || m.moves.len() > MOVES_MAX) {
            return bad(format!("{} {} {}", mate.species, mate.level, mate.moves.len()));
        }
    }
    Ok(())
}

/// Asks the engine for that moment, in the build of a test.
pub(crate) fn put(host: &Host, root: &str, data: &GameData, m: &Moment, hooks: &mut Hooks) -> Result<()> {
    let asked = situation(host, root, data, hooks.money.unwrap_or(ORIGINAL_MONEY), m)?;
    if asked.no_first_mon {
        hooks.first_mon = None;
    }
    hooks.situation = (!asked.is_nothing()).then_some(asked);
    Ok(())
}

/// The moment in the engine's own words, for the build of the test. The scenes must be written already: they say
/// which of the engine's marks is each of the author's. `start` is the money a new game of the project starts with.
pub fn situation(host: &Host, root: &str, data: &GameData, start: u32, m: &Moment) -> Result<Situation> {
    check(m)?;
    let gone = |what: &str| ForgeError::new("moment_gone", what);
    let there = |list: &[crate::gamedata::Choice], id: &str| list.iter().any(|c| c.id == id);
    let all = scene::people(host, root)?;
    let played = match &m.until {
        None => Played::default(),
        Some(id) => {
            let story = crate::story::load(host, root)?;
            let last = story.chapters.iter().position(|c| c.id == *id);
            let last = last.ok_or_else(|| ForgeError::new("moment_chapter", id.clone()))?;
            let places: Vec<&[String]> = story.chapters[..=last].iter().map(|c| c.places.as_slice()).collect();
            played::each(&all, &places).pop().unwrap_or_default()
        }
    };

    let mut mons: Vec<Companion> = Vec::new();
    let mate = |species: &str, level: u32, moves: &[String]| -> Result<Companion> {
        if !there(&data.species, species) {
            return Err(gone(species));
        }
        Ok(Companion { species: species.into(), level: level as u8, moves: moves.to_vec() })
    };
    match &m.team {
        Team::Usual => {
            for g in played.mons.iter().take(TEAM_MAX) {
                mons.push(mate(&g.species, g.level, &[])?);
            }
        }
        Team::None => {}
        Team::Own { mons: chosen } => {
            if chosen.iter().any(|c| !c.moves.is_empty()) {
                let moves = crate::pokemon::kit(host, root)?.moves;
                let known = |id: &str| moves.iter().any(|m| m.id == id);
                if let Some(id) = chosen.iter().flat_map(|c| &c.moves).find(|id| !known(id)) {
                    return Err(gone(id));
                }
            }
            for c in chosen {
                mons.push(mate(&c.species, c.level, &c.moves)?);
            }
        }
    }

    let mut items = played.items.clone();
    for Stack { item, amount } in &m.items {
        let had = items.entry(item.clone()).or_default();
        *had = (*had + amount).min(AMOUNT_MAX);
    }
    if let Some(id) = items.keys().find(|id| !there(&data.items, id)) {
        return Err(gone(id));
    }

    let slots = scene::names(host, root)?;
    let slot = |map: &BTreeMap<String, String>, name: &str| map.get(name).cloned();
    let mut flags = played.marks.clone();
    flags.extend(played.flags.iter().chain(&m.flags).map(|(name, on)| (name.clone(), *on)));
    let mut vars = played.vars.clone();
    vars.extend(m.vars.iter().map(|(name, value)| (name.clone(), *value)));
    // A name no scene uses any more has no mark in the game, and nothing asks for it.
    let of = |on: bool| flags.iter().filter(move |(_, v)| **v == on).filter_map(|(name, _)| slot(&slots.flags, name));
    let badges = match m.badges {
        Some(n) => (1..=n).collect(),
        None => played.badges.clone(),
    };
    let mut on: Vec<String> = badges.iter().map(|n| format!("FLAG_BADGE0{n}_GET")).collect();
    if !mons.is_empty() {
        // Without this the menu of the game does not show the team.
        on.push("FLAG_SYS_POKEMON_GET".into());
    }
    on.extend(of(true));

    Ok(Situation {
        // The one a new game starts with, too.
        no_first_mon: m.team != Team::Usual,
        mons,
        money: m.money.or_else(|| (played.money != 0).then(|| played.purse(start))),
        items: items.into_iter().collect(),
        beaten: played.beaten.iter().cloned().collect(),
        off: of(false).collect(),
        on,
        vars: vars.iter().filter_map(|(name, value)| Some((slot(&slots.vars, name)?, *value))).collect(),
    })
}
