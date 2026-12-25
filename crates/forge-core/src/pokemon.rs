//! Pokémon the person makes for their game.
//!
//! Each one starts from a Pokémon of the game it is like: whatever the person does not say (how it cries, how it
//! moves in battle, what a machine can teach it…) is that one's. It is written to the engine the way its guide for
//! new Pokémon says, in files of Forge's own, and the engine's files only get the lines that lead to them. A
//! project without Pokémon of its own gets those files back exactly as they came.

use crate::cover::{read_colours, read_indexed, write_colours, Indexed};
use crate::cpre::{args, closes, is_word, Defs};
use crate::drawings::{mons::dye_of, Subject};
use crate::error::{ForgeError, Result};
use crate::fsx as fs;
use crate::gamedata::{designated_names, read_text, Choice, GameData};
use crate::host::Host;
use crate::kept::Files;
use crate::movie::{Movie, INTRO};
use crate::names;
use crate::page::{without, Page};
use crate::picture::data_url;
use crate::pokeart::{self, Notes, Place};
use crate::project::Base;
use crate::scene::Font;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt::Write as _;

pub mod game;
mod hand;
mod icons;
pub mod motion;
pub mod order;
pub(crate) use hand::{draw, drawing, fitted, icon_of, whose_parts as parts_of, FOOTPRINT, PRINT};
pub use hand::{Hand, Which};
pub use motion::Motion;

/// The first one is written while nothing is drawn by hand, for the versions of Forge that did not know how, and the
/// second one until something of how they go about on the maps is, and the third one until a small one has colours of
/// its own.
pub const FORMAT: u32 = 5;
pub const FILE: &str = "forge/pokemon.json";
/// The person's drawings, as they gave them: `forge/pokemon/<id>/delante.png` and `detras.png`.
const DRAWINGS: &str = "forge/pokemon";
/// What the game loads, made out of them.
const MADE: &str = "graphics/pokemon/forge";
/// The moves, the drawings and the table's entries of the person's Pokémon.
const CODE: &str = "src/data/pokemon/forge_pokemon.h";
const TABLE: &str = "src/data/pokemon/forge_species_info.h";

const SPECIES: &str = "include/constants/species.h";
const POKEDEX: &str = "include/constants/pokedex.h";
const INFO: &str = "src/data/pokemon/species_info.h";
const FAMILIES: &str = "src/data/pokemon/species_info";
/// The texts of the Pokédex that several Pokémon have, each one with its name.
const SHARED_TEXTS: &str = "src/data/pokemon/species_info/shared_dex_text.h";
const ORDERS: &str = "src/data/pokemon/pokedex_orders.h";
const LEARNSETS: &str = "src/data/pokemon/level_up_learnsets";
const PICTURES: &str = "src/data/graphics/pokemon.h";
const MOVES: &str = "src/data/moves_info.h";
const MOVE_NUMBERS: &str = "include/constants/moves.h";
const ABILITIES: &str = "src/data/abilities.h";
const ITEMS: &str = "src/data/items.h";
const TYPES: &str = "src/data/types_info.h";
/// What an entry says how a Pokémon goes about on the maps with.
const GOES: &str = "OVERWORLD";
/// The settings that decide what a Pokémon is like.
const SETTINGS: [&str; 5] = [
    "include/config/general.h",
    "include/config/pokemon.h",
    "include/config/species_enabled.h",
    "include/config/overworld.h",
    "include/config/battle.h",
];

/// Letters of a Pokémon's name and of what kind of Pokémon it is («Pokémon Semilla»).
pub const NAME_LENGTH: usize = 12;
/// Lines of the text of the Pokédex, and how wide they can be, in pixels.
pub const DEX_LINES: usize = 4;
const DEX_WIDTH: u32 = 226;
/// How tall one can be, in tenths of a metre, and how heavy, in tenths of a kilo.
const TALLEST: u32 = 999;
const HEAVIEST: u32 = 9999;
/// Moves a Pokémon can learn by itself.
pub const MAX_MOVES: usize = 40;
/// Pokémon of the person's own that fit in the game.
pub const ROOM: usize = 100;
/// The ones that fit in the spare corner of a saved game. With one more, the list of the Pokémon seen and caught
/// takes more place in it, and the games saved before cannot be gone on with.
pub const SAVE_ROOM: usize = 6;

const START: &str = "// SeCaVa Forge >>> Pokémon propios. No lo edites a mano: Forge lo rehace cada vez.";
/// What the lists of the regional Pokédex end with when there are Pokémon of the person's own.
const IN_DEX: &str = " FORGE_POKEMON_DEX(F)";
/// The mark of the lines added to the lists the Pokédex is sorted by.
const LINE: &str = " // SeCaVa Forge";

// ---------------------------------------------------------------- model

/// A Pokémon of the person's own. What is `None` is as in the one it is like.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Monster {
    /// What Forge and the engine know it by. It stays when its name changes. Empty in one not saved yet.
    #[serde(default)]
    pub id: String,
    /// Its number among the person's own, so that taking one away does not renumber the rest.
    #[serde(default)]
    pub slot: usize,
    pub name: String,
    /// The Pokémon of the game it is like.
    pub base: String,
    #[serde(default)]
    pub look: Look,
    /// What the person has drawn of it point by point, in place of what its look says.
    #[serde(default, skip_serializing_if = "Hand::nothing")]
    pub hand: Hand,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub types: Option<Vec<String>>,
    /// HP, Attack, Defence, Special Attack, Special Defence and Speed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stats: Option<[u32; 6]>,
    /// The usual one, a second one and the hidden one. `ABILITY_NONE` where there is none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub abilities: Option<[String; 3]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub moves: Option<Vec<Learned>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dex: Option<Dex>,
    /// What it turns into.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub evolves: Vec<Evolution>,
    /// Who turns into it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<Evolution>,
    /// How it moves when it comes out.
    #[serde(default, skip_serializing_if = "Motion::nothing")]
    pub motion: Motion,
}

/// How it is drawn. The turns are degrees round the wheel of tints.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Look {
    /// As the one it is like.
    #[default]
    Same,
    /// The drawing of the one it is like, with other colours.
    Dyed { turn: u32, shiny: u32 },
    /// Drawn by the person. The shiny one has its colours turned.
    Own {
        shiny: u32,
        /// There is a drawing from behind too.
        #[serde(default)]
        back: bool,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Learned {
    pub level: u32,
    #[serde(rename = "move")]
    pub id: String,
}

/// What the Pokédex says of it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct Dex {
    /// `Semilla` in «Pokémon Semilla».
    pub category: String,
    /// In tenths of a metre.
    pub height: u32,
    /// In tenths of a kilo.
    pub weight: u32,
    pub text: String,
}

/// A Pokémon turns into another. Which one is the other depends on who says it (see [`Monster`]).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Evolution {
    pub species: String,
    pub how: How,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum How {
    Level { level: u32 },
    Item { item: String },
    Friendship,
    Trade,
}

#[derive(Debug, Serialize, Deserialize, Default)]
struct Saved {
    #[serde(default)]
    format: u32,
    #[serde(default)]
    pokemon: Vec<Monster>,
}

/// A Pokémon the game cannot be made with as it is. `code` is a key under `pokemon.issue.*`.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Issue {
    pub id: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name_en: Option<String>,
    pub code: &'static str,
    pub detail: String,
}

/// What a Pokémon of the game is like.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Model {
    pub types: Vec<String>,
    pub stats: [u32; 6],
    pub abilities: [String; 3],
    pub moves: Vec<Learned>,
    pub dex: Dex,
    /// What it turns into.
    pub evolves: Vec<String>,
}

/// How a Pokémon looks, as images for the interface.
#[derive(Debug, Clone, Serialize, PartialEq, Default)]
pub struct Seen {
    pub front: String,
    pub back: String,
    pub shiny: String,
    pub icon: String,
}

/// The same with the tint of its colours turned.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Tint {
    pub turn: u32,
    pub front: String,
    pub back: String,
    pub icon: String,
}

/// A drawing before it is somebody's: itself, and with every tint there is to choose from.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Shown {
    pub seen: Seen,
    pub tints: Vec<Tint>,
    pub notes: Notes,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct MoveInfo {
    pub id: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub english: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name_en: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub english_en: Option<String>,
    #[serde(rename = "type")]
    pub kind: String,
    pub power: u32,
    /// `physical`, `special` or `status`.
    pub category: &'static str,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct AbilityInfo {
    pub id: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub english: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name_en: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub english_en: Option<String>,
    /// What it does, in a game in Spanish.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// The same for Forge in English: empty if the game is not.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text_en: Option<String>,
}

/// What the project offers to make a Pokémon with.
#[derive(Debug, Clone, Serialize, Default)]
pub struct Kit {
    /// `false` when the engine does not keep its Pokémon the way Forge knows.
    pub available: bool,
    /// The Pokémon a new one can be like.
    pub bases: Vec<String>,
    pub types: Vec<Choice>,
    pub moves: Vec<MoveInfo>,
    pub abilities: Vec<AbilityInfo>,
    /// The things that make a Pokémon turn into another when they are used on it.
    pub stones: Vec<String>,
}

/// Where one of the person's Pokémon is in the rest of the project.
#[derive(Debug, Clone, Serialize, PartialEq, Eq, Default)]
pub struct Uses {
    /// People and scenes that start by themselves that give it, bring it out or fight with it.
    pub scenes: usize,
    /// A new game starts with it.
    pub start: bool,
    /// Maps where it comes out in the wild.
    pub wild: usize,
    /// Trainers of the game who have been given it.
    pub teams: usize,
    /// The ones in the game that turn into it, by their constants.
    pub grows: Vec<String>,
    /// Movies where it is in front: their names, and nothing for the opening.
    pub films: Vec<String>,
}

impl Uses {
    /// Whether the player can come across it. In a movie it is only seen.
    fn any(&self) -> bool {
        self.start || self.scenes + self.wild + self.teams > 0 || !self.grows.is_empty()
    }
}

/// The person's own Pokémon, for the screen that lists them.
#[derive(Debug, Clone, Serialize, Default)]
pub struct View {
    /// `false` when the engine does not keep its Pokémon the way Forge knows.
    pub available: bool,
    pub pokemon: Vec<Monster>,
    /// How each one looks, by its `id`.
    pub faces: BTreeMap<String, Seen>,
    pub issues: Vec<Issue>,
    pub uses: BTreeMap<String, Uses>,
    /// How many fit in the game, and how many before the saved games have to make room for them.
    pub room: usize,
    pub save_room: usize,
}

// ---------------------------------------------------------------- files

fn files<'a>(host: &'a Host, root: &'a str) -> Files<'a> {
    Files::new(host, root, "pokemon_file")
}

// ---------------------------------------------------------------- the person's own

/// The Pokémon of the project.
pub fn load(host: &Host, root: &str) -> Result<Vec<Monster>> {
    let saved: Saved = match files(host, root).maybe(FILE)? {
        Some(bytes) => serde_json::from_slice(&bytes)?,
        None => Saved::default(),
    };
    if saved.format > FORMAT {
        return Err(ForgeError::new("project_too_new", FILE));
    }
    Ok(saved.pokemon)
}

/// What the engine calls a Pokémon of the person's own.
pub fn constant(id: &str) -> String {
    format!("SPECIES_FORGE_{id}")
}

/// They go in the list of Pokémon as any other, the first ones: whoever makes one is looking for it.
pub(crate) fn choices(host: &Host, root: &str, others: &[Choice]) -> Result<Vec<Choice>> {
    let taken = others.iter().collect();
    let own = |m: Monster| Choice { id: constant(&m.id), name: m.name, ..Default::default() };
    let mut list: Vec<Choice> = load(host, root)?.into_iter().map(own).collect();
    names::tell_own(list.iter_mut().map(Choice::both), &taken);
    Ok(list)
}

fn id_of(name: &str, taken: &[Monster]) -> String {
    names::id_of(name, "POKEMON", |id| taken.iter().any(|m| m.id == id))
}

fn store(f: &Files, pokemon: Vec<Monster>) -> Result<()> {
    let format = match &pokemon {
        all if all.iter().any(|m| !m.motion.nothing()) => FORMAT,
        all if all.iter().all(|m| m.hand.nothing()) => 1,
        all if all.iter().any(|m| m.hand.icon == Some(hand::OWN_COLOURS)) => 4,
        all if all.iter().any(|m| m.hand.follow) => 3,
        _ => 2,
    };
    let text = serde_json::to_string_pretty(&Saved { format, pokemon })? + "\n";
    f.write(FILE, text.as_bytes())
}

/// Saves one of the person's Pokémon, a new one if it has no `id` yet, with the drawings they have just chosen.
pub fn save(host: &Host, root: &str, mut m: Monster, front: Option<&[u8]>, back: Option<&[u8]>) -> Result<Monster> {
    fs::together(host, root, || {
        let f = files(host, root);
        let mut all = load(host, root)?;
        m.name = m.name.trim().to_string();
        match all.iter().find(|o| o.id == m.id) {
            Some(before) => {
                m.slot = before.slot;
                // It is drawn in its own place: here it can only stop being so.
                let battle = before.hand.battle && m.hand.battle && front.is_none() && back.is_none();
                m.hand = Hand { battle, ..before.hand.clone() };
                m.motion = before.motion.clone();
            }
            None => {
                m.hand = Hand::default();
                m.motion = Motion::default();
                m.id = id_of(&m.name, &all);
                m.slot = (0..).find(|n| !all.iter().any(|o| o.slot == *n)).unwrap_or(0);
            }
        }
        if m.slot >= ROOM {
            return Err(ForgeError::new("pokemon_full", ROOM.to_string()));
        }
        if let Look::Own { back: behind, .. } = &mut m.look {
            let [of_front, of_back] = drawings(&m.id);
            if back.is_some() {
                *behind = true;
            }
            let front = match front {
                Some(bytes) => {
                    f.write(&of_front, bytes)?;
                    bytes.to_vec()
                }
                None => f.maybe(&of_front)?.ok_or_else(|| ForgeError::new("pokemon_art_missing", ""))?,
            };
            if let Some(bytes) = back {
                f.write(&of_back, bytes)?;
            }
            let back = if *behind { f.maybe(&of_back)? } else { None };
            // Better now than when the game is made.
            pokeart::art(&front, back.as_deref())?;
        }
        let known = Known::load(host, root, &all, Some(&m))?;
        if let Some((code, detail)) = known.wrong(&m, || came(host, root, &m.base)).into_iter().next() {
            return Err(ForgeError::new("pokemon_invalid", format!("{code} {detail}")));
        }
        match all.iter_mut().find(|o| o.id == m.id) {
            Some(before) => *before = m.clone(),
            None => all.push(m.clone()),
        }
        store(&f, all)?;
        Ok(m)
    })
}

/// Takes one away. The others stop turning into it, and it comes out nowhere.
pub fn remove(host: &Host, root: &str, id: &str) -> Result<()> {
    fs::together(host, root, || {
        let mut all = load(host, root)?;
        all.retain(|m| m.id != id);
        let gone = constant(id);
        for m in &mut all {
            m.evolves.retain(|e| e.species != gone);
            if m.from.as_ref().is_some_and(|e| e.species == gone) {
                m.from = None;
            }
        }
        crate::wild::forget(host, root, &gone)?;
        game::forget(host, root, &gone)?;
        crate::sound::forget(host, root, &gone)?;
        order::forget(host, root, &gone, all.len())?;
        store(&files(host, root), all)
    })
}

/// Nobody learns this move any more: it has just been taken away.
pub(crate) fn forget_move(host: &Host, root: &str, gone: &str) -> Result<()> {
    let mut all = load(host, root)?;
    let mut learned = false;
    for moves in all.iter_mut().filter_map(|m| m.moves.as_mut()) {
        let before = moves.len();
        moves.retain(|l| l.id != gone);
        learned |= moves.len() < before;
    }
    if learned {
        store(&files(host, root), all)?;
    }
    game::forget_move(host, root, gone)
}

/// Where the person's drawings of a Pokémon are: from the front and from behind.
fn drawings(id: &str) -> [String; 2] {
    ["delante", "detras"].map(|side| format!("{DRAWINGS}/{}/{side}.png", id.to_lowercase()))
}

// ---------------------------------------------------------------- reading the engine

/// One thing an entry of the table says: `.height = 5` or `SHADOW(-3, 4, SHADOW_SIZE_S)`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Part {
    pub name: String,
    pub text: String,
}

impl Part {
    pub(crate) fn field(name: &str, value: impl std::fmt::Display) -> Part {
        Part { name: name.to_string(), text: format!(".{name} = {value}") }
    }

    pub(crate) fn value(&self) -> &str {
        self.text.split_once('=').map_or("", |(_, v)| v.trim())
    }
}

/// What is between the brackets of `[SPECIES_X] = { … }`. `None` if it is written with a macro.
fn body_of<'a>(table: &'a str, id: &str) -> Option<&'a str> {
    let key = format!("[{id}]");
    let after = table[table.find(&key)? + key.len()..].trim_start().strip_prefix('=')?.trim_start();
    after.starts_with('{').then(|| closes(after).map(|end| &after[1..end - 1]))?
}

/// The entry of a Pokémon, thing by thing.
pub(crate) fn parts(body: &str) -> Vec<Part> {
    let mut out = Vec::new();
    let mut rest = body.trim_start();
    while !rest.is_empty() {
        let mut end;
        let name;
        if let Some(field) = rest.strip_prefix('.') {
            name = field[..field.find(|c| !is_word(c)).unwrap_or(field.len())].to_string();
            // Up to the comma that is not inside of anything.
            end = args_end(rest);
        } else {
            let word = rest.find(|c| !is_word(c)).unwrap_or(rest.len());
            name = rest[..word].to_string();
            end = word.max(1);
            let after = rest[word..].trim_start_matches(' ');
            if after.starts_with('(') {
                end = rest.len() - after.len() + closes(after).unwrap_or(after.len());
            }
        }
        end = end.min(rest.len());
        if !name.is_empty() {
            out.push(Part { name, text: rest[..end].trim_end().to_string() });
        }
        rest = rest[end..].trim_start().trim_start_matches(',').trim_start();
    }
    out
}

/// Where the first of these things ends.
fn args_end(text: &str) -> usize {
    args(text).first().map_or(text.len(), |a| a.as_ptr() as usize - text.as_ptr() as usize + a.len())
}

/// What is said between quotes, one after another, with the line breaks as spaces.
pub(crate) fn said(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars();
    let mut quoted = false;
    while let Some(c) = chars.next() {
        match c {
            '"' => quoted = !quoted,
            '\\' if quoted => match chars.next() {
                Some('n' | 'l' | 'p') => out.push(' '),
                Some(c) => out.push(c),
                None => {}
            },
            c if quoted => out.push(c),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `MON_TYPES(TYPE_PSYCHIC, UPDATED >= GEN_6 ? TYPE_FAIRY : TYPE_PSYCHIC)` → each of the ones the game has.
fn listed(defs: &Defs, text: &str) -> Vec<String> {
    let text = &defs.expand(text);
    let open = text.find(['(', '{']).map_or(0, |n| n + 1);
    let close = text.rfind([')', '}']).unwrap_or(text.len()).max(open);
    let (mut depth, mut from, mut out) = (0, open, Vec::new());
    for (at, c) in text[open..close].char_indices() {
        match c {
            '(' | '{' => depth += 1,
            ')' | '}' => depth -= 1,
            ',' if depth == 0 => {
                out.push(&text[from..open + at]);
                from = open + at + 1;
            }
            _ => {}
        }
    }
    out.push(&text[from..close]);
    let one = |piece: &str| {
        let bare = piece.trim();
        defs.chosen(bare.strip_prefix('(').and_then(|t| t.strip_suffix(')')).unwrap_or(bare)).to_string()
    };
    out.into_iter().map(one).filter(|w| !w.is_empty()).collect()
}

/// The words of a constant's kind in a text: `MON_TYPES(TYPE_GRASS, TYPE_POISON)` → both.
fn constants(text: &str, prefix: &str) -> Vec<String> {
    text.split(|c| !is_word(c)).filter(|w| w.starts_with(prefix)).map(str::to_string).collect()
}

/// A file of the game's graphics as the engine's code names it.
struct Declared {
    /// `const u32 gMonFrontPic_X[] = INCGFX_U32("…/front.png", ".4bpp.smol");`
    line: String,
    /// The picture or the list of colours it is made of.
    source: String,
}

/// The engine's Pokémon, read with the project's settings.
pub(crate) struct Reader<'a> {
    pub files: Files<'a>,
    pub defs: Defs,
    /// What the game's Pokémon have another of since their drawings are the person's.
    fits: Fits,
    /// What the person has changed of the game's Pokémon.
    changed: game::Changed,
    /// The files of the table already read, as the compiler sees them.
    families: Vec<String>,
    pictures: Option<String>,
    learnsets: Option<String>,
    shared_texts: Option<String>,
    /// The items that make a Pokémon turn into another when they are used on it.
    stones: Option<Vec<String>>,
    /// The lists of colours of the small ones, with the person's.
    shared: Option<icons::Shared>,
}

/// What entries of the table say again: the Pokémon, the field and its value.
pub(crate) type Fits = BTreeMap<String, BTreeMap<String, String>>;

/// What the engine's macro for the shadow says, in its order.
pub(crate) const SHADOW: [&str; 3] = ["enemyShadowXOffset", "enemyShadowYOffset", "enemyShadowSize"];

/// The entry with those fields said again.
fn said_again(mut entry: Vec<Part>, fields: &BTreeMap<String, String>) -> Vec<Part> {
    for (field, value) in fields {
        let shadow = SHADOW.iter().position(|f| f == field);
        match entry.iter_mut().find(|p| p.name == if shadow.is_some() { "SHADOW" } else { field }) {
            Some(part) => match shadow {
                Some(n) => {
                    let mut said: Vec<&str> = shadow_of(part);
                    if let Some(one) = said.get_mut(n) {
                        *one = value;
                    }
                    part.text = format!("SHADOW({})", said.join(", "));
                }
                None => *part = Part::field(field, value),
            },
            None if shadow.is_none() => entry.push(Part::field(field, value)),
            None => {}
        }
    }
    entry
}

/// `SHADOW(-3, 4, SHADOW_SIZE_S)` → what is said of it.
fn shadow_of(part: &Part) -> Vec<&str> {
    let inside = part.text.strip_prefix("SHADOW").map(str::trim).and_then(|t| t.strip_prefix('(')?.strip_suffix(')'));
    args(inside.unwrap_or_default())
}

impl<'a> Reader<'a> {
    pub(crate) fn new(host: &'a Host, root: &'a str) -> Result<Self> {
        Ok(Reader { changed: game::Changed::read(host, root)?, ..Reader::unchanged(host, root)? })
    }

    /// The game's Pokémon as they came, whatever the person has changed of them.
    fn unchanged(host: &'a Host, root: &'a str) -> Result<Self> {
        let fits = fits(host, root)?;
        Ok(Reader { fits, ..Reader::bare(host, root) })
    }

    /// The same without what the person has changed in the game's Pokémon: they are as the engine has them.
    pub(crate) fn bare(host: &'a Host, root: &'a str) -> Self {
        let mut defs = Defs::default();
        let _kept = fs::warm(host, root, &SETTINGS);
        for rel in SETTINGS {
            defs.read(&read_text(host, root, rel).unwrap_or_default());
        }
        let (files, fits, changed) = (files(host, root), Fits::new(), game::Changed::default());
        let (families, pictures, learnsets, shared_texts, stones) = (Vec::new(), None, None, None, None);
        Reader { files, defs, fits, changed, families, pictures, learnsets, shared_texts, stones, shared: None }
    }

    fn text(&self, rel: &str) -> Result<String> {
        read_text(self.files.host, self.files.root, rel)
    }

    fn stones(&mut self) -> Result<Vec<String>> {
        if let Some(stones) = &self.stones {
            return Ok(stones.clone());
        }
        let text = self.defs.clone().read(&self.text(ITEMS)?);
        let turns = |lines: &[&str]| lines.iter().any(|l| l.contains("ItemUseOutOfBattle_EvolutionStone"));
        let stones = entries(&text, "ITEM_").into_iter().filter(|(_, l)| turns(l)).map(|(id, _)| id.to_string());
        Ok(self.stones.insert(stones.collect()).clone())
    }

    /// Reads the engine's table, that is in several files.
    fn table(&mut self) -> Result<()> {
        if !self.families.is_empty() {
            return Ok(());
        }
        let files: Vec<String> = fs::names(self.files.path(FAMILIES))
            .map_err(|e| ForgeError::new("game_data_missing", format!("{FAMILIES}: {e}")))?
            .into_iter()
            .filter(|name| name.ends_with("_families.h"))
            .map(|name| format!("{FAMILIES}/{name}"))
            .collect();
        let _kept = fs::warm(self.files.host, self.files.root, &files);
        for f in &files {
            let text = self.text(f)?;
            self.families.push(self.defs.read(&text));
        }
        let stones = if self.changed.turns() { self.stones()? } else { Vec::new() };
        let families = &self.families;
        self.changed.finish(&self.defs, &stones, |id| families.iter().find_map(|table| body_of(table, id)).map(parts));
        // A text left as it was goes on as the engine writes it.
        for (id, text) in self.changed.texts() {
            let entry = self.families.iter().find_map(|table| body_of(table, &id)).map(parts).unwrap_or_default();
            let was = entry.iter().find(|p| p.name == "description").map_or("", |p| p.value());
            if same_words(&self.dex_text(was)?, &text) {
                self.changed.fields.entry(id).or_default().remove("description");
            }
        }
        self.moved()
    }

    /// The entry of a Pokémon of the game.
    pub(crate) fn entry(&mut self, species: &str) -> Result<Vec<Part>> {
        self.table()?;
        let body = self.families.iter().find_map(|table| body_of(table, species));
        let entry = body.map(parts).ok_or_else(|| ForgeError::new("pokemon_base", species))?;
        let again = [self.fits.get(species), self.changed.fields.get(species)];
        Ok(again.into_iter().flatten().fold(entry, said_again))
    }

    /// Every entry of the table as the engine has it, the ones that are written with a macro too.
    pub(crate) fn everyone(&mut self) -> Result<Vec<(String, Vec<Part>)>> {
        self.table()?;
        let mut out = Vec::new();
        // The Egg is in the file that brings the others together.
        let egg = self.defs.clone().read(&self.text(INFO)?);
        for table in self.families.iter().chain([&egg]) {
            let mut rest = table.as_str();
            while let Some(at) = rest.find("[SPECIES_") {
                rest = &rest[at + 1..];
                let Some((id, after)) = rest.split_once(']') else { break };
                let Some(value) = after.trim_start().strip_prefix('=').map(str::trim_start) else { continue };
                if !id.chars().all(is_word) {
                    continue;
                }
                let end = if value.starts_with('{') { closes(value) } else { None }.unwrap_or_else(|| args_end(value));
                out.push((id.to_string(), self.spread(&value[..end], 0)));
                rest = &value[end..];
            }
        }
        Ok(out)
    }

    /// The things an entry says, with the ones its macros say in their place.
    fn spread(&self, text: &str, depth: usize) -> Vec<Part> {
        let text = text.trim();
        let whole = if depth < 8 { self.defs.called(text) } else { None };
        if let Some(whole) = whole {
            return self.spread(&whole, depth + 1);
        }
        let inside = text.strip_prefix('{').and_then(|t| t.strip_suffix('}')).unwrap_or(text);
        let mut out = Vec::new();
        for part in parts(inside) {
            match self.defs.called(&part.text).filter(|_| depth < 8) {
                Some(more) => out.extend(self.spread(&more, depth + 1)),
                None => out.push(part),
            }
        }
        out
    }

    /// The code that names the graphics of the Pokémon, as the compiler sees it.
    pub(crate) fn pictures(&mut self) -> Result<&str> {
        if self.pictures.is_none() {
            let text = self.text(PICTURES)?;
            self.pictures = Some(self.defs.clone().read(&text));
        }
        Ok(self.pictures.as_deref().unwrap_or_default())
    }

    /// The same, once it has been read.
    pub(crate) fn drawn_with(&self) -> &str {
        self.pictures.as_deref().unwrap_or_default()
    }

    /// The Pokémon that have an entry of their own, and not one made with a macro.
    fn bases(&mut self) -> Result<HashSet<String>> {
        self.table()?;
        let mut out = HashSet::new();
        for table in &self.families {
            for piece in table.split("[SPECIES_").skip(1) {
                let Some((id, after)) = piece.split_once(']') else { continue };
                let after = after.trim_start().strip_prefix('=').map(str::trim_start);
                // Some have braces of their own and nearly everything inside in a macro (the flowers of Florges).
                let whole = |a: &str| a.starts_with('{') && a.contains(".baseHP") && a.contains(".types");
                if after.is_some_and(whole) && id.chars().all(is_word) {
                    out.insert(format!("SPECIES_{id}"));
                }
            }
        }
        Ok(out)
    }

    pub(crate) fn number(&self, entry: &[Part], field: &str) -> Option<u32> {
        let part = entry.iter().find(|p| p.name == field)?;
        self.defs.number(part.value()).and_then(|n| n.try_into().ok())
    }

    fn model(&mut self, species: &str) -> Result<Model> {
        let entry = self.entry(species)?;
        let value = |field: &str| entry.iter().find(|p| p.name == field).map_or("", |p| p.value());
        let bad = |field: &str| ForgeError::new("pokemon_base", format!("{species} .{field}"));
        let mut types = listed(&self.defs, value("types"));
        types.dedup();
        let mut stats = [0; 6];
        let fields = ["baseHP", "baseAttack", "baseDefense", "baseSpAttack", "baseSpDefense", "baseSpeed"];
        for (stat, field) in stats.iter_mut().zip(fields) {
            *stat = self.number(&entry, field).ok_or_else(|| bad(field))?;
        }
        let mut abilities = listed(&self.defs, value("abilities")).into_iter();
        let abilities = [(); 3].map(|_| abilities.next().unwrap_or_else(|| "ABILITY_NONE".to_string()));
        let dex = Dex {
            category: said(value("categoryName")),
            height: self.number(&entry, "height").unwrap_or(0),
            weight: self.number(&entry, "weight").unwrap_or(0),
            text: self.dex_text(value("description"))?,
        };
        let evolves = constants(value("evolutions"), "SPECIES_");
        let moves = self.learnset(value("levelUpLearnset"))?;
        Ok(Model { types, stats, abilities, moves, dex, evolves })
    }

    /// What the Pokédex says, that may be one of the texts that are apart for several Pokémon to have it.
    fn dex_text(&mut self, value: &str) -> Result<String> {
        if value.is_empty() || !value.chars().all(is_word) {
            return Ok(said(value));
        }
        if self.shared_texts.is_none() {
            let text = self.text(SHARED_TEXTS)?;
            self.shared_texts = Some(self.defs.clone().read(&text));
        }
        let all = self.shared_texts.as_deref().unwrap_or_default();
        let after = all.split_once(&format!(" {value}[]")).map_or("", |(_, after)| after);
        let text = after.find('(').map_or("", |at| &after[at..]);
        Ok(said(&text[..closes(text).unwrap_or(0)]))
    }

    /// The moves of a list of the engine, by its name in the code.
    fn learnset(&mut self, name: &str) -> Result<Vec<Learned>> {
        if let Some(moves) = self.changed.learnset(name) {
            return Ok(moves);
        }
        if self.learnsets.is_none() {
            // The generations go from 0, and the last file is the ninth one's.
            let of = self.defs.number("P_LVL_UP_LEARNSETS").map_or(9, |n| (n + 1).clamp(1, 9));
            let text = self.text(&format!("{LEARNSETS}/gen_{of}.h"))?;
            self.learnsets = Some(self.defs.clone().read(&text));
        }
        let list = self.learnsets.as_deref().unwrap_or_default();
        let Some(at) = list.find(&format!(" {name}[]")) else { return Ok(Vec::new()) };
        let body = &list[at..];
        let body = &body[..body.find("};").unwrap_or(body.len())];
        let one = |piece: &str| {
            let (level, id) = piece.split_once(')')?.0.split_once(',')?;
            Some(Learned { level: level.trim().parse().ok()?, id: id.trim().to_string() })
        };
        Ok(body.split("LEVEL_UP_MOVE(").skip(1).filter_map(one).collect())
    }

    /// How the engine's code names a graphic.
    fn declared(&mut self, symbol: &str) -> Result<Declared> {
        let bad = || ForgeError::new("pokemon_base", symbol);
        if let Some(source) = dye_of(symbol) {
            // One of the person's for a Pokémon of the game. Any of the game's will do: only its name and its file
            // change.
            let text = self.pictures()?;
            let like = crate::trainers::symbols(text, "gMonPalette_").into_keys().min().ok_or_else(bad)?;
            return Ok(Declared { line: self.declared(&like)?.line.replacen(&like, symbol, 1), source });
        }
        let text = self.pictures()?;
        let mark = format!(" {symbol}[]");
        let at = text.find(&mark).ok_or_else(bad)?;
        let start = text[..at].rfind('\n').map_or(0, |n| n + 1);
        let line = text[start..].lines().next().unwrap_or_default().trim().to_string();
        let file = line.split('"').nth(1).ok_or_else(bad)?;
        // Older engines name the built file; what it is made of is next to it.
        let source = if file.ends_with(".png") || file.ends_with(".pal") {
            file.to_string()
        } else {
            let plain = &file[..file.rfind('/').map_or(0, |n| n + 1) + name_end(file)];
            format!("{plain}.{}", if file.ends_with(".gbapal") || file.contains(".gbapal.") { "pal" } else { "png" })
        };
        Ok(Declared { line, source })
    }

    /// A graphic of Forge's, named the way the engine names the one it takes the place of.
    fn declaration(&mut self, symbol: &str, new: &str, file: &str) -> Result<String> {
        let line = self.declared(symbol)?.line;
        let mut quoted = line.splitn(3, '"');
        let (Some(before), Some(path), Some(after)) = (quoted.next(), quoted.next(), quoted.next()) else {
            return Err(ForgeError::new("pokemon_base", symbol));
        };
        // Older engines name the built file: only its name changes.
        let built = &path[path.rfind('/').map_or(0, |n| n + 1) + name_end(path)..];
        let kind = if built == ".png" || built == ".pal" { &file[file.rfind('.').unwrap_or(0)..] } else { built };
        let plain = &file[..file.rfind('.').unwrap_or(file.len())];
        Ok(format!("static {}\"{plain}{kind}\"{after}\n", before.replacen(symbol, new, 1)))
    }

    /// The lists of colours of the person's that the game's Pokémon have.
    fn dyes(&mut self) -> Result<String> {
        let names: BTreeSet<String> = self.fits.values().flat_map(|fields| fields.values().cloned()).collect();
        let named = names.iter().filter_map(|name| Some((name, dye_of(name)?)));
        named.map(|(name, rel)| self.declaration(name, name, &rel)).collect()
    }

    fn colours(&self, rel: &str) -> Result<Vec<[u8; 3]>> {
        let bytes = self.files.bytes(rel)?;
        if rel.ends_with(".png") {
            return Ok(read_indexed(&bytes, rel)?.colours);
        }
        read_colours(&bytes, rel)
    }

    /// The drawings of a Pokémon of the game.
    fn drawn(&mut self, entry: &[Part]) -> Result<Drawn> {
        let symbol = |field: &str| {
            let part = entry.iter().find(|p| p.name == field).map(|p| p.value().to_string());
            part.ok_or_else(|| ForgeError::new("pokemon_base", format!(".{field}")))
        };
        let mut picture = |field: &str| {
            let d = self.declared(&symbol(field)?)?;
            read_indexed(&self.files.bytes(&d.source)?, &d.source)
        };
        let (front, back, icon) = (picture("frontPic")?, picture("backPic")?, picture("iconSprite")?);
        let mut list = |field: &str| {
            let d = self.declared(&symbol(field)?)?;
            self.colours(&d.source)
        };
        let (colours, shiny) = (list("palette")?, list("shinyPalette")?);
        let of = self.number(entry, "iconPalIndex").unwrap_or(0) as usize;
        let icon_colours = self.icon_lists()?.get(of).cloned().unwrap_or_else(|| icon.colours.clone());
        Ok(Drawn { front, back, icon, colours, shiny, icon_colours })
    }

    /// The lists of colours the small ones of the menus share, as the game came with them.
    fn icon_lists(&self) -> Result<Vec<Vec<[u8; 3]>>> {
        icon_files().iter().map(|rel| read_colours(&self.files.original(rel)?, rel)).collect()
    }
}

pub(crate) fn icon_files() -> Vec<String> {
    (0..6).map(|n| format!("graphics/pokemon/icon_palettes/pal{n}.pal")).collect()
}

/// `front.4bpp.lz` → how long `front` is, from the last `/` on.
fn name_end(file: &str) -> usize {
    let name = &file[file.rfind('/').map_or(0, |n| n + 1)..];
    name.find('.').unwrap_or(name.len())
}

/// How a Pokémon of the game is drawn.
struct Drawn {
    front: Indexed,
    back: Indexed,
    icon: Indexed,
    colours: Vec<[u8; 3]>,
    shiny: Vec<[u8; 3]>,
    icon_colours: Vec<[u8; 3]>,
}

/// The lists of colours of the small ones, as the game came with them.
pub(crate) fn icon_lists(host: &Host, root: &str) -> Result<Vec<Vec<[u8; 3]>>> {
    Reader::new(host, root)?.icon_lists()
}

/// What a Pokémon of the game is like, to start from.
pub fn model(host: &Host, root: &str, species: &str) -> Result<Model> {
    Reader::new(host, root)?.model(species)
}

/// The turns of the wheel to choose from.
pub(crate) fn turns() -> impl Iterator<Item = u32> {
    (1..12).map(|n| n * 30)
}

/// A small one with the colours it was painted with. What the game shows is as near to them as the lists let it be.
fn small_url(px: &pokeart::Points) -> Result<String> {
    let icon = pokeart::painted(px);
    Ok(data_url(&pokeart::show(&icon, &icon.colours)?))
}

/// How a Pokémon of the game looks, and how it would with other colours.
pub fn show(host: &Host, root: &str, species: &str) -> Result<Shown> {
    let mut r = Reader::new(host, root)?;
    let entry = r.entry(species)?;
    let d = r.drawn(&entry)?;
    let url = |img: &Indexed, colours: &[[u8; 3]]| pokeart::show(img, colours).map(|png| data_url(&png));
    let tint = |turn: u32| {
        let colours = pokeart::turned_list(&d.colours, turn);
        Ok(Tint {
            turn,
            front: url(&d.front, &colours)?,
            back: url(&d.back, &colours)?,
            icon: small_url(&pokeart::icon_turned(&d.icon, &d.icon_colours, turn))?,
        })
    };
    Ok(Shown {
        seen: Seen {
            front: url(&d.front, &d.colours)?,
            back: url(&d.back, &d.colours)?,
            shiny: url(&d.front, &d.shiny)?,
            icon: url(&d.icon, &d.icon_colours)?,
        },
        tints: turns().map(tint).collect::<Result<_>>()?,
        notes: Notes::default(),
    })
}

/// How the person's drawings will look in the game, and which colours there are for the shiny one. Those not given
/// are the ones `id` has already. `behind`: with a drawing from behind, and not the front one seen from there.
pub fn show_own(
    host: &Host,
    root: &str,
    id: Option<&str>,
    front: Option<&[u8]>,
    back: Option<&[u8]>,
    behind: bool,
) -> Result<Shown> {
    let r = Reader::new(host, root)?;
    let kept = |side: usize| match id {
        Some(id) => r.files.maybe(&drawings(id)[side]),
        None => Ok(None),
    };
    let front = match front {
        Some(bytes) => bytes.to_vec(),
        None => kept(0)?.ok_or_else(|| ForgeError::new("pokemon_art_missing", ""))?,
    };
    let back = match back {
        _ if !behind => None,
        Some(bytes) => Some(bytes.to_vec()),
        None => kept(1)?,
    };
    let art = pokeart::art(&front, back.as_deref())?;
    let url = |img: &Indexed, colours: &[[u8; 3]]| pokeart::show(img, colours).map(|png| data_url(&png));
    let tint = |turn: u32| {
        let colours = pokeart::turned_list(&art.colours, turn);
        Ok(Tint {
            turn,
            front: url(&art.front, &colours)?,
            back: url(&art.back, &colours)?,
            icon: small_url(&pokeart::icon_of(&art.front, &colours)?)?,
        })
    };
    let plain = tint(0)?;
    let tints = turns().map(tint).collect::<Result<Vec<_>>>()?;
    let seen = Seen { front: plain.front, back: plain.back, shiny: String::new(), icon: plain.icon };
    Ok(Shown { seen, tints, notes: art.notes })
}

/// How each of the person's Pokémon looks, by their `id`. One that cannot be drawn is left out.
pub fn portraits(host: &Host, root: &str, all: &[Monster]) -> Result<BTreeMap<String, Seen>> {
    let mut out = BTreeMap::new();
    if all.is_empty() {
        return Ok(out);
    }
    let mut r = Reader::new(host, root)?;
    let url = |img: &Indexed, colours: &[[u8; 3]]| pokeart::show(img, colours).map(|png| data_url(&png));
    for m in all {
        let mut one = || -> Result<Seen> {
            let d = r.last(m)?;
            let icon = pokeart::dressed(&d.icon, &r.shared()?.lists).picture;
            Ok(Seen {
                front: url(&d.front, &d.colours)?,
                back: url(&d.back, &d.colours)?,
                shiny: url(&d.front, &d.shiny)?,
                icon: url(&icon, &icon.colours)?,
            })
        };
        if let Ok(seen) = one() {
            out.insert(m.id.clone(), seen);
        }
    }
    Ok(out)
}

/// The small picture of each of these Pokémon, the person's own ones too, by their constant. One that cannot be
/// drawn is left out.
pub fn icons(host: &Host, root: &str, species: &[String]) -> Result<BTreeMap<String, String>> {
    let asked: HashSet<&str> = species.iter().map(String::as_str).collect();
    let mine: Vec<Monster> = load(host, root)?.into_iter().filter(|m| asked.contains(&*constant(&m.id))).collect();
    let faces = portraits(host, root, &mine)?;
    let mut out: BTreeMap<String, String> = faces.into_iter().map(|(id, seen)| (constant(&id), seen.icon)).collect();
    let mut r = Reader::new(host, root)?;
    let lists = r.icon_lists()?;
    let mut entries = HashMap::new();
    for id in asked.iter().filter(|id| !out.contains_key(**id) && !id.starts_with(&constant(""))) {
        if let Ok(entry) = r.entry(id) {
            entries.insert(id.to_string(), entry);
        }
    }
    if asked.iter().any(|id| !entries.contains_key(*id) && !out.contains_key(*id)) {
        // The ones whose entry is made with a macro: Unown, Vivillon…
        for (id, entry) in r.everyone()? {
            if asked.contains(id.as_str()) && !entries.contains_key(&id) {
                let entry = match r.fits.get(&id) {
                    Some(fields) => said_again(entry, fields),
                    None => entry,
                };
                entries.insert(id, entry);
            }
        }
    }
    for (id, entry) in &entries {
        let mut one = || -> Result<String> {
            let part = entry.iter().find(|p| p.name == "iconSprite").map(|p| p.value().to_string());
            let source = r.declared(&part.unwrap_or_default())?.source;
            let icon = read_indexed(&r.files.bytes(&source)?, &source)?;
            let of = r.number(entry, "iconPalIndex").unwrap_or(0) as usize;
            Ok(data_url(&pokeart::show(&icon, lists.get(of).unwrap_or(&icon.colours))?))
        };
        if let Ok(icon) = one() {
            out.insert(id.to_string(), icon);
        }
    }
    Ok(out)
}

/// Where each of them is in the rest of the project.
fn uses(host: &Host, root: &str, all: &[Monster]) -> Result<BTreeMap<String, Uses>> {
    let mut said = Vec::new();
    for map in crate::scene::people(host, root)?.values() {
        for who in &map.npcs {
            said.push(serde_json::to_string(who)?);
        }
        for auto in &map.autos {
            said.push(serde_json::to_string(auto)?);
        }
        for thing in &map.things {
            said.push(serde_json::to_string(thing)?);
        }
    }
    let first = crate::newgame::load(host, root)?.first_mon.map(|m| m.species);
    let wild = crate::wild::uses(host, root)?;
    let teams = crate::base::in_teams(host, root)?;
    let movies = crate::movie::load(host, root)?;
    let shown = |movie: &Movie, who: &str| {
        let mut front = movie.scenes.iter().filter_map(|s| s.front.as_ref());
        front.any(|f| matches!(&f.who, Subject::Pokemon { id, .. } if id == who))
    };
    let name_of = |m: &Movie| if m.id == INTRO { String::new() } else { m.name.clone() };
    let of = |m: &Monster| {
        let id = constant(&m.id);
        let word = format!("\"{id}\"");
        Uses {
            scenes: said.iter().filter(|s| s.contains(&word)).count(),
            start: first.as_ref() == Some(&id),
            wild: wild.get(&id).copied().unwrap_or(0),
            teams: teams.values().filter(|team| team.contains(&id)).count(),
            grows: Vec::new(),
            films: movies.iter().filter(|m| shown(m, &id)).map(name_of).collect(),
        }
    };
    let mut out = all.iter().map(|m| (m.id.clone(), of(m))).collect();
    grown(&mut out, &who_turns(all, &game::load(host, root)?));
    Ok(out)
}

/// Who turns into whom, of what the person has said: their own, what theirs come from, and the game's they have changed.
fn who_turns(all: &[Monster], changed: &BTreeMap<String, game::Change>) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for m in all {
        out.extend(m.evolves.iter().map(|e| (constant(&m.id), e.species.clone())));
        out.extend(m.from.iter().map(|e| (e.species.clone(), constant(&m.id))));
    }
    for (id, change) in changed {
        out.extend(change.evolves.iter().flatten().map(|t| (id.clone(), t.species.clone())));
    }
    out
}

/// Says of each one which of those in the game turn into it. One of the person's that is nowhere does not count, nor
/// what it turns into; the game's are all taken to be somewhere.
fn grown(uses: &mut BTreeMap<String, Uses>, turns: &[(String, String)]) {
    let own: HashMap<String, String> = uses.keys().map(|id| (constant(id), id.clone())).collect();
    let mut more = true;
    while more {
        more = false;
        for (from, into) in turns {
            if own.get(from).is_some_and(|id| !uses[id].any()) {
                continue;
            }
            let Some(of) = own.get(into).and_then(|id| uses.get_mut(id)) else { continue };
            if !of.grows.contains(from) {
                of.grows.push(from.clone());
                more = true;
            }
        }
    }
}

/// The person's own Pokémon with what the screen says of each. Without any, only if there can be.
pub fn view(host: &Host, root: &str) -> Result<View> {
    let pokemon = load(host, root)?;
    let mut out = View { available: available(host, root)?, room: ROOM, save_room: SAVE_ROOM, ..Default::default() };
    if !pokemon.is_empty() && out.available {
        out.faces = portraits(host, root, &pokemon)?;
        out.issues = check_own(host, root, &crate::gamedata::load(host, root)?)?;
        out.uses = uses(host, root, &pokemon)?;
    }
    out.pokemon = pokemon;
    Ok(out)
}

/// The lines between the brackets of each `[PREFIX_X] = {`, by their constant.
fn entries<'a>(text: &'a str, prefix: &str) -> Vec<(&'a str, Vec<&'a str>)> {
    let mut out: Vec<(&str, Vec<&str>)> = Vec::new();
    for line in text.lines() {
        let t = line.trim();
        match t.strip_prefix('[').and_then(|r| r.split_once(']')) {
            Some((id, _)) if id.starts_with(prefix) => out.push((id, vec![t])),
            _ => {
                if let Some((_, lines)) = out.last_mut() {
                    lines.push(t);
                }
            }
        }
    }
    out
}

/// What the project offers to make a Pokémon with.
pub fn kit(host: &Host, root: &str) -> Result<Kit> {
    if !available(host, root)? {
        return Ok(Kit::default());
    }
    let mut r = Reader::new(host, root)?;
    let _kept = fs::warm(host, root, &[MOVES, MOVE_NUMBERS, ABILITIES, TYPES]);
    let base = crate::project::base_of(host, root);
    let told = |c: Choice| names::named(c, base);

    let text = r.defs.clone().read(&r.text(MOVES)?);
    let real = real_moves(&r.text(MOVE_NUMBERS)?);
    let named: HashMap<String, Choice> =
        designated_names(&text, "MOVE_", ".name").into_iter().map(|c| (c.id.clone(), told(c))).collect();
    let mut moves = Vec::new();
    for (id, lines) in entries(&text, "MOVE_") {
        let Some(c) = named.get(id).filter(|_| real.contains(id)) else { continue };
        let value = |field: &str| {
            let said = lines.iter().filter_map(|l| l.strip_prefix(field)?.trim_start().strip_prefix('=')).next();
            said.map_or("", |v| r.defs.chosen(v.trim().trim_end_matches(',')))
        };
        moves.push(MoveInfo {
            id: id.to_string(),
            name: c.name.clone(),
            english: c.english.clone(),
            name_en: c.name_en.clone(),
            english_en: c.english_en.clone(),
            kind: value(".type").to_string(),
            power: r.defs.number(value(".power")).and_then(|n| n.try_into().ok()).unwrap_or(0),
            category: match value(".category") {
                "DAMAGE_CATEGORY_PHYSICAL" => "physical",
                "DAMAGE_CATEGORY_SPECIAL" => "special",
                _ => "status",
            },
        });
    }

    let text = r.defs.clone().read(&r.text(ABILITIES)?);
    let named: HashMap<String, Choice> =
        designated_names(&text, "ABILITY_", ".name").into_iter().map(|c| (c.id.clone(), told(c))).collect();
    let mut abilities = Vec::new();
    for (id, lines) in entries(&text, "ABILITY_") {
        let Some(c) = named.get(id).filter(|_| id != "ABILITY_NONE") else { continue };
        let what = lines.iter().position(|l| l.starts_with(".description")).map(|at| {
            let last = lines[at..].iter().position(|l| l.ends_with("),")).map_or(lines.len(), |n| at + n + 1);
            said(&lines[at..last].join(" "))
        });
        let what = what.filter(|t| !t.is_empty());
        let (text, text_en) = if base == Base::Ingles {
            (what.as_ref().map(|_| String::new()), what)
        } else {
            (what.clone(), what.map(|_| String::new()))
        };
        abilities.push(AbilityInfo {
            id: id.to_string(),
            name: c.name.clone(),
            english: c.english.clone(),
            name_en: c.name_en.clone(),
            english_en: c.english_en.clone(),
            // The game says it in its own language: to who has Forge in the other one it would be of no help.
            text,
            text_en,
        });
    }

    // With the names of the person's, and the moves of their own.
    crate::moves::apply(host, root, &mut moves)?;
    let types = types_of(&r.defs.clone().read(&r.text(TYPES)?));
    let mut bases: Vec<String> = r.bases()?.into_iter().collect();
    bases.sort_unstable();
    let mut stones = r.stones()?;
    stones.splice(0..0, crate::items::like(host, root, &stones)?);
    Ok(Kit { available: true, bases, types, moves, abilities, stones })
}

/// The types something can be of, out of the engine's table of them.
pub(crate) fn types_of(text: &str) -> Vec<Choice> {
    designated_names(text, "TYPE_", ".name")
        .into_iter()
        .filter(|c| !["TYPE_NONE", "TYPE_MYSTERY", "TYPE_STELLAR"].contains(&c.id.as_str()))
        // The game cuts them short to fit in its boxes.
        .map(|c| {
            let key = &c.id["TYPE_".len()..];
            let Some(whole) = names::names().types.get(key) else { return c };
            Choice { name: whole.clone(), name_en: names::in_english().types.get(key).cloned(), ..c }
        })
        .collect()
}

/// The moves a Pokémon can know. After them come the ones of the Z crystals and of the giants.
pub(crate) fn real_moves(numbers: &str) -> HashSet<String> {
    numbers
        .lines()
        .map(str::trim)
        .take_while(|l| !l.starts_with("MOVES_COUNT ="))
        .filter_map(|l| l.split(|c| !is_word(c)).next())
        .filter(|w| w.starts_with("MOVE_") && *w != "MOVE_NONE" && *w != "MOVE_STRUGGLE")
        .map(str::to_string)
        .collect()
}

// ---------------------------------------------------------------- problems

fn tall(height: u32) -> bool {
    (1..=TALLEST).contains(&height)
}

fn heavy(weight: u32) -> bool {
    (1..=HEAVIEST).contains(&weight)
}

fn same_words(a: &str, b: &str) -> bool {
    a.split_whitespace().eq(b.split_whitespace())
}

/// What the Pokédex of the engine says of a Pokémon of the game.
fn came(host: &Host, root: &str, id: &str) -> Option<Dex> {
    Some(Reader::unchanged(host, root).ok()?.model(id).ok()?.dex)
}

/// What there is in the project, to tell what a Pokémon asks for that is not there.
struct Known {
    font: Font,
    species: HashSet<String>,
    bases: HashSet<String>,
    stones: HashSet<String>,
    moves: HashSet<String>,
    abilities: HashSet<String>,
    types: HashSet<String>,
}

impl Known {
    fn load(host: &Host, root: &str, own: &[Monster], new: Option<&Monster>) -> Result<Known> {
        let data = crate::gamedata::load(host, root)?;
        let kit = kit(host, root)?;
        if !kit.available {
            return Err(ForgeError::new("pokemon_engine", ""));
        }
        Known::of(&data, kit, Font::load(host, root)?, own.iter().chain(new))
    }

    fn of<'a>(data: &GameData, kit: Kit, font: Font, own: impl Iterator<Item = &'a Monster>) -> Result<Known> {
        let mut species: HashSet<String> = data.species.iter().map(|c| c.id.clone()).collect();
        species.extend(own.map(|m| constant(&m.id)));
        Ok(Known {
            font,
            species,
            bases: kit.bases.into_iter().collect(),
            stones: kit.stones.into_iter().collect(),
            moves: kit.moves.into_iter().map(|m| m.id).collect(),
            abilities: kit.abilities.into_iter().map(|a| a.id).collect(),
            types: kit.types.into_iter().map(|t| t.id).collect(),
        })
    }

    /// What the person has to change of a Pokémon. What the one it is like brings (`came`) is not theirs to change: in
    /// the Pokédex some giant ones weigh nothing, and some texts have more than what fits.
    fn wrong(&self, m: &Monster, came: impl FnOnce() -> Option<Dex>) -> Vec<(&'static str, String)> {
        let mut out = self.problems(m);
        let Some(dex) = m.dex.as_ref().filter(|_| out.iter().any(|(code, _)| ["size", "text_long"].contains(code)))
        else {
            return out;
        };
        let Some(came) = came() else { return out };
        let tall = tall(dex.height) || dex.height == came.height;
        let heavy = heavy(dex.weight) || dex.weight == came.weight;
        out.retain(|(code, _)| match *code {
            "size" => !tall || !heavy,
            "text_long" => !same_words(&dex.text, &came.text),
            _ => true,
        });
        out
    }

    /// What is wrong with it, on its own: a key under `pokemon.issue.*` and what it is about.
    fn problems(&self, m: &Monster) -> Vec<(&'static str, String)> {
        let mut out = Vec::new();
        let mut word = |text: &str, empty: &'static str, long: &'static str| {
            let n = text.trim().chars().count();
            if n == 0 {
                out.push((empty, String::new()));
            } else if n > NAME_LENGTH {
                out.push((long, format!("{n}/{NAME_LENGTH}")));
            }
            if let Some(c) = odd_letter(&self.font, text, "\n\\\"{}$") {
                out.push(("char", c.to_string()));
            }
        };
        word(&m.name, "name_empty", "name_long");
        if let Some(dex) = &m.dex {
            word(&dex.category, "category_empty", "category_long");
            let lines = dex_lines(&self.font, &dex.text);
            if lines.is_empty() {
                out.push(("text_empty", String::new()));
            } else if lines.len() > DEX_LINES {
                out.push(("text_long", format!("{}/{DEX_LINES}", lines.len())));
            }
            if let Some(c) = odd_letter(&self.font, &dex.text, "\\{}$") {
                out.push(("char", c.to_string()));
            }
            if !tall(dex.height) || !heavy(dex.weight) {
                out.push(("size", String::new()));
            }
        }
        if !self.bases.contains(&m.base) {
            out.push(("base", m.base.clone()));
        }
        if let Some(types) = &m.types {
            if !(1..=2).contains(&types.len()) || types.iter().any(|t| !self.types.contains(t)) {
                out.push(("types", types.join(", ")));
            }
        }
        if m.stats.is_some_and(|s| s.iter().any(|n| !(1..=255).contains(n))) {
            out.push(("stats", String::new()));
        }
        if let Some(abilities) = &m.abilities {
            if abilities[0] == "ABILITY_NONE" {
                out.push(("ability_first", String::new()));
            }
            out.extend(
                abilities
                    .iter()
                    .filter(|a| *a != "ABILITY_NONE" && !self.abilities.contains(*a))
                    .map(|a| ("ability", a.clone())),
            );
        }
        if let Some(moves) = &m.moves {
            if !moves.iter().any(|l| l.level <= 1) {
                out.push(("moves_first", String::new()));
            }
            if moves.len() > MAX_MOVES {
                out.push(("moves_many", format!("{}/{MAX_MOVES}", moves.len())));
            }
            for l in moves {
                if !self.moves.contains(&l.id) {
                    out.push(("move", l.id.clone()));
                }
                if l.level > 100 {
                    out.push(("level", l.level.to_string()));
                }
            }
        }
        for (e, from) in m.evolves.iter().map(|e| (e, false)).chain(m.from.iter().map(|e| (e, true))) {
            if e.species == constant(&m.id) {
                out.push(("evolves_itself", String::new()));
            } else if !self.species.contains(&e.species)
                // The one of the game that turns into it has to be one Forge can write to.
                || (from && !e.species.starts_with(&constant("")) && !self.bases.contains(&e.species))
            {
                out.push(("evolves_unknown", e.species.clone()));
            }
            match &e.how {
                How::Level { level } if !(2..=100).contains(level) => out.push(("level", level.to_string())),
                How::Item { item } if !self.stones.contains(item) => out.push(("item", item.clone())),
                _ => {}
            }
        }
        out
    }
}

/// What stops the game from being made with the person's Pokémon, one by one.
pub fn check(host: &Host, root: &str, data: &GameData) -> Result<Vec<Issue>> {
    let mut out = check_own(host, root, data)?;
    out.extend(game::check(host, root, data)?);
    Ok(out)
}

fn check_own(host: &Host, root: &str, data: &GameData) -> Result<Vec<Issue>> {
    let all = load(host, root)?;
    if all.is_empty() {
        return Ok(Vec::new());
    }
    let kit = kit(host, root)?;
    if !kit.available {
        return Err(ForgeError::new("pokemon_engine", ""));
    }
    let known = Known::of(data, kit, Font::load(host, root)?, all.iter())?;
    let issue =
        |m: &Monster, (code, detail)| Issue { id: m.id.clone(), name: m.name.clone(), name_en: None, code, detail };
    let wrong = |m: &Monster| known.wrong(m, || came(host, root, &m.base));
    Ok(all.iter().flat_map(|m| wrong(m).into_iter().map(|p| issue(m, p)).collect::<Vec<_>>()).collect())
}

/// How a text of the Pokédex will look.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct DexText {
    pub lines: Vec<String>,
    /// The lines there is room for.
    pub most: usize,
    /// A letter the game cannot write.
    pub bad_char: Option<char>,
}

pub fn dex_text(host: &Host, root: &str, text: &str) -> Result<DexText> {
    let font = Font::load(host, root)?;
    Ok(DexText { lines: dex_lines(&font, text), most: DEX_LINES, bad_char: odd_letter(&font, text, "\\{}$") })
}

/// The first letter of `text` that is not in the game's, or is one of `also`.
pub(crate) fn odd_letter(font: &Font, text: &str, also: &str) -> Option<char> {
    text.chars().find(|c| also.contains(*c)).or_else(|| font.unsupported(text))
}

/// The text of the Pokédex in the lines the game shows it in.
pub fn dex_lines(font: &Font, text: &str) -> Vec<String> {
    lines_of(font, text, DEX_WIDTH)
}

/// A text in lines of that width at most, in pixels.
pub(crate) fn lines_of(font: &Font, text: &str, width: u32) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        match lines.last_mut() {
            Some(line) if font.measure(&format!("{line} {word}")) <= width => {
                line.push(' ');
                line.push_str(word);
            }
            _ => lines.push(word.to_string()),
        }
    }
    lines
}

// ---------------------------------------------------------------- writing the engine

/// The engine's text without anything of Forge's.
fn pristine(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for line in without(text, START).split_inclusive('\n') {
        let t = line.trim_end();
        if let Some(before) = t.strip_suffix(IN_DEX) {
            out.push_str(before);
            out.push_str(&line[t.len()..]);
        } else if !t.ends_with(LINE) {
            out.push_str(line);
        }
    }
    out
}

fn page(rel: &'static str, text: &str) -> Page {
    Page::new(rel, text, START, "pokemon_engine")
}

/// The engine is one Forge can add Pokémon to: every place it writes in is there.
pub fn available(host: &Host, root: &str) -> Result<bool> {
    let _kept = fs::warm(host, root, &[SPECIES, POKEDEX, INFO, ORDERS]);
    let f = files(host, root);
    let mut texts = Vec::new();
    for rel in [SPECIES, POKEDEX, INFO, ORDERS] {
        match f.maybe(rel)?.map(String::from_utf8) {
            Some(Ok(text)) => texts.push(pristine(&text)),
            _ => return Ok(false),
        }
    }
    let none = Extras::default();
    Ok(in_species(&texts[0], &[]).is_ok()
        && in_pokedex(&texts[1], &[], None).is_ok()
        && in_info(&texts[2], true, false).is_ok()
        && in_orders(&texts[3], &[], &[], &none).is_ok())
}

/// The person's Pokémon by their number, with a gap where one was taken away.
fn by_slot(own: &[&Monster], prefix: &str) -> Vec<String> {
    let last = own.iter().map(|m| m.slot + 1).max().unwrap_or(0);
    (0..last)
        .map(|n| match own.iter().find(|m| m.slot == n) {
            Some(m) => format!("{prefix}FORGE_{}", m.id),
            // No name of a person's begins with this.
            None => format!("{prefix}FORGE__LIBRE_{n}"),
        })
        .collect()
}

fn in_species(text: &str, own: &[&Monster]) -> Result<String> {
    let mut page = page(SPECIES, text);
    let at = page.find(0, |l| l.starts_with("SPECIES_CUSTOM_END,"))?;
    page.put(at, &by_slot(own, "    SPECIES_").iter().map(|n| format!("{n},")).collect::<Vec<_>>());
    Ok(page.text())
}

/// `order`: the list one of the regions has instead of its own. In the others the person's go after the game's.
fn in_pokedex(text: &str, own: &[&Monster], order: Option<&order::Listed>) -> Result<String> {
    let mut page = page(POKEDEX, text);
    let mut sorted: Vec<&&Monster> = own.iter().collect();
    sorted.sort_by_key(|m| m.slot);
    // An order can be of nothing but the game's.
    if !own.is_empty() || order.is_none() {
        let numbers = by_slot(own, "NATIONAL_DEX_");
        let start = page.find(0, |l| l.starts_with("enum NationalDexOrder"))?;
        let at = page.find(start, |l| l == "};")?;
        page.put(at, &numbers.iter().map(|n| format!("    {n},")).collect::<Vec<_>>());

        let at = page.find(at, |l| l.starts_with("#define POKEMON_SLOTS_NUMBER"))?;
        let listed: String = sorted.iter().map(|m| format!(" F(FORGE_{})", m.id)).collect();
        let mut block = vec![format!("#define FORGE_POKEMON_DEX(F){listed}")];
        if let Some(last) = numbers.last() {
            block.push("#undef NATIONAL_DEX_COUNT".to_string());
            block.push(format!("#define NATIONAL_DEX_COUNT {last}"));
            if numbers.len() > SAVE_ROOM {
                // Room for all there can be at once: the saved games change of size only this time.
                block.push("#undef POKEMON_SLOTS_NUMBER".to_string());
                block.push(format!("#define POKEMON_SLOTS_NUMBER ({} + {ROOM})", numbers[0]));
            }
        }
        page.put(at + 1, &block);
    }

    for region in ["HOENN", "KANTO"] {
        match order.filter(|o| o.region == region) {
            Some(order) => order.put(&mut page)?,
            None if own.is_empty() && order.is_some() => {}
            None => at_the_end(&mut page, region, sorted.last().map(|m| m.id.as_str()))?,
        }
    }
    Ok(page.text())
}

/// The person's own go after the game's in the list of a region. `last_own`: the last one of them.
fn at_the_end(page: &mut Page, region: &str, last_own: Option<&str>) -> Result<()> {
    let name = format!("#define FOREACH_SPECIES_IN_{region}_DEX_ORDER(F)");
    let start = page.find(0, |l| l.starts_with(&name))?;
    let last = page.find(start, |l| !l.ends_with('\\'))?;
    page.lines[last].push_str(IN_DEX);
    // Older engines count them by the last one.
    let count = format!("#define {region}_DEX_COUNT ");
    if let (Ok(at), Some(id)) = (page.find(last, |l| l.starts_with(&count)), last_own) {
        let block = [format!("#undef {region}_DEX_COUNT"), format!("{count}({region}_DEX_FORGE_{id} + 1)")];
        page.put(at + 1, &block);
    }
    Ok(())
}

/// `code`: there are Pokémon of the person's. `over`: some Pokémon of the game has its entry said again in part.
fn in_info(text: &str, code: bool, over: bool) -> Result<String> {
    let mut page = page(INFO, text);
    let start = page.find(0, |l| l.starts_with("const struct SpeciesInfo gSpeciesInfo[]"))?;
    let end = page.find(start, |l| l == "};")?;
    let include = |rel: &str| format!("#include \"{}\"", rel.rsplit_once('/').map_or(rel, |(_, name)| name));
    if over {
        page.put(end + 1, &["#pragma GCC diagnostic pop".to_string()]);
    }
    page.put(end, &[include(TABLE)]);
    let mut before = Vec::new();
    if code {
        before.push(include(CODE));
    }
    if over {
        before.push("#pragma GCC diagnostic push".to_string());
        before.push("#pragma GCC diagnostic ignored \"-Woverride-init\"".to_string());
    }
    page.put(start, &before);
    Ok(page.text())
}

/// What the lists of the Pokédex sort every Pokémon by, by their number in it.
#[derive(Clone, Default)]
struct Extras {
    /// As a constant has it: `MR_MIME`.
    name: HashMap<String, String>,
    height: HashMap<String, u32>,
    weight: HashMap<String, u32>,
}

/// One of the person's in the lists the Pokédex is sorted by.
struct Sorted {
    number: String,
    /// What it is sorted by, written as the engine writes its own: `MR_MIME`.
    name: String,
    height: u32,
    weight: u32,
}

/// The one that is in a line of the lists.
fn number_in(line: &str) -> Option<&str> {
    line.trim().split(',').next().filter(|n| n.starts_with("NATIONAL_DEX_"))
}

/// What one of the game's is sorted by: what it is called or, if nobody says, what its number says. As the game's own
/// list goes, «Chi-Yu» is before «Chien-Pao».
fn sorted_as(number: &str, names: &HashMap<String, String>) -> String {
    names.get(number).map_or(&number["NATIONAL_DEX_".len()..], |name| name.as_str()).replace('_', " ")
}

/// The game's own list goes by what it calls them. In an engine in Spanish it can still go by their names in English,
/// that are the ones of their numbers: «Furioseta» is among the B there.
fn sorted_by(page: &Page, names: &HashMap<String, String>) -> Result<bool> {
    let start = page.find(0, |l| l.contains("gPokedexOrder_Alphabetical[]"))?;
    let end = page.find(start, |l| l == "};")?;
    let astray = |names: &HashMap<String, String>| {
        let all: Vec<String> =
            page.lines[start..end].iter().filter_map(|l| number_in(l)).map(|n| sorted_as(n, names)).collect();
        all.windows(2).filter(|two| two[0] > two[1]).count()
    };
    Ok(astray(names) <= astray(&HashMap::new()))
}

/// `moved`: the game's that go somewhere else in them because of what the person has changed.
fn in_orders(text: &str, own: &[Sorted], moved: &[game::Moved], all: &Extras) -> Result<String> {
    let mut page = page(ORDERS, text);
    let mut all = all.clone();
    for (number, (height, weight)) in moved.iter().filter_map(|m| Some((&m.number, m.size?))) {
        all.height.insert(number.clone(), height);
        all.weight.insert(number.clone(), weight);
    }
    if !sorted_by(&page, &all.name)? {
        all.name.clear();
    }
    let named = moved.iter().filter_map(|m| Some((&m.number, m.name.as_ref()?)));
    for (number, name) in own.iter().map(|o| (&o.number, &o.name)).chain(named) {
        all.name.insert(number.clone(), name.clone());
    }
    let name_of = |number: &str| sorted_as(number, &all.name);
    for (list, by) in [("Alphabetical", None), ("Weight", Some(&all.weight)), ("Height", Some(&all.height))] {
        let start = page.find(0, |l| l.contains(&format!("gPokedexOrder_{list}[]")))?;
        let mut again: Vec<Sorted> = Vec::new();
        for m in moved.iter().filter(|m| if by.is_some() { m.size.is_some() } else { m.name.is_some() }) {
            let end = page.find(start, |l| l == "};")?;
            // After the comma there may be which of its shapes it is: `NATIONAL_DEX_DEOXYS,//_NORMAL,`.
            let is = |l: &String| l.trim().split_once(',').is_some_and(|(number, _)| number == m.number);
            let Some(at) = page.lines[start..end].iter().position(is) else { continue };
            page.swap(start + at, &[]);
            let (height, weight) = m.size.unwrap_or_default();
            let name = m.name.clone().unwrap_or_default();
            again.push(Sorted { number: m.number.clone(), name, height, weight });
        }
        for o in own.iter().chain(&again) {
            let end = page.find(start, |l| l == "};")?;
            let size = if list == "Weight" { o.weight } else { o.height };
            let later = |l: &str| {
                number_in(l).is_some_and(|number| match by {
                    None => name_of(number) > o.name.replace('_', " "),
                    Some(sizes) => sizes.get(number).is_some_and(|n| *n > size),
                })
            };
            let at = page.lines[start..end].iter().position(|l| later(l)).map_or(end, |n| start + n);
            page.lines.insert(at, format!("    {},{LINE}", o.number));
        }
    }
    Ok(page.text())
}

/// What a Pokémon does not take from the one it is like: who that one is and what it turns into, in a battle or for
/// good.
const NOT_TAKEN: &[&str] = &[
    "speciesName",
    "natDexNum",
    "evolutions",
    "formSpeciesIdTable",
    "formChangeTable",
    "teachingType",
    "isTotem",
    "isMegaEvolution",
    "isPrimalReversion",
    "isUltraBurst",
    "isGigantamax",
    "isTeraForm",
    "isAlolanForm",
    "isGalarianForm",
    "isHisuianForm",
    "isPaldeanForm",
];

fn list_of(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// How the engine writes that something turns into `into`.
fn evolution(how: &How, into: &str) -> String {
    match how {
        How::Level { level } => format!("{{EVO_LEVEL, {level}, {into}}}"),
        How::Item { item } => format!("{{EVO_ITEM, {item}, {into}}}"),
        How::Friendship => {
            format!("{{EVO_LEVEL, 0, {into}, CONDITIONS({{IF_MIN_FRIENDSHIP, FRIENDSHIP_EVO_THRESHOLD}})}}")
        }
        How::Trade => format!("{{EVO_TRADE, 0, {into}}}"),
    }
}

/// What one Pokémon of the game or of the person's turns into because of the person's ones, by who it is.
fn turning(own: &[Monster]) -> BTreeMap<String, Vec<String>> {
    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut put = |who: String, what: String| {
        let list = out.entry(who).or_default();
        if !list.contains(&what) {
            list.push(what);
        }
    };
    for m in own {
        for e in &m.evolves {
            put(constant(&m.id), evolution(&e.how, &e.species));
        }
        if let Some(e) = &m.from {
            put(e.species.clone(), evolution(&e.how, &constant(&m.id)));
        }
    }
    out
}

/// A list of moves for the engine, by level.
fn learnset_code(list: &str, moves: &[Learned]) -> String {
    let mut sorted: Vec<&Learned> = moves.iter().collect();
    sorted.sort_by_key(|l| l.level.max(1));
    let lines = sorted.iter().map(|l| format!("    LEVEL_UP_MOVE({}, {}),\n", l.level.max(1), l.id));
    format!("static const struct LevelUpMove {list}[] = {{\n{}    LEVEL_UP_END\n}};\n", lines.collect::<String>())
}

/// The entries and what they need, while they are being written.
struct Writer<'a> {
    r: Reader<'a>,
    font: Font,
    code: String,
    table: String,
    /// What the ones of the game whose small one has other colours now say of it.
    again: Fits,
}

impl Writer<'_> {
    /// Names a graphic of Forge's the way the engine names the one it takes the place of.
    fn declare(&mut self, symbol: &str, new: &str, file: &str) -> Result<()> {
        self.code.push_str(&self.r.declaration(symbol, new, file)?);
        Ok(())
    }

    /// Makes the drawings of a Pokémon and says what its entry has instead of the other's.
    fn drawings(&mut self, m: &Monster, entry: &[Part]) -> Result<Vec<Part>> {
        let mut out: Vec<Part> = Vec::new();
        if m.look == Look::Same && m.hand.nothing() {
            return Ok(out);
        }
        let dir = format!("{MADE}/{}", m.id.to_lowercase());
        let d = self.r.last(m)?;
        let battle = m.hand.battle || matches!(m.look, Look::Own { .. });
        let coloured = battle || m.look != Look::Same;
        let mut made: Vec<(&str, &str, Vec<u8>)> = Vec::new();
        if battle {
            made.push(("frontPic", "anim_front.png", pokeart::write_sprite(&d.front)?));
            made.push(("backPic", "back.png", pokeart::write_sprite(&d.back)?));
            out.extend(self.r.placed(m, entry, &d)?);
        }
        if coloured {
            made.push(("palette", "normal.pal", write_colours(&d.colours)));
            made.push(("shinyPalette", "shiny.pal", write_colours(&d.shiny)));
        }
        if coloured || m.hand.icon.is_some() {
            let icon = pokeart::dressed(&d.icon, &self.r.shared()?.lists);
            made.push(("iconSprite", "icon.png", pokeart::write_sprite(&icon.picture)?));
            out.push(Part::field("iconPalIndex", icon.list));
        }
        for (field, file, bytes) in made {
            let rel = format!("{dir}/{file}");
            self.r.files.write(&rel, &bytes)?;
            let symbol = entry.iter().find(|p| p.name == field).map(|p| p.value().to_string()).unwrap_or_default();
            let new = format!("sForge_{field}_{}", m.id);
            self.declare(&symbol, &new, &rel)?;
            out.push(Part::field(field, new));
        }
        if let Some(print) = &d.footprint {
            let rel = format!("{dir}/footprint.png");
            self.r.files.write(&rel, print)?;
            // Any of the game's will do: only its name and its file change.
            let like =
                hand::any_footprint(self.r.pictures()?).ok_or_else(|| ForgeError::new("pokemon_base", "FOOTPRINT"))?;
            self.code.push_str("#if P_FOOTPRINTS\n");
            self.declare(&like, &format!("{}Forge_{}", hand::FOOTPRINT, m.id), &rel)?;
            self.code.push_str("#endif\n");
            out.push(Part { name: "FOOTPRINT".to_string(), text: format!("FOOTPRINT(Forge_{})", m.id) });
        }
        out.extend(self.going(m, entry, &dir)?);
        Ok(out)
    }

    /// How it goes about on the maps, if it is not like the other one.
    fn going(&mut self, m: &Monster, entry: &[Part], dir: &str) -> Result<Option<Part>> {
        let dyed = matches!(m.look, Look::Dyed { .. });
        let Some(g) = (if dyed || m.hand.follow { self.r.going(m)? } else { None }) else { return Ok(None) };
        let said = entry.iter().find(|p| p.name == GOES).and_then(|p| crate::drawings::mons::walk_args(&p.text));
        let Some(mut said) = said.filter(|s| s.len() > 6 && (dyed || g.body.art.mine)) else { return Ok(None) };
        let (table, picture) = (format!("sPicTable_Forge_{}", m.id), format!("sForge_overworld_{}", m.id));
        if g.body.art.mine {
            let rel = format!("{dir}/overworld.png");
            self.r.files.write(&rel, &self.r.files.bytes(&g.body.art.files[0])?)?;
            self.declare(&g.picture, &picture, &rel)?;
            let (w, h) = (g.sheet.width / 8, g.sheet.height / 8);
            let _ = writeln!(self.code, "static const struct SpriteFrameImage {table}[] = {{");
            let _ = writeln!(self.code, "    overworld_ascending_frames({picture}, {w}, {h}),\n}};");
            said[0] = &table;
        }
        let shiny = g.sheet.shiny.as_ref().unwrap_or(&g.sheet.colours);
        let lists = [("overworldPalette", "normal", &g.sheet.colours), ("overworldShinyPalette", "shiny", shiny)];
        let mut names = Vec::new();
        for (field, file, colours) in lists {
            let rel = format!("{dir}/overworld_{file}.pal");
            self.r.files.write(&rel, &write_colours(colours))?;
            let name = format!("sForge_{field}_{}", m.id);
            // Any of the game's will do: only its name and its file change.
            let like = said[5 + names.len()].to_string();
            self.declare(&like, &name, &rel)?;
            names.push(name);
        }
        said.truncate(5);
        said.extend(names.iter().map(String::as_str));
        Ok(Some(Part { name: GOES.to_string(), text: format!("{GOES}({})", said.join(", ")) }))
    }

    /// Writes a Pokémon. Returns how tall and heavy it is.
    fn pokemon(&mut self, m: &Monster, evolves: Option<&Vec<String>>) -> Result<(u32, u32)> {
        let entry = self.r.entry(&m.base)?;
        let _ = writeln!(self.code, "\n// {}, como {}", m.id, m.base);
        let mut drawn = self.drawings(m, &entry)?;
        if !m.motion.nothing() {
            let two = self.r.has_two(m, &entry)?;
            let motion = self.r.own_motion(m, two)?;
            drawn.retain(|p| !motion.iter().any(|new| new.name == p.name));
            drawn.extend(motion);
        }
        if let Some(fields) = self.again.get(&m.base).filter(|_| !drawn.iter().any(|d| d.name == "iconSprite")) {
            drawn.extend(fields.iter().map(|(field, value)| Part::field(field, value)));
        }
        let text = |s: &str| crate::scene::escape(s.trim());

        let mut new = vec![
            ("speciesName", format!("_(\"{}\")", text(&m.name))),
            ("natDexNum", format!("NATIONAL_DEX_FORGE_{}", m.id)),
        ];
        if let Some(types) = &m.types {
            new.push(("types", format!("MON_TYPES({})", types.join(", "))));
        }
        if let Some(s) = &m.stats {
            let fields = ["baseHP", "baseAttack", "baseDefense", "baseSpAttack", "baseSpDefense", "baseSpeed"];
            new.extend(fields.into_iter().zip(s).map(|(field, n)| (field, n.to_string())));
        }
        if let Some(a) = &m.abilities {
            new.push(("abilities", format!("{{ {} }}", a.join(", "))));
        }
        if let Some(dex) = &m.dex {
            new.push(("categoryName", format!("_(\"{}\")", text(&dex.category))));
            new.push(("height", dex.height.to_string()));
            new.push(("weight", dex.weight.to_string()));
            // The one of the Pokémon it is like, if it is left as it was, goes on as the engine writes it.
            let was = entry.iter().find(|p| p.name == "description").map_or("", |p| p.value());
            if !same_words(&self.r.dex_text(was)?, &dex.text) {
                let lines: Vec<String> =
                    dex_lines(&self.font, &text(&dex.text)).iter().map(|l| format!("            \"{l}")).collect();
                new.push(("description", format!("COMPOUND_STRING(\n{}\")", lines.join("\\n\"\n"))));
            }
        }
        if let Some(moves) = &m.moves {
            let list = format!("sForge_moves_{}", m.id);
            self.code.push_str(&learnset_code(&list, moves));
            new.push(("levelUpLearnset", list));
        }
        if let Some(evolves) = evolves {
            new.push(("evolutions", format!("EVOLUTION({})", evolves.join(", "))));
        }

        let alone = m.look != Look::Same || m.hand.battle;
        let goes = drawn.iter().any(|d| d.name == GOES);
        let gone = |p: &Part| {
            NOT_TAKEN.contains(&p.name.as_str())
                || new.iter().any(|(name, _)| *name == p.name)
                || drawn.iter().any(|d| d.name == p.name)
                // With other colours or another drawing there is no female one apart, and no shadow of the other's.
                || (alone && (p.name.ends_with("Female") || p.name.ends_with("_FEMALE")))
                || (m.hand.icon.is_some() && ["iconSpriteFemale", "iconPalIndexFemale"].contains(&p.name.as_str()))
                || (drawn.iter().any(|d| d.name == "SHADOW") && p.name == "NO_SHADOW")
                || (goes && (p.name.starts_with("OVERWORLD") || p.name.starts_with("overworld")))
        };
        let _ = writeln!(self.table, "    [{}] =\n    {{", constant(&m.id));
        for (name, value) in &new {
            let _ = writeln!(self.table, "        .{name} = {value},");
        }
        for p in drawn.iter().chain(entry.iter().filter(|p| !gone(p))) {
            let comma = if p.text.starts_with('.') { "," } else { "" };
            let _ = writeln!(self.table, "        {}{comma}", p.text);
        }
        let _ = writeln!(self.table, "    }},\n");
        let size = |field: &str| self.r.number(&entry, field).unwrap_or(0);
        Ok(m.dex.as_ref().map_or_else(|| (size("height"), size("weight")), |d| (d.height, d.weight)))
    }

    /// A Pokémon of the game that turns into one of the person's, besides whatever it turned into before.
    fn also_turns(&mut self, species: &str, into: &[String]) -> Result<()> {
        let entry = self.r.entry(species)?;
        let before = entry.iter().find(|p| p.name == "evolutions").map(|p| p.value()).unwrap_or_default();
        let before = before.strip_prefix("EVOLUTION(").and_then(|b| b.strip_suffix(')')).unwrap_or("");
        // The person's go first: the game takes the first one that can be.
        let all: Vec<String> = into.iter().cloned().chain(args(before).into_iter().map(list_of)).collect();
        let _ = writeln!(self.table, "    [{species}].evolutions = EVOLUTION({}),\n", all.join(", "));
        Ok(())
    }
}

/// What the engine's Pokémon are called and how tall and heavy they are, by their number in the Pokédex. The first of
/// each counts: the others are its forms.
fn sizes(r: &mut Reader) -> Result<Extras> {
    r.table()?;
    let mut out = Extras::default();
    for table in &r.families {
        let (mut number, mut name) = (None::<String>, String::new());
        for line in table.lines() {
            let Some((field, value)) = line.trim().strip_prefix('.').and_then(|l| l.split_once('=')) else {
                continue;
            };
            let value = value.trim().trim_end_matches(',');
            let into = match field.trim() {
                "speciesName" => {
                    name = names::as_constant(&said(value));
                    continue;
                }
                "natDexNum" => {
                    if !name.is_empty() {
                        out.name.entry(value.to_string()).or_insert(std::mem::take(&mut name));
                    }
                    number = Some(value.to_string());
                    continue;
                }
                "height" => &mut out.height,
                "weight" => &mut out.weight,
                _ => continue,
            };
            if let (Some(number), Some(n)) = (&number, r.defs.number(value).and_then(|n| n.try_into().ok())) {
                into.entry(number.clone()).or_insert(n);
            }
        }
    }
    Ok(out)
}

const CODE_HEAD: &str =
    "// Los Pokémon propios. Generado por SeCaVa Forge: no lo edites a mano, se rehace en cada compilación.\n";
const HEAD: &str = "// Generado por SeCaVa Forge. No lo edites a mano: se rehace en cada compilación.\n\n";

/// What the entries say again: the drawings and the cries that are the person's.
fn fits(host: &Host, root: &str) -> Result<Fits> {
    let mut fits = crate::drawings::fits(host, root)?;
    crate::sound::said(host, root, &mut fits)?;
    Ok(fits)
}

/// The lines that say again part of the entries of the game's Pokémon.
fn again(fits: &Fits) -> String {
    let one = |id: &String, fields: &BTreeMap<String, String>| {
        fields.iter().map(|(field, value)| format!("    [{id}].{field} = {value},\n")).collect::<String>()
    };
    fits.iter().map(|(id, fields)| one(id, fields)).collect()
}

/// What the person has chosen goes before what comes out of their drawings.
fn only_once(fits: &mut Fits, chosen: &Fits) {
    for (id, fields) in fits.iter_mut() {
        fields.retain(|field, _| !chosen.get(id).is_some_and(|c| c.contains_key(field)));
    }
    fits.retain(|_, fields| !fields.is_empty());
}

/// Writes the project's own Pokémon to the engine, and what the drawings of the game's need. Without any of that, its
/// files go back to being the engine's.
pub fn sync(host: &Host, root: &str) -> Result<()> {
    fs::together(host, root, || {
        let own = load(host, root)?;
        let f = files(host, root);
        let _kept = fs::warm(host, root, &[SPECIES, POKEDEX, INFO, ORDERS, order::RATING]);
        let mut texts = HashMap::new();
        for rel in [SPECIES, POKEDEX, INFO, ORDERS] {
            match f.maybe(rel)?.map(String::from_utf8) {
                Some(Ok(now)) => {
                    texts.insert(rel, pristine(&now));
                }
                // An engine without these files has nothing of Forge's to take back.
                _ if own.is_empty() => {}
                _ => return Err(ForgeError::new("pokemon_engine", rel)),
            }
        }
        let mut fits = fits(host, root)?;
        if own.is_empty() {
            icons::write(&f, &icons::Shared::default(), &icons::Again::default())?;
            let mut code = String::new();
            if texts.contains_key(INFO) && !(fits.is_empty() && game::load(host, root)?.is_empty()) {
                let mut r = Reader::new(host, root)?;
                r.table()?;
                code = r.dyes()? + &r.changed.code();
                only_once(&mut fits, &r.changed.fields);
                f.write(TABLE, format!("{HEAD}{}{}", again(&fits), again(&r.changed.fields)).as_bytes())?;
                texts.insert(INFO, in_info(&texts[INFO], !code.is_empty(), true)?);
                let moved = game::moved(&mut r)?;
                if !moved.is_empty() {
                    let sizes = sizes(&mut r)?;
                    texts.insert(ORDERS, in_orders(&texts[ORDERS], &[], &moved, &sizes)?);
                }
            } else {
                f.retire(TABLE)?;
            }
            let order = match order::load(host, root)?.kind {
                order::Kind::Game => None,
                _ => order::asked(&mut Reader::new(host, root)?, &own)?,
            };
            if let Some(order) = &order {
                let dex = texts.get(POKEDEX).ok_or_else(|| ForgeError::new("pokemon_engine", POKEDEX))?;
                texts.insert(POKEDEX, in_pokedex(dex, &[], Some(order))?);
            }
            order::sync_rating(&f, order.as_ref())?;
            match code.is_empty() {
                true => f.retire(CODE)?,
                false => f.write(CODE, format!("{CODE_HEAD}{code}").as_bytes())?,
            }
            for (rel, text) in &texts {
                f.write(rel, text.as_bytes())?;
            }
            return Ok(());
        }

        let mut w = Writer {
            r: Reader::new(host, root)?,
            font: Font::load(host, root)?,
            code: CODE_HEAD.to_string(),
            table: HEAD.to_string(),
            again: Fits::new(),
        };
        w.r.table()?;
        let icons = w.r.again()?;
        icons::write(&f, w.r.shared()?, &icons)?;
        w.code.push_str(&icons.code);
        w.again = icons.fits;
        w.code.push_str(&w.r.dyes()?);
        w.code.push_str(&w.r.changed.code());
        let mut turning = turning(&own);
        let mut sorted = Vec::new();
        for m in &own {
            let (height, weight) = w.pokemon(m, turning.remove(&constant(&m.id)).as_ref())?;
            // Its number stays when its name changes: it is sorted by what it is called now.
            let name = names::id_of(&m.name, &m.id, |_| false);
            sorted.push(Sorted { number: format!("NATIONAL_DEX_FORGE_{}", m.id), name, height, weight });
        }
        w.table.push_str(&again(&w.r.changed.fields));
        // The ones left are the game's.
        for (species, into) in &turning {
            w.also_turns(species, into)?;
        }
        for (id, fields) in std::mem::take(&mut w.again) {
            fits.entry(id).or_default().extend(fields);
        }
        only_once(&mut fits, &w.r.changed.fields);
        w.table.push_str(&again(&fits));
        let list: Vec<&Monster> = own.iter().collect();
        f.write(CODE, w.code.as_bytes())?;
        f.write(TABLE, w.table.as_bytes())?;
        f.write(SPECIES, in_species(&texts[SPECIES], &list)?.as_bytes())?;
        let order = order::asked(&mut w.r, &own)?;
        f.write(POKEDEX, in_pokedex(&texts[POKEDEX], &list, order.as_ref())?.as_bytes())?;
        order::sync_rating(&f, order.as_ref())?;
        let over = !turning.is_empty() || !fits.is_empty() || !w.r.changed.fields.is_empty();
        f.write(INFO, in_info(&texts[INFO], true, over)?.as_bytes())?;
        let (moved, sizes) = (game::moved(&mut w.r)?, sizes(&mut w.r)?);
        f.write(ORDERS, in_orders(&texts[ORDERS], &sorted, &moved, &sizes)?.as_bytes())
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::page::END;
    use crate::pokeart::tests::ball;

    pub(crate) fn own(id: &str, slot: usize, base: &str) -> Monster {
        Monster {
            id: id.into(),
            slot,
            name: "Pebblit".into(),
            base: base.into(),
            look: Look::Same,
            hand: Hand::default(),
            types: None,
            stats: None,
            abilities: None,
            moves: None,
            dex: None,
            evolves: Vec::new(),
            from: None,
            motion: Motion::default(),
        }
    }

    /// A name goes among the ones the game sorts by: what it calls the others or, in the list of some engines in
    /// Spanish, what they are called in English.
    #[test]
    fn a_name_goes_among_the_names_of_the_game() {
        let called = [("BRUTE_BONNET", "FURIOSETA"), ("SCREAM_TAIL", "COLAGRITO"), ("IRON_CROWN", "FERROTESTA")];
        let name = called.map(|(who, name)| (format!("NATIONAL_DEX_{who}"), name.to_string())).into();
        let all = Extras { name, ..Extras::default() };
        let list = |order: &[&str]| -> String { order.iter().map(|n| format!("    NATIONAL_DEX_{n},\n")).collect() };
        // The one that is after it.
        let next = |order: &[&str], name: &str| {
            let one = |list: &str, inside: &str| format!("const u16 gPokedexOrder_{list}[] =\n{{\n{inside}}};\n");
            let text = one("Alphabetical", &list(order)) + &one("Weight", "") + &one("Height", "");
            let own = Sorted { number: "NATIONAL_DEX_NEW".into(), name: name.into(), height: 1, weight: 1 };
            let text = in_orders(&text, &[own], &[], &all).unwrap();
            let (_, after) = text.split_once("NATIONAL_DEX_NEW,").unwrap();
            let after = after.lines().nth(1).unwrap().trim().trim_end_matches(',');
            after.strip_prefix("NATIONAL_DEX_").unwrap_or("").to_string()
        };
        let by_name = ["ABRA", "SCREAM_TAIL", "FERROSEED", "IRON_CROWN", "BRUTE_BONNET", "HYPNO", "INKAY", "SCRAGGY"];
        let by_number = ["ABRA", "BRUTE_BONNET", "FERROSEED", "HYPNO", "INKAY", "IRON_CROWN", "SCRAGGY", "SCREAM_TAIL"];
        for (name, among_names, among_numbers) in [
            ("AARON", "ABRA", "ABRA"),
            ("COCO", "SCREAM_TAIL", "FERROSEED"),
            ("FERROSO", "IRON_CROWN", "HYPNO"),
            ("GOTA", "HYPNO", "HYPNO"),
            ("IGLU", "INKAY", "INKAY"),
            ("SCRE", "", "SCREAM_TAIL"),
            ("ZUZU", "", ""),
        ] {
            assert_eq!((&*next(&by_name, name), &*next(&by_number, name)), (among_names, among_numbers), "{name}");
        }
    }

    #[test]
    fn an_entry_is_read_thing_by_thing() {
        let table = "    [SPECIES_A] = SOMETHING(1),\n    [SPECIES_PEB] =\n    {\n        .baseHP = 40,\n        .abilities = { ABILITY_X, ABILITY_NONE },\n        .speciesName = _(\"A, {B} (\\\"c\\\")\"),\n        SHADOW(-3, 4, SHADOW_SIZE_S)\n        NO_SHADOW\n        FOOTPRINT(Peb)\n        .evolutions = EVOLUTION({EVO_LEVEL, 16, SPECIES_B}\n                                ,{EVO_ITEM, ITEM_X, SPECIES_C}),\n    },\n";
        assert_eq!(body_of(table, "SPECIES_A"), None);
        let read = parts(body_of(table, "SPECIES_PEB").unwrap());
        let names: Vec<&str> = read.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["baseHP", "abilities", "speciesName", "SHADOW", "NO_SHADOW", "FOOTPRINT", "evolutions"]);
        assert_eq!(read[1].value(), "{ ABILITY_X, ABILITY_NONE }");
        assert_eq!(said(read[2].value()), "A, {B} (\"c\")");
        assert_eq!(read[3].text, "SHADOW(-3, 4, SHADOW_SIZE_S)");
        assert_eq!(constants(read[6].value(), "SPECIES_"), ["SPECIES_B", "SPECIES_C"]);
        assert_eq!(args("{A, 1}\n ,{B, 2},"), ["{A, 1}", "{B, 2}"]);
    }

    #[test]
    fn values_that_depend_on_the_settings() {
        let mut d = Defs::default();
        d.read("#define GEN_2 1\n#define GEN_9 8\n#define UPDATED GEN_9\n");
        assert_eq!(d.chosen("UPDATED >= GEN_2 ? TYPE_ROCK : TYPE_NORMAL"), "TYPE_ROCK");
        assert_eq!(d.chosen("UPDATED < GEN_2 ? TYPE_ROCK : TYPE_NORMAL"), "TYPE_NORMAL");
        assert_eq!(d.chosen(" TYPE_FIRE "), "TYPE_FIRE");
    }

    #[test]
    fn names_the_engine_takes() {
        assert_eq!(id_of(" Pájaro Azul ", &[]), "PAJARO_AZUL");
        assert_eq!(id_of("¡Ñu!", &[]), "NU");
        assert_eq!(id_of("★★", &[]), "POKEMON");
        assert_eq!(id_of("Peb", &[own("PEB", 0, ""), own("PEB_2", 1, "")]), "PEB_3");
    }

    #[test]
    fn a_gap_keeps_the_numbers_of_the_rest() {
        let (a, c) = (own("A", 0, ""), own("C", 2, ""));
        assert_eq!(by_slot(&[&c, &a], "X_"), ["X_FORGE_A", "X_FORGE__LIBRE_1", "X_FORGE_C"]);
    }

    #[test]
    fn who_turns_into_whom() {
        let mut a = own("A", 0, "");
        let mut b = own("B", 1, "");
        let level = |species: &str, level| Evolution { species: species.into(), how: How::Level { level } };
        a.evolves = vec![level("SPECIES_FORGE_B", 16)];
        // the same thing said from the other side is said once
        b.from = Some(level("SPECIES_FORGE_A", 16));
        a.from = Some(Evolution { species: "SPECIES_PEB".into(), how: How::Friendship });
        let t = turning(&[a, b]);
        assert_eq!(t["SPECIES_FORGE_A"], ["{EVO_LEVEL, 16, SPECIES_FORGE_B}"]);
        assert_eq!(
            t["SPECIES_PEB"],
            ["{EVO_LEVEL, 0, SPECIES_FORGE_A, CONDITIONS({IF_MIN_FRIENDSHIP, FRIENDSHIP_EVO_THRESHOLD})}"]
        );
    }

    /// A copy of the parts of the real engine this module reads and writes.
    pub(crate) fn engine() -> Option<(String, std::path::PathBuf)> {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let from = std::path::PathBuf::from(std::env::var("FORGE_TEST_DECOMP").ok()?);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let to = std::env::temp_dir().join(format!("forge-pokemon-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&to);
        fn copy(from: &std::path::Path, to: &std::path::Path) {
            if from.is_dir() {
                std::fs::create_dir_all(to).unwrap();
                for e in std::fs::read_dir(from).unwrap() {
                    let e = e.unwrap();
                    copy(&e.path(), &to.join(e.file_name()));
                }
            } else {
                std::fs::create_dir_all(to.parent().unwrap()).unwrap();
                std::fs::copy(from, to).unwrap();
            }
        }
        for rel in [
            "include/config",
            "include/constants",
            "src/data/pokemon",
            "src/data/graphics",
            "src/data/object_events",
            "src/event_object_movement.c",
            "src/data/items.h",
            "src/data/trainers.party",
            "src/battle_main.c",
            "src/fonts.c",
            order::RATING,
            "charmap.txt",
            MOVES,
            ABILITIES,
            TYPES,
            "graphics/pokemon/treecko",
            "graphics/pokemon/torchic",
            "graphics/pokemon/venusaur",
            "graphics/pokemon/pikachu",
            "graphics/pokemon/hippowdon",
            "graphics/pokemon/arceus",
            "graphics/pokemon/sneasel",
            "graphics/pokemon/unown",
            "graphics/pokemon/icon_palettes",
            "include/pokemon_animation.h",
            "src/pokemon_animation.c",
            "src/pokemon_sprite_visualizer.c",
        ] {
            copy(&from.join(rel), &to.join(rel));
        }
        Some((to.to_string_lossy().to_string(), to))
    }

    /// With `FORGE_TEST_DECOMP`: what the game says of a Pokémon, whatever its settings.
    #[test]
    fn reads_the_real_pokemon() {
        let Ok(root) = std::env::var("FORGE_TEST_DECOMP") else { return };
        let host = Host::Native;
        let m = model(&host, &root, "SPECIES_TREECKO").unwrap();
        assert_eq!((m.types.as_slice(), m.stats), (["TYPE_GRASS".to_string()].as_slice(), [40, 45, 35, 65, 55, 70]));
        assert_eq!(m.abilities, ["ABILITY_OVERGROW", "ABILITY_NONE", "ABILITY_UNBURDEN"]);
        assert_eq!((m.dex.height, m.dex.weight, m.evolves.as_slice()), (5, 50, ["SPECIES_GROVYLE".into()].as_slice()));
        assert!(!m.dex.category.is_empty() && m.dex.text.split(' ').count() > 10, "{:?}", m.dex);
        assert!(m.moves.iter().any(|l| l.level == 1 && l.id == "MOVE_POUND"), "{:?}", m.moves);
        // Types and abilities said with a name of the engine's, by its settings.
        assert_eq!(model(&host, &root, "SPECIES_RALTS").unwrap().types, ["TYPE_PSYCHIC", "TYPE_FAIRY"]);
        assert_eq!(model(&host, &root, "SPECIES_GENGAR").unwrap().abilities[0], "ABILITY_CURSED_BODY");
        // Every one a new Pokémon can be like can be read and drawn.
        let mut r = Reader::new(&host, &root).unwrap();
        let bases = r.bases().unwrap();
        assert!(bases.len() > 1300, "{}", bases.len());
        let font = Font::load(&host, &root).unwrap();
        let mut long = 0;
        for id in &bases {
            let m = r.model(id).unwrap_or_else(|e| panic!("{id}: {e}"));
            assert!(m.types.iter().all(|t| t.starts_with("TYPE_") && t.chars().all(is_word)), "{id}: {m:?}");
            assert!(m.abilities.iter().all(|a| a.starts_with("ABILITY_") && a.chars().all(is_word)), "{id}: {m:?}");
            assert!(
                (1..=2).contains(&m.types.len()) && m.stats.iter().all(|n| *n > 0) && !m.moves.is_empty(),
                "{id}: {m:?}"
            );
            long += usize::from(dex_lines(&font, &m.dex.text).len() > DEX_LINES);
            let entry = r.entry(id).unwrap();
            for field in ["frontPic", "backPic", "palette", "shinyPalette", "iconSprite"] {
                let symbol = entry.iter().find(|p| p.name == field).unwrap_or_else(|| panic!("{id} .{field}"));
                let d = r.declared(symbol.value()).unwrap_or_else(|e| panic!("{id}: {e}"));
                assert!(r.files.path(&d.source).exists(), "{id}: {}", d.source);
            }
        }
        // The room for the text is the one the engine's own keep to: hardly any goes over it.
        assert!(long * 100 < bases.len(), "{long}");
    }

    /// With `FORGE_TEST_DECOMP`: what there is to choose from has a name in Spanish.
    #[test]
    fn offers_what_the_engine_has() {
        let Ok(root) = std::env::var("FORGE_TEST_DECOMP") else { return };
        let kit = kit(&Host::Native, &root).unwrap();
        assert!(kit.available);
        assert_eq!(kit.types.len(), 18);
        assert!(kit.types.iter().any(|t| t.name == "Eléctrico"));
        let m = kit.moves.iter().find(|m| m.id == "MOVE_POUND").unwrap();
        assert_eq!(
            (m.name.as_str(), m.kind.as_str(), m.power, m.category),
            ("Destructor", "TYPE_NORMAL", 40, "physical")
        );
        assert!(kit.moves.len() > 800, "{}", kit.moves.len());
        for out in ["MOVE_MAX_GUARD", "MOVE_G_MAX_VINE_LASH", "MOVE_10000000_VOLT_THUNDERBOLT", "MOVE_NONE"] {
            assert!(!kit.moves.iter().any(|m| m.id == out), "{out}");
        }
        for m in &kit.moves {
            assert!(m.kind.starts_with("TYPE_") && !m.kind.contains(' '), "{m:?}");
            assert!(m.category == "status" || m.power > 0, "{m:?}");
        }
        assert!(kit.abilities.iter().any(|a| a.name == "Hedor") && kit.abilities.len() > 300);
        // What it does is said in the language of the game, and there is always something in the place of both.
        assert!(kit.abilities.iter().all(|a| a.text.is_some() == a.text_en.is_some()));
        for (item, turns) in [("ITEM_FIRE_STONE", true), ("ITEM_POTION", false), ("ITEM_NONE", false)] {
            assert_eq!(kit.stones.iter().any(|s| s == item), turns, "{item}");
        }
        let text = dex_text(&Host::Native, &root, &"Duerme de pie. ".repeat(20)).unwrap();
        assert!(text.lines.len() > text.most && text.bad_char.is_none());
        assert_eq!(dex_text(&Host::Native, &root, "漢").unwrap().bad_char, Some('漢'));
    }

    /// The evolution of one that is in the game is in it too, and what that one turns into. Two that only turn into each
    /// other are not.
    #[test]
    fn what_one_in_the_game_turns_into_is_in_it_too() {
        let of = |id: &str, uses: Uses| (id.to_string(), uses);
        let mut uses = BTreeMap::from([
            of("GRANDE", Uses::default()),
            of("CHICO", Uses { scenes: 1, ..Default::default() }),
            of("ENORME", Uses::default()),
            of("SOLO", Uses::default()),
            of("OTRO", Uses::default()),
            of("NUEVO", Uses::default()),
        ]);
        let mut turns = Vec::new();
        for (from, into) in [("GRANDE", "ENORME"), ("CHICO", "GRANDE"), ("SOLO", "OTRO"), ("OTRO", "SOLO")] {
            turns.push((constant(from), constant(into)));
        }
        turns.push(("SPECIES_EEVEE".into(), constant("NUEVO")));
        turns.push((constant("CHICO"), "SPECIES_MEW".into()));
        grown(&mut uses, &turns);
        let grows = |id: &str| uses[id].grows.clone();
        assert_eq!((grows("GRANDE"), grows("ENORME")), (vec![constant("CHICO")], vec![constant("GRANDE")]));
        assert_eq!(grows("NUEVO"), ["SPECIES_EEVEE"]);
        assert!(["CHICO", "SOLO", "OTRO"].iter().all(|id| grows(id).is_empty()));
    }

    /// With `FORGE_TEST_DECOMP`: Pokémon of the person's own are written to the real engine, and taken away without
    /// leaving anything.
    #[test]
    fn writes_them_to_the_real_engine_and_takes_them_away() {
        let Some((root, dir)) = engine() else { return };
        let host = Host::Native;
        let read = |rel: &str| std::fs::read_to_string(dir.join(rel)).unwrap();
        let before = [SPECIES, POKEDEX, INFO, ORDERS].map(read);
        assert!(available(&host, &root).unwrap());
        sync(&host, &root).unwrap();
        assert_eq!([SPECIES, POKEDEX, INFO, ORDERS].map(read), before);

        let mut first = own("", 0, "SPECIES_TREECKO");
        first.name = "Pebblit".into();
        first.evolves =
            vec![Evolution { species: "SPECIES_TORCHIC".into(), how: How::Item { item: "ITEM_FIRE_STONE".into() } }];
        let first = save(&host, &root, first, None, None).unwrap();
        assert_eq!((first.id.as_str(), first.slot), ("PEBBLIT", 0));
        let mut second = own("", 0, "SPECIES_TORCHIC");
        second.name = "Rocón".into();
        second.look = Look::Own { shiny: 120, back: false };
        second.types = Some(vec!["TYPE_ROCK".into(), "TYPE_FAIRY".into()]);
        second.stats = Some([1, 2, 3, 4, 5, 6]);
        second.abilities = Some(["ABILITY_STURDY".into(), "ABILITY_NONE".into(), "ABILITY_STENCH".into()]);
        second.moves = Some(vec![
            Learned { level: 7, id: "MOVE_ROCK_THROW".into() },
            Learned { level: 1, id: "MOVE_TACKLE".into() },
        ]);
        second.dex =
            Some(Dex { category: "Canto".into(), height: 3, weight: 1, text: "Rueda \"mucho\" y duerme.".into() });
        second.from = Some(Evolution { species: "SPECIES_TREECKO".into(), how: How::Level { level: 12 } });
        assert_eq!(save(&host, &root, second.clone(), None, None).unwrap_err().code, "pokemon_art_missing");
        let second = save(&host, &root, second, Some(&ball(40, 30, 2)), None).unwrap();
        assert_eq!((second.id.as_str(), second.slot), ("ROCON", 1));
        let mut third = own("", 0, "SPECIES_TREECKO");
        third.name = "Otro".into();
        third.look = Look::Dyed { turn: 90, shiny: 200 };
        let third = save(&host, &root, third, None, None).unwrap();

        // One that is only seen in a movie is not one that the player can come across.
        let films = dir.join("forge/peliculas.json");
        let front = r#"{"front":{"who":{"kind":"pokemon","id":"SPECIES_FORGE_OTRO","which":"battle"}}}"#;
        let film = |id: &str, name: &str| format!(r#"{{"id":"{id}","name":"{name}","scenes":[{{}},{front}]}}"#);
        std::fs::write(&films, format!(r#"{{"movies":[{},{}]}}"#, film(INTRO, ""), film("fin", "El final"))).unwrap();
        let seen = view(&host, &root).unwrap();
        std::fs::remove_file(films).unwrap();
        assert!(seen.available && seen.issues.is_empty(), "{:?}", seen.issues);
        let grown = Uses { grows: vec!["SPECIES_TREECKO".into()], ..Default::default() };
        assert_eq!((seen.pokemon.len(), seen.faces.len(), seen.uses["ROCON"].clone()), (3, 3, grown));
        assert_eq!(seen.uses["OTRO"], Uses { films: vec!["".into(), "El final".into()], ..Default::default() });
        assert!(!seen.uses["OTRO"].any());
        sync(&host, &root).unwrap();
        assert!(read(SPECIES).contains(&format!(
            "{START}\n    SPECIES_FORGE_PEBBLIT,\n    SPECIES_FORGE_ROCON,\n    SPECIES_FORGE_OTRO,\n{END}\n    SPECIES_CUSTOM_END,"
        )));
        let dex = read(POKEDEX);
        assert!(dex.contains(&format!("    NATIONAL_DEX_FORGE_OTRO,\n{END}\n}};")));
        assert!(dex.contains("#define FORGE_POKEMON_DEX(F) F(FORGE_PEBBLIT) F(FORGE_ROCON) F(FORGE_OTRO)\n#undef NATIONAL_DEX_COUNT\n#define NATIONAL_DEX_COUNT NATIONAL_DEX_FORGE_OTRO\n"));
        assert!(
            dex.contains("    F(DEOXYS) FORGE_POKEMON_DEX(F)\n") && dex.contains("    F(MEW) FORGE_POKEMON_DEX(F)\n")
        );
        assert!(!dex.contains("#undef POKEMON_SLOTS_NUMBER"));
        let info = read(INFO);
        let at = |text: &str| info.find(text).unwrap_or_else(|| panic!("{text}"));
        assert!(at("#include \"forge_pokemon.h\"") < at("#pragma GCC diagnostic ignored"));
        assert!(at("#pragma GCC diagnostic ignored") < at("gSpeciesInfo[] ="));
        assert!(at("[SPECIES_EGG] =") < at("#include \"forge_species_info.h\""));
        assert!(at("#include \"forge_species_info.h\"") < at("#pragma GCC diagnostic pop"));

        let table = read(TABLE);
        let entry = |id: &str| parts(body_of(&table, id).unwrap());
        let value = |id: &str, field: &str| {
            let e = entry(id);
            let found: Vec<_> = e.iter().filter(|p| p.name == field).collect();
            assert_eq!(found.len(), 1, "{id} .{field}");
            found[0].text.clone()
        };
        assert_eq!(value("SPECIES_FORGE_PEBBLIT", "speciesName"), ".speciesName = _(\"Pebblit\")");
        assert_eq!(
            value("SPECIES_FORGE_PEBBLIT", "evolutions"),
            ".evolutions = EVOLUTION({EVO_ITEM, ITEM_FIRE_STONE, SPECIES_TORCHIC})"
        );
        assert_eq!(value("SPECIES_FORGE_PEBBLIT", "frontPic"), ".frontPic = gMonFrontPic_Treecko");
        assert_eq!(value("SPECIES_FORGE_PEBBLIT", "cryId"), ".cryId = CRY_TREECKO");
        let rocon = "SPECIES_FORGE_ROCON";
        assert_eq!(value(rocon, "types"), ".types = MON_TYPES(TYPE_ROCK, TYPE_FAIRY)");
        assert_eq!(value(rocon, "baseSpeed"), ".baseSpeed = 6");
        assert_eq!(value(rocon, "frontPicSize"), ".frontPicSize = MON_COORDS_SIZE(40, 30)");
        assert_eq!(value(rocon, "SHADOW"), "SHADOW(0, -4, SHADOW_SIZE_S)");
        assert_eq!(value(rocon, "levelUpLearnset"), ".levelUpLearnset = sForge_moves_ROCON");
        assert!(value(rocon, "description").contains("\"Rueda “mucho” y duerme.\")"));
        assert!(!entry(rocon).iter().any(|p| p.name.contains("Female") || p.name == "evolutions"));
        assert!(table.contains(
            "    [SPECIES_TREECKO].evolutions = EVOLUTION({EVO_LEVEL, 12, SPECIES_FORGE_ROCON}, {EVO_LEVEL, 16, SPECIES_GROVYLE}),\n"
        ));
        // No entry says anything twice, and the engine's is all there.
        for id in ["SPECIES_FORGE_PEBBLIT", rocon, "SPECIES_FORGE_OTRO"] {
            let e = entry(id);
            let names: HashSet<&str> = e.iter().map(|p| p.name.as_str()).collect();
            assert_eq!(names.len(), e.len(), "{id}");
            assert!(e.len() > 40, "{id}: {}", e.len());
        }

        let code = read(CODE);
        assert!(code.contains("static const struct LevelUpMove sForge_moves_ROCON[] = {\n    LEVEL_UP_MOVE(1, MOVE_TACKLE),\n    LEVEL_UP_MOVE(7, MOVE_ROCK_THROW),\n    LEVEL_UP_END\n};\n"));
        assert!(code.contains("static const u32 sForge_frontPic_ROCON[] = INCGFX_U32(\"graphics/pokemon/forge/rocon/anim_front.png\", \".4bpp.smol\");\n"), "{code}");
        assert!(code.contains("static const u16 sForge_shinyPalette_OTRO[] = INCGFX_U16(\"graphics/pokemon/forge/otro/shiny.pal\", \".gbapal\");\n"));
        assert!(!code.contains("sForge_frontPic_OTRO") && !code.contains("PEBBLIT["));
        for file in ["rocon/anim_front.png", "rocon/back.png", "rocon/normal.pal", "rocon/icon.png", "otro/icon.png"] {
            assert!(dir.join(MADE).join(file).exists(), "{file}");
        }

        // Each in its place of the lists: one of a hundred grams among the lightest, by the letters where it goes.
        let orders = read(ORDERS);
        let line = |text: &str| orders.lines().position(|l| l.trim_start().starts_with(text)).unwrap();
        let mine = line("NATIONAL_DEX_FORGE_PEBBLIT,");
        assert!(line("NATIONAL_DEX_PAWNIARD,") < mine && mine < line("NATIONAL_DEX_PECHARUNT,"));
        assert_eq!(orders.matches("NATIONAL_DEX_FORGE_ROCON, // SeCaVa Forge").count(), 3);

        // A second time changes nothing.
        let now = [SPECIES, POKEDEX, INFO, ORDERS, CODE, TABLE].map(read);
        sync(&host, &root).unwrap();
        assert_eq!([SPECIES, POKEDEX, INFO, ORDERS, CODE, TABLE].map(read), now);

        // One less: the others keep their numbers, and nobody turns into it.
        remove(&host, &root, "ROCON").unwrap();
        sync(&host, &root).unwrap();
        assert!(read(SPECIES)
            .contains("    SPECIES_FORGE_PEBBLIT,\n    SPECIES_FORGE__LIBRE_1,\n    SPECIES_FORGE_OTRO,\n"));
        assert!(!read(TABLE).contains("ROCON"));
        // Nor is anything said again of the game's when nobody has a small one of its own.
        remove(&host, &root, "OTRO").unwrap();
        sync(&host, &root).unwrap();
        assert!(!read(INFO).contains("#pragma"));
        remove(&host, &root, "PEBBLIT").unwrap();
        assert_eq!(third.slot, 2);
        sync(&host, &root).unwrap();
        assert_eq!([SPECIES, POKEDEX, INFO, ORDERS].map(read), before);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// With `FORGE_TEST_DECOMP`: what cannot be is told before it is saved.
    #[test]
    fn tells_what_is_wrong() {
        let Some((root, dir)) = engine() else { return };
        let host = Host::Native;
        let known = Known::load(&host, &root, &[], None).unwrap();
        let problems = |change: &dyn Fn(&mut Monster)| {
            let mut m = own("X", 0, "SPECIES_TREECKO");
            change(&mut m);
            known.problems(&m).into_iter().map(|(code, _)| code).collect::<Vec<_>>()
        };
        assert!(problems(&|_| {}).is_empty());
        assert_eq!(problems(&|m| m.name = " ".into()), ["name_empty"]);
        assert_eq!(problems(&|m| m.name = "Demasiado largo".into()), ["name_long"]);
        assert_eq!(problems(&|m| m.name = "Peb★".into()), ["char"]);
        assert_eq!(problems(&|m| m.base = "SPECIES_UNOWN_B".into()), ["base"]);
        assert_eq!(problems(&|m| m.types = Some(vec![])), ["types"]);
        assert_eq!(problems(&|m| m.stats = Some([0, 1, 1, 1, 1, 1])), ["stats"]);
        assert_eq!(problems(&|m| m.abilities = Some(["ABILITY_NONE"; 3].map(String::from))), ["ability_first"]);
        assert_eq!(
            problems(&|m| m.moves = Some(vec![Learned { level: 5, id: "MOVE_NADA".into() }])),
            ["moves_first", "move"]
        );
        let dex = |text: &str| Some(Dex { category: "Roca".into(), height: 1, weight: 1, text: text.into() });
        assert_eq!(problems(&|m| m.dex = dex(&"palabra ".repeat(60))), ["text_long"]);
        assert_eq!(problems(&|m| m.dex = Some(Dex { height: 0, ..dex("Bien.").unwrap() })), ["size"]);
        let turns = |species: &str, how: How| Evolution { species: species.into(), how };
        assert_eq!(problems(&|m| m.evolves = vec![turns("SPECIES_FORGE_X", How::Trade)]), ["evolves_itself"]);
        assert_eq!(
            problems(&|m| m.evolves = vec![turns("SPECIES_NADIE", How::Level { level: 1 })]),
            ["evolves_unknown", "level"]
        );
        assert_eq!(problems(&|m| m.from = Some(turns("SPECIES_UNOWN_B", How::Friendship))), ["evolves_unknown"]);
        assert_eq!(
            problems(&|m| m.evolves = vec![turns("SPECIES_MEW", How::Item { item: "ITEM_NADA".into() })]),
            ["item"]
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// With `FORGE_TEST_DECOMP`: with the seventh the saved games make room for all of them at once.
    #[test]
    fn the_saved_game_grows_once() {
        let Ok(root) = std::env::var("FORGE_TEST_DECOMP") else { return };
        let text = read_text(&Host::Native, &root, POKEDEX).unwrap();
        let many: Vec<Monster> = (0..8).map(|n| own(&format!("P{n}"), n, "")).collect();
        let some = |n: usize| in_pokedex(&text, &many.iter().take(n).collect::<Vec<_>>(), None).unwrap();
        assert!(!some(SAVE_ROOM).contains("#undef POKEMON_SLOTS_NUMBER"));
        for n in [SAVE_ROOM + 1, SAVE_ROOM + 2] {
            assert!(some(n).contains("#define POKEMON_SLOTS_NUMBER (NATIONAL_DEX_FORGE_P0 + 100)"));
        }
        assert_eq!(pristine(&some(8)), text);
    }

    /// With `FORGE_TEST_DECOMP`: the drawings of the real Pokémon are shown, with every tint.
    #[test]
    fn shows_the_real_drawings() {
        let Ok(root) = std::env::var("FORGE_TEST_DECOMP") else { return };
        let host = Host::Native;
        let s = show(&host, &root, "SPECIES_TREECKO").unwrap();
        assert_eq!(s.tints.len(), 11);
        for url in [&s.seen.front, &s.seen.back, &s.seen.shiny, &s.seen.icon, &s.tints[3].icon] {
            assert!(url.starts_with("data:image/png;base64,"));
        }
        let o = show_own(&host, &root, None, Some(&ball(40, 30, 3)), None, false).unwrap();
        assert_eq!((o.tints.len(), o.notes), (11, Notes::default()));
        assert_eq!(show_own(&host, &root, Some("NADIE"), None, None, true).unwrap_err().code, "pokemon_art_missing");
    }
}
