//! Scenes: what NPCs say and do, edited as blocks in the interface, and what happens in a place by itself.
//!
//! The easy source lives in `forge/mapas/<Map>.json`, one file per map. On
//! every build it is checked and turned into engine script code
//! (`data/forge/escenas.inc`), and the NPCs are written into the map's own
//! `map.json`, so Porymap still shows them. The scenes that start by themselves are not written into any
//! file of the game's maps: the script file carries a list of them that the engine looks up (see
//! [`crate::hooks`]).

use crate::base::bytes;
use crate::error::{ForgeError, Result};
use crate::fsx as fs;
use crate::gamedata::{played, read_text, GameData};
use crate::host::Host;
use crate::project::Game;
use crate::trainers::{Fighter, Kit};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt::Write as _;
use std::path::PathBuf;

mod deals;
mod things;
pub use deals::{Good, Prize};
pub(crate) use things::taken_flag_name;
pub use things::{label as thing_label, room, Holds, Painted, Room, Thing, BALL};

pub const FORMAT: u32 = 1;
pub const SCRIPT_FILE: &str = "data/forge/escenas.inc";
const INCLUDE_LINE: &str = "\t.include \"data/forge/escenas.inc\"";
const LOCALID_PREFIX: &str = "LOCALID_FORGE_";
/// Usable width of a line in the field message box, in pixels.
pub const LINE_WIDTH: u32 = 208;
/// Width reserved for the player's name, or the rival's (7 letters of up to 8 px).
const PLAYER_NAME_WIDTH: u32 = 56;
/// Messages are expanded into a 1000 byte buffer (`gStringVar4`).
pub(crate) const MAX_MESSAGE_BYTES: usize = 900;
const MAX_OPTION_WIDTH: u32 = 120;
const MAX_SPEAKER_WIDTH: u32 = 64;
const MAX_OBJECTS: usize = 64;
/// Tiles one scene can start on.
const MAX_TILES: usize = 256;
/// Forge's own pieces of the engine that a scene calls (written by [`crate::hooks`]).
pub(crate) const LOOK_NATIVE: &str = "ForgeElegirAspecto";
pub(crate) const NAME_NATIVE: &str = "ForgePonerNombre";
pub(crate) const HOME_NATIVE: &str = "ForgeAquiVuelves";
/// The list of the scenes that start by themselves, where the engine looks them up, and how many there are.
pub(crate) const AUTOS_TABLE: &str = "gForgeSolas";
pub(crate) const AUTOS_COUNT: &str = "gForgeSolasNumero";
/// Placeholder the user types for the player's name.
pub const PLAYER_TAG: &str = "{JUGADOR}";
/// Placeholder the user types for the rival's name.
pub const RIVAL_TAG: &str = "{RIVAL}";
/// The names a text can have, as the user types them and as the game has them.
pub(crate) const NAME_TAGS: [(&str, &str); 2] = [(PLAYER_TAG, "{PLAYER}"), (RIVAL_TAG, "{RIVAL}")];

// ---------------------------------------------------------------- model

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct MapScenes {
    #[serde(default)]
    pub format: u32,
    #[serde(default)]
    pub npcs: Vec<Npc>,
    /// What happens in the place without anyone being spoken to.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub autos: Vec<Auto>,
    /// What there is to look at or to pick up: signs, objects, PCs.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub things: Vec<Thing>,
}

impl MapScenes {
    fn is_empty(&self) -> bool {
        self.npcs.is_empty() && self.autos.is_empty() && self.things.is_empty()
    }

    /// Every scene of the map made block by block, whoever it is of.
    pub(crate) fn scenes(&self) -> impl Iterator<Item = &Vec<Step>> {
        let people = self.npcs.iter().map(|n| &n.scene);
        people.chain(self.autos.iter().map(|a| &a.scene)).chain(self.things.iter().map(|t| &t.scene))
    }
}

/// A scene that starts by itself.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Auto {
    /// Short name, unique among the scenes of the map that start by themselves: like a person's.
    pub id: String,
    /// What the author calls it («Llegada al pueblo»). `id` is made from it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub when: Trigger,
    /// It happens once and never again. A scene that starts on arriving is always like that.
    #[serde(default = "yes")]
    pub once: bool,
    /// What happens, when it was chosen from the short list of the guided steps. It wins over `scene`, which
    /// is for scenes made block by block.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub does: Option<Happens>,
    #[serde(default)]
    pub scene: Vec<Step>,
}

/// What starts a scene of those.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Trigger {
    /// The first time the player is in the place, however they got there.
    Arrive,
    /// The player steps on any of these tiles.
    Tiles { tiles: Vec<Tile> },
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub struct Tile {
    pub x: i64,
    pub y: i64,
}

/// The usual things that happen by themselves, each with the few words it needs.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Happens {
    /// One thing after another is told, with nobody saying it.
    Tell { texts: Vec<String> },
    /// The player says who they are: a boy or a girl and, if `name`, what they are called. `before` is told
    /// first and `after` at the end.
    Hero {
        #[serde(default)]
        before: Vec<String>,
        ask: String,
        boy: String,
        girl: String,
        #[serde(default = "yes")]
        name: bool,
        #[serde(default)]
        after: Vec<String>,
    },
    /// Whoever steps there is told `text` and goes back a step, until `needs` is so. It has nothing to remember:
    /// it asks every time. Only for a scene that starts on some tiles.
    Stop { needs: Cond, text: String },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Npc {
    /// Short name, unique in the map: lowercase letters, digits and `_`.
    pub id: String,
    #[serde(deserialize_with = "look")]
    pub sprite: String,
    pub x: i64,
    pub y: i64,
    #[serde(default)]
    pub movement: Movement,
    #[serde(default)]
    pub facing: Dir,
    /// Turns towards the player when spoken to.
    #[serde(default = "yes")]
    pub face_player: bool,
    /// What the person is called, as the author wrote it («Abuela Rosa»). `id` is made from it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// What happens when the player talks to them, when it was chosen from the short list of the guided
    /// steps. It wins over `scene`, which is for scenes made block by block.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub does: Option<Does>,
    #[serde(default)]
    pub scene: Vec<Step>,
}

/// What a person looks like. The game's own can have a look that its story decides (`OBJ_EVENT_GFX_VAR_0`) or none at
/// all (`0`), which is no look for one of the author's who takes their place: they begin with a usual one.
fn look<'de, D: serde::Deserializer<'de>>(from: D) -> std::result::Result<String, D::Error> {
    let sprite = String::deserialize(from)?;
    let none = sprite.starts_with("OBJ_EVENT_GFX_VAR_") || sprite == "0";
    Ok(if none { "OBJ_EVENT_GFX_BOY_1".into() } else { sprite })
}

/// The usual things a person does when spoken to, each with the few words it needs.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Does {
    /// Says one thing after another.
    Say { texts: Vec<String> },
    /// Gives something once; afterwards only says `after`.
    Item {
        item: String,
        #[serde(default = "one")]
        amount: u32,
        before: String,
        after: String,
    },
    /// Gives a Pokémon once; afterwards only says `after`.
    Pokemon { species: String, level: u32, before: String, after: String },
    /// Heals the player's Pokémon every time. With `home`, it is also where the player wakes up from then on
    /// when they run out of Pokémon.
    Heal {
        before: String,
        after: String,
        #[serde(default, skip_serializing_if = "no")]
        home: bool,
    },
    /// Challenges the player with a trainer of the author's: on sight from `sight` tiles away (0: only when
    /// spoken to). Says `intro` before, `defeat` on losing and `after` from then on. With a `prize`, hands it
    /// over once, after losing.
    Battle {
        fighter: Fighter,
        sight: u32,
        intro: String,
        defeat: String,
        after: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        prize: Option<Prize>,
    },
    /// Sells things: says `before` on being spoken to and `after` when the player is done.
    Shop { goods: Vec<Good>, before: String, after: String },
    /// Stands in the way saying `before` until `needs` is so. Then says `after` and leaves for good, keeping what
    /// was asked for (the object, the money) with `take`.
    Guard {
        needs: Cond,
        #[serde(default, skip_serializing_if = "no")]
        take: bool,
        before: String,
        after: String,
    },
}

fn yes() -> bool {
    true
}

/// A choice left as it usually is has no line in the file.
fn no(chosen: &bool) -> bool {
    !chosen
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Movement {
    #[default]
    Still,
    LookAround,
    Wander,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Dir {
    #[default]
    Down,
    Up,
    Left,
    Right,
}

impl Dir {
    fn word(self) -> &'static str {
        match self {
            Dir::Down => "down",
            Dir::Up => "up",
            Dir::Left => "left",
            Dir::Right => "right",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MoveKind {
    Walk,
    WalkSlow,
    Run,
    Jump,
    Face,
    InPlace,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MoveStep {
    pub kind: MoveKind,
    pub dir: Dir,
    #[serde(default = "one")]
    pub times: u32,
}

fn one() -> u32 {
    1
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Emote {
    Exclamation,
    Question,
    Heart,
    DoubleExclamation,
    Cross,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Fade {
    ToBlack,
    FromBlack,
    ToWhite,
    FromWhite,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Transition {
    #[default]
    Normal,
    Door,
    Silent,
    White,
    Teleport,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum VarOp {
    Set,
    Add,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Give {
    Give,
    Take,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Cmp {
    Eq,
    Ne,
    Lt,
    Gt,
    Le,
    Ge,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Branch {
    pub label: String,
    #[serde(default)]
    pub steps: Vec<Step>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Cond {
    Flag {
        flag: String,
        set: bool,
    },
    Var {
        var: String,
        cmp: Cmp,
        value: u16,
    },
    Defeated {
        trainer: String,
    },
    /// The player has the badge of this number, from 1 to 8.
    Badge {
        badge: u32,
    },
    /// The player has this many badges or more, whichever they are.
    Badges {
        count: u32,
    },
    /// The player carries at least so many of an object.
    HasItem {
        item: String,
        #[serde(default = "one")]
        amount: u32,
    },
    /// The player has at least this much money.
    Money {
        amount: u32,
    },
}

/// `who` in a step: `player`, `self` (the NPC whose scene it is) or the id of
/// another Forge NPC on the same map.
pub type Actor = String;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Step {
    Say {
        #[serde(default)]
        speaker: Option<String>,
        text: String,
    },
    Ask {
        text: String,
        #[serde(default)]
        yes: Vec<Step>,
        #[serde(default)]
        no: Vec<Step>,
    },
    Choose {
        text: String,
        options: Vec<Branch>,
    },
    Move {
        who: Actor,
        path: Vec<MoveStep>,
    },
    Emote {
        who: Actor,
        emote: Emote,
    },
    Wait {
        seconds: f32,
    },
    Show {
        npc: String,
    },
    Hide {
        npc: String,
    },
    Fade {
        fade: Fade,
    },
    Shake {
        #[serde(default = "one")]
        strength: u32,
    },
    Music {
        #[serde(default)]
        song: Option<String>,
    },
    Sound {
        sound: String,
    },
    GiveItem {
        item: String,
        #[serde(default = "one")]
        amount: u32,
    },
    GivePokemon {
        species: String,
        level: u32,
    },
    Heal,
    TrainerBattle {
        trainer: String,
        defeat_text: String,
    },
    WildBattle {
        species: String,
        level: u32,
    },
    If {
        cond: Cond,
        #[serde(default)]
        then: Vec<Step>,
        #[serde(default)]
        otherwise: Vec<Step>,
    },
    SetFlag {
        flag: String,
        value: bool,
    },
    SetVar {
        var: String,
        op: VarOp,
        value: u16,
    },
    Warp {
        map: String,
        x: i64,
        y: i64,
        #[serde(default)]
        transition: Transition,
    },
    /// The player chooses between a boy and a girl, and is that from then on.
    ChooseLook {
        text: String,
        boy: String,
        girl: String,
    },
    /// The player writes their name on the game's own screen for names.
    NameHero,
    /// The shop opens, and the scene goes on when the player leaves it.
    Shop {
        goods: Vec<Good>,
    },
    /// The player gets the badge of this number (1 to 8), with the game's tune for it and `text` on screen.
    GiveBadge {
        badge: u32,
        #[serde(default)]
        text: String,
    },
    TakeItem {
        item: String,
        #[serde(default = "one")]
        amount: u32,
    },
    Money {
        op: Give,
        amount: u32,
    },
    /// From now on the player wakes up where they are when they run out of Pokémon.
    SetHome,
    /// One of the project's movies fills the screen (see [`crate::movie`]). What comes after it is for the movie to
    /// say: the scene goes on, or the game goes back to its beginning.
    Movie {
        movie: String,
    },
    End,
}

// ---------------------------------------------------------------- problems

/// Something the user has to fix. `code` is a key under `scene.issue.*`.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Issue {
    pub map: String,
    pub npc: Option<String>,
    /// The scene that starts by itself, when the problem is in one of those.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub auto: Option<String>,
    /// The sign, the object or the PC, when the problem is in one of those.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thing: Option<String>,
    /// Position of the step, e.g. `3` or `3.yes.1` (counted from 1).
    pub step: Option<String>,
    pub code: &'static str,
    pub detail: String,
    /// The game is not made until it is put right.
    pub stops: bool,
}

// ---------------------------------------------------------------- text

/// First byte of the game's text that is an order (line break, name of the player, end) and not a letter.
pub(crate) const FIRST_CONTROL: u8 = 0xF7;

/// Character set and glyph widths of the project's normal font.
pub struct Font {
    codes: HashMap<char, u8>,
    widths: Vec<u8>,
}

impl Font {
    pub fn load(host: &Host, root: &str) -> Result<Font> {
        Font::of(host, root, "Normal")
    }

    /// One of the game's fonts for Latin letters, by what the engine calls it: `Normal`, `Narrow`…
    pub(crate) fn of(host: &Host, root: &str, kind: &str) -> Result<Font> {
        let charmap = read_text(host, root, "charmap.txt")?;
        let fonts = read_text(host, root, "src/fonts.c")?;
        Ok(Font::parse_kind(&charmap, &fonts, kind))
    }

    pub fn parse(charmap: &str, fonts_c: &str) -> Font {
        Font::parse_kind(charmap, fonts_c, "Normal")
    }

    fn parse_kind(charmap: &str, fonts_c: &str, kind: &str) -> Font {
        let mut codes = HashMap::new();
        for line in charmap.lines() {
            // 'á'         = 17
            // '\''        = B4
            // '_'         = AE @ a note
            let Some(rest) = line.strip_prefix('\'') else { continue };
            let (c, rest) = match rest.strip_prefix("\\'") {
                Some(rest) => ('\'', rest),
                None => {
                    let mut chars = rest.chars();
                    let Some(c) = chars.next() else { continue };
                    (c, chars.as_str())
                }
            };
            let Some(value) = rest.strip_prefix('\'').and_then(|v| v.trim().strip_prefix('=')) else { continue };
            // From `FIRST_CONTROL` on the bytes are orders, not letters: `'$'` ends the text.
            match u8::from_str_radix(value.split_whitespace().next().unwrap_or(""), 16) {
                Ok(b) if b < FIRST_CONTROL => {
                    codes.entry(c).or_insert(b);
                }
                _ => {}
            }
        }
        let mut widths = Vec::new();
        if let Some(start) = fonts_c.find(&format!("gFont{kind}LatinGlyphWidths[]")) {
            let body = &fonts_c[start..];
            let body = &body[body.find('{').map_or(0, |i| i + 1)..body.find('}').unwrap_or(body.len())];
            widths = body.split(',').filter_map(|n| n.trim().parse().ok()).collect();
        }
        Font { codes, widths }
    }

    fn width(&self, c: char) -> u32 {
        self.codes.get(&c).and_then(|&b| self.widths.get(b as usize)).copied().unwrap_or(6) as u32
    }

    /// Width in pixels; the tag of a name counts as a full-length name.
    pub fn measure(&self, s: &str) -> u32 {
        let mut total = 0;
        for piece in s.replace(RIVAL_TAG, PLAYER_TAG).split(PLAYER_TAG).enumerate() {
            if piece.0 > 0 {
                total += PLAYER_NAME_WIDTH;
            }
            total += piece.1.chars().map(|c| self.width(c)).sum::<u32>();
        }
        total
    }

    /// The text in the game's letters, one byte each, or `None` if the game lacks one.
    pub(crate) fn encode(&self, s: &str) -> Option<Vec<u8>> {
        s.chars().map(|c| self.codes.get(&normalize(c)).copied()).collect()
    }

    /// Where a letter is in the game's sheet of letters, and how wide it is.
    pub(crate) fn glyph(&self, c: char) -> Option<(u8, u32)> {
        let c = normalize(c);
        self.codes.get(&c).map(|&code| (code, self.width(c)))
    }

    /// How wide one of the pictures of the sheet of letters is, by its number.
    pub(crate) fn wide(&self, code: u8) -> u32 {
        self.widths.get(usize::from(code)).copied().unwrap_or(6).into()
    }

    /// First character the game cannot show.
    pub fn unsupported(&self, s: &str) -> Option<char> {
        let s = s.replace(PLAYER_TAG, "").replace(RIVAL_TAG, "");
        let bad = s.chars().find(|&c| c != '\n' && !self.codes.contains_key(&normalize(c)));
        bad
    }
}

/// Characters people type that the game spells differently.
fn normalize(c: char) -> char {
    match c {
        '"' => '“',
        '\t' => ' ',
        _ => c,
    }
}

/// Puts the text in game form: wraps it to the box width with `\n`/`\l`,
/// turns blank lines into new boxes (`\p`) and the tags of the names into the game's.
pub fn wrap(font: &Font, text: &str) -> String {
    let mut out = String::new();
    let paragraphs: Vec<&str> = text.trim().split("\n\n").map(str::trim).filter(|p| !p.is_empty()).collect();
    for (pi, para) in paragraphs.iter().enumerate() {
        if pi > 0 {
            out.push_str("\\p");
        }
        let mut lines: Vec<String> = Vec::new();
        for user_line in para.split('\n') {
            let mut line = String::new();
            for word in user_line.split_whitespace() {
                let candidate = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
                if !line.is_empty() && font.measure(&candidate) > LINE_WIDTH {
                    lines.push(std::mem::take(&mut line));
                    line = word.to_string();
                } else {
                    line = candidate;
                }
            }
            if !line.is_empty() {
                lines.push(line);
            }
        }
        for (li, line) in lines.iter().enumerate() {
            if li > 0 {
                out.push_str(if li == 1 { "\\n" } else { "\\l" });
            }
            out.push_str(&escape(line));
        }
    }
    out
}

pub(crate) fn escape(s: &str) -> String {
    let mut out = String::new();
    let mut open_quote = true;
    let mut rest = s;
    while let Some(c) = rest.chars().next() {
        if let Some((tag, code)) = NAME_TAGS.iter().find(|(tag, _)| rest.starts_with(tag)) {
            out.push_str(code);
            rest = &rest[tag.len()..];
            continue;
        }
        rest = &rest[c.len_utf8()..];
        match c {
            '"' => {
                out.push(if open_quote { '“' } else { '”' });
                open_quote = !open_quote;
            }
            '\\' | '$' | '{' | '}' => {}
            '\t' => out.push(' '),
            _ => out.push(c),
        }
    }
    out
}

// ---------------------------------------------------------------- names

/// Readable flag and variable names, each tied to a free engine slot.
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct Names {
    #[serde(default)]
    pub flags: BTreeMap<String, String>,
    #[serde(default)]
    pub vars: BTreeMap<String, String>,
}

/// Free slots: flags and variables of the project's game that nothing in it uses.
pub struct Pool {
    flags: Vec<String>,
    vars: Vec<String>,
    /// The flags that can remember a hidden object: the game counts those from a slot of its own on.
    hidden: Vec<String>,
}

/// Slots a flag of the story can have: after the ones every map clears, before the ones that are not saved.
const FLAG_SLOTS: std::ops::Range<u32> = 0x20..0x4000;
/// Slots a variable of the story can have.
const VAR_SLOTS: std::ops::Range<u32> = 0x4000..0x8000;
/// The first slot the mark of a hidden object can have, by its name in the engine's lists, and how many there are
/// from it on: the game keeps the mark in thirteen bits.
const HIDDEN_START: &str = "FLAG_HIDDEN_ITEMS_START";
const HIDDEN_SLOTS: u32 = 1 << 13;
/// How the engine names the flags and variables that nothing uses.
const UNUSED: [&str; 2] = ["FLAG_UNUSED_0x", "VAR_UNUSED_0x"];

/// The words (names and numbers) of a piece of C.
fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).filter(|w| !w.is_empty())
}

/// `#define NAME 0x1F` → the name and its number. Anything else (a sum, another name) is not a plain slot.
fn plain_define(line: &str) -> Option<(&str, u32)> {
    let mut p = line.split_whitespace();
    (p.next()? == "#define").then_some(())?;
    let (id, v) = (p.next()?, p.next()?);
    Some((id, u32::from_str_radix(v.strip_prefix("0x")?, 16).ok()?))
}

/// What a build of `game` reads of a header: without the half that `#if IS_FRLG` keeps for the other game.
fn build_view(text: &str, game: Game) -> String {
    let mut out = String::with_capacity(text.len());
    // Inside the block that asks for the game: how deep in other blocks, and whether past its `#else`.
    let mut block: Option<(usize, bool)> = None;
    for line in text.lines() {
        let directive = line.trim_start().strip_prefix('#').map(str::trim_start).unwrap_or("");
        let order = directive.split(|c: char| !c.is_ascii_alphabetic()).next().unwrap_or("");
        match (&mut block, order) {
            (None, "if") if directive[2..].split("//").next().is_some_and(|c| c.trim() == "IS_FRLG") => {
                block = Some((0, false));
                continue;
            }
            (Some((depth, _)), "if" | "ifdef" | "ifndef") => *depth += 1,
            (Some((0, past_else)), "else") => {
                *past_else = true;
                continue;
            }
            (Some((0, _)), "endif") => {
                block = None;
                continue;
            }
            (Some((depth, _)), "endif") => *depth -= 1,
            _ => {}
        }
        // The first half of the block is FireRed's and the second is Emerald's.
        if block.is_none_or(|(_, past_else)| past_else == (game == Game::Emerald)) {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

impl Pool {
    pub fn load(host: &Host, root: &str, game: Game) -> Result<Pool> {
        const OPTIONS: &str = "include/config";
        const LISTS: [&str; 4] = [
            "include/constants/flags.h",
            "include/constants/vars.h",
            "include/constants/flags_frlg.h",
            "include/constants/vars_frlg.h",
        ];
        let read = |rel: &str| read_text(host, root, rel);
        let dir = host.host_path(&format!("{}/{OPTIONS}", root.trim_end_matches('/')));
        let options: Vec<String> =
            fs::names(dir).unwrap_or_default().iter().map(|name| format!("{OPTIONS}/{name}")).collect();
        // Some thirty small files of options, and the lists: all of them in one go.
        let _kept = fs::warm(host, root, &options.iter().map(String::as_str).chain(LISTS).collect::<Vec<_>>());
        // Anything mentioned in the engine options is not free.
        let mut taken = String::new();
        for rel in &options {
            taken.push_str(&read(rel).unwrap_or_default());
        }
        // The one the rules have is in the engine options only once a game has been made.
        taken.push_str(&format!(" {}", crate::rules::flag(host, root)?.unwrap_or_default()));
        let (flags, vars) = (read(LISTS[0])?, read(LISTS[1])?);
        Ok(match game {
            Game::Emerald => Pool::parse(&flags, &vars, &taken),
            Game::Firered => Pool::parse_firered((&read(LISTS[2])?, &flags), (&read(LISTS[3])?, &vars), &taken),
        })
    }

    /// The free slots of Emerald, from the engine's lists of flags and of variables.
    pub fn parse(flags_h: &str, vars_h: &str, taken: &str) -> Pool {
        let taken: HashSet<&str> = words(taken).collect();
        let flags = free(flags_h, &["FLAG_UNUSED_0x"], FLAG_SLOTS, "", &taken);
        Pool {
            hidden: for_hidden(&flags, flags_h),
            flags,
            vars: free(vars_h, &["VAR_UNUSED_0x"], VAR_SLOTS, "", &taken),
        }
    }

    /// The free slots of FireRed. Each pair is the game's own list and the engine's general one: FireRed calls its
    /// free slots `FLAG_0x…` and `VAR_0x…`, and a slot the general list names for every game is not free either.
    pub fn parse_firered(flags: (&str, &str), vars: (&str, &str), taken: &str) -> Pool {
        let taken: HashSet<&str> = words(taken).collect();
        let general = |text: &str| build_view(text, Game::Firered);
        let free_flags = free(flags.0, &["FLAG_0x", "FLAG_UNUSED_0x"], FLAG_SLOTS, &general(flags.1), &taken);
        Pool {
            hidden: for_hidden(&free_flags, flags.0),
            flags: free_flags,
            vars: free(vars.0, &["VAR_0x", "VAR_UNUSED_0x"], VAR_SLOTS, &general(vars.1), &taken),
        }
    }
}

/// The names of `list` that nothing uses, in its order. A free name begins like one of `prefixes`, its slot is a
/// plain number inside `slots`, nothing mentions it again (not the list, not the engine options in `taken`) and
/// `others` gives that slot to nothing with a name of its own. The slots between the marks of the daily flags are
/// left out: the game clears them every day.
fn free(
    list: &str,
    prefixes: &[&str],
    slots: std::ops::Range<u32>,
    others: &str,
    taken: &HashSet<&str>,
) -> Vec<String> {
    let mut mentions: HashMap<&str, usize> = HashMap::new();
    for w in words(list) {
        *mentions.entry(w).or_default() += 1;
    }
    let busy: HashSet<u32> = others
        .lines()
        .filter_map(plain_define)
        .filter(|(id, _)| !UNUSED.iter().any(|p| id.starts_with(p)))
        .map(|(_, v)| v)
        .collect();
    let (mut out, mut seen, mut daily) = (Vec::new(), HashSet::new(), false);
    for line in list.lines() {
        match line.split_whitespace().nth(1) {
            Some("DAILY_FLAGS_START") => daily = true,
            Some("DAILY_FLAGS_END") => daily = false,
            _ => {}
        }
        let Some((id, slot)) = plain_define(line) else { continue };
        let free = prefixes.iter().any(|p| id.starts_with(p))
            && slots.contains(&slot)
            && !daily
            // A name that appears again in the list is aliased; leave it.
            && mentions.get(id) == Some(&1)
            && !taken.contains(id)
            && !busy.contains(&slot);
        if free && seen.insert(slot) {
            out.push(id.to_string());
        }
    }
    out
}

/// The flags of `free` that can remember a hidden object, by what `list` says of each slot.
fn for_hidden(free: &[String], list: &str) -> Vec<String> {
    // FireRed's list gives that one as a plain count.
    let number = |v: &str| v.strip_prefix("0x").map_or_else(|| v.parse().ok(), |h| u32::from_str_radix(h, 16).ok());
    let start = list.lines().find_map(|line| {
        let mut p = line.split_whitespace().skip_while(|w| *w == "#define");
        (p.next()? == HIDDEN_START).then(|| number(p.next()?)).flatten()
    });
    let Some(start) = start else { return Vec::new() };
    let slots: HashMap<&str, u32> = list.lines().filter_map(plain_define).collect();
    let fits = |id: &&String| slots.get(id.as_str()).is_some_and(|n| (start..start + HIDDEN_SLOTS).contains(n));
    free.iter().filter(fits).cloned().collect()
}

impl Names {
    /// The slot of `name`: the one it has, or the first free one of `pool`. A slot the game does not offer (the
    /// name was given one for another game, or the engine uses it now) is given up for a free one.
    fn assign(map: &mut BTreeMap<String, String>, pool: &[String], name: &str) -> Option<String> {
        if let Some(v) = map.get(name).filter(|v| pool.contains(v)) {
            return Some(v.clone());
        }
        let used: HashSet<&String> = map.values().collect();
        let free = pool.iter().find(|s| !used.contains(s))?.clone();
        map.insert(name.to_string(), free.clone());
        Some(free)
    }
}

// ---------------------------------------------------------------- generation

pub struct Context<'a> {
    pub font: &'a Font,
    pub data: &'a GameData,
    pub pool: &'a Pool,
    /// Map folder name → (map constant, width, height).
    pub maps: &'a HashMap<String, (String, i64, i64)>,
    /// What the project offers to make trainers with.
    pub kit: &'a Kit,
    /// The trainers of the project (`Map/person`) that need a free slot to remember that they are beaten.
    pub past: &'a BTreeSet<String>,
    /// How the engine calls the trainers of the project there are now. The files of the game have the ones there were
    /// the last time it was made.
    pub own: &'a HashSet<String>,
    /// The movies of the project a scene can play.
    pub movies: &'a BTreeSet<String>,
}

/// Whose scene is being written.
#[derive(Clone, Copy)]
enum Owner<'a> {
    Person(&'a Npc),
    Auto(&'a Auto),
    Thing(&'a Thing),
}

impl Owner<'_> {
    fn id(&self) -> &str {
        match self {
            Owner::Person(npc) => &npc.id,
            Owner::Auto(auto) => &auto.id,
            Owner::Thing(thing) => &thing.id,
        }
    }
}

struct Gen<'a> {
    cx: &'a Context<'a>,
    names: &'a mut Names,
    map: &'a str,
    scenes: &'a MapScenes,
    owner: Owner<'a>,
    prefix: String,
    code: String,
    data: String,
    counter: usize,
    issues: Vec<Issue>,
    landings: Vec<Landing>,
    hide_flags: &'a mut BTreeMap<String, String>,
    speaker_set: bool,
    message_open: bool,
    /// The scene has the player choose a look or write a name: the engine needs Forge's own code for that.
    hero: bool,
    /// The movies the scene plays.
    movies: BTreeSet<String>,
    /// The mark of a scene that starts by itself and happens once.
    seen: Option<String>,
    /// The scene asks how many badges the player has: that is counted in one place for all of them.
    counts: bool,
    /// The scene changes where the player wakes up: Forge's own code does that.
    home: bool,
}

pub fn localid(map: &str, npc: &str) -> String {
    format!("{LOCALID_PREFIX}{}_{}", map.to_uppercase(), npc.to_uppercase())
}

pub fn script_label(map: &str, npc: &str) -> String {
    format!("Forge_{map}_{npc}")
}

/// The label of a scene that starts by itself. People and those scenes are named apart.
pub fn auto_label(map: &str, auto: &str) -> String {
    format!("ForgeSola_{map}_{auto}")
}

/// Remembers that a scene that happens once has happened.
pub(crate) fn seen_flag_name(map: &str, auto: &str) -> String {
    format!("@visto:{map}/{auto}")
}

pub(crate) fn hide_flag_name(map: &str, npc: &str) -> String {
    format!("@oculto:{map}/{npc}")
}

/// Remembers that a person already gave what they had to give.
pub(crate) fn given_flag_name(map: &str, npc: &str) -> String {
    format!("@dado:{map}/{npc}")
}

/// The flag of a badge, from 1 to 8. It is the only thing the engine looks at to know that the player has it.
pub(crate) fn badge_flag(badge: u32) -> String {
    format!("FLAG_BADGE{:02}_GET", badge.clamp(1, 8))
}

/// How the flags of the trainers the game keeps no mark for are named: remembers that they are beaten.
const BEATEN: &str = "@vencido:";

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 24
        && id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        && !id.starts_with(|c: char| c.is_ascii_digit())
}

impl<'a> Gen<'a> {
    fn new(
        cx: &'a Context<'a>,
        names: &'a mut Names,
        (map, scenes): (&'a str, &'a MapScenes),
        owner: Owner<'a>,
        hide_flags: &'a mut BTreeMap<String, String>,
    ) -> Gen<'a> {
        let prefix = match owner {
            Owner::Person(npc) => script_label(map, &npc.id),
            Owner::Auto(auto) => auto_label(map, &auto.id),
            Owner::Thing(thing) => things::label(map, &thing.id),
        };
        Gen {
            cx,
            names,
            map,
            scenes,
            owner,
            prefix,
            code: String::new(),
            data: String::new(),
            counter: 0,
            issues: Vec::new(),
            landings: Vec::new(),
            hide_flags,
            speaker_set: false,
            message_open: false,
            hero: false,
            movies: BTreeSet::new(),
            seen: None,
            counts: false,
            home: false,
        }
    }

    fn issue(&mut self, step: &str, code: &'static str, detail: impl Into<String>) {
        let found = self.found(step, code, detail);
        self.issues.push(found);
    }

    fn found(&self, step: &str, code: &'static str, detail: impl Into<String>) -> Issue {
        let id = Some(self.owner.id().to_string());
        let (npc, auto, thing) = match self.owner {
            Owner::Person(_) => (id, None, None),
            Owner::Auto(_) => (None, id, None),
            Owner::Thing(_) => (None, None, id),
        };
        Issue {
            map: self.map.to_string(),
            npc,
            auto,
            thing,
            step: (!step.is_empty()).then(|| step.to_string()),
            code,
            detail: detail.into(),
            stops: true,
        }
    }

    fn label(&mut self, kind: &str) -> String {
        self.counter += 1;
        format!("{}_{kind}{}", self.prefix, self.counter)
    }

    fn line(&mut self, s: impl AsRef<str>) {
        self.code.push('\t');
        self.code.push_str(s.as_ref());
        self.code.push('\n');
    }

    fn close_message(&mut self) {
        if self.message_open {
            self.line("closemessage");
            self.message_open = false;
        }
    }

    fn text(&mut self, at: &str, text: &str, max_width: Option<u32>) -> String {
        if text.trim().is_empty() {
            self.issue(at, "text_empty", "");
        }
        if let Some(c) = self.cx.font.unsupported(text) {
            self.issue(at, "text_bad_char", c.to_string());
        }
        let wrapped = if let Some(max) = max_width {
            let w = self.cx.font.measure(text.trim());
            if w > max {
                self.issue(at, "text_too_wide", format!("{w}/{max}"));
            }
            escape(text.trim())
        } else {
            let wrapped = wrap(self.cx.font, text);
            let bytes = bytes(&wrapped);
            if bytes > MAX_MESSAGE_BYTES {
                self.issue(at, "text_too_long", format!("{bytes}/{MAX_MESSAGE_BYTES}"));
            }
            wrapped
        };
        let label = self.label("T");
        let _ = writeln!(self.data, "{label}:\n\t.string \"{wrapped}$\"\n");
        label
    }

    fn known(&mut self, at: &str, list: fn(&GameData) -> &Vec<crate::gamedata::Choice>, id: &str, code: &'static str) {
        if !list(self.cx.data).iter().any(|c| c.id == id) {
            self.issue(at, code, id.to_string());
        }
    }

    fn trainer(&mut self, at: &str, id: &str) {
        if !crate::trainers::named_here(id) {
            self.known(at, |d| &d.trainers, id, "trainer_unknown");
        } else if !self.cx.own.contains(id) {
            self.issue(at, "trainer_unknown", id.to_string());
        }
    }

    fn actor(&mut self, at: &str, who: &str) -> String {
        match who {
            "player" => "LOCALID_PLAYER".to_string(),
            "self" => match self.owner {
                Owner::Person(npc) => localid(self.map, &npc.id),
                // Nobody is being spoken to in a scene that starts by itself.
                Owner::Auto(_) | Owner::Thing(_) => {
                    self.issue(at, "auto_no_self", "");
                    "LOCALID_PLAYER".to_string()
                }
            },
            other => {
                if !self.scenes.npcs.iter().any(|n| n.id == other) {
                    self.issue(at, "npc_unknown", other.to_string());
                }
                localid(self.map, other)
            }
        }
    }

    fn flag(&mut self, at: &str, name: &str) -> String {
        if name.trim().is_empty() {
            self.issue(at, "flag_empty", "");
            return "0".into();
        }
        Names::assign(&mut self.names.flags, &self.cx.pool.flags, name.trim()).unwrap_or_else(|| {
            self.issue(at, "flags_full", "");
            "0".into()
        })
    }

    fn var(&mut self, at: &str, name: &str) -> String {
        if name.trim().is_empty() {
            self.issue(at, "var_empty", "");
            return "0".into();
        }
        Names::assign(&mut self.names.vars, &self.cx.pool.vars, name.trim()).unwrap_or_else(|| {
            self.issue(at, "vars_full", "");
            "0".into()
        })
    }

    fn hide_flag(&mut self, npc: &str) -> String {
        let name = hide_flag_name(self.map, npc);
        let assigned = Names::assign(&mut self.names.flags, &self.cx.pool.flags, &name);
        match assigned {
            Some(f) => {
                self.hide_flags.insert(npc.to_string(), f.clone());
                f
            }
            None => {
                self.issue("", "flags_full", "");
                "0".into()
            }
        }
    }

    fn movement(&mut self, actor: &str, moves: &[String]) {
        let label = self.label("M");
        let _ = writeln!(self.data, "{label}:");
        for m in moves {
            let _ = writeln!(self.data, "\t{m}");
        }
        let _ = writeln!(self.data, "\tstep_end\n");
        self.line(format!("applymovement {actor}, {label}"));
        self.line(format!("waitmovement {actor}"));
    }

    fn steps(&mut self, steps: &[Step], path: &str) {
        for (i, step) in steps.iter().enumerate() {
            let at = if path.is_empty() { format!("{}", i + 1) } else { format!("{path}.{}", i + 1) };
            self.step(step, &at);
        }
    }

    fn step(&mut self, step: &Step, at: &str) {
        // The shop opens over what whoever sells has just said, as the game's do.
        let keeps_message = matches!(
            step,
            Step::Say { .. }
                | Step::Ask { .. }
                | Step::Choose { .. }
                | Step::ChooseLook { .. }
                | Step::Shop { .. }
                | Step::GiveBadge { .. }
        );
        if !keeps_message {
            self.close_message();
        }
        match step {
            Step::Say { speaker, text } => {
                let speaker = speaker.as_deref().map(str::trim).filter(|s| !s.is_empty());
                if let Some(name) = speaker {
                    let l = self.text(at, name, Some(MAX_SPEAKER_WIDTH));
                    self.line(format!("setspeaker {l}"));
                    self.speaker_set = true;
                } else if self.speaker_set {
                    self.line("setspeaker SP_NAME_NONE");
                    self.speaker_set = false;
                }
                let t = self.text(at, text, None);
                self.line(format!("msgbox {t}, MSGBOX_DEFAULT"));
                self.message_open = true;
            }
            Step::Ask { text, yes, no } => {
                let t = self.text(at, text, None);
                let (l_no, l_end) = (self.label("L"), self.label("L"));
                self.line(format!("msgbox {t}, MSGBOX_YESNO"));
                self.message_open = true;
                self.line(format!("goto_if_eq VAR_RESULT, NO, {l_no}"));
                self.branch(yes, &format!("{at}.yes"), &l_end);
                let _ = writeln!(self.code, "{l_no}:");
                self.branch(no, &format!("{at}.no"), &l_end);
                let _ = writeln!(self.code, "{l_end}:");
            }
            Step::Choose { text, options } => {
                if !(2..=6).contains(&options.len()) {
                    self.issue(at, "options_count", options.len().to_string());
                }
                let t = self.text(at, text, None);
                self.line(format!("message {t}"));
                self.line("waitmessage");
                let labels: Vec<String> =
                    options.iter().map(|o| self.text(at, &o.label, Some(MAX_OPTION_WIDTH))).collect();
                self.line(format!("dynmultichoice 0, 0, TRUE, 6, 0, DYN_MULTICHOICE_CB_NONE, {}", labels.join(", ")));
                self.message_open = true;
                let targets: Vec<String> = options.iter().map(|_| self.label("L")).collect();
                let l_end = self.label("L");
                for (n, l) in targets.iter().enumerate() {
                    self.line(format!("goto_if_eq VAR_RESULT, {n}, {l}"));
                }
                // B cancels: same as the last option.
                if let Some(last) = targets.last() {
                    self.line(format!("goto {last}"));
                }
                for (n, (o, l)) in options.iter().zip(&targets).enumerate() {
                    let _ = writeln!(self.code, "{l}:");
                    self.message_open = true;
                    self.branch(&o.steps, &format!("{at}.{}", n + 1), &l_end);
                }
                let _ = writeln!(self.code, "{l_end}:");
            }
            Step::Move { who, path } => {
                let actor = self.actor(at, who);
                if path.is_empty() {
                    self.issue(at, "move_empty", "");
                }
                let mut moves = Vec::new();
                for m in path {
                    if !(1..=20).contains(&m.times) {
                        self.issue(at, "move_times", m.times.to_string());
                    }
                    let d = m.dir.word();
                    let name = match m.kind {
                        MoveKind::Walk => format!("walk_{d}"),
                        MoveKind::WalkSlow => format!("walk_slow_{d}"),
                        MoveKind::Run => format!("walk_fast_{d}"),
                        MoveKind::Jump => format!("jump_{d}"),
                        MoveKind::Face => format!("face_{d}"),
                        MoveKind::InPlace => format!("walk_in_place_{d}"),
                    };
                    for _ in 0..m.times.clamp(1, 20) {
                        moves.push(name.clone());
                    }
                }
                self.movement(&actor, &moves);
            }
            Step::Emote { who, emote } => {
                let actor = self.actor(at, who);
                let e = match emote {
                    Emote::Exclamation => "emote_exclamation_mark",
                    Emote::Question => "emote_question_mark",
                    Emote::Heart => "emote_heart",
                    Emote::DoubleExclamation => "emote_double_exclamation_mark",
                    Emote::Cross => "emote_x",
                };
                self.movement(&actor, &[e.to_string(), "delay_16".to_string()]);
            }
            Step::Wait { seconds } => {
                if !(0.0..=60.0).contains(seconds) {
                    self.issue(at, "wait_range", seconds.to_string());
                }
                let frames = (seconds.clamp(0.0, 60.0) * 60.0).round() as u32;
                if frames > 0 {
                    self.line(format!("delay {frames}"));
                }
            }
            Step::Show { npc } | Step::Hide { npc } => {
                if !self.scenes.npcs.iter().any(|n| &n.id == npc) {
                    self.issue(at, "npc_unknown", npc.clone());
                }
                let id = localid(self.map, npc);
                let flag = self.hide_flag(npc);
                if matches!(step, Step::Show { .. }) {
                    self.line(format!("clearflag {flag}"));
                    self.line(format!("addobject {id}"));
                } else {
                    self.line(format!("removeobject {id}"));
                    self.line(format!("setflag {flag}"));
                }
            }
            Step::Fade { fade } => {
                let f = match fade {
                    Fade::ToBlack => "FADE_TO_BLACK",
                    Fade::FromBlack => "FADE_FROM_BLACK",
                    Fade::ToWhite => "FADE_TO_WHITE",
                    Fade::FromWhite => "FADE_FROM_WHITE",
                };
                self.line(format!("fadescreen {f}"));
            }
            Step::Shake { strength } => {
                let s = (*strength).clamp(1, 3);
                for (var, v) in [("VAR_0x8004", s), ("VAR_0x8005", s), ("VAR_0x8006", 4 + 4 * s), ("VAR_0x8007", 5)] {
                    self.line(format!("setvar {var}, {v}"));
                }
                self.line("special ShakeCamera");
                self.line("waitstate");
            }
            Step::Music { song } => match song.as_deref() {
                Some(s) if !s.is_empty() => {
                    self.known(at, |d| &d.music, s, "music_unknown");
                    self.line(format!("playbgm {}, FALSE", played(s)));
                }
                _ => self.line("fadedefaultbgm"),
            },
            Step::Sound { sound } => {
                self.known(at, |d| &d.sounds, sound, "sound_unknown");
                self.line(format!("playse {sound}"));
                self.line("waitse");
            }
            Step::GiveItem { item, amount } => {
                self.known(at, |d| &d.items, item, "item_unknown");
                if !(1..=99).contains(amount) {
                    self.issue(at, "amount_range", amount.to_string());
                }
                self.line(format!("giveitem {item}, {}", amount.clamp(&1, &99)));
            }
            Step::GivePokemon { species, level } => {
                self.known(at, |d| &d.species, species, "species_unknown");
                if !(1..=100).contains(level) {
                    self.issue(at, "level_range", level.to_string());
                }
                self.line("playfanfare MUS_OBTAIN_ITEM");
                self.line(format!("givemon {species}, {}", level.clamp(&1, &100)));
                // Without this the pause menu does not show the team.
                self.line("setflag FLAG_SYS_POKEMON_GET");
                self.line("waitfanfare");
            }
            Step::Heal => {
                self.line("playfanfare MUS_HEAL");
                self.line("waitfanfare");
                self.line("special HealPlayerParty");
            }
            Step::TrainerBattle { trainer, defeat_text } => {
                self.trainer(at, trainer);
                let t = self.text(at, defeat_text, None);
                self.line(format!("trainerbattle_no_intro {trainer}, {t}"));
            }
            Step::WildBattle { species, level } => {
                self.known(at, |d| &d.species, species, "species_unknown");
                if !(1..=100).contains(level) {
                    self.issue(at, "level_range", level.to_string());
                }
                self.line(format!("setwildbattle {species}, {}", level.clamp(&1, &100)));
                self.line("dowildbattle");
            }
            Step::If { cond, then, otherwise } => {
                let (l_else, l_end) = (self.label("L"), self.label("L"));
                self.unless(at, cond, &l_else);
                let open = self.message_open;
                self.branch(then, &format!("{at}.then"), &l_end);
                let _ = writeln!(self.code, "{l_else}:");
                self.message_open = open;
                self.branch(otherwise, &format!("{at}.else"), &l_end);
                let _ = writeln!(self.code, "{l_end}:");
            }
            Step::SetFlag { flag, value } => {
                let f = self.flag(at, flag);
                self.line(format!("{} {f}", if *value { "setflag" } else { "clearflag" }));
            }
            Step::SetVar { var, op, value } => {
                let v = self.var(at, var);
                self.line(format!("{} {v}, {value}", if *op == VarOp::Set { "setvar" } else { "addvar" }));
            }
            Step::Warp { map, x, y, transition } => match self.cx.maps.get(map) {
                None => self.issue(at, "map_unknown", map.clone()),
                Some((id, w, h)) => {
                    if (*x, *y) == NO_TILE {
                        self.issue(at, "warp_no_tile", "");
                    } else if !(0..*w).contains(x) || !(0..*h).contains(y) {
                        self.issue(at, "warp_outside", format!("{x},{y}"));
                    } else {
                        let blocked = Issue { stops: false, ..self.found(at, "warp_blocked", format!("{x},{y}")) };
                        self.landings.push(Landing { map: map.clone(), x: *x, y: *y, blocked });
                    }
                    let cmd = match transition {
                        Transition::Normal => "warp",
                        Transition::Door => "warpdoor",
                        Transition::Silent => "warpsilent",
                        Transition::White => "warpwhitefade",
                        Transition::Teleport => "warpteleport",
                    };
                    let id = id.clone();
                    self.end_cleanup();
                    self.line(format!("{cmd} {id}, {x}, {y}"));
                    self.line("waitstate");
                }
            },
            Step::ChooseLook { text, boy, girl } => {
                let t = self.text(at, text, None);
                self.line(format!("message {t}"));
                self.line("waitmessage");
                let (boy, girl) =
                    (self.text(at, boy, Some(MAX_OPTION_WIDTH)), self.text(at, girl, Some(MAX_OPTION_WIDTH)));
                self.line(format!("dynmultichoice 0, 0, TRUE, 6, 0, DYN_MULTICHOICE_CB_NONE, {boy}, {girl}"));
                self.message_open = true;
                // Forge's own piece of the engine: it reads the answer and changes how the player looks.
                self.line(format!("callnative {LOOK_NATIVE}"));
                self.hero = true;
            }
            Step::NameHero => {
                // The way the game's own scripts open that screen for the name of a Pokémon.
                self.line("fadescreen FADE_TO_BLACK");
                self.line(format!("callnative {NAME_NATIVE}"));
                self.line("waitstate");
                self.hero = true;
            }
            Step::Shop { goods } => self.shop(at, goods),
            Step::GiveBadge { badge, text } => {
                self.badge(at, *badge);
                self.give_badge(at, *badge, text)
            }
            Step::TakeItem { item, amount } => self.take_item(at, item, *amount),
            Step::Money { op, amount } => self.money(at, *op, *amount),
            Step::SetHome => self.set_home(),
            Step::Movie { movie } => {
                if !self.cx.movies.contains(movie) {
                    return self.issue(at, "movie_unknown", movie.clone());
                }
                // As for any other screen of the game: it opens in black, and the scene waits until it closes.
                self.line("fadescreen FADE_TO_BLACK");
                self.line(format!("callnative {}", crate::movie::native(movie)));
                self.line("waitstate");
                self.movies.insert(movie.clone());
            }
            Step::End => {
                self.end_cleanup();
                self.line(self.release());
                self.line("end");
            }
        }
    }

    /// How the scene lets go of whoever it stopped: the person spoken to, or everybody.
    fn release(&self) -> &'static str {
        match self.owner {
            Owner::Person(_) => "release",
            Owner::Auto(_) | Owner::Thing(_) => "releaseall",
        }
    }

    /// Runs `steps` and jumps to `end` afterwards (the label right after the
    /// whole block), restoring the "message open" state for each branch.
    fn branch(&mut self, steps: &[Step], path: &str, end: &str) {
        let open = self.message_open;
        self.steps(steps, path);
        self.line(format!("goto {end}"));
        // The code after the block may follow any branch; assume the worst.
        self.message_open = open || self.message_open;
    }

    fn end_cleanup(&mut self) {
        self.close_message();
        if self.speaker_set {
            self.line("setspeaker SP_NAME_NONE");
        }
    }

    fn run(&mut self) {
        match self.owner {
            Owner::Person(npc) => self.run_person(npc),
            Owner::Auto(auto) => self.run_auto(auto),
            Owner::Thing(thing) => self.run_thing(thing),
        }
    }

    /// A scene that starts by itself: everybody stops while it lasts. One that happens once says so before
    /// anything else, so that it cannot start again whatever it does next.
    fn run_auto(&mut self, auto: &Auto) {
        let label = auto_label(self.map, &auto.id);
        let _ = writeln!(self.code, "{label}::");
        self.line("lockall");
        if auto.happens_once() {
            let seen = self.flag("", &seen_flag_name(self.map, &auto.id));
            self.line(format!("setflag {seen}"));
            self.seen = Some(seen);
        }
        match &auto.does {
            None => {
                if auto.scene.is_empty() {
                    self.issue("", "scene_empty", "");
                }
                self.steps(&auto.scene, "");
            }
            Some(Happens::Tell { texts }) => {
                if texts.is_empty() {
                    self.issue("texts", "text_empty", "");
                }
                for (n, text) in texts.iter().enumerate() {
                    self.say(&format!("texts.{}", n + 1), text);
                }
            }
            Some(Happens::Hero { before, ask, boy, girl, name, after }) => {
                for (n, text) in before.iter().enumerate() {
                    self.say(&format!("before.{}", n + 1), text);
                }
                let look = Step::ChooseLook { text: ask.clone(), boy: boy.clone(), girl: girl.clone() };
                self.step(&look, "ask");
                if *name {
                    self.step(&Step::NameHero, "");
                }
                for (n, text) in after.iter().enumerate() {
                    self.say(&format!("after.{}", n + 1), text);
                }
            }
            Some(Happens::Stop { needs, text }) => self.stop(auto, needs, text),
        }
        self.end_cleanup();
        self.line("releaseall");
        self.line("end");
        self.code.push('\n');
    }

    fn run_person(&mut self, npc: &Npc) {
        let label = script_label(self.map, &npc.id);
        let _ = writeln!(self.code, "{label}::");
        if let Some(Does::Battle { fighter, sight, intro, defeat, after, prize }) = &npc.does {
            self.battle(npc, (fighter, *sight), [intro, defeat, after], prize.as_ref());
            return;
        }
        self.line("lock");
        if npc.face_player {
            self.line("faceplayer");
        }
        match &npc.does {
            None => self.steps(&npc.scene, ""),
            Some(does) => self.does(&npc.id, does),
        }
        self.end_cleanup();
        self.line("release");
        self.line("end");
        self.code.push('\n');
    }

    /// One message of the short list: it stays on screen until the next thing happens.
    fn say(&mut self, at: &str, text: &str) {
        self.step(&Step::Say { speaker: None, text: text.to_string() }, at);
    }

    /// The usual things a person does (see [`Does`]), written the way the game's own scripts do them.
    fn does(&mut self, id: &str, does: &Does) {
        match does {
            Does::Say { texts } => {
                if texts.is_empty() {
                    self.issue("texts", "text_empty", "");
                }
                for (n, text) in texts.iter().enumerate() {
                    self.say(&format!("texts.{}", n + 1), text);
                }
            }
            Does::Heal { before, after, home } => {
                self.say("before", before);
                self.close_message();
                self.line("fadescreen FADE_TO_BLACK");
                self.step(&Step::Heal, "");
                if *home {
                    self.set_home();
                }
                self.line("fadescreen FADE_FROM_BLACK");
                self.say("after", after);
            }
            Does::Item { item, amount, before, after } => {
                let given = self.flag("", &given_flag_name(self.map, id));
                let l_after = self.label("L");
                self.line(format!("goto_if_set {given}, {l_after}"));
                self.say("before", before);
                self.step(&Step::GiveItem { item: item.clone(), amount: *amount }, "item");
                // The engine's own words when the bag has no room; the person can come back for it.
                self.line("goto_if_eq VAR_RESULT, FALSE, Common_EventScript_ShowBagIsFull");
                self.line(format!("setflag {given}"));
                self.line("release");
                self.line("end");
                let _ = writeln!(self.code, "{l_after}:");
                self.say("after", after);
            }
            Does::Pokemon { species, level, before, after } => {
                let given = self.flag("", &given_flag_name(self.map, id));
                let l_after = self.label("L");
                self.line(format!("goto_if_set {given}, {l_after}"));
                self.say("before", before);
                self.close_message();
                self.known("species", |d| &d.species, species, "species_unknown");
                if !(1..=100).contains(level) {
                    self.issue("level", "level_range", level.to_string());
                }
                self.line(format!("givemon {species}, {}", level.clamp(&1, &100)));
                // With the team and the boxes full, the engine says so and the person can come back.
                self.line("goto_if_eq VAR_RESULT, MON_CANT_GIVE, Common_EventScript_NoMoreRoomForPokemon");
                self.line("setflag FLAG_SYS_POKEMON_GET");
                self.line(format!("setflag {given}"));
                self.line("playfanfare MUS_OBTAIN_ITEM");
                self.line("waitfanfare");
                self.line("release");
                self.line("end");
                let _ = writeln!(self.code, "{l_after}:");
                self.say("after", after);
            }
            Does::Shop { goods, before, after } => {
                let hello = self.text("before", before, None);
                // The words stay while the shop is open, without waiting for a button: as the game's shops do.
                self.line(format!("message {hello}"));
                self.line("waitmessage");
                self.shop("goods", goods);
                self.say("after", after);
            }
            Does::Guard { needs, take, before, after } => self.guard(id, (needs, *take), before, after),
            Does::Battle { .. } => {}
        }
    }
}

/// What the scenes ask of the engine besides its own orders (see [`crate::hooks`]).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Asks {
    /// Some scene starts by itself: the engine has to look it up.
    pub autos: bool,
    /// Some scene has the player choose a look or write a name.
    pub hero: bool,
    /// Some scene changes where the player wakes up when they run out of Pokémon.
    pub home: bool,
    /// The trainers of the project the game keeps no «beaten» mark for, with the flag each one has instead.
    pub beaten: Vec<(String, String)>,
}

/// Where a step that takes the player to another map still has no tile.
const NO_TILE: (i64, i64) = (-1, -1);

/// A tile some step takes the player to, with what to say if nobody can stand on it: that is in the drawing
/// of its map, which is not read to write the scenes.
#[derive(Debug)]
pub struct Landing {
    map: String,
    x: i64,
    y: i64,
    blocked: Issue,
}

/// Result of turning every map's scenes into game code.
#[derive(Debug, Default)]
pub struct Generated {
    pub script: String,
    /// Map folder → object events Forge owns, in order.
    pub objects: BTreeMap<String, Vec<Value>>,
    /// Map folder → what Forge puts on its tiles to be looked at or found, in order.
    pub tiles: BTreeMap<String, Vec<Value>>,
    pub issues: Vec<Issue>,
    pub landings: Vec<Landing>,
    pub asks: Asks,
    /// The movies the scenes play.
    pub movies: BTreeSet<String>,
}

impl Generated {
    /// Adds what came out of one scene, whoever it belongs to. Tells whether it counts the badges of the player.
    fn take(&mut self, gen: &mut Gen, code: &mut String, data: &mut String) -> bool {
        self.asks.hero |= gen.hero;
        self.asks.home |= gen.home;
        self.movies.append(&mut gen.movies);
        self.issues.append(&mut gen.issues);
        self.landings.append(&mut gen.landings);
        code.push_str(&gen.code);
        data.push_str(&gen.data);
        gen.counts
    }
}

fn movement_type(m: Movement, facing: Dir) -> String {
    match m {
        Movement::Still => format!("MOVEMENT_TYPE_FACE_{}", facing.word().to_uppercase()),
        Movement::LookAround => "MOVEMENT_TYPE_LOOK_AROUND".into(),
        Movement::Wander => "MOVEMENT_TYPE_WANDER_AROUND".into(),
    }
}

/// What a map has of the game's own, besides what Forge puts on it.
#[derive(Debug, Default, Clone)]
pub struct Existing {
    pub objects: usize,
    /// The tiles where there is something to look at or to find already.
    pub tiles: Vec<Tile>,
}

/// Checks and translates all scenes. `existing` gives, per map, what the map already has besides Forge's own.
pub fn generate(
    cx: &Context,
    all: &BTreeMap<String, MapScenes>,
    names: &mut Names,
    existing: &HashMap<String, Existing>,
) -> Generated {
    let mut g = Generated::default();
    let mut code = String::from("@ Generado por SeCaVa Forge a partir de forge/mapas/*.json.\n@ No lo edites a mano: se rehace en cada compilación.\n\n");
    let mut data = String::new();
    let fights = |npc: &Npc| matches!(npc.does, Some(Does::Battle { .. }));
    let mut trainer_names = HashSet::new();
    // The flag of someone or something that is not there any more is free again.
    names.forget(all, cx.past);
    let (mut counts, mut badges) = (false, HashMap::new());
    // The scenes that start by themselves, the way the engine looks them up: on arriving and on a step.
    let (mut arriving, mut stepping): (Vec<String>, Vec<String>) = (Vec::new(), Vec::new());
    for (map, scenes) in all {
        let problem = |code, detail: String| Issue {
            map: map.clone(),
            npc: None,
            auto: None,
            thing: None,
            step: None,
            code,
            detail,
            stops: true,
        };
        let Some((map_id, w, h)) = cx.maps.get(map) else {
            g.issues.push(problem("map_unknown", map.clone()));
            continue;
        };
        let theirs = existing.get(map).cloned().unwrap_or_default();
        let total = theirs.objects + scenes.npcs.len() + scenes.things.iter().filter(|t| t.stands()).count();
        if total > MAX_OBJECTS {
            g.issues.push(problem("too_many_npcs", format!("{total}/{MAX_OBJECTS}")));
        }
        let mut seen = HashSet::new();
        let mut hide_flags = BTreeMap::new();
        for npc in &scenes.npcs {
            let mut gen = Gen::new(cx, &mut *names, (map, scenes), Owner::Person(npc), &mut hide_flags);
            if !valid_id(&npc.id) {
                gen.issue("", "npc_bad_id", npc.id.clone());
            }
            if !seen.insert(npc.id.clone()) {
                gen.issue("", "npc_duplicate", npc.id.clone());
            }
            if !(0..*w).contains(&npc.x) || !(0..*h).contains(&npc.y) {
                gen.issue("", "npc_outside", format!("{},{}", npc.x, npc.y));
            }
            if let Some(other) =
                scenes.npcs.iter().take_while(|n| !std::ptr::eq(*n, npc)).find(|n| (n.x, n.y) == (npc.x, npc.y))
            {
                gen.issue("", "npc_same_tile", other.id.clone());
            }
            if !cx.data.sprites.iter().any(|c| c.id == npc.sprite) {
                gen.issue("", "sprite_unknown", npc.sprite.clone());
            }
            if fights(npc) {
                let trainer = crate::trainers::constant(map, &npc.id);
                let key = format!("{map}/{}", npc.id);
                if cx.past.contains(&key) {
                    let name = format!("{BEATEN}{key}");
                    match Names::assign(&mut gen.names.flags, &cx.pool.flags, &name) {
                        Some(flag) => g.asks.beaten.push((trainer.clone(), flag)),
                        None => {
                            let count = all.values().flat_map(|s| &s.npcs).filter(|npc| fights(npc)).count();
                            let fit = count.min(cx.kit.room) + g.asks.beaten.len();
                            gen.issue("", "trainers_full", format!("{count}/{fit}"));
                        }
                    }
                }
                // The engine tells trainers apart by the names of their map and their own run together.
                if !trainer_names.insert(trainer) {
                    gen.issue("", "npc_duplicate", npc.id.clone());
                }
            }
            if let Some(badge) = npc.prize().and_then(|p| p.badge) {
                // Two people can give the same one, but it is only won once.
                if let Some(other) = badges.insert(badge, (map, npc)) {
                    let who = other.1.name.clone().unwrap_or_else(|| other.1.id.clone());
                    let twice = gen.found("prize", "badge_twice", who);
                    gen.issues.push(Issue { stops: false, ..twice });
                }
            }
            gen.run();
            counts |= g.take(&mut gen, &mut code, &mut data);
        }
        let mut seen = HashSet::new();
        // Which scene starts on each tile: two cannot start on the same one.
        let mut starts: HashMap<Tile, &str> = HashMap::new();
        for auto in &scenes.autos {
            let mut gen = Gen::new(cx, &mut *names, (map, scenes), Owner::Auto(auto), &mut hide_flags);
            if !valid_id(&auto.id) {
                gen.issue("", "auto_bad_id", auto.id.clone());
            }
            if !seen.insert(auto.id.clone()) {
                gen.issue("", "auto_duplicate", auto.id.clone());
            }
            let mut tiles = Vec::new();
            if let Trigger::Tiles { tiles: chosen } = &auto.when {
                if chosen.is_empty() {
                    gen.issue("", "auto_no_tiles", "");
                }
                if chosen.len() > MAX_TILES {
                    gen.issue("", "auto_tiles_many", format!("{}/{MAX_TILES}", chosen.len()));
                }
                for tile in chosen {
                    if !(0..*w).contains(&tile.x) || !(0..*h).contains(&tile.y) {
                        gen.issue("", "auto_outside", format!("{},{}", tile.x, tile.y));
                        continue;
                    }
                    match starts.insert(*tile, &auto.id) {
                        None => tiles.push(*tile),
                        // The same tile twice in one scene counts once.
                        Some(other) if other == auto.id => {}
                        // Said with the name the author knows the other one by.
                        Some(other) => {
                            let theirs = scenes.autos.iter().find(|a| a.id == other).and_then(|a| a.name.as_deref());
                            gen.issue("", "auto_same_tile", theirs.unwrap_or(other).to_string());
                        }
                    }
                }
            }
            gen.run();
            // One line of the list per tile; a scene that can start again has no mark (0).
            let (label, mark) = (auto_label(map, &auto.id), gen.seen.clone().unwrap_or_else(|| "0".into()));
            let entry =
                |x: i64, y: i64| format!("\tmap {map_id}\n\t.2byte {mark}\n\t.2byte {x}, {y}\n\t.4byte {label}\n");
            match auto.when {
                Trigger::Arrive => arriving.push(entry(0, 0)),
                Trigger::Tiles { .. } => stepping.extend(tiles.iter().map(|t| entry(t.x, t.y))),
            }
            g.asks.autos = true;
            counts |= g.take(&mut gen, &mut code, &mut data);
        }
        let mut seen = HashSet::new();
        // What the engine needs of each thing: an object that stands on the map, or a tile to look at.
        let (mut standing, mut looked_at): (Vec<Value>, Vec<Value>) = (Vec::new(), Vec::new());
        let tiles = theirs.tiles.len() + scenes.things.iter().filter(|t| !t.stands()).count();
        if tiles > things::MAX_TILES {
            g.issues.push(problem("too_many_things", format!("{tiles}/{}", things::MAX_TILES)));
        }
        for (at, thing) in scenes.things.iter().enumerate() {
            let mut gen = Gen::new(cx, &mut *names, (map, scenes), Owner::Thing(thing), &mut hide_flags);
            if !seen.insert(thing.id.clone()) {
                gen.issue("", "thing_duplicate", thing.id.clone());
            }
            gen.place(at, thing, (*w, *h), &theirs.tiles);
            gen.run();
            let list = if thing.stands() { &mut standing } else { &mut looked_at };
            list.push(thing.event(map, gen.seen.as_deref()));
            counts |= g.take(&mut gen, &mut code, &mut data);
        }
        g.tiles.insert(map.clone(), looked_at);
        let people = scenes.npcs.iter().map(|npc| {
            let range = if npc.movement == Movement::Wander { 1 } else { 0 };
            // Someone who challenges on sight is a trainer for the engine, with how far they see.
            let sight = match &npc.does {
                Some(Does::Battle { sight, .. }) => (*sight).min(crate::trainers::MAX_SIGHT),
                _ => 0,
            };
            serde_json::json!({
                "local_id": localid(map, &npc.id),
                "graphics_id": npc.sprite,
                "x": npc.x,
                "y": npc.y,
                "elevation": 3,
                "movement_type": movement_type(npc.movement, npc.facing),
                "movement_range_x": range,
                "movement_range_y": range,
                "trainer_type": if sight > 0 { "TRAINER_TYPE_NORMAL" } else { "TRAINER_TYPE_NONE" },
                "trainer_sight_or_berry_tree_id": sight.to_string(),
                "script": script_label(map, &npc.id),
                "flag": hide_flags.get(&npc.id).cloned().unwrap_or_else(|| "0".into()),
            })
        });
        g.objects.insert(map.clone(), people.chain(standing).collect());
    }
    if counts {
        code.push_str(&deals::count_badges());
    }
    code.push_str("\t.align 2\n");
    if g.asks.autos {
        // How many start on arriving and how many on a step, and then all of them in that order: the engine
        // reads this list (see `crate::hooks`).
        let _ = writeln!(code, "{AUTOS_COUNT}::\n\t.2byte {}, {}\n{AUTOS_TABLE}::", arriving.len(), stepping.len());
        arriving.iter().chain(&stepping).for_each(|entry| code.push_str(entry));
        code.push('\n');
    }
    code.push_str(&data);
    g.script = code;
    g
}

// ---------------------------------------------------------------- files

struct Files<'a> {
    host: &'a Host,
    root: &'a str,
}

impl Files<'_> {
    fn path(&self, rel: &str) -> PathBuf {
        self.host.file(self.root, rel)
    }
    fn write(&self, rel: &str, contents: &str) -> Result<()> {
        let p = self.path(rel);
        if let Some(dir) = p.parent() {
            fs::create_dir_all(dir)?;
        }
        // Leave the file (and its date) alone when nothing changed, so make
        // does not rebuild it.
        if fs::read_to_string(&p).ok().as_deref() == Some(contents) {
            return Ok(());
        }
        fs::write(&p, contents).map_err(|e| ForgeError::new("scene_write", format!("{rel}: {e}")))
    }
}

pub fn scenes_path(map: &str) -> String {
    format!("forge/mapas/{map}.json")
}
const NAMES_PATH: &str = "forge/nombres.json";

/// Which slot of the game each name has. A project that was never made has given none yet; a file that cannot be
/// read is a failure: giving them again from nothing would mix up what the saved games remember.
fn load_names(host: &Host, root: &str) -> Result<Names> {
    match fs::read(host.file(root, NAMES_PATH)) {
        Ok(bytes) => {
            serde_json::from_slice(&bytes).map_err(|e| ForgeError::new("scene_file_bad", format!("{NAMES_PATH}: {e}")))
        }
        Err(e) if fs::absent(&e) => Ok(Names::default()),
        Err(e) => Err(e.into()),
    }
}

/// The scenes of a map as they were saved; a map that has none yet has nobody. A file that is there and
/// cannot be read is a failure, not a map with nobody: whoever saved from that would write its people away.
pub fn load_map(host: &Host, root: &str, map: &str) -> Result<MapScenes> {
    let f = Files { host, root };
    match fs::read(f.path(&scenes_path(map))) {
        Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
        Err(e) if fs::absent(&e) => Ok(MapScenes { format: FORMAT, ..Default::default() }),
        Err(e) => Err(e.into()),
    }
}

/// Everything the person has written for somebody to say in the scenes, as they typed it.
pub(crate) fn said(host: &Host, root: &str) -> Result<Vec<String>> {
    fn strings(v: Value, out: &mut Vec<String>) {
        match v {
            Value::String(s) => out.push(s),
            Value::Array(list) => list.into_iter().for_each(|v| strings(v, out)),
            Value::Object(map) => map.into_iter().for_each(|(_, v)| strings(v, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for scenes in load_all(&Files { host, root })?.into_values() {
        strings(serde_json::to_value(scenes)?, &mut out);
    }
    // Names and numbers are strings too; none of them is as long as a speech that may not fit.
    out.retain(|s| s.len() > 100);
    Ok(out)
}

/// What goes away for good when a place is left with these scenes, if it is something that took work.
fn lost(host: &Host, root: &str, map: &str, scenes: &MapScenes) -> Option<&'static str> {
    let had = load_map(host, root, map).ok()?;
    let person = |n: &&Npc| n.does.is_some() || !n.scene.is_empty();
    let gone = |n: &Npc| scenes.npcs.iter().all(|m| m.id != n.id);
    if had.npcs.iter().filter(person).any(gone) {
        return Some(crate::copies::SOMEBODY);
    }
    let gone = |a: &Auto| (a.does.is_some() || !a.scene.is_empty()) && scenes.autos.iter().all(|b| b.id != a.id);
    had.autos.iter().any(gone).then_some(crate::copies::SCENE)
}

pub fn save_map(host: &Host, root: &str, map: &str, scenes: &MapScenes) -> Result<()> {
    if let Some(order) = lost(host, root, map, scenes) {
        // They have said that they want it: if no copy can be made, the list of them says why.
        let _ = crate::copies::before(host, root, order);
    }
    fs::together(host, root, || {
        if map.is_empty() || !map.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            return Err(ForgeError::new("map_unknown", map.to_string()));
        }
        let mut s = scenes.clone();
        s.format = FORMAT;
        Files { host, root }.write(&scenes_path(map), &(serde_json::to_string_pretty(&s)? + "\n"))?;
        crate::base::only_with(host, root, map, &s.npcs)
    })
}

/// A map that has been taken away has nobody. The copy of the project made just before has them.
pub(crate) fn forget_map(host: &Host, root: &str, map: &str) -> Result<()> {
    let f = Files { host, root };
    if !fs::exists(f.path(&scenes_path(map))) {
        return Ok(());
    }
    let nobody = serde_json::to_string_pretty(&MapScenes { format: FORMAT, ..Default::default() })? + "\n";
    fs::retire(f.path(&scenes_path(map)), nobody)
        .map_err(|e| ForgeError::new("scene_write", format!("{}: {e}", scenes_path(map))))
}

/// Every step of a scene, with the steps inside its answers and branches.
pub(crate) fn each_step(steps: &[Step], f: &mut impl FnMut(&Step)) {
    for s in steps {
        f(s);
        match s {
            Step::Ask { yes, no, .. } => {
                each_step(yes, f);
                each_step(no, f);
            }
            Step::Choose { options, .. } => options.iter().for_each(|o| each_step(&o.steps, f)),
            Step::If { then, otherwise, .. } => {
                each_step(then, f);
                each_step(otherwise, f);
            }
            _ => {}
        }
    }
}

/// The same, to change them.
fn each_step_mut(steps: &mut [Step], f: &mut impl FnMut(&mut Step)) {
    for s in steps {
        f(s);
        match s {
            Step::Ask { yes, no, .. } => {
                each_step_mut(yes, f);
                each_step_mut(no, f);
            }
            Step::Choose { options, .. } => options.iter_mut().for_each(|o| each_step_mut(&mut o.steps, f)),
            Step::If { then, otherwise, .. } => {
                each_step_mut(then, f);
                each_step_mut(otherwise, f);
            }
            _ => {}
        }
    }
}

/// What has to change in the scenes when `map` changes size: everything on it moves `dx` tiles right and `dy`
/// down (it grew or shrank on its left or top side) and it ends up `size` tiles wide and high. That is the
/// people and the things of that map, the tiles its scenes start on (the ones on a part that is cut are left out) and every
/// step of the project that takes the player to a spot on it. Returns the files that change, without writing
/// them.
pub fn shifted(
    host: &Host,
    root: &str,
    map: &str,
    (dx, dy): (i64, i64),
    size: (i64, i64),
) -> Result<Vec<(String, MapScenes)>> {
    let all = if (dx, dy) == (0, 0) {
        // Nothing moves: only this map's own file can change, by losing tiles.
        BTreeMap::from([(map.to_string(), load_map(host, root, map)?)])
    } else {
        load_all(&Files { host, root })?
    };
    let mut out = Vec::new();
    for (name, before) in all {
        let mut s = before.clone();
        let mut to_here = |step: &mut Step| {
            if let Step::Warp { map: to, x, y, .. } = step {
                if to == map {
                    *x += dx;
                    *y += dy;
                }
            }
        };
        for npc in &mut s.npcs {
            if name == map {
                npc.x += dx;
                npc.y += dy;
            }
            each_step_mut(&mut npc.scene, &mut to_here);
        }
        for auto in &mut s.autos {
            if let (true, Trigger::Tiles { tiles }) = (name == map, &mut auto.when) {
                for tile in tiles.iter_mut() {
                    tile.x += dx;
                    tile.y += dy;
                }
                tiles.retain(|t| (0..size.0).contains(&t.x) && (0..size.1).contains(&t.y));
            }
            each_step_mut(&mut auto.scene, &mut to_here);
        }
        for thing in &mut s.things {
            if name == map {
                thing.x += dx;
                thing.y += dy;
            }
            each_step_mut(&mut thing.scene, &mut to_here);
        }
        if s != before {
            out.push((name, s));
        }
    }
    Ok(out)
}

fn load_all(f: &Files) -> Result<BTreeMap<String, MapScenes>> {
    let mut all = BTreeMap::new();
    let dir = f.path("forge/mapas");
    let names = match fs::names(&dir) {
        Ok(names) => names,
        // A project where nobody has been put anywhere yet has no such folder.
        Err(e) if fs::absent(&e) => Vec::new(),
        Err(e) => return Err(e.into()),
    };
    for name in names {
        let Some(stem) = name.strip_suffix(".json") else { continue };
        let s: MapScenes = serde_json::from_slice(&fs::read(dir.join(&name))?)
            .map_err(|e| ForgeError::new("scene_file_bad", format!("{stem}: {e}")))?;
        if !s.is_empty() {
            all.insert(stem.to_string(), s);
        }
    }
    Ok(all)
}

/// What Forge has put on each map of the project: people, scenes that start by themselves and things.
pub fn people(host: &Host, root: &str) -> Result<BTreeMap<String, MapScenes>> {
    load_all(&Files { host, root })
}

/// Which of the engine's marks and counters is each of the author's, as the last build left them.
pub(crate) fn names(host: &Host, root: &str) -> Result<Names> {
    match fs::read(host.file(root, NAMES_PATH)) {
        Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
        Err(e) if fs::absent(&e) => Ok(Names::default()),
        Err(e) => Err(e.into()),
    }
}

/// Map folder → (constant, width, height), from the decomp.
pub fn map_sizes(host: &Host, root: &str) -> Result<HashMap<String, (String, i64, i64)>> {
    let f = Files { host, root };
    let layouts: Value = serde_json::from_slice(&fs::read(f.path("data/layouts/layouts.json"))?)?;
    let sizes: HashMap<&str, (i64, i64)> = layouts["layouts"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|l| Some((l["id"].as_str()?, (l["width"].as_i64()?, l["height"].as_i64()?))))
        .collect();
    let mut out = HashMap::new();
    for m in crate::map::list(host, root)? {
        if let Some(&(w, h)) = sizes.get(m.layout.as_str()) {
            out.insert(m.name, (m.id, w, h));
        }
    }
    Ok(out)
}

/// Report of [`sync`].
#[derive(Debug, Clone, Default, Serialize)]
pub struct SyncReport {
    /// The files are written: nothing of what was found stops the game from being made.
    pub ok: bool,
    pub issues: Vec<Issue>,
    /// What the scripts that were written ask of the engine.
    pub asks: Asks,
    /// The movies they play, which have to be in the game.
    pub movies: BTreeSet<String>,
}

struct Prepared {
    maps: HashMap<String, (String, i64, i64)>,
    names: Names,
    /// The maps with people or things of Forge now or the last time, as their files are.
    map_json: BTreeMap<String, Value>,
    generated: Generated,
    all: BTreeMap<String, MapScenes>,
}

fn prepare(host: &Host, root: &str, data: &GameData) -> Result<Prepared> {
    let f = Files { host, root };
    let game = crate::project::game_of(host, root);
    let all = load_all(&f)?;
    let font = Font::load(host, root)?;
    let pool = Pool::load(host, root, game)?;
    let kit = crate::trainers::kit(host, root, game)?;
    let mut names = load_names(host, root)?;

    // Every map is read here, and again to learn its size: all of them come in one go, for both.
    let folders = fs::names(f.path("data/maps")).unwrap_or_default();
    let kept = crate::map::warm_maps(host, root, folders.iter().map(String::as_str));
    let maps = map_sizes(host, root)?;
    let mut map_json: BTreeMap<String, Value> = BTreeMap::new();
    let mut existing = HashMap::new();
    for name in folders {
        let Ok(bytes) = fs::read(f.path(&crate::map::map_rel(&name))) else { continue };
        // Maps that had Forge NPCs before but no longer do must be cleaned too. A map where scenes start by
        // themselves and nobody stands is not written at all: those scenes are not in its file.
        let ours = all.get(&name).is_some_and(|s| !s.npcs.is_empty() || !s.things.is_empty());
        let has = |word: &str| bytes.windows(word.len()).any(|w| w == word.as_bytes());
        if !ours && !has(LOCALID_PREFIX) && !has(things::MARK) {
            continue;
        }
        let v: Value = serde_json::from_slice(&bytes)?;
        existing.insert(name.clone(), things::existing(&v));
        map_json.insert(name, v);
    }
    drop(kept);

    let past = crate::trainers::past(host, root, &all, kit.room);
    let movies = crate::movie::for_scenes(host, root)?;
    let own = crate::trainers::own(&all).into_iter().map(|o| o.constant).collect();
    let cx =
        Context { font: &font, data, pool: &pool, maps: &maps, kit: &kit, past: &past, own: &own, movies: &movies };
    let generated = generate(&cx, &all, &mut names, &existing);
    Ok(Prepared { maps, names, map_json, generated, all })
}

/// How many trainers of the project can have a flag of the ones nothing uses, besides the ones the game keeps a mark
/// for: all the free ones but those the story has.
pub fn free_marks(host: &Host, root: &str, game: Game) -> Result<usize> {
    Ok(room(host, root, game, &load_all(&Files { host, root })?, &BTreeSet::new())?.marks)
}

/// A flag nothing uses, for something of the engine that is not the story's: the last one, since the story takes
/// them from the first on. Whoever takes it has to tell [`Pool::load`] it is no longer free.
pub(crate) fn spare_flag(host: &Host, root: &str, game: Game) -> Result<Option<String>> {
    let names: Names = match fs::read(host.file(root, NAMES_PATH)) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|_| ForgeError::new("scene_file_bad", NAMES_PATH))?,
        Err(_) => Names::default(),
    };
    let used: HashSet<&String> = names.flags.values().collect();
    Ok(Pool::load(host, root, game)?.flags.into_iter().rfind(|flag| !used.contains(flag)))
}

/// Problems in the scenes of the project, without writing anything. Some do not stop the game from being made.
pub fn check(host: &Host, root: &str, data: &GameData) -> Result<Vec<Issue>> {
    let Generated { mut issues, landings, .. } = prepare(host, root, data)?.generated;
    issues.extend(on_walls(host, root, landings));
    Ok(issues)
}

/// The steps that leave the player on a tile nobody can step on, from where they may not get out. A door is
/// one too, and the games do leave the player on theirs, to walk out of it.
fn on_walls(host: &Host, root: &str, landings: Vec<Landing>) -> Vec<Issue> {
    let mut drawings = HashMap::new();
    let wall = |l: &Landing| {
        let drawing = drawings.entry(l.map.clone()).or_insert_with(|| {
            let (m, layout, blocks) = crate::map::load_blocks(&crate::map::Ctx { host, root }, &l.map).ok()?;
            Some((m, layout["width"].as_i64()?, blocks))
        });
        let Some((m, width, blocks)) = drawing else { return false };
        let door = m["warp_events"].as_array().into_iter().flatten().any(|e| e["x"] == l.x && e["y"] == l.y);
        !door && blocks.get((l.y * *width + l.x) as usize).is_some_and(|b| b & 0x0C00 != 0)
    };
    landings.into_iter().filter(wall).map(|l| l.blocked).collect()
}

/// Checks every scene and, when nothing in them stops the game from being made, writes the game files:
/// the script, the include line, the NPCs in each `map.json` and the names.
pub fn sync(host: &Host, root: &str, data: &GameData) -> Result<SyncReport> {
    fs::together(host, root, || {
        let f = Files { host, root };
        let Prepared { maps, names, mut map_json, mut generated, all } = prepare(host, root, data)?;
        if generated.issues.iter().any(|i| i.stops) {
            return Ok(SyncReport { issues: generated.issues, ..Default::default() });
        }
        crate::trainers::sync(host, root, crate::project::game_of(host, root), &all)?;
        for (map, objects) in generated.objects.iter_mut().filter(|(_, objects)| !objects.is_empty()) {
            let (Ok(walk), Some(&(_, w, _))) = (crate::map::walk_info(host, root, map), maps.get(map)) else {
                continue;
            };
            for o in objects {
                let (x, y) = (o["x"].as_i64().unwrap_or(0), o["y"].as_i64().unwrap_or(0));
                let elevation = walk.get((y * w + x) as usize).map_or(0, |b| b & 0xF);
                o["elevation"] = Value::from(if elevation == 0 { 3 } else { elevation });
            }
        }
        for (map, v) in map_json.iter_mut() {
            for (key, new) in [("object_events", &generated.objects), ("bg_events", &generated.tiles)] {
                let new = new.get(map).cloned().unwrap_or_default();
                // A map that has no list of them and needs none keeps having none.
                if new.is_empty() && v[key].is_null() {
                    continue;
                }
                let mut list: Vec<Value> = v[key].as_array().cloned().unwrap_or_default();
                list.retain(|o| !is_forge(o));
                list.extend(new);
                v[key] = Value::Array(list);
            }
            f.write(&format!("data/maps/{map}/map.json"), &(serde_json::to_string_pretty(v)? + "\n"))?;
        }
        f.write(SCRIPT_FILE, &generated.script)?;
        f.write(NAMES_PATH, &(serde_json::to_string_pretty(&names)? + "\n"))?;
        ensure_include(&f)?;
        Ok(SyncReport { ok: true, issues: generated.issues, asks: generated.asks, movies: generated.movies })
    })
}

/// How a text will look in the game: boxes of lines, as the player sees them.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Preview {
    pub boxes: Vec<Vec<String>>,
    /// First character the game cannot show.
    pub bad_char: Option<char>,
    /// Bytes used out of the message limit.
    pub bytes: usize,
    pub max_bytes: usize,
    /// Width of the longest line, in pixels.
    pub width: u32,
}

pub fn preview(font: &Font, text: &str) -> Preview {
    read_as(font, text, &wrap(font, text))
}

/// The same in a project: with the words of its world.
pub fn preview_in(host: &Host, root: &str, text: &str) -> Result<Preview> {
    let font = Font::load(host, root)?;
    let typed = wrap(&font, text);
    let said = crate::words::speaker(host, root)?(&font, &typed);
    // Two things have to fit, and it is told of the one that is nearer to what there is room for: what is typed, and
    // what comes out of it with the words, that has a little more.
    let (is, most) = [(bytes(&typed), MAX_MESSAGE_BYTES), (bytes(&said), crate::words::MESSAGE)]
        .into_iter()
        .filter(|(_, most)| said != typed || *most == MAX_MESSAGE_BYTES)
        .max_by_key(|(is, most)| is * MAX_MESSAGE_BYTES / most)
        .expect("what is typed");
    Ok(Preview { bytes: is, max_bytes: most, ..read_as(&font, text, &said) })
}

fn read_as(font: &Font, text: &str, wrapped: &str) -> Preview {
    let boxes: Vec<Vec<String>> = wrapped
        .split("\\p")
        .map(|b| b.split("\\n").flat_map(|l| l.split("\\l")).map(|l| l.replace("{PLAYER}", PLAYER_TAG)).collect())
        .collect();
    let width = boxes.iter().flatten().map(|l| font.measure(l)).max().unwrap_or(0);
    Preview { boxes, bad_char: font.unsupported(text), bytes: bytes(wrapped), max_bytes: MAX_MESSAGE_BYTES, width }
}

/// Whether something of a `map.json` is a person or a thing made with Forge (written there on every build).
pub(crate) fn is_forge(o: &Value) -> bool {
    o["local_id"].as_str().is_some_and(|s| s.starts_with(LOCALID_PREFIX)) || o[things::MARK].is_string()
}

fn ensure_include(f: &Files) -> Result<()> {
    let rel = "data/event_scripts.s";
    let text = fs::read_to_string(f.path(rel)).map_err(|e| ForgeError::new("scene_write", format!("{rel}: {e}")))?;
    if text.lines().any(|l| l.trim() == INCLUDE_LINE.trim()) {
        return Ok(());
    }
    let mut text = text;
    if !text.ends_with('\n') {
        text.push('\n');
    }
    text.push_str(INCLUDE_LINE);
    text.push('\n');
    f.write(rel, &text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gamedata::Choice;

    pub(super) fn font() -> Font {
        let charmap = "' '         = 00\n'a'         = D5\n'b'         = D6\n'¡'         = 52\n'!'         = AB\n'“'         = B1\n'”'         = B2\n'.'         = AD\n";
        let mut widths = vec!["6"; 256];
        widths[0] = "3";
        let fonts = format!("const u8 gFontNormalLatinGlyphWidths[] = {{ {} }};", widths.join(", "));
        Font::parse(charmap, &fonts)
    }

    #[test]
    fn scenes_that_cannot_be_read_are_not_a_map_with_nobody() {
        let dir = std::env::temp_dir().join(format!("forge-scene-mudo-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("forge/mapas")).unwrap();
        let (h, root) = (Host::Native, dir.to_string_lossy().to_string());
        let saved = r#"{"format":1,"npcs":[{"id":"ana","sprite":"OBJ_EVENT_GFX_BOY_1","x":1,"y":2}]}"#;
        std::fs::write(dir.join("forge/mapas/Alfa.json"), saved).unwrap();
        assert_eq!(load_map(&h, &root, "Alfa").unwrap().npcs.len(), 1);
        // A map nobody has been put on has no file, and that is a map with nobody.
        assert!(load_map(&h, &root, "Beta").unwrap().npcs.is_empty());
        // While the files do not answer it is neither: saving from an empty answer would write its people away.
        fs::silence();
        let (one, all) = (load_map(&h, &root, "Alfa").map(|s| s.npcs.len()), people(&h, &root).map(|p| p.len()));
        fs::cut_after(None);
        for lost in [one.unwrap_err(), all.unwrap_err()] {
            assert!(lost.code == "io" && lost.detail.contains("(os error 121)"), "{lost:?}");
        }
        assert_eq!(people(&h, &root).unwrap().len(), 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    pub(super) fn data() -> GameData {
        let c = |id: &str| Choice { id: id.into(), name: id.into(), ..Default::default() };
        GameData {
            items: vec![c("ITEM_POTION"), c("ITEM_BALL"), c("ITEM_KEY")],
            species: vec![c("SPECIES_TREECKO")],
            trainers: vec![c("TRAINER_ROXANNE_1")],
            music: vec![c("MUS_LITTLEROOT")],
            sounds: vec![c("SE_PIN")],
            sprites: vec![c("OBJ_EVENT_GFX_BOY_1")],
        }
    }

    #[test]
    fn reads_the_apostrophe_and_noted_lines_of_the_charmap() {
        let f = Font::parse("'a' = 01\n'\\'' = B4\n'_' = AE @ a note\n'\\n' = FE @ new line\n'$' = FF\n", "");
        assert_eq!(f.unsupported("a'_a"), None);
        assert_eq!(f.unsupported("a\\"), Some('\\'));
        assert_eq!(f.encode("a'_"), Some(vec![0x01, 0xB4, 0xAE]));
        // The byte that ends a text is not a letter the game can show.
        assert_eq!(f.unsupported("a$"), Some('$'));
        assert_eq!(f.encode("a$"), None);
    }

    #[test]
    fn wraps_to_box_width() {
        let f = font();
        // "ab " = 15 px per word with space: 208 px fit 13 words of "ab" (12*15+12 = 192, +15 = 207).
        let text = vec!["ab"; 30].join(" ");
        let w = wrap(&f, &text);
        let lines: Vec<&str> = w.split("\\n").flat_map(|p| p.split("\\l")).collect();
        assert!(lines.len() >= 3);
        assert!(lines.iter().all(|l| f.measure(l) <= LINE_WIDTH));
        assert!(w.contains("\\n") && w.contains("\\l"));
        assert_eq!(wrap(&f, "ab\n\nba"), "ab\\pba");
        assert_eq!(wrap(&f, "ab {JUGADOR}"), "ab {PLAYER}");
        assert_eq!(wrap(&f, "{RIVAL}: ab{RIVA}\n{JUGADOR}{RIVAL}"), "{RIVAL}: abRIVA\\n{PLAYER}{RIVAL}");
        assert_eq!(f.measure("{RIVAL}"), f.measure("{JUGADOR}"));
        assert_eq!(bytes("ab{PLAYER}{RIVAL}"), 17);
        assert_eq!(wrap(&f, "\"ab\""), "“ab”");
        assert_eq!(f.unsupported("ab{JUGADOR}¡!{RIVAL}"), None);
        assert_eq!(f.unsupported("ab{RIVA"), Some('{'));
        assert_eq!(f.unsupported("abz"), Some('z'));
        let p = preview(&f, "ab ab\n\nba {JUGADOR}");
        assert_eq!(p.boxes, vec![vec!["ab ab".to_string()], vec!["ba {JUGADOR}".to_string()]]);
    }

    #[test]
    fn pool_skips_aliased_and_config_flags() {
        let flags = "#define FLAG_UNUSED_0x020 0x20 // Unused Flag\n#define FLAG_UNUSED_0x021 0x21\n#define FLAG_X FLAG_UNUSED_0x021\n#define FLAG_UNUSED_0x022 0x22\n#define FLAG_UNUSED_0x4003 0x4003\n";
        let vars = "#define VAR_UNUSED_0x404E 0x404E // Unused Var\n#define VAR_UNUSED_0x8014 0x8014\n";
        let p = Pool::parse(flags, vars, "#define B_FLAG_SKY_BATTLE FLAG_UNUSED_0x022\n");
        assert_eq!(p.flags, vec!["FLAG_UNUSED_0x020"]);
        assert_eq!(p.vars, vec!["VAR_UNUSED_0x404E"]);
    }

    #[test]
    fn firered_has_free_slots_of_its_own() {
        // FireRed's list: slots without a name, one that marks where a range ends, the ones the game clears
        // every day, one made of a sum and one that is only there so that Emerald's scripts can be read.
        let own_flags = "#define FLAG_0x020 0x020\n#define FLAG_HIDE_OAK 0x021\n#define FLAG_0x022 0x022\n\
#define FLAG_0x023 0x023\n#define DAILY_FLAGS_START (FLAG_0x023 + 1)\n#define FLAG_0x024 0x024\n\
#define DAILY_FLAGS_END (FLAG_0x024 + 7)\n#define FLAG_0x030 0x030\n#define FLAG_UNUSED_0x4A7 0x4A7 // Unused Flag\n\
#define FLAG_0x860 (SYS_FLAGS + 0x60)\n#define FLAG_UNUSED_0x8E3 0\n";
        // The engine's list keeps Emerald's slots in the half FireRed does not read.
        let flags =
            "#define FLAG_TEMP_1 (TEMP_FLAGS_START + 0x1)\n#if IS_FRLG\n#include \"constants/flags_frlg.h\"\n#else\n\
#define FLAG_UNUSED_0x020 0x20 // Unused Flag\n#define FLAG_STORY 0x22\n#endif\n";
        let own_vars = "#define VAR_0x4029 0x4029\n#define VAR_0x402A 0x402A\n#define VAR_MAP_SCENE 0x4050\n\
#define VAR_0x4091 0x4091\n#define VAR_0x40FF 0x40FF\n";
        let vars = "#if IS_FRLG\n#include \"constants/vars_frlg.h\"\n#else\n#define VAR_STEP_COUNTER 0x402A\n#endif\n";
        let p = Pool::parse_firered((own_flags, flags), (own_vars, vars), "#define B_VAR_X VAR_0x40FF\n");
        assert_eq!(p.flags, vec!["FLAG_0x020", "FLAG_0x022", "FLAG_0x030", "FLAG_UNUSED_0x4A7"]);
        assert_eq!(p.vars, vec!["VAR_0x4029", "VAR_0x402A", "VAR_0x4091"]);
        // An older engine keeps the variables of both games together: a slot Emerald's code counts in is not
        // free in FireRed either, and one that Emerald does not use is.
        let together = "#include \"constants/vars_frlg.h\"\n#define VAR_STEP_COUNTER 0x402A\n\
#define VAR_UNUSED_0x4091 0x4091 // Unused Var\n";
        let p = Pool::parse_firered((own_flags, flags), (own_vars, together), "");
        assert_eq!(p.vars, vec!["VAR_0x4029", "VAR_0x4091", "VAR_0x40FF"]);
        // Emerald's list has none of FireRed's names.
        let p = Pool::parse(flags, vars, "");
        assert_eq!((p.flags, p.vars.len()), (vec!["FLAG_UNUSED_0x020".to_string()], 0));
    }

    #[test]
    fn each_game_reads_its_half_of_a_header() {
        let h = "a\n#if IS_FRLG\nfire\n#ifdef X\nx\n#else\ny\n#endif\n#else\nemerald\n#endif\nz\n#if OTHER\nb\n#else\nc\n#endif\n";
        assert_eq!(
            build_view(h, Game::Firered),
            "a\nfire\n#ifdef X\nx\n#else\ny\n#endif\nz\n#if OTHER\nb\n#else\nc\n#endif\n"
        );
        assert_eq!(build_view(h, Game::Emerald), "a\nemerald\nz\n#if OTHER\nb\n#else\nc\n#endif\n");
    }

    #[test]
    fn a_slot_the_game_does_not_offer_is_given_up() {
        let pool = vec!["FLAG_0x020".to_string(), "FLAG_0x021".to_string()];
        let mut map = BTreeMap::from([
            ("dado".to_string(), "FLAG_0x020".to_string()),
            ("visto".to_string(), "FLAG_UNUSED_0x020".to_string()),
        ]);
        assert_eq!(Names::assign(&mut map, &pool, "dado").as_deref(), Some("FLAG_0x020"));
        assert_eq!(Names::assign(&mut map, &pool, "visto").as_deref(), Some("FLAG_0x021"));
        assert_eq!(map["visto"], "FLAG_0x021");
        // No slot is left for one more.
        assert_eq!(Names::assign(&mut map, &pool, "otro"), None);
    }

    fn sample() -> MapScenes {
        serde_json::from_value(serde_json::json!({
            "npcs": [{
                "id": "ana", "sprite": "OBJ_EVENT_GFX_BOY_1", "x": 3, "y": 4,
                "scene": [
                    { "type": "say", "speaker": "ab", "text": "¡ab!" },
                    { "type": "ask", "text": "ab", "yes": [ { "type": "give_item", "item": "ITEM_POTION" } ], "no": [] },
                    { "type": "move", "who": "self", "path": [ { "kind": "walk", "dir": "left", "times": 2 } ] },
                    { "type": "if", "cond": { "type": "flag", "flag": "ya ab", "set": false },
                      "then": [ { "type": "trainer_battle", "trainer": "TRAINER_ROXANNE_1", "defeat_text": "ab." },
                                { "type": "set_flag", "flag": "ya ab", "value": true } ] },
                    { "type": "hide", "npc": "ana" }
                ]
            }]
        }))
        .unwrap()
    }

    #[test]
    fn generates_script_and_objects() {
        let (f, d) = (font(), data());
        let pool =
            Pool { flags: vec!["FLAG_UNUSED_0x020".into(), "FLAG_UNUSED_0x021".into()], vars: vec![], hidden: vec![] };
        let maps = HashMap::from([("Town".to_string(), ("MAP_TOWN".to_string(), 20, 20))]);
        let kit = kit();
        let cx = Context {
            font: &f,
            data: &d,
            pool: &pool,
            maps: &maps,
            kit: &kit,
            past: &BTreeSet::new(),
            own: &HashSet::new(),
            movies: &BTreeSet::new(),
        };
        let all = BTreeMap::from([("Town".to_string(), sample())]);
        let mut names = Names::default();
        let g = generate(&cx, &all, &mut names, &HashMap::new());
        assert_eq!(g.issues, vec![]);
        let s = &g.script;
        for needle in [
            "Forge_Town_ana::",
            "setspeaker Forge_Town_ana_T1",
            "msgbox Forge_Town_ana_T2, MSGBOX_DEFAULT",
            "MSGBOX_YESNO",
            "giveitem ITEM_POTION, 1",
            "applymovement LOCALID_FORGE_TOWN_ANA, Forge_Town_ana_M",
            "goto_if_set FLAG_UNUSED_0x020, ",
            "trainerbattle_no_intro TRAINER_ROXANNE_1, ",
            "setflag FLAG_UNUSED_0x020",
            "removeobject LOCALID_FORGE_TOWN_ANA",
            "setflag FLAG_UNUSED_0x021",
            "setspeaker SP_NAME_NONE",
            "\twalk_left\n\twalk_left\n\tstep_end",
            ".string \"¡ab!$\"",
        ] {
            assert!(s.contains(needle), "missing {needle:?} in\n{s}");
        }
        assert_eq!(names.flags["ya ab"], "FLAG_UNUSED_0x020");
        let obj = &g.objects["Town"][0];
        assert_eq!(obj["local_id"], "LOCALID_FORGE_TOWN_ANA");
        assert_eq!(obj["flag"], "FLAG_UNUSED_0x021");
        assert_eq!(obj["movement_type"], "MOVEMENT_TYPE_FACE_DOWN");
    }

    pub(super) fn kit() -> Kit {
        let pic = |id: &str| crate::trainers::Pic {
            id: id.into(),
            name: id.into(),
            english: None,
            name_en: None,
            class: None,
            other_game: false,
            image: String::new(),
            palette: None,
            gender: None,
            music: None,
        };
        Kit {
            available: true,
            pics: vec![pic("TRAINER_PIC_AB")],
            classes: vec![Choice { id: "TRAINER_CLASS_AB".into(), name: "AB".into(), ..Default::default() }],
            room: 1,
            manners: BTreeMap::new(),
        }
    }

    /// A map with one person who does one of the usual things.
    pub(super) fn guided(does: serde_json::Value) -> BTreeMap<String, MapScenes> {
        let scenes = serde_json::from_value(serde_json::json!({
            "npcs": [{ "id": "ana", "name": "Ana B.", "sprite": "OBJ_EVENT_GFX_BOY_1", "x": 3, "y": 4, "does": does }]
        }))
        .unwrap();
        BTreeMap::from([("Town".to_string(), scenes)])
    }

    fn generated(all: &BTreeMap<String, MapScenes>) -> (Generated, Names) {
        let (f, d, kit) = (font(), data(), kit());
        let pool = Pool { flags: vec!["FLAG_UNUSED_0x020".into()], vars: vec![], hidden: vec![] };
        let maps = HashMap::from([("Town".to_string(), ("MAP_TOWN".to_string(), 20, 20))]);
        let past = crate::trainers::past(&Host::Native, "/no/hay", all, kit.room);
        let cx = Context {
            font: &f,
            data: &d,
            pool: &pool,
            maps: &maps,
            kit: &kit,
            past: &past,
            own: &HashSet::new(),
            movies: &BTreeSet::new(),
        };
        let mut names = Names::default();
        (generate(&cx, all, &mut names, &HashMap::new()), names)
    }

    /// So many free flags, and besides them so many that can remember a hidden object.
    pub(super) fn pool(flags: usize, hidden: usize) -> Pool {
        let hidden: Vec<String> = (0..hidden).map(|n| format!("FLAG_UNUSED_0x{:03X}", 0x210 + n)).collect();
        let flags = (0..flags).map(|n| format!("FLAG_UNUSED_0x{:03X}", 0x20 + n));
        Pool { flags: flags.chain(hidden.iter().cloned()).collect(), vars: vec![], hidden }
    }

    pub(super) fn made_on(
        all: &BTreeMap<String, MapScenes>,
        flags: usize,
        hidden: usize,
        theirs: Existing,
    ) -> (Generated, Names) {
        let (f, d, kit, pool) = (font(), data(), kit(), pool(flags, hidden));
        let maps = HashMap::from([("Town".to_string(), ("MAP_TOWN".to_string(), 20, 20))]);
        let cx = Context {
            font: &f,
            data: &d,
            pool: &pool,
            maps: &maps,
            kit: &kit,
            past: &BTreeSet::new(),
            own: &HashSet::new(),
            movies: &BTreeSet::new(),
        };
        let mut names = Names::default();
        (generate(&cx, all, &mut names, &HashMap::from([("Town".to_string(), theirs)])), names)
    }

    pub(super) fn made(all: &BTreeMap<String, MapScenes>, flags: usize, hidden: usize) -> (Generated, Names) {
        made_on(all, flags, hidden, Existing::default())
    }

    pub(super) fn problems(g: &Generated) -> Vec<(&'static str, Option<&str>)> {
        g.issues.iter().map(|i| (i.code, i.step.as_deref())).collect()
    }

    #[test]
    fn a_trainer_of_the_project_is_one_there_is_now() {
        let (f, mut d, kit, pool) = (font(), data(), kit(), pool(4, 0));
        // What the files of the game had the last time it was made: one that has gone since, and not the new one.
        d.trainers.push(crate::gamedata::Choice { id: "TRAINER_FORGE_ALDEA_ZOE".into(), ..d.trainers[0].clone() });
        let maps = HashMap::from([("Town".to_string(), ("MAP_TOWN".to_string(), 20, 20))]);
        let beaten = |trainer: &str| serde_json::json!({ "type": "if", "cond": { "type": "defeated", "trainer": trainer }, "then": [], "otherwise": [] });
        let scene = [beaten("TRAINER_FORGE_TOWN_EVA"), beaten("TRAINER_FORGE_ALDEA_ZOE"), beaten("TRAINER_ROXANNE_1")];
        let scenes = serde_json::from_value(serde_json::json!({
            "npcs": [{ "id": "leo", "sprite": "OBJ_EVENT_GFX_BOY_1", "x": 3, "y": 4, "scene": scene }]
        }));
        let all = BTreeMap::from([("Town".to_string(), scenes.unwrap())]);
        let cx = Context {
            font: &f,
            data: &d,
            pool: &pool,
            maps: &maps,
            kit: &kit,
            past: &BTreeSet::new(),
            own: &HashSet::from(["TRAINER_FORGE_TOWN_EVA".to_string()]),
            movies: &BTreeSet::new(),
        };
        let g = generate(&cx, &all, &mut Names::default(), &HashMap::new());
        let found: Vec<_> = g.issues.iter().map(|i| (i.code, i.detail.as_str())).collect();
        assert_eq!(found, [("trainer_unknown", "TRAINER_FORGE_ALDEA_ZOE")]);
    }

    #[test]
    fn the_usual_things_people_do_become_the_games_own_scripts() {
        // Says one thing after another.
        let (g, _) = generated(&guided(serde_json::json!({ "kind": "say", "texts": ["ab", "ba"] })));
        assert_eq!(g.issues, vec![]);
        assert!(g.script.contains("Forge_Town_ana::\n\tlock\n\tfaceplayer\n\tmsgbox Forge_Town_ana_T1, MSGBOX_DEFAULT\n\tmsgbox Forge_Town_ana_T2, MSGBOX_DEFAULT\n\tclosemessage\n\trelease\n\tend\n"), "{}", g.script);
        assert_eq!(g.objects["Town"][0]["trainer_type"], "TRAINER_TYPE_NONE");

        // Gives something once, and says so if the bag is full.
        let (g, names) = generated(&guided(
            serde_json::json!({ "kind": "item", "item": "ITEM_POTION", "amount": 2, "before": "ab", "after": "ba" }),
        ));
        assert_eq!(g.issues, vec![]);
        assert_eq!(names.flags["@dado:Town/ana"], "FLAG_UNUSED_0x020");
        assert!(g.script.contains("\tgoto_if_set FLAG_UNUSED_0x020, Forge_Town_ana_L1\n\tmsgbox Forge_Town_ana_T2, MSGBOX_DEFAULT\n\tclosemessage\n\tgiveitem ITEM_POTION, 2\n\tgoto_if_eq VAR_RESULT, FALSE, Common_EventScript_ShowBagIsFull\n\tsetflag FLAG_UNUSED_0x020\n\trelease\n\tend\nForge_Town_ana_L1:\n\tmsgbox Forge_Town_ana_T3, MSGBOX_DEFAULT\n\tclosemessage\n\trelease\n\tend\n"), "{}", g.script);

        // Gives a Pokémon once, with the team shown in the menu from then on.
        let (g, _) = generated(&guided(
            serde_json::json!({ "kind": "pokemon", "species": "SPECIES_TREECKO", "level": 5, "before": "ab", "after": "ba" }),
        ));
        assert_eq!(g.issues, vec![]);
        assert!(g.script.contains("\tclosemessage\n\tgivemon SPECIES_TREECKO, 5\n\tgoto_if_eq VAR_RESULT, MON_CANT_GIVE, Common_EventScript_NoMoreRoomForPokemon\n\tsetflag FLAG_SYS_POKEMON_GET\n\tsetflag FLAG_UNUSED_0x020\n\tplayfanfare MUS_OBTAIN_ITEM\n\twaitfanfare\n\trelease\n\tend\n"), "{}", g.script);

        // Heals every time.
        let (g, names) = generated(&guided(serde_json::json!({ "kind": "heal", "before": "ab", "after": "ba" })));
        assert_eq!(g.issues, vec![]);
        assert!(names.flags.is_empty());
        assert!(g.script.contains("\tclosemessage\n\tfadescreen FADE_TO_BLACK\n\tplayfanfare MUS_HEAL\n\twaitfanfare\n\tspecial HealPlayerParty\n\tfadescreen FADE_FROM_BLACK\n\tmsgbox Forge_Town_ana_T2, MSGBOX_DEFAULT\n"), "{}", g.script);
    }

    pub(super) fn challenger(sight: u32) -> serde_json::Value {
        serde_json::json!({
            "kind": "battle", "sight": sight, "intro": "ab", "defeat": "ba", "after": "ab ba",
            "fighter": { "name": "ab", "pic": "TRAINER_PIC_AB", "class": "TRAINER_CLASS_AB", "skill": "easy",
                         "team": [{ "species": "SPECIES_TREECKO", "level": 5 }] }
        })
    }

    #[test]
    fn someone_who_challenges_is_a_trainer_like_the_games() {
        let (g, _) = generated(&guided(challenger(3)));
        assert_eq!(g.issues, vec![]);
        // No lock nor release: the engine's order does it, as in the game's routes.
        assert!(g.script.contains("Forge_Town_ana::\n\ttrainerbattle_single TRAINER_FORGE_TOWN_ANA, Forge_Town_ana_T1, Forge_Town_ana_T2\n\tmsgbox Forge_Town_ana_T3, MSGBOX_AUTOCLOSE\n\tend\n"), "{}", g.script);
        let o = &g.objects["Town"][0];
        assert_eq!(
            (o["trainer_type"].as_str(), o["trainer_sight_or_berry_tree_id"].as_str()),
            (Some("TRAINER_TYPE_NORMAL"), Some("3"))
        );
        // Only when spoken to: the same script on someone who is not looking for a fight.
        let (g, _) = generated(&guided(challenger(0)));
        let o = &g.objects["Town"][0];
        assert_eq!(
            (o["trainer_type"].as_str(), o["trainer_sight_or_berry_tree_id"].as_str()),
            (Some("TRAINER_TYPE_NONE"), Some("0"))
        );
        assert!(g.script.contains("trainerbattle_single TRAINER_FORGE_TOWN_ANA"));
    }

    #[test]
    fn problems_of_the_usual_things_say_where_they_are() {
        let found = |does: serde_json::Value| -> Vec<(&'static str, Option<String>)> {
            generated(&guided(does)).0.issues.into_iter().map(|i| (i.code, i.step)).collect()
        };
        assert_eq!(found(serde_json::json!({ "kind": "say", "texts": [] })), [("text_empty", Some("texts".into()))]);
        assert_eq!(
            found(serde_json::json!({ "kind": "say", "texts": ["ab", "zz"] })),
            [("text_bad_char", Some("texts.2".into()))]
        );
        assert_eq!(
            found(serde_json::json!({ "kind": "item", "item": "ITEM_NOPE", "before": "ab", "after": " " })),
            [("item_unknown", Some("item".into())), ("text_empty", Some("after".into()))]
        );
        assert_eq!(
            found(
                serde_json::json!({ "kind": "pokemon", "species": "SPECIES_NOPE", "level": 0, "before": "ab", "after": "ab" })
            ),
            [("species_unknown", Some("species".into())), ("level_range", Some("level".into()))]
        );
        let mut bad = challenger(9);
        bad["fighter"]["name"] = "ab ab ab ab ab".into();
        bad["fighter"]["team"] = serde_json::json!([]);
        assert_eq!(
            found(bad),
            [
                ("fighter_name_long", Some("fighter".into())),
                ("fighter_team_size", Some("fighter".into())),
                ("sight_range", Some("sight".into()))
            ]
        );
        // The game keeps the mark of one trainer of the author's here. The second is given a free one, and there is
        // none for the third.
        let mut some = guided(challenger(1));
        for (id, x) in [("bea", 5), ("eva", 6)] {
            let mut other = some["Town"].npcs[0].clone();
            other.id = id.into();
            other.x = x;
            some.get_mut("Town").unwrap().npcs.push(other);
        }
        let (g, _) = generated(&some);
        assert_eq!(
            g.issues.iter().map(|i| (i.code, i.npc.as_deref(), i.detail.as_str())).collect::<Vec<_>>(),
            [("trainers_full", Some("eva"), "3/2")]
        );
        some.get_mut("Town").unwrap().npcs.pop();
        let (g, names) = generated(&some);
        assert_eq!(g.issues, vec![]);
        assert_eq!(g.asks.beaten, [("TRAINER_FORGE_TOWN_BEA".to_string(), "FLAG_UNUSED_0x020".to_string())]);
        assert_eq!(names.flags, BTreeMap::from([("@vencido:Town/bea".into(), "FLAG_UNUSED_0x020".into())]));
    }

    /// With `FORGE_TEST_DECOMP`: every order, constant, label and letter of the scripts Forge writes exists in the
    /// real engine, in each of its two games. The game is not built here, so this is what stands between a typo
    /// and a build that fails on the author's computer.
    #[test]
    fn real_engine_knows_every_word_of_the_scripts() {
        let Ok(root) = std::env::var("FORGE_TEST_DECOMP") else { return };
        for game in [Game::Emerald, Game::Firered] {
            every_word_is_known(&root, game);
        }
    }

    fn every_word_is_known(root: &str, game: Game) {
        let h = Host::Native;
        let text = |rel: &str| {
            std::fs::read_to_string(std::path::Path::new(root).join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
        };
        fn files(dir: &std::path::Path, ext: &[&str], out: &mut Vec<(String, String)>) {
            for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                let p = e.path();
                if p.is_dir() {
                    files(&p, ext, out);
                } else if p.extension().and_then(|x| x.to_str()).is_some_and(|x| ext.contains(&x)) {
                    out.push((
                        e.file_name().to_string_lossy().into_owned(),
                        std::fs::read_to_string(&p).unwrap_or_default(),
                    ));
                }
            }
        }
        let word = |s: &str| -> String { s.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect() };

        // What the engine knows: its orders, its constants, its labels and its specials.
        let mut known: HashSet<String> = ["TRUE", "FALSE", "NULL"].iter().map(|s| s.to_string()).collect();
        let mut orders: HashSet<String> = HashSet::new();
        let mut macros = Vec::new();
        files(&std::path::Path::new(root).join("asm/macros"), &["inc"], &mut macros);
        for (_, t) in &macros {
            for l in t.lines().map(str::trim) {
                if let Some(rest) = l.strip_prefix(".macro ") {
                    orders.insert(word(rest));
                } else if let Some(rest) = l.strip_prefix("create_movement_action ") {
                    orders.insert(word(rest));
                } else if let Some((name, _)) = l.split_once(" = ") {
                    known.insert(word(name));
                }
            }
        }
        // The constants are the ones a build of this game reads: each game has its half of some lists, and the
        // lists that are only FireRed's count when a list the game reads brings them in.
        let mut headers = Vec::new();
        for dir in ["include/constants", "include/config", "include/gba"] {
            files(&std::path::Path::new(root).join(dir), &["h"], &mut headers);
        }
        let headers: Vec<(String, String)> =
            headers.into_iter().map(|(name, t)| (name, build_view(&t, game))).collect();
        let brought_in =
            |name: &str| headers.iter().any(|(_, t)| t.contains(&format!("#include \"constants/{name}\"")));
        for (name, t) in &headers {
            if name.ends_with("_frlg.h") && !brought_in(name) {
                continue;
            }
            for l in t.lines().map(str::trim) {
                known.insert(word(l.strip_prefix("#define ").unwrap_or(l)));
            }
        }
        let mut scripts = Vec::new();
        files(&std::path::Path::new(root).join("data"), &["inc", "s"], &mut scripts);
        for (_, t) in &scripts {
            for l in t.lines() {
                if let Some(rest) = l.trim().strip_prefix("def_special ") {
                    known.insert(word(rest));
                } else if l.trim_end().ends_with(':') && !l.starts_with(char::is_whitespace) {
                    known.insert(word(l));
                }
            }
        }
        // Each game's free slots have names of their own, and the other game's flags are not there (an older
        // engine keeps the variables of both games in one list).
        let (free, other) = match game {
            Game::Emerald => (["FLAG_UNUSED_0x020", "VAR_UNUSED_0x404E"], "FLAG_0x020"),
            Game::Firered => (["FLAG_0x020", "VAR_0x4091"], "FLAG_UNUSED_0x020"),
        };
        assert!(free.iter().all(|w| known.contains(*w)) && !known.contains(other), "{game:?}");

        // A place, a song, a trainer and a look for a trainer, all of this game.
        let (place, song, trainer, pic, class) = match game {
            Game::Emerald => (
                "LittlerootTown",
                "MUS_LITTLEROOT",
                "TRAINER_ROXANNE_1",
                "TRAINER_PIC_YOUNGSTER",
                "TRAINER_CLASS_YOUNGSTER",
            ),
            Game::Firered => (
                "PalletTown_Frlg",
                "MUS_RG_PALLET",
                "TRAINER_LEADER_BROCK",
                "TRAINER_PIC_YOUNGSTER_FRLG",
                "TRAINER_CLASS_YOUNGSTER_FRLG",
            ),
        };
        // The names of the maps are made from their own files when the game is built.
        let town: Value = serde_json::from_str(&text(&format!("data/maps/{place}/map.json"))).unwrap();
        known.insert(town["id"].as_str().unwrap().to_string());

        // One person for each of the usual things, and one whose scene uses every block there is.
        let goods = serde_json::json!([
            { "item": "ITEM_POTION" }, { "item": "ITEM_SUPER_POTION", "from": 2 }, { "item": "ITEM_POKE_BALL" }
        ]);
        let scene = serde_json::json!([
            { "type": "say", "speaker": "Ana", "text": "¡Hola, {JUGADOR}! ¿Qué tal estás?" },
            { "type": "say", "text": "Adiós." },
            { "type": "ask", "text": "¿Sí o no?", "yes": [{ "type": "emote", "who": "self", "emote": "heart" }], "no": [{ "type": "emote", "who": "player", "emote": "cross" }] },
            { "type": "choose", "text": "Elige.", "options": [
                { "label": "Uno", "steps": [{ "type": "emote", "who": "self", "emote": "exclamation" }] },
                { "label": "Dos", "steps": [{ "type": "emote", "who": "self", "emote": "question" }, { "type": "emote", "who": "self", "emote": "double_exclamation" }] } ] },
            { "type": "move", "who": "self", "path": [
                { "kind": "walk", "dir": "left" }, { "kind": "walk_slow", "dir": "right" }, { "kind": "run", "dir": "up" },
                { "kind": "jump", "dir": "down" }, { "kind": "face", "dir": "left" }, { "kind": "in_place", "dir": "right" } ] },
            { "type": "wait", "seconds": 1.0 },
            { "type": "hide", "npc": "otro" }, { "type": "show", "npc": "otro" },
            { "type": "fade", "fade": "to_black" }, { "type": "fade", "fade": "from_black" },
            { "type": "fade", "fade": "to_white" }, { "type": "fade", "fade": "from_white" },
            { "type": "shake", "strength": 2 },
            { "type": "music", "song": song }, { "type": "music" }, { "type": "sound", "sound": "SE_PIN" },
            { "type": "give_item", "item": "ITEM_POTION", "amount": 3 },
            { "type": "give_pokemon", "species": "SPECIES_TREECKO", "level": 5 },
            { "type": "heal" },
            { "type": "trainer_battle", "trainer": trainer, "defeat_text": "Me has ganado." },
            { "type": "wild_battle", "species": "SPECIES_ZIGZAGOON", "level": 3 },
            { "type": "if", "cond": { "type": "flag", "flag": "visto", "set": true }, "then": [{ "type": "set_flag", "flag": "visto", "value": false }], "otherwise": [{ "type": "set_flag", "flag": "visto", "value": true }] },
            { "type": "if", "cond": { "type": "var", "var": "veces", "cmp": "ge", "value": 2 }, "then": [{ "type": "set_var", "var": "veces", "op": "set", "value": 0 }], "otherwise": [{ "type": "set_var", "var": "veces", "op": "add", "value": 1 }] },
            { "type": "if", "cond": { "type": "defeated", "trainer": trainer }, "then": [{ "type": "end" }] },
            { "type": "choose_look", "text": "¿Cómo eres?", "boy": "Un chico", "girl": "Una chica" },
            { "type": "name_hero" },
            { "type": "shop", "goods": goods },
            { "type": "give_badge", "badge": 3, "text": "¡{JUGADOR} tiene la tercera medalla!" },
            { "type": "take_item", "item": "ITEM_POTION", "amount": 2 },
            { "type": "money", "op": "give", "amount": 500 }, { "type": "money", "op": "take", "amount": 999999 },
            { "type": "set_home" },
            { "type": "if", "cond": { "type": "badge", "badge": 8 }, "then": [{ "type": "end" }] },
            { "type": "if", "cond": { "type": "badges", "count": 4 }, "then": [{ "type": "end" }] },
            { "type": "if", "cond": { "type": "has_item", "item": "ITEM_POTION", "amount": 2 }, "then": [{ "type": "end" }] },
            { "type": "if", "cond": { "type": "money", "amount": 1000 }, "then": [{ "type": "end" }] },
            { "type": "movie", "movie": "final" },
            { "type": "warp", "map": place, "x": 5, "y": 5, "transition": "door" },
            { "type": "warp", "map": place, "x": 5, "y": 5, "transition": "silent" },
            { "type": "warp", "map": place, "x": 5, "y": 5, "transition": "white" },
            { "type": "warp", "map": place, "x": 5, "y": 5, "transition": "teleport" },
            { "type": "warp", "map": place, "x": 5, "y": 5 }
        ]);
        let person = |id: &str, x: i64, extra: serde_json::Value| {
            let mut p = serde_json::json!({ "id": id, "sprite": "OBJ_EVENT_GFX_BOY_1", "x": x, "y": 4 });
            p.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
            p
        };
        let fighter = serde_json::json!({ "name": "Tomás", "pic": pic, "class": class, "skill": "hard",
            "team": [{ "species": "SPECIES_POOCHYENA", "level": 4 }, { "species": "SPECIES_ZIGZAGOON", "level": 5 }] });
        // The scenes that start by themselves: one of each kind, and one made of the same blocks (all but the
        // ones that are about the person spoken to).
        let alone: Vec<serde_json::Value> =
            scene.as_array().unwrap().iter().filter(|step| !step.to_string().contains("\"self\"")).cloned().collect();
        let tiles = |list: &[(i64, i64)]| {
            let tiles: Vec<_> = list.iter().map(|(x, y)| serde_json::json!({ "x": x, "y": y })).collect();
            serde_json::json!({ "kind": "tiles", "tiles": tiles })
        };
        let autos = serde_json::json!([
            { "id": "quien", "name": "¿Quién eres?", "when": { "kind": "arrive" }, "does": { "kind": "hero",
                "before": ["Antes de nada…"], "ask": "¿Eres un chico o una chica?", "boy": "Un chico", "girl": "Una chica",
                "name": true, "after": ["Encantado, {JUGADOR}."] } },
            { "id": "aviso", "when": tiles(&[(7, 7), (8, 7)]), "does": { "kind": "tell", "texts": ["Aquí huele a mar."] } },
            { "id": "bloques_solos", "when": tiles(&[(9, 9)]), "once": false, "scene": alone },
            { "id": "alto", "when": tiles(&[(1, 9)]), "once": false, "does": { "kind": "stop",
                "needs": { "type": "badge", "badge": 1 }, "text": "Aún no puedes pasar." } },
        ]);
        // And one of each kind of thing.
        let things = serde_json::json!([
            { "id": "cartel", "x": 1, "y": 1, "does": { "kind": "sign", "text": "Aquí empieza todo." } },
            { "id": "bola", "x": 2, "y": 1, "does": { "kind": "item", "item": "ITEM_POTION", "amount": 2 } },
            { "id": "escondido", "x": 3, "y": 1, "does": { "kind": "item", "item": "ITEM_POKE_BALL", "hidden": true } },
            { "id": "pc", "x": 4, "y": 1, "does": { "kind": "pc" } },
            { "id": "estante", "x": 5, "y": 1, "scene": alone },
        ]);
        let mut leader = serde_json::json!({ "kind": "battle", "fighter": fighter, "sight": 0,
            "intro": "Soy quien manda aquí.", "defeat": "¡Vaya!", "after": "Sigue así." });
        leader["prize"] = serde_json::json!({ "badge": 1, "got": "¡{JUGADOR} ha ganado la medalla!",
            "item": "ITEM_POTION", "words": "Te la has ganado." });
        let scenes: MapScenes = serde_json::from_value(serde_json::json!({ "autos": autos, "things": things, "npcs": [
            person("lider", 7, serde_json::json!({ "does": leader })),
            person("tienda", 8, serde_json::json!({ "does": { "kind": "shop", "goods": goods, "before": "¿Qué te pongo?", "after": "¡Vuelve pronto!" } })),
            person("guardia", 9, serde_json::json!({ "does": { "kind": "guard", "take": true, "needs": { "type": "has_item", "item": "ITEM_POTION" },
                "before": "Tengo sed.", "after": "¡Gracias! Pasa, pasa." } })),
            person("bloques", 1, serde_json::json!({ "scene": scene })),
            person("otro", 2, serde_json::json!({ "does": { "kind": "say", "texts": ["Hace buen día.", "¿No crees?"] } })),
            person("regalo", 3, serde_json::json!({ "does": { "kind": "item", "item": "ITEM_POTION", "amount": 1, "before": "Toma, para el camino.", "after": "Úsala bien." } })),
            person("cria", 4, serde_json::json!({ "does": { "kind": "pokemon", "species": "SPECIES_TREECKO", "level": 5, "before": "Cuida de él.", "after": "¿Cómo está?" } })),
            person("cura", 5, serde_json::json!({ "does": { "kind": "heal", "home": true, "before": "Descansad un poco.", "after": "¡Como nuevos!" } })),
            person("rival", 6, serde_json::json!({ "movement": "look_around", "does": { "kind": "battle", "fighter": fighter, "sight": 4,
                "intro": "¡Eh, tú! ¡Luchemos!", "defeat": "¡Vaya paliza!", "after": "Entrenaré más." } }))
        ] }))
        .unwrap();
        let all = BTreeMap::from([(place.to_string(), scenes)]);

        let font = Font::load(&h, root).unwrap();
        let data = crate::gamedata::load_as(&h, root, game, crate::project::Base::Ingles).unwrap();
        let pool = Pool::load(&h, root, game).unwrap();
        let kit = crate::trainers::kit(&h, root, game).unwrap();
        let maps = HashMap::from([(place.to_string(), (town["id"].as_str().unwrap().to_string(), 20, 20))]);
        let cx = Context {
            font: &font,
            data: &data,
            pool: &pool,
            maps: &maps,
            kit: &kit,
            past: &BTreeSet::new(),
            own: &HashSet::new(),
            movies: &BTreeSet::from(["final".to_string()]),
        };
        let mut names = Names::default();
        let g = generate(&cx, &all, &mut names, &HashMap::new());
        assert_eq!(g.issues, vec![], "{game:?}");
        assert_eq!(g.asks, Asks { autos: true, hero: true, home: true, beaten: vec![] });
        // The marks and the counter of the scene have slots, and they are this game's.
        assert!(names.flags.len() >= 5 && names.vars.len() == 1, "{names:?}");
        let on_the_map = serde_json::to_string(&(&g.objects, &g.tiles)).unwrap();
        for slot in names.flags.values().chain(names.vars.values()) {
            let used = [&g.script, &on_the_map].iter().any(|text| text.contains(slot.as_str()));
            assert!(known.contains(slot) && used, "{game:?}: {slot}");
        }
        // A trainer of the other game is in the engine, but is nobody in this one.
        let stranger = match game {
            Game::Emerald => "TRAINER_LEADER_BROCK",
            Game::Firered => "TRAINER_ROXANNE_1",
        };
        assert!(data.trainers.iter().any(|c| c.id == trainer) && !data.trainers.iter().any(|c| c.id == stranger));

        let own: HashSet<String> = g.script.lines().filter(|l| l.trim_end().ends_with(':')).map(word).collect();
        let mut unknown: Vec<String> = Vec::new();
        for l in g.script.lines() {
            let t = l.trim();
            if t.is_empty() || t.starts_with('@') || t.starts_with('.') || t.ends_with(':') {
                continue;
            }
            let (order, args) = t.split_once(' ').unwrap_or((t, ""));
            if !orders.contains(order) {
                unknown.push(format!("orden «{order}»"));
            }
            for a in args.split([',', ' ']).filter(|a| !a.is_empty()) {
                let ours = a.starts_with("LOCALID_FORGE_")
                    || a.starts_with("TRAINER_FORGE_")
                    || own.contains(a)
                    // Forge's own code of the engine, written with the scripts (see `crate::hooks`).
                    || [LOOK_NATIVE, NAME_NATIVE, HOME_NATIVE].contains(&a)
                    || a == crate::movie::native("final");
                if !ours && a.parse::<i64>().is_err() && !known.contains(a) {
                    unknown.push(format!("«{a}» en «{t}»"));
                }
            }
        }
        unknown.sort();
        unknown.dedup();
        assert!(unknown.is_empty(), "{game:?}: el motor no conoce: {unknown:#?}");
        // The list of the scenes that start by themselves: its marks are this game's, and the lines that are
        // not orders (the numbers) are the ones Forge's own code reads.
        let list = &g.script[g.script.find(&format!("{AUTOS_COUNT}::")).unwrap()..];
        let list = &list[..list.find("\n\n").unwrap()];
        assert_eq!(list.matches(&format!("\tmap {}\n", town["id"].as_str().unwrap())).count(), 5, "{list}");
        assert!(list.starts_with(&format!("{AUTOS_COUNT}::\n\t.2byte 1, 4\n{AUTOS_TABLE}::\n")), "{list}");
        for line in list.lines().filter_map(|l| l.strip_prefix("\t.2byte ")).skip(1).step_by(2) {
            assert!(
                line == "0" || (known.contains(line) && names.flags.values().any(|f| f == line)),
                "{game:?}: {line}"
            );
        }

        // Each map object is written with the words the engine reads.
        for o in &g.objects[place] {
            for key in ["movement_type", "trainer_type", "graphics_id"] {
                let v = o[key].as_str().unwrap();
                assert!(known.contains(v), "{key}: {v}");
            }
            // Someone who can disappear does so with a mark of this game.
            if let Some(flag) = o["flag"].as_str().filter(|f| *f != "0") {
                assert!(known.contains(flag), "{game:?}: {flag}");
            }
        }
        // What is only looked at, too, and the mark of what is hidden is one the game can keep for that.
        let kinds: Vec<&str> = g.tiles[place].iter().map(|e| e["type"].as_str().unwrap()).collect();
        assert_eq!(kinds, ["sign", "hidden_item", "sign", "sign"]);
        assert!(known.contains("BG_EVENT_PLAYER_FACING_ANY") && known.contains("ITEM_NONE"));
        let (flags, first) = match game {
            Game::Emerald => ("include/constants/flags.h", 500),
            Game::Firered => ("include/constants/flags_frlg.h", 1000),
        };
        let flags = text(flags);
        let slot = |name: &str| flags.lines().filter_map(plain_define).find(|(id, _)| *id == name).unwrap().1;
        assert!(slot(g.tiles[place][1]["flag"].as_str().unwrap()) >= first);
        // The game writes its own signs and hidden objects with the same fields.
        for (map, kind) in [("Route120", "hidden_item"), ("Route120", "sign"), ("Route1_Frlg", "sign")] {
            let theirs: Value = serde_json::from_str(&text(&format!("data/maps/{map}/map.json"))).unwrap();
            let same = theirs["bg_events"].as_array().unwrap().iter().find(|e| e["type"] == kind).unwrap();
            for ours in g.tiles[place].iter().filter(|e| e["type"] == kind) {
                assert!(same.as_object().unwrap().keys().all(|key| ours.get(key).is_some()), "{kind}: {ours}");
            }
        }
        // The leader is written like the game's: what is won right after the fight, with no music before it.
        let quiet = |l: &str| l.starts_with("\ttrainerbattle_single ") && l.ends_with(", NO_MUSIC");
        assert!(g.script.lines().any(quiet), "{}", g.script);
        let rival = g.objects[place].iter().find(|o| o["script"] == format!("Forge_{place}_rival")).unwrap();
        assert_eq!(
            (rival["trainer_type"].as_str(), rival["trainer_sight_or_berry_tree_id"].as_str()),
            (Some("TRAINER_TYPE_NORMAL"), Some("4"))
        );
        let challenge = format!("\ttrainerbattle_single {}, Forge_{place}_rival_T1, Forge_{place}_rival_T2\n\tmsgbox Forge_{place}_rival_T3, MSGBOX_AUTOCLOSE\n\tend\n", crate::trainers::constant(place, "rival"));
        assert!(g.script.contains(&challenge), "{}", g.script);
        if game == Game::Emerald {
            // The game's own trainers stand on its routes with the same fields.
            let route = text("data/maps/Route102/map.json");
            assert!(route.contains(
                "\"trainer_type\": \"TRAINER_TYPE_NORMAL\",\n      \"trainer_sight_or_berry_tree_id\": \"3\","
            ));
            // …and their scripts are the ones Forge writes for a challenger.
            let game = text("data/maps/Route102/scripts.inc");
            assert!(game.contains("\ttrainerbattle_single TRAINER_RICK, Route102_Text_RickIntro, Route102_Text_RickDefeated\n\tmsgbox Route102_Text_RickPostBattle, MSGBOX_AUTOCLOSE\n\tend\n"));
        }
    }

    /// A map where things happen by themselves, and nobody stands.
    pub(super) fn alone(autos: serde_json::Value) -> BTreeMap<String, MapScenes> {
        BTreeMap::from([("Town".to_string(), serde_json::from_value(serde_json::json!({ "autos": autos })).unwrap())])
    }

    pub(super) fn on(tiles: &[(i64, i64)]) -> serde_json::Value {
        let tiles: Vec<_> = tiles.iter().map(|(x, y)| serde_json::json!({ "x": x, "y": y })).collect();
        serde_json::json!({ "kind": "tiles", "tiles": tiles })
    }

    fn with_flags(all: &BTreeMap<String, MapScenes>, flags: usize) -> (Generated, Names) {
        let (f, d, kit) = (font(), data(), kit());
        let pool =
            Pool { flags: (0..flags).map(|n| format!("FLAG_UNUSED_0x02{n}")).collect(), vars: vec![], hidden: vec![] };
        let maps = HashMap::from([("Town".to_string(), ("MAP_TOWN".to_string(), 20, 20))]);
        let cx = Context {
            font: &f,
            data: &d,
            pool: &pool,
            maps: &maps,
            kit: &kit,
            past: &BTreeSet::new(),
            own: &HashSet::new(),
            movies: &BTreeSet::from(["final".to_string()]),
        };
        let mut names = Names::default();
        (generate(&cx, all, &mut names, &HashMap::new()), names)
    }

    #[test]
    fn a_scene_that_starts_by_itself_is_a_script_and_a_line_of_the_list() {
        let tell = serde_json::json!({ "kind": "tell", "texts": ["ab", "ba"] });
        let all = alone(serde_json::json!([
            // The same tile twice counts once.
            { "id": "paso", "when": on(&[(5, 7), (6, 7), (5, 7)]), "does": tell },
            { "id": "siempre", "when": on(&[(1, 2)]), "once": false, "scene": [{ "type": "say", "text": "ab" }, { "type": "end" }] },
            { "id": "llegada", "name": "La llegada", "when": { "kind": "arrive" }, "once": false, "does": tell },
        ]));
        let (g, names) = with_flags(&all, 2);
        assert_eq!(g.issues, vec![]);
        assert_eq!(g.asks, Asks { autos: true, ..Default::default() });
        // Nobody stands on the map: it has no people to write in its file.
        assert_eq!(g.objects["Town"], Vec::<Value>::new());
        // Everybody stops while it lasts, and one that happens once says so before anything else. On arriving
        // it is always once.
        assert!(g.script.contains("ForgeSola_Town_paso::\n\tlockall\n\tsetflag FLAG_UNUSED_0x020\n\tmsgbox ForgeSola_Town_paso_T1, MSGBOX_DEFAULT\n\tmsgbox ForgeSola_Town_paso_T2, MSGBOX_DEFAULT\n\tclosemessage\n\treleaseall\n\tend\n"), "{}", g.script);
        assert!(g.script.contains("ForgeSola_Town_siempre::\n\tlockall\n\tmsgbox ForgeSola_Town_siempre_T1, MSGBOX_DEFAULT\n\tclosemessage\n\treleaseall\n\tend\n"), "{}", g.script);
        assert!(
            g.script.contains("ForgeSola_Town_llegada::\n\tlockall\n\tsetflag FLAG_UNUSED_0x021\n"),
            "{}",
            g.script
        );
        assert_eq!(
            (names.flags["@visto:Town/paso"].as_str(), names.flags["@visto:Town/llegada"].as_str(), names.flags.len()),
            ("FLAG_UNUSED_0x020", "FLAG_UNUSED_0x021", 2)
        );
        // The list the engine reads: the ones on arriving first, then a line for each tile. No mark: every time.
        let list = "\t.align 2\ngForgeSolasNumero::\n\t.2byte 1, 3\ngForgeSolas::\n\
\tmap MAP_TOWN\n\t.2byte FLAG_UNUSED_0x021\n\t.2byte 0, 0\n\t.4byte ForgeSola_Town_llegada\n\
\tmap MAP_TOWN\n\t.2byte FLAG_UNUSED_0x020\n\t.2byte 5, 7\n\t.4byte ForgeSola_Town_paso\n\
\tmap MAP_TOWN\n\t.2byte FLAG_UNUSED_0x020\n\t.2byte 6, 7\n\t.4byte ForgeSola_Town_paso\n\
\tmap MAP_TOWN\n\t.2byte 0\n\t.2byte 1, 2\n\t.4byte ForgeSola_Town_siempre\n\n";
        assert!(g.script.contains(list), "{}", g.script);
        // Each line is what Forge's own code of the engine reads: 12 bytes, in this order.
        let read = crate::hooks::tests::scenes_code();
        assert!(read.contains("struct ForgeSola\n{\n    u8 grupo;\n    u8 numero;\n    u16 marca;\n    s16 x;\n    s16 y;\n    const u8 *guion;\n};"));
        assert!(read
            .contains(&format!("extern const u16 {AUTOS_COUNT}[2];\nextern const struct ForgeSola {AUTOS_TABLE}[];")));

        // With people only, there is no list and the engine is asked nothing.
        let (g, _) = generated(&guided(serde_json::json!({ "kind": "say", "texts": ["ab"] })));
        assert!(g.asks == Asks::default() && !g.script.contains("gForgeSolas"), "{}", g.script);
    }

    #[test]
    fn the_player_says_who_they_are_in_a_scene() {
        let hero = |name: bool| {
            serde_json::json!([{ "id": "quien", "when": { "kind": "arrive" }, "does": {
                "kind": "hero", "before": ["ab"], "ask": "ab ba", "boy": "ab", "girl": "ba", "name": name, "after": ["ba {JUGADOR}"]
            } }])
        };
        let (g, _) = with_flags(&alone(hero(true)), 1);
        assert_eq!(g.issues, vec![]);
        assert_eq!(g.asks, Asks { autos: true, hero: true, ..Default::default() });
        // The question stays on screen with its two answers; the name is written on the game's own screen, which
        // opens and closes in black.
        assert!(g.script.contains("\tsetflag FLAG_UNUSED_0x020\n\tmsgbox ForgeSola_Town_quien_T1, MSGBOX_DEFAULT\n\tmessage ForgeSola_Town_quien_T2\n\twaitmessage\n\tdynmultichoice 0, 0, TRUE, 6, 0, DYN_MULTICHOICE_CB_NONE, ForgeSola_Town_quien_T3, ForgeSola_Town_quien_T4\n\tcallnative ForgeElegirAspecto\n\tclosemessage\n\tfadescreen FADE_TO_BLACK\n\tcallnative ForgePonerNombre\n\twaitstate\n\tmsgbox ForgeSola_Town_quien_T5, MSGBOX_DEFAULT\n\tclosemessage\n\treleaseall\n\tend\n"), "{}", g.script);
        assert!(g.script.contains(".string \"ba {PLAYER}$\""));
        // Both orders are in Forge's own code of the engine, under those names.
        let read = crate::hooks::tests::scenes_code();
        for native in [LOOK_NATIVE, NAME_NATIVE] {
            assert!(read.contains(&format!("\nvoid {native}(struct ScriptContext *ctx)\n{{")), "{native}");
        }
        // Without the name, the scene goes on from the answer.
        let (g, _) = with_flags(&alone(hero(false)), 1);
        assert!(
            g.script.contains("\tcallnative ForgeElegirAspecto\n\tmsgbox ForgeSola_Town_quien_T5, MSGBOX_DEFAULT\n"),
            "{}",
            g.script
        );
        assert!(!g.script.contains("ForgePonerNombre"));

        // The same two things as blocks, in the scene of somebody the player talks to.
        let mut person = guided(serde_json::json!({ "kind": "say", "texts": ["ab"] }));
        let ana = &mut person.get_mut("Town").unwrap().npcs[0];
        ana.does = None;
        ana.scene = vec![Step::ChooseLook { text: "ab".into(), boy: "ab".into(), girl: "ba".into() }, Step::NameHero];
        let (g, _) = generated(&person);
        assert_eq!((g.issues, g.asks), (vec![], Asks { hero: true, ..Default::default() }));
        assert!(g.script.contains("\tcallnative ForgeElegirAspecto\n\tclosemessage\n\tfadescreen FADE_TO_BLACK\n\tcallnative ForgePonerNombre\n\twaitstate\n\trelease\n\tend\n"), "{}", g.script);
    }

    #[test]
    fn a_scene_plays_a_movie() {
        let scene = |movie: &str| {
            let blocks = serde_json::json!([{ "type": "say", "text": "ab" }, { "type": "movie", "movie": movie }, { "type": "say", "text": "ba" }]);
            with_flags(&alone(serde_json::json!([{ "id": "fin", "when": { "kind": "arrive" }, "scene": blocks }])), 1).0
        };
        let g = scene("final");
        assert_eq!(g.issues, vec![]);
        // The words before it are put away, it opens in black, and the scene goes on when it is over.
        assert!(g.script.contains("_T1, MSGBOX_DEFAULT\n\tclosemessage\n\tfadescreen FADE_TO_BLACK\n\tcallnative ForgePelicula_final\n\twaitstate\n\tmsgbox "), "{}", g.script);
        assert_eq!(g.movies, BTreeSet::from(["final".to_string()]));
        // The engine is asked nothing else for it, and a scene without any asks for none.
        assert_eq!(g.asks, Asks { autos: true, ..Default::default() });
        assert!(with_flags(&guided(serde_json::json!({ "kind": "say", "texts": ["ab"] })), 1).0.movies.is_empty());

        // The game has it whoever plays it: somebody, or something that is looked at.
        let plays: Vec<Step> =
            serde_json::from_value(serde_json::json!([{ "type": "movie", "movie": "final" }])).unwrap();
        let mut person = guided(serde_json::json!({ "kind": "say", "texts": ["ab"] }));
        let ana = &mut person.get_mut("Town").unwrap().npcs[0];
        (ana.does, ana.scene) = (None, plays);
        let mut thing = alone(serde_json::json!([]));
        thing.get_mut("Town").unwrap().things = serde_json::from_value(serde_json::json!([
            { "id": "lampara", "name": "Lámpara", "x": 1, "y": 1, "scene": [{ "type": "movie", "movie": "final" }] }
        ]))
        .unwrap();
        for all in [person, thing] {
            let g = with_flags(&all, 1).0;
            assert_eq!((g.issues, g.movies), (vec![], BTreeSet::from(["final".to_string()])));
        }

        // One that is not there (none chosen, or taken away since), and the opening, which is not for a scene.
        for (movie, detail) in [("", ""), ("otra", "otra"), ("intro", "intro")] {
            let g = scene(movie);
            let found: Vec<_> =
                g.issues.iter().map(|i| (i.code, &i.step.as_deref().unwrap()[..], &i.detail[..], i.stops)).collect();
            assert_eq!(found, [("movie_unknown", "2", detail, true)]);
            assert!(g.movies.is_empty() && !g.script.contains("ForgePelicula"), "{}", g.script);
        }
    }

    #[test]
    fn problems_of_the_scenes_that_start_by_themselves_say_which_one() {
        let tell = serde_json::json!({ "kind": "tell", "texts": ["ab"] });
        let found = |autos: serde_json::Value, flags: usize| -> Vec<(&'static str, Option<String>, String)> {
            let issues = with_flags(&alone(autos), flags).0.issues;
            assert!(issues.iter().all(|i| i.npc.is_none() && i.map == "Town"));
            issues.into_iter().map(|i| (i.code, i.auto, i.detail)).collect()
        };
        let of = |id: &str| Some(id.to_string());
        // Nowhere to start, a tile off the map, and a tile another scene already starts on.
        assert_eq!(
            found(
                serde_json::json!([
                    { "id": "nada", "when": on(&[]), "does": tell },
                    { "id": "fuera", "when": on(&[(20, 3), (3, -1)]), "does": tell },
                    { "id": "una", "when": on(&[(4, 4)]), "does": tell },
                    { "id": "otra", "when": on(&[(4, 4), (4, 5)]), "does": tell },
                    { "id": "el_cruce", "name": "El cruce", "when": on(&[(9, 9)]), "does": tell },
                    { "id": "tercera", "when": on(&[(9, 9)]), "does": tell },
                ]),
                6
            ),
            [
                ("auto_no_tiles", of("nada"), String::new()),
                ("auto_outside", of("fuera"), "20,3".to_string()),
                ("auto_outside", of("fuera"), "3,-1".to_string()),
                ("auto_same_tile", of("otra"), "una".to_string()),
                // The other one is called what its author calls it.
                ("auto_same_tile", of("tercera"), "El cruce".to_string()),
            ]
        );
        // Two with one name, a name the game cannot use, and a scene with nothing in it.
        assert_eq!(
            found(
                serde_json::json!([
                    { "id": "una", "when": on(&[(1, 1)]), "does": tell },
                    { "id": "una", "when": { "kind": "arrive" }, "does": tell },
                    { "id": "Mal Puesta", "when": on(&[(2, 2)]), "does": tell },
                    { "id": "vacia", "when": on(&[(3, 3)]) },
                ]),
                4
            ),
            [
                ("auto_duplicate", of("una"), "una".to_string()),
                ("auto_bad_id", of("Mal Puesta"), "Mal Puesta".to_string()),
                ("scene_empty", of("vacia"), String::new()),
            ]
        );
        // Nobody is being spoken to; texts are checked like a person's; a mark is needed and there is none left.
        let steps = serde_json::json!([
            { "id": "sola", "when": on(&[(1, 1)]), "once": false, "scene": [{ "type": "emote", "who": "self", "emote": "heart" }] },
            { "id": "quien", "when": on(&[(2, 2)]), "once": false, "does": { "kind": "hero", "ask": " ", "boy": "ab", "girl": "zz" } },
            { "id": "dicho", "when": on(&[(3, 3)]), "once": false, "does": { "kind": "tell", "texts": [] } },
            { "id": "llegada", "when": { "kind": "arrive" }, "does": tell },
        ]);
        let issues = with_flags(&alone(steps), 0).0.issues;
        assert_eq!(
            issues.iter().map(|i| (i.code, i.auto.as_deref(), i.step.as_deref())).collect::<Vec<_>>(),
            [
                ("auto_no_self", Some("sola"), Some("1")),
                ("text_empty", Some("quien"), Some("ask")),
                ("text_bad_char", Some("quien"), Some("ask")),
                ("text_empty", Some("dicho"), Some("texts")),
                ("flags_full", Some("llegada"), None),
            ]
        );
        // More tiles than one scene can have.
        let many: Vec<(i64, i64)> = (0..MAX_TILES as i64 + 1).map(|n| (n % 20, n / 20)).collect();
        assert_eq!(
            found(serde_json::json!([{ "id": "campo", "when": on(&many), "once": false, "does": tell }]), 0),
            [("auto_tiles_many", of("campo"), format!("{}/{MAX_TILES}", MAX_TILES + 1))]
        );
    }

    #[test]
    fn a_file_without_scenes_of_that_kind_stays_as_it_was() {
        let old = r#"{"format":1,"npcs":[{"id":"ana","sprite":"OBJ_EVENT_GFX_BOY_1","x":3,"y":4,"scene":[]}]}"#;
        let scenes: MapScenes = serde_json::from_str(old).unwrap();
        assert!(scenes.autos.is_empty());
        assert!(!serde_json::to_string(&scenes).unwrap().contains("autos"));
        // What the wizard writes comes back the same.
        let text = r#"{"format":1,"npcs":[],"autos":[{"id":"quien","name":"¿Quién eres?","when":{"kind":"tiles","tiles":[{"x":1,"y":2}]},"once":false,"does":{"kind":"hero","before":[],"ask":"ab","boy":"ab","girl":"ba","name":true,"after":[]},"scene":[]},{"id":"paso","when":{"kind":"arrive"},"once":true,"scene":[{"type":"choose_look","text":"ab","boy":"ab","girl":"ba"},{"type":"name_hero"}]}]}"#;
        let scenes: MapScenes = serde_json::from_str(text).unwrap();
        assert_eq!(serde_json::to_string(&scenes).unwrap(), text);
        assert_eq!(scenes.autos[0].when, Trigger::Tiles { tiles: vec![Tile { x: 1, y: 2 }] });
    }

    #[test]
    fn reports_problems() {
        let (f, d) = (font(), data());
        let pool = Pool { flags: vec![], vars: vec![], hidden: vec![] };
        let maps = HashMap::from([("Town".to_string(), ("MAP_TOWN".to_string(), 20, 20))]);
        let kit = kit();
        let cx = Context {
            font: &f,
            data: &d,
            pool: &pool,
            maps: &maps,
            kit: &kit,
            past: &BTreeSet::new(),
            own: &HashSet::new(),
            movies: &BTreeSet::new(),
        };
        let mut s = sample();
        s.npcs[0].x = 40;
        s.npcs[0].scene.push(Step::Say { speaker: None, text: "zz".into() });
        s.npcs[0].scene.push(Step::GiveItem { item: "ITEM_NOPE".into(), amount: 1 });
        let all = BTreeMap::from([("Town".to_string(), s)]);
        let g = generate(&cx, &all, &mut Names::default(), &HashMap::new());
        let codes: Vec<&str> = g.issues.iter().map(|i| i.code).collect();
        assert!(codes.contains(&"npc_outside"));
        assert!(codes.contains(&"text_bad_char"));
        assert!(codes.contains(&"item_unknown"));
        assert!(codes.contains(&"flags_full"));
        let bad = g.issues.iter().find(|i| i.code == "item_unknown").unwrap();
        assert_eq!(bad.step.as_deref(), Some("7"));
    }

    #[test]
    fn a_step_that_leaves_the_player_on_a_wall_is_told_and_does_not_stop_the_game() {
        let (f, d) = (font(), data());
        let pool =
            Pool { flags: vec!["FLAG_UNUSED_0x020".into(), "FLAG_UNUSED_0x021".into()], vars: vec![], hidden: vec![] };
        let maps = HashMap::from([("Town".to_string(), ("MAP_TOWN".to_string(), 3, 2))]);
        let kit = kit();
        let cx = Context {
            font: &f,
            data: &d,
            pool: &pool,
            maps: &maps,
            kit: &kit,
            past: &BTreeSet::new(),
            own: &HashSet::new(),
            movies: &BTreeSet::new(),
        };
        let to = |x, y| Step::Warp { map: "Town".into(), x, y, transition: Transition::Normal };
        // a wall, the ground, a door in the wall, no tile chosen yet, and a tile that is not on the map
        let scene: Vec<Step> = [(0, 0), (1, 0), (2, 1), NO_TILE, (3, 0)].map(|(x, y)| to(x, y)).into();
        let mut s = sample();
        (s.npcs[0].x, s.npcs[0].y, s.npcs[0].scene) = (1, 1, scene);
        let g = generate(&cx, &BTreeMap::from([("Town".to_string(), s)]), &mut Names::default(), &HashMap::new());
        let told = |i: &Issue| (i.code, i.step.clone().unwrap(), i.detail.clone(), i.stops);
        let of = |code, step: &str, detail: &str, stops| (code, step.to_string(), detail.to_string(), stops);
        assert_eq!(
            g.issues.iter().map(told).collect::<Vec<_>>(),
            [of("warp_no_tile", "4", "", true), of("warp_outside", "5", "3,0", true)]
        );

        let dir = std::env::temp_dir().join(format!("forge_walls_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let w = |rel: &str, bytes: &[u8]| {
            let p = dir.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, bytes).unwrap();
        };
        w("data/maps/Town/map.json", br#"{"layout": "LAYOUT_TOWN", "warp_events": [{"x": 2, "y": 1}]}"#);
        w(
            "data/layouts/layouts.json",
            br#"{"layouts": [{"id": "LAYOUT_TOWN", "width": 3, "height": 2, "blockdata_filepath": "town.bin"}]}"#,
        );
        let blocks = [0x0401u16, 0x3001, 0x3001, 0x3001, 0x3001, 0x0401];
        w("town.bin", &blocks.iter().flat_map(|b| b.to_le_bytes()).collect::<Vec<_>>());
        let walls = on_walls(&Host::Native, &dir.to_string_lossy(), g.landings);
        assert_eq!(walls.iter().map(told).collect::<Vec<_>>(), [of("warp_blocked", "1", "0,0", false)]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
