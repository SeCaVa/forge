//! What the things of the world are called: the Pokémon, their balls, the ones who train them, the region, and the
//! name of the game that is inside its file.
//!
//! The engine has these words in some six hundred and fifty files. None of them is touched: they change in the one
//! place where every text goes through on its way into the game, the engine's own tool for that (`tools/preproc`). It
//! reads `forge/palabras.txt`, a list made here of every way the engine says each thing ([`list`]); what the tool does
//! with it is in `words/palabras.cpp`, and the same is done here to show it before ([`text`]). Without words of the
//! person's there is no list and the tool is the engine's.
//!
//! What the engine does not say but has drawn, like the names over its screens, is drawn again with them ([`signs`]).

mod list;
mod signs;
mod text;

use crate::error::{ForgeError, Result};
use crate::fsx as fs;
use crate::host::Host;
use crate::kept::Files;
use crate::project::{Base, Game, Project};
use crate::scene::{Font, LINE_WIDTH};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use text::{Entry, Table};

pub use signs::Shown;

pub const FORMAT: u32 = 1;
pub const FILE: &str = "forge/palabras.json";
/// What the engine's tool reads.
pub const LIST: &str = "forge/palabras.txt";
/// The list the game was last made with. It goes with the pieces of the game: without them there is none.
const MADE: &str = "build/forge_palabras.txt";
/// The name the game was last made with.
const NAMED: &str = "build/forge_titulo.txt";
/// Where the engine's tool reads the files it is given.
const TOOL: &str = "tools/preproc/io.cpp";
const CODE: &str = include_str!("words/palabras.cpp");
const START: &str = "// SeCaVa Forge >>> Las palabras del mundo. No lo edites a mano: Forge lo rehace cada vez.";
const MAKEFILE: &str = "Makefile";
const TITLE_MARK: &str = "# SeCaVa Forge >>> El nombre del juego. Antes: ";

/// Letters a word can have. The longest one of the engine has fourteen.
pub const MOST: usize = 20;
/// Letters of the name inside the file of the game.
pub const TITLE: usize = 12;
/// How many words more the person can change by hand.
const OTHERS: usize = 60;
/// Letters that fit in the names the engine keeps in a box of a fixed size.
const CLASS_NAME: usize = 12;
/// Where there is a name (`*.h`: in all the files of the folder), what is wrong if it does not fit, how many letters
/// do, and what is said before it. With one more letter in most of them, the game is not made; with one more in the
/// others, it writes over what is next to them. The person's own are here too, in the files that Forge writes.
const BOXES: [(&str, &str, usize, &str); 38] = [
    ("src/data/items.h", "item", 19, ".name = "),
    ("src/data/items.h", "item", 21, ".pluralName = "),
    ("src/data/forge_items_info.h", "item", 19, ".name = "),
    ("src/data/forge_items_info.h", "item", 21, ".pluralName = "),
    ("src/data/decoration/header.h", "decoration", 15, ".name = "),
    ("src/data/pokemon/species_info/*.h", "species", 12, ".speciesName = "),
    ("src/data/pokemon/forge_species_info.h", "species", 12, ".speciesName = "),
    // What the Pokédex says of a kind of Pokémon, that in English is «Ball» for one of them.
    ("src/data/pokemon/species_info/*.h", "category", 12, ".categoryName = "),
    ("src/data/pokemon/species_info.h", "category", 12, ".categoryName = "),
    ("src/data/pokemon/forge_species_info.h", "category", 12, ".categoryName = "),
    ("src/data/types_info.h", "type", 8, ".name = "),
    ("src/data/types_info.h", "type", 16, ".generic = "),
    ("src/data/abilities.h", "ability", 16, ".name = "),
    ("src/berry.c", "berry", 6, ".name = "),
    ("src/data/battle_environment.h", "place", 25, ".name = "),
    ("src/data/region_map/region_map_sections.json", "place", 19, "\"name\": "),
    ("src/data/trainers.party", "person", 10, IN_PARTY),
    ("src/data/trainers_frlg.party", "person", 10, IN_PARTY),
    ("src/data/battle_partners.party", "person", 10, IN_PARTY),
    ("src/data/debug_trainers.party", "person", 10, IN_PARTY),
    ("src/data/battle_frontier/trainer_hill.h", "person", 10, ".name = "),
    ("src/data/battle_frontier/trainer_hill.h", "species", 10, ".nickname = "),
    ("src/data/battle_frontier/apprentice.h", "person", 7, SEVERAL),
    ("src/data/battle_frontier/battle_frontier_trainers.h", "person", 7, ".trainerName = "),
    ("src/data/battle_frontier/battle_tent.h", "person", 7, ".trainerName = "),
    ("src/data/contest_opponents.h", "person", 7, ".trainerName = "),
    ("src/data/contest_opponents.h", "species", 12, ".nickname = "),
    ("src/data/contest_opponents.h", "species", 10, ".monName = "),
    ("src/data/trade.h", "person", 10, ".otName = "),
    ("src/data/trade.h", "species", 12, ".nickname = "),
    ("src/trainer_tower_sets.c", "person", 10, ".name = "),
    ("src/trainer_tower_sets.c", "species", 10, ".nickname = "),
    ("src/strings.c", "alone", 12, "const u8 gText_Pokemon["),
    ("src/strings.c", "alone", 12, "const u8 gText_EggNickname["),
    ("src/battle_controller_player.c", "alone", 6, "u8 cat_desc["),
    ("src/battle_controller_player.c", "alone", 6, "u8 pwr_desc["),
    ("src/battle_controller_player.c", "alone", 6, "u8 acc_desc["),
    ("src/field_weather.c", "alone", 23, "[WEATHER_"),
];
/// What goes before the name of a trainer in the files of their teams, that say it without quotes.
const IN_PARTY: &str = "Name: ";
/// What goes before the names of somebody who has one in each language, all in the same line.
const SEVERAL: &str = ".name = {";
/// Where the kinds of trainers are.
const CLASSES: &str = "src/battle_main.c";
/// Bytes the game has for what somebody says, with some room for what it puts in it while playing.
pub(crate) const MESSAGE: usize = 980;
/// A list made by another version of this is made again.
const LIST_VERSION: u32 = 6;
/// Points of a line in the box where people speak. The engine's own lines go up to here.
const BOX: u32 = 216;
/// Texts of each kind that are shown.
const SHOWN: usize = 12;

// ---------------------------------------------------------------- model

/// Something the engine has a word for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Pokemon,
    Ball,
    Pokedex,
    Trainer,
    Center,
    Mart,
    Gym,
    League,
    Pc,
    Pokenav,
    Pokeblock,
    Bag,
    Region,
}

pub const KINDS: [Kind; 13] = [
    Kind::Pokemon,
    Kind::Ball,
    Kind::Pokedex,
    Kind::Trainer,
    Kind::Center,
    Kind::Mart,
    Kind::Gym,
    Kind::League,
    Kind::Pc,
    Kind::Pokenav,
    Kind::Pokeblock,
    Kind::Bag,
    Kind::Region,
];

/// What the person calls it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Word {
    pub one: String,
    /// Several of them. Without it, as the language makes it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub many: Option<String>,
    /// It is said of «ella»: «la posada». Without it, going by how the word ends.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feminine: Option<bool>,
    /// A woman, and several. Only of whoever trains Pokémon.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub her: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hers: Option<String>,
    /// It goes with its article: «en el Valle». Only of the region.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub article: bool,
}

/// Any other word of the engine, letter by letter.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Swap {
    pub from: String,
    pub to: String,
}

/// The person's choices. What is not here is called as in the original game.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Words {
    #[serde(default)]
    pub format: u32,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub words: BTreeMap<Kind, Word>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub others: Vec<Swap>,
    /// The name that is inside the file of the game: what the menus of the consoles and of some emulators show.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
}

/// One of the things that can be called something else.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Known {
    pub kind: Kind,
    /// How the engine calls it.
    pub name: &'static str,
    pub feminine: bool,
    /// Letters it has: a longer one may not fit where this one does.
    pub letters: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct View {
    pub words: Words,
    pub known: Vec<Known>,
    /// Articles and plurals are the ones of the Spanish translation.
    pub spanish: bool,
    /// The name the game came with inside its file.
    pub title: String,
    /// Letters there can be.
    pub most: usize,
    pub most_title: usize,
    /// This engine has where to change them.
    pub available: bool,
}

/// Something that stops the words from being kept.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Issue {
    /// Which word it is of. `None`: the ones written by hand, or the name of the game.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<Kind>,
    /// A key under `mundo.words.issue.*`.
    pub code: &'static str,
    pub detail: String,
}

/// A text of the engine, before and after.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Sample {
    pub before: String,
    pub after: String,
}

/// How the game reads with some words.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Look {
    pub issues: Vec<Issue>,
    /// What people say, to see how it sounds.
    pub samples: Vec<Sample>,
    /// Texts that change.
    pub changed: usize,
    /// Speeches whose lines no longer fitted, and are cut in other places now.
    pub wrapped: usize,
    /// Texts of the menus and the battles that are longer than they were: how many, and the ones that grow the most.
    pub longer: usize,
    pub longest: Vec<Sample>,
    /// Kinds of trainers whose name did not fit with the new words, and how they are called instead.
    pub shortened: Vec<Sample>,
    /// What the engine has drawn with these words.
    pub signs: Vec<Shown>,
}

impl Look {
    /// Nothing is kept, and no game is made, with something wrong.
    fn right(&self) -> Result<()> {
        let Some(issue) = self.issues.first() else { return Ok(()) };
        let code = match issue.code {
            "title" => "words_title",
            "empty" | "letter" | "long" | "many" => "words_bad",
            "speech" => "words_message",
            // It does not fit in one of the names of the game.
            _ => "words_boxed",
        };
        Err(ForgeError::new(code, issue.detail.clone()))
    }
}

impl Words {
    fn nothing(&self) -> bool {
        self.words.is_empty() && self.others.is_empty() && self.title.is_none()
    }

    /// As it is kept: without spaces around, and without what says nothing.
    fn tidy(mut self) -> Words {
        let clean = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
        let given = |s: Option<String>| s.map(|s| clean(&s)).filter(|s| !s.is_empty());
        for w in self.words.values_mut() {
            w.one = clean(&w.one);
            w.many = given(w.many.take());
            w.her = given(w.her.take());
            w.hers = given(w.hers.take());
        }
        self.words.retain(|_, w| *w != Word::default());
        for swap in &mut self.others {
            (swap.from, swap.to) = (clean(&swap.from), clean(&swap.to));
        }
        self.others.retain(|s| !s.from.is_empty() || !s.to.is_empty());
        self.title = given(self.title.take());
        self.format = FORMAT;
        self
    }

    /// What is wrong with them, on their own.
    fn wrong(&self, font: &Font, base: Base) -> Vec<Issue> {
        let mut out = Vec::new();
        let mut look = |kind: Option<Kind>, s: &str| {
            let mut say = |code, detail: String| out.push(Issue { kind, code, detail });
            if s.is_empty() {
                say("empty", String::new());
            } else if let Some(c) = s.chars().find(|c| "{}\\\"~$\t\n".contains(*c)) {
                say("letter", c.to_string());
            } else if let Some(c) = font.unsupported(s) {
                say("letter", c.to_string());
            } else if let Some(c) = font.unsupported(&s.to_uppercase()) {
                say("letter", c.to_string());
            } else if s.chars().count() > MOST {
                say("long", format!("{s} ({}/{MOST})", s.chars().count()));
            }
        };
        for (kind, w) in &self.words {
            let said = [Some(&w.one), w.many.as_ref(), w.her.as_ref(), w.hers.as_ref()];
            said.into_iter().flatten().for_each(|s| look(Some(*kind), s));
            if w.many.is_none() && w.one.chars().count() <= MOST {
                look(Some(*kind), &list::plural(&w.one, base));
            }
        }
        for swap in &self.others {
            look(None, &swap.to);
            look(None, &swap.from);
        }
        if self.others.len() > OTHERS {
            out.push(Issue { kind: None, code: "many", detail: format!("{}/{OTHERS}", self.others.len()) });
        }
        if let Some(title) = &self.title {
            if title.len() > TITLE || !title.chars().all(|c| c == ' ' || c.is_ascii_uppercase() || c.is_ascii_digit()) {
                out.push(Issue { kind: None, code: "title", detail: format!("{title} ({TITLE})") });
            }
        }
        out.sort_by(|a, b| (a.kind, a.code, &a.detail).cmp(&(b.kind, b.code, &b.detail)));
        out.dedup();
        out
    }
}

// ---------------------------------------------------------------- the texts of the engine

/// The files where people speak, and the ones of the menus and the battles.
fn spoken(f: &Files) -> Result<Vec<String>> {
    let within = |dir: &str| -> Vec<String> { fs::names(f.path(dir)).unwrap_or_default() };
    let mut out: Vec<String> = vec!["data/event_scripts.s".into()];
    for dir in ["data/text", "data/scripts"] {
        out.extend(within(dir).into_iter().filter(|n| n.ends_with(".inc")).map(|n| format!("{dir}/{n}")));
    }
    let groups: serde_json::Value = serde_json::from_slice(&f.bytes("data/maps/map_groups.json")?)?;
    out.extend(crate::map::in_order(&groups).iter().map(|(_, map)| format!("data/maps/{map}/scripts.inc")));
    Ok(out)
}
const WRITTEN: [&str; 4] = ["src/strings.c", "src/battle_message.c", "src/data/script_menu.h", "src/data/party_menu.h"];

/// Every text there is between quotes in a file, whole: what goes on in another line of it is the same text.
fn texts(source: &str, script: bool) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut open = false;
    for line in source.lines() {
        let line = line.trim();
        let said = if script { line.strip_prefix(".string").map(str::trim_start) } else { Some(line) };
        let quoted = said.and_then(|l| Some((l.find('"')?, l.rfind('"')?, l))).filter(|(a, b, _)| a < b);
        let Some((first, last, line)) = quoted.filter(|_| !line.starts_with('#')) else {
            open = false;
            continue;
        };
        let text = &line[first + 1..last];
        if open && (script || first == 0) {
            out.last_mut().expect("open").push_str(text);
        } else {
            out.push(text.to_string());
        }
        open = if script { !text.ends_with('$') } else { line[last + 1..].is_empty() };
    }
    out
}

/// How many points a line takes. What stands for a name takes what a name does.
fn width(font: &Font, line: &str) -> u32 {
    let (mut sum, mut rest) = (0, line);
    while let Some(at) = rest.find('{') {
        let end = rest[at..].find('}').map_or(rest.len(), |n| at + n + 1);
        sum += font.measure(&rest[..at]);
        sum += match &rest[at..end] {
            "{PLAYER}" | "{RIVAL}" => 42,
            "{POKEBLOCK}" => 40,
            "{PKMN}" => 16,
            s if s.starts_with("{STR_VAR") => 42,
            _ => 0,
        };
        rest = &rest[end..];
    }
    sum + font.measure(rest)
}

fn lines(s: &str) -> Vec<&str> {
    s.split("\\n").flat_map(|s| s.split("\\l")).collect()
}

/// The words of a line, with what is between braces whole: `{PAUSE 96}` has a space inside.
fn apart(s: &str) -> Vec<&str> {
    let mut inside = false;
    s.split(|c| {
        inside = c == '{' || (inside && c != '}');
        c == ' ' && !inside
    })
    .collect()
}

/// The game puts what is said together in a place with a size: past it, it would write over something else. What says
/// that a text does not fit there with the new words, if it did without them.
pub(crate) fn overflows(text: &str, new: &str) -> Option<String> {
    let [before, bytes] = [text, new].map(|s| crate::base::bytes(s.trim_end_matches('$')));
    (bytes > MESSAGE.max(before)).then(|| {
        let begins: String = shown(text).chars().take(60).collect();
        format!("«{begins}…» ({bytes}/{MESSAGE})")
    })
}

/// If one of the boxes of a speech no longer fits with the new words, the entry of the list that says it whole, cut in
/// other places.
fn wrapped(font: &Font, table: &Table, page: &str) -> Option<Entry> {
    let new = table.say(page);
    let widest = |s: &str| lines(s).iter().map(|l| width(font, l.trim_end_matches('$'))).max().unwrap_or(0);
    let now = widest(&new);
    if new == page || now <= BOX || now <= widest(page) {
        return None;
    }
    let from = page.trim_end_matches('$').replace("\\n", " ").replace("\\l", " ");
    // Something in columns, or that begins or ends in the middle of nothing, is left as it is.
    if apart(&from).iter().any(|w| w.is_empty()) || from.contains("CLEAR") || from.contains('\t') {
        return None;
    }
    let words = new.trim_end_matches('$').replace("\\n", " ").replace("\\l", " ");
    let mut out: Vec<String> = Vec::new();
    for word in apart(&words) {
        match out.last_mut() {
            Some(line) if width(font, &format!("{line} {word}")) <= LINE_WIDTH => {
                line.push(' ');
                line.push_str(word);
            }
            _ => out.push(word.to_string()),
        }
    }
    let mut to = String::new();
    for (n, line) in out.iter().enumerate() {
        to.push_str(["", "\\n", "\\l"][n.min(2)]);
        to.push_str(line);
    }
    (out.len() > 1).then(|| Entry::new(from, to))
}

/// The text of the first quotes there are, whatever is said of it after them.
fn quoted(line: &str) -> Option<&str> {
    let (_, text) = line.split_once('"')?;
    text.find("\")").or(text.rfind('"')).map(|end| &text[..end])
}

/// The name of a line that has `before` at its beginning, or after which one it is of: `[ABILITY_STENCH].name = `.
fn name_in<'a>(line: &'a str, before: &str) -> Option<&'a str> {
    let (of, name) = line.trim().split_once(before)?;
    match of.is_empty() || of.ends_with(']') {
        true if before == IN_PARTY => Some(name),
        true => quoted(name),
        false => None,
    }
}

/// Every name of a line: there are several in the ones that say it in each language.
fn names_in<'a>(line: &'a str, before: &str) -> Vec<&'a str> {
    match line.trim().strip_prefix(before).filter(|_| before == SEVERAL) {
        Some(all) => all.split("_(").filter_map(quoted).collect(),
        None => name_in(line, before).into_iter().collect(),
    }
}

/// Letters of a name in the game, that has one for each half of «PKMN».
fn letters(name: &str) -> usize {
    name.replace("{PKMN}", "PM").chars().count()
}

/// The names of a file of the engine that change with the new words and have more letters than they can.
fn too_long(f: &Files, table: &Table, rel: &str, before: &str, most: usize) -> Result<Vec<(String, String)>> {
    let Some(source) = f.maybe(rel)?.and_then(|b| String::from_utf8(b).ok()) else { return Ok(Vec::new()) };
    let old: BTreeSet<&str> = source.lines().flat_map(|l| names_in(l, before)).collect();
    let both = old.into_iter().map(|old| (old.to_string(), table.say(old)));
    Ok(both.filter(|(old, new)| old != new && letters(new) > most).collect())
}

/// [`BOXES`], with each file of the folders. The trainers of the other game are not in this one: whatever they are
/// called there, they fit.
fn boxes(f: &Files, game: Game) -> Vec<(String, &'static str, usize, &'static str)> {
    let other = crate::trainers::party_file(if game == Game::Emerald { Game::Firered } else { Game::Emerald });
    let files = |rel: &str| match rel.strip_suffix("*.h") {
        Some(dir) => {
            let names = fs::names(f.path(dir)).unwrap_or_default().into_iter();
            names.filter(|name| name.ends_with(".h")).map(|name| format!("{dir}{name}")).collect()
        }
        None => vec![rel.to_string()],
    };
    let each = |(rel, code, most, before)| files(rel).into_iter().map(move |rel| (rel, code, most, before));
    BOXES.into_iter().filter(|b| b.0 != other).flat_map(each).collect()
}

fn boxed(f: &Files, table: &Table, boxes: &[(String, &'static str, usize, &'static str)]) -> Result<Vec<Issue>> {
    let mut out = Vec::new();
    for (rel, code, most, before) in boxes {
        for (old, new) in too_long(f, table, rel, before, *most)? {
            let issue = Issue { kind: None, code, detail: format!("{old} → {new} ({}/{most})", letters(&new)) };
            // The shapes of a Pokémon are all called the same.
            if !out.contains(&issue) {
                out.push(issue);
            }
        }
    }
    Ok(out)
}

/// The kinds of trainers whose name does not fit any more, with one that does: «{PKMN} BREEDER» is the breeder.
fn classes(f: &Files, table: &Table) -> Result<Vec<Entry>> {
    let long = too_long(f, table, CLASSES, "[TRAINER_CLASS_", CLASS_NAME)?;
    let fits = |s: &str| s.chars().count() <= CLASS_NAME;
    let shorter = |from: String, new: String| {
        let mut to = new.as_str();
        while let Some((_, rest)) = to.split_once(' ').filter(|_| !fits(to)) {
            to = rest;
        }
        {
            let short = list::short(to, CLASS_NAME);
            Entry::new(from, short)
        }
    };
    Ok(long.into_iter().map(|(from, new)| shorter(from, new)).collect())
}

/// Makes room in the list for the names that go in a box: the kinds of trainers that do not fit are called something
/// shorter, and of the rest it is told which ones do not.
fn fit(f: &Files, game: Game, entries: &mut Vec<Entry>, look: &mut Look) -> Result<()> {
    let boxes = boxes(f, game);
    let _kept = fs::warm(f.host, f.root, &boxes.iter().map(|b| b.0.as_str()).chain([CLASSES]).collect::<Vec<_>>());
    for short in classes(f, &Table::new(entries))? {
        // The list is one for all the texts: if the kind is called just like one of the words, making it shorter there
        // would make it so for everybody who says it.
        if let Some(whole) =
            entries.iter().find(|e| e.around().is_none() && e.from.trim_start_matches('~') == short.from)
        {
            let detail = format!("{} → {} ({}/{CLASS_NAME})", whole.from, whole.to, letters(&whole.to));
            look.issues.push(Issue { kind: None, code: "class", detail });
            continue;
        }
        look.shortened.push(Sample { before: shown(&short.from), after: shown(&short.to) });
        entries.push(short);
    }
    look.issues.extend(boxed(f, &Table::new(entries), &boxes)?);
    Ok(())
}

/// The longest ones first: the ones that count when several say the same. Of two that say it, the one that goes with what
/// is next to it.
fn sort(entries: &mut [Entry]) {
    let place = |e: &Entry| (e.with.needs == 0, e.with);
    entries.sort_by(|a, b| {
        let longest = b.from.chars().count().cmp(&a.from.chars().count());
        longest.then_with(|| a.from.cmp(&b.from)).then_with(|| place(a).cmp(&place(b)))
    });
}

/// The list the engine's tool reads, and how the game reads with it.
fn read(f: &Files, words: &Words, base: Base, game: Game) -> Result<(Vec<Entry>, Look)> {
    let mut look = Look { issues: words.wrong(&Font::load(f.host, f.root)?, base), ..Look::default() };
    let mut entries = list::entries(words, base, game);
    if !look.issues.is_empty() || entries.is_empty() {
        return Ok((Vec::new(), look));
    }
    let font = Font::load(f.host, f.root)?;
    let spoken = spoken(f)?;
    let speech = crate::newgame::speech_file(game);
    let rels: Vec<&str> = spoken.iter().map(String::as_str).chain(WRITTEN).collect();
    let _kept = fs::warm(f.host, f.root, &rels);
    fit(f, game, &mut entries, &mut look)?;
    let mut more: BTreeMap<String, String> = BTreeMap::new();
    let mut long: BTreeSet<String> = BTreeSet::new();
    {
        let table = Table::new(&entries);
        long.extend(typed(f, &font)?.iter().filter_map(|text| overflows(text, &table.say(text))));
        let mut kinds: BTreeSet<Kind> = words.words.keys().copied().collect();
        for rel in &spoken {
            let Some(source) = f.maybe(rel)?.and_then(|b| String::from_utf8(b).ok()) else { continue };
            for text in texts(&source, true) {
                let new = table.say(&text);
                if new == text {
                    continue;
                }
                look.changed += 1;
                // What the person has the professor say is measured above as it is typed, and here it is as it was the last
                // time the game was made.
                if *rel != speech {
                    long.extend(overflows(&text, &new));
                }
                for (old, new) in text.split("\\p").zip(new.split("\\p")).filter(|(a, b)| a != b) {
                    if let Some(entry) = wrapped(&font, &table, old) {
                        look.wrapped += 1;
                        more.insert(entry.from, entry.to);
                    }
                    // One of each word, short and without anything the game fills in.
                    let plain = !old.contains('{') && (20..90).contains(&old.len());
                    let of = kinds.iter().find(|k| {
                        plain && list::roots(**k, base, game).iter().any(|r| old.contains(r) && !new.contains(r))
                    });
                    if let Some(kind) = of.copied() {
                        kinds.remove(&kind);
                        look.samples.push(Sample { before: shown(old), after: shown(new) });
                    }
                }
            }
        }
        // What the person has made somebody say may go back to what it was: that has to fit too.
        for was in crate::base::before(f.host, f.root)? {
            let pages = texts(&was, true);
            let cut = pages.iter().flat_map(|t| t.split("\\p")).filter_map(|page| wrapped(&font, &table, page));
            more.extend(cut.map(|e| (e.from, e.to)));
        }
        let mut grown: Vec<(u32, Sample)> = Vec::new();
        for rel in WRITTEN {
            let Some(source) = f.maybe(rel)?.and_then(|b| String::from_utf8(b).ok()) else { continue };
            for text in texts(&source, false) {
                let new = table.say(&text);
                look.changed += (new != text) as usize;
                for (old, new) in lines(&text).into_iter().zip(lines(&new)) {
                    let by = width(&font, new).saturating_sub(width(&font, old));
                    if by > 0 {
                        grown.push((by, Sample { before: shown(old), after: shown(new) }));
                    }
                }
            }
        }
        look.longer = grown.len();
        grown.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.before.cmp(&b.1.before)));
        grown.dedup();
        look.longest = grown.into_iter().take(SHOWN).map(|(_, s)| s).collect();
    }
    look.issues.extend(long.into_iter().map(|detail| Issue { kind: None, code: "speech", detail }));
    let known: BTreeSet<String> = entries.iter().map(|e| e.from.clone()).collect();
    entries.extend(more.into_iter().filter(|(from, _)| !known.contains(from)).map(|(from, to)| Entry::new(from, to)));
    sort(&mut entries);
    Ok((entries, look))
}

/// A text of the engine as it is read, without its orders.
fn shown(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s.trim_end_matches('$');
    while let Some(at) = rest.find(['\\', '{']) {
        out.push_str(&rest[..at]);
        if rest[at..].starts_with('\\') {
            out.push(' ');
            rest = rest.get(at + 2..).unwrap_or_default();
        } else {
            let end = rest[at..].find('}').map_or(rest.len(), |n| at + n + 1);
            out.push_str(match &rest[at..end] {
                "{PKMN}" => "PKMN",
                "{POKEBLOCK}" => "Pokécubo",
                s if s.starts_with("{STR_VAR") || s == "{PLAYER}" || s == "{RIVAL}" => "…",
                _ => "",
            });
            rest = &rest[end..];
        }
    }
    (out + rest).split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The first line of the list: what it was made from.
fn head(words: &Words) -> Result<String> {
    let made = serde_json::to_string(&(LIST_VERSION, words))?;
    Ok(format!(
        "# Las palabras del mundo: la del juego, un tabulador y la tuya. SeCaVa Forge lo rehace al guardarlas. {made}"
    ))
}

fn listed(words: &Words, entries: &[Entry]) -> Result<String> {
    Ok(entries.iter().fold(head(words)? + "\n", |out, e| out + &e.line()))
}

// ---------------------------------------------------------------- the project

fn files<'a>(host: &'a Host, root: &'a str) -> Files<'a> {
    Files::new(host, root, "words_file")
}

pub fn load(host: &Host, root: &str) -> Result<Words> {
    let words: Words = files(host, root).own(FILE)?.unwrap_or_default();
    if words.format > FORMAT {
        return Err(ForgeError::new("project_too_new", FILE));
    }
    Ok(words)
}

/// How the texts of the engine read with the words of the project: for whoever draws one of them.
pub(crate) fn teller(host: &Host, root: &str) -> Result<impl Fn(&str) -> String> {
    let list = files(host, root).maybe(LIST)?.and_then(|b| String::from_utf8(b).ok()).unwrap_or_default();
    let entries: Vec<Entry> = list.lines().filter(|l| !l.starts_with('#')).filter_map(Entry::read).collect();
    Ok(move |text: &str| if entries.is_empty() { text.to_string() } else { Table::new(&entries).say(text) })
}

/// How something the person writes for somebody to say will be read, from its lines in game form: with the words of the
/// project, and cut in other places where they no longer fit.
pub(crate) fn speaker(host: &Host, root: &str) -> Result<impl Fn(&Font, &str) -> String> {
    let list = files(host, root).maybe(LIST)?.and_then(|b| String::from_utf8(b).ok()).unwrap_or_default();
    let entries: Vec<Entry> = list.lines().filter(|l| !l.starts_with('#')).filter_map(Entry::read).collect();
    Ok(move |font: &Font, text: &str| {
        if entries.is_empty() {
            return text.to_string();
        }
        let table = Table::new(&entries);
        let page = |page: &str| wrapped(font, &table, page).map_or_else(|| table.say(page), |cut| cut.to);
        text.split("\\p").map(page).collect::<Vec<_>>().join("\\p")
    })
}

/// Everything Forge writes for somebody to say: the scenes, the speech at the beginning and what the person has changed
/// of the people of the game, with the rest of what is said in the same files.
fn told(f: &Files, game: Game) -> Result<Vec<String>> {
    let read =
        |rel: &str| -> Result<String> { Ok(f.maybe(rel)?.and_then(|b| String::from_utf8(b).ok()).unwrap_or_default()) };
    let mut rels: BTreeSet<String> = crate::base::told(f.host, f.root)?;
    rels.extend([crate::scene::SCRIPT_FILE, crate::newgame::speech_file(game)].map(str::to_string));
    let mut out: Vec<String> = Vec::new();
    for rel in rels {
        out.extend(texts(&read(&rel)?, true));
    }
    out.extend(crate::newgame::said_apart(game, &read(crate::newgame::WORDS_FILE)?));
    Ok(out)
}

/// What the person has written for somebody to say, as it is now: the files of the engine with the scenes and the speech
/// are from the last time the game was made.
fn typed(f: &Files, font: &Font) -> Result<Vec<String>> {
    let mut out: Vec<String> = Vec::new();
    for rel in crate::base::told(f.host, f.root)? {
        out.extend(texts(&f.maybe(&rel)?.and_then(|b| String::from_utf8(b).ok()).unwrap_or_default(), true));
    }
    let speech = crate::newgame::load(f.host, f.root)?.speech;
    let said = crate::scene::said(f.host, f.root)?.into_iter().chain(speech.into_values());
    out.extend(said.map(|text| crate::scene::wrap(font, &text)));
    Ok(out)
}

/// The text of the game that somebody goes back to saying, if it no longer fits with the words of the project.
pub(crate) fn too_long_again(host: &Host, root: &str, was: &str) -> Result<Option<String>> {
    let say = teller(host, root)?;
    Ok(texts(was, true).iter().find_map(|text| overflows(text, &say(text))))
}

/// The boxes of what Forge writes for somebody to say that no longer fit with the new words. They are others each time.
fn mine(f: &Files, game: Game, entries: &[Entry]) -> Result<Vec<Entry>> {
    if entries.is_empty() {
        return Ok(Vec::new());
    }
    let (font, table) = (Font::load(f.host, f.root)?, Table::new(entries));
    let known: BTreeSet<&str> = entries.iter().map(|e| e.from.as_str()).collect();
    let mut out: BTreeMap<String, String> = BTreeMap::new();
    for text in told(f, game)? {
        if let Some(detail) = overflows(&text, &table.say(&text)) {
            return Err(ForgeError::new("words_message", detail));
        }
        let cut = text.split("\\p").filter_map(|page| wrapped(&font, &table, page));
        out.extend(cut.filter(|e| !known.contains(e.from.as_str())).map(|e| (e.from, e.to)));
    }
    Ok(out.into_iter().map(|(from, to)| Entry { own: true, ..Entry::new(from, to) }).collect())
}

/// What the engine calls a thing, whatever the project does.
pub(crate) fn own_name(kind: Kind, project: &Project) -> &'static str {
    list::name(kind, project.base, project.manifest.game)
}

/// The words of the project and what each thing is called in the engine.
pub fn view(host: &Host, project: &Project) -> Result<View> {
    let f = files(host, &project.root);
    let (base, game) = (project.base, project.manifest.game);
    let known = KINDS.map(|kind| {
        let name = list::name(kind, base, game);
        Known { kind, name, feminine: list::feminine(kind, base, game), letters: name.chars().count() }
    });
    let makefile = String::from_utf8(f.bytes(MAKEFILE)?).map_err(|_| f.bad(MAKEFILE))?;
    let tool = f.maybe(TOOL)?.and_then(|b| String::from_utf8(b).ok());
    Ok(View {
        words: load(host, &project.root)?,
        known: known.to_vec(),
        spanish: base == Base::Castellano,
        title: title_line(&untitled(&makefile), game).map(|(_, was)| was).unwrap_or_default(),
        most: MOST,
        most_title: TITLE,
        available: tool.is_some_and(|t| with_words(&without_words(&t)).is_some()),
    })
}

/// How the game would read with these words. Nothing is kept.
pub fn look(host: &Host, project: &Project, words: Words) -> Result<Look> {
    let (f, words, base, game) = (files(host, &project.root), words.tidy(), project.base, project.manifest.game);
    let mut look = read(&f, &words, base, game)?.1;
    if look.issues.is_empty() {
        look.signs = signs::look(&f, &words, base, game)?;
    }
    Ok(look)
}

/// Keeps the words of the person's, and says how the game reads with them. With something wrong, nothing is kept.
pub fn save(host: &Host, project: &Project, words: Words) -> Result<Look> {
    fs::together(host, &project.root, || {
        let f = files(host, &project.root);
        let words = words.tidy();
        let (entries, look) = read(&f, &words, project.base, project.manifest.game)?;
        look.right()?;
        if words.nothing() {
            f.retire(FILE)?;
        } else {
            f.write_json(FILE, &words)?;
        }
        write(&f, &words, &entries, project.manifest.game)?;
        signs::lift(&f, None)?;
        signs::put(&f, &words, project.base, project.manifest.game)?;
        Ok(look)
    })
}

/// Leaves the pictures of the engine without the signs that have been drawn with the words. While the project is made
/// ready, whoever changes one of those pictures for something else finds it as it would be without them.
pub fn lift_signs(host: &Host, root: &str) -> Result<()> {
    fs::together(host, root, || signs::lift(&files(host, root), None))
}

/// The same for the pictures that go with these files only, before the person's drawing of one of them is kept. They get
/// their signs again when the project is made ready.
pub(crate) fn lift_signs_of(f: &Files, rels: &[&str]) -> Result<()> {
    signs::lift(f, Some(rels))
}

/// What is in these files of the project but for the signs that Forge has drawn: the ones that have any.
pub(crate) fn without_signs(f: &Files, rels: &[&str]) -> Result<BTreeMap<String, Vec<u8>>> {
    signs::bare(f, rels)
}

/// Draws the signs of the engine with the words of the project. It goes after whoever else changes its pictures.
pub fn draw_signs(host: &Host, project: &Project) -> Result<()> {
    fs::together(host, &project.root, || {
        let f = files(host, &project.root);
        signs::lift(&f, None)?;
        signs::put(&f, &load(host, &project.root)?, project.base, project.manifest.game)
    })
}

/// Leaves the engine as the words say. The list was made when they were kept; a project that has lost it gets another.
/// The names the person has written since then have to fit as well, and what they have written for somebody to say, so it
/// goes after whoever writes them. Returns whether the world has any word of its own.
pub fn sync(host: &Host, project: &Project) -> Result<bool> {
    fs::together(host, &project.root, || {
        let f = files(host, &project.root);
        let (words, base, game) = (load(host, &project.root)?, project.base, project.manifest.game);
        let there = f.maybe(LIST)?.and_then(|b| String::from_utf8(b).ok());
        // It is not worked out again each time the game is made, if it is the one of these words.
        let mut entries = match there.as_ref().map(|t| t.split_once('\n').unwrap_or((t, ""))) {
            Some((first, rest)) if first == head(&words)? => {
                let mut entries: Vec<Entry> = rest.lines().filter_map(Entry::read).filter(|e| !e.own).collect();
                if !entries.is_empty() {
                    // The kinds of trainers that had to be shorter may be called something else now, or be gone: only
                    // what the words say stays, and the speeches cut in other places.
                    let said: BTreeSet<String> =
                        list::entries(&words, base, game).into_iter().map(|e| e.from).collect();
                    entries.retain(|e| said.contains(&e.from) || e.to.contains("\\n"));
                    let mut look = Look::default();
                    fit(&f, game, &mut entries, &mut look)?;
                    look.right()?;
                    sort(&mut entries);
                }
                entries
            }
            _ => {
                let (entries, look) = read(&f, &words, base, game)?;
                look.right()?;
                entries
            }
        };
        let mine = mine(&f, game, &entries)?;
        entries.extend(mine);
        sort(&mut entries);
        write(&f, &words, &entries, game)?;
        Ok(!entries.is_empty())
    })
}

fn write(f: &Files, words: &Words, entries: &[Entry], game: Game) -> Result<()> {
    if entries.is_empty() {
        f.retire(LIST)?;
    } else {
        f.write(LIST, listed(words, entries)?.as_bytes())?;
    }
    if let Some(now) = f.maybe(TOOL)? {
        let now = String::from_utf8(now).map_err(|_| f.bad(TOOL))?;
        let plain = without_words(&now);
        let new = if entries.is_empty() {
            plain
        } else {
            with_words(&plain).ok_or_else(|| ForgeError::new("words_engine", TOOL))?
        };
        f.write(TOOL, new.as_bytes())?;
    } else if !entries.is_empty() {
        return Err(ForgeError::new("words_engine", TOOL));
    }
    let now = f.text(MAKEFILE)?;
    let plain = untitled(&now);
    let new = match &words.title {
        Some(title) => titled(&plain, title, game).ok_or_else(|| ForgeError::new("words_engine", MAKEFILE))?,
        None => plain,
    };
    f.write(MAKEFILE, new.as_bytes())
}

fn without_words(tool: &str) -> String {
    crate::page::without(tool, START)
}

/// The engine's tool with the code that changes the words: after what it includes, and called with what it has read.
fn with_words(tool: &str) -> Option<String> {
    let mut page = crate::page::Page::new(TOOL, tool, START, "words_engine");
    let last = page.lines.iter().rposition(|l| l.starts_with("#include"))?;
    let end = page.find(last, |l| l == "return buffer;").ok()?;
    page.swap(end, &["    return forge::Said(buffer, size);".into()]);
    page.put(last + 1, &CODE.lines().map(str::to_string).collect::<Vec<_>>());
    Some(page.text())
}

/// The line of the Makefile with the name of the game, and the name.
fn title_line(makefile: &str, game: Game) -> Option<(usize, String)> {
    let lines: Vec<&str> = makefile.lines().collect();
    let from = match game {
        Game::Emerald => 0,
        Game::Firered => lines.iter().position(|l| l.trim_start().starts_with("ifeq (firered"))?,
    };
    let named = |l: &&str| l.trim_start().strip_prefix("TITLE").is_some_and(|r| r.trim_start().starts_with([':', '?']));
    let at = from + lines[from..].iter().position(named)?;
    Some((at, lines[at].split_once('=')?.1.trim().to_string()))
}

fn titled(makefile: &str, title: &str, game: Game) -> Option<String> {
    let (at, _) = title_line(makefile, game)?;
    let mut lines: Vec<String> = makefile.split('\n').map(str::to_string).collect();
    let was = lines[at].clone();
    let end = if was.ends_with('\r') { "\r" } else { "" };
    lines[at] = format!("{}= {title}{end}", was.split_once('=')?.0);
    lines.insert(at, format!("{TITLE_MARK}{was}"));
    Some(lines.join("\n"))
}

fn untitled(makefile: &str) -> String {
    let mut out: Vec<&str> = Vec::new();
    let mut lines = makefile.split('\n');
    while let Some(line) = lines.next() {
        match line.strip_prefix(TITLE_MARK) {
            Some(was) => {
                lines.next();
                out.push(was);
            }
            None => out.push(line),
        }
    }
    out.join("\n")
}

// ---------------------------------------------------------------- making the game again

/// What the engine says at the beginning of the files that `make` writes.
const GENERATED: &str = "DO NOT MODIFY THIS FILE";
/// The only source of the engine, without its ending, that cannot be compiled until `make` has written others. It writes
/// them the first time only if something they are made from is newer than this one: with a new date, a project that has
/// never been made would stop here for ever. It is what was compiled of it that goes.
const NEEDS_OTHERS: &str = "src/mining_minigame";

/// What has to be run before the game is made when the words are not the ones it was last made with. `make` only looks
/// at the dates of the files, and the ones that say these words have not changed: they are given a new date. Not the
/// ones it makes from others, like the trainers: as new as what they are made from, they would never be made again. The
/// name is written on the pieces already joined, so they are joined again.
pub(crate) fn stale(host: &Host, root: &str) -> Result<Option<String>> {
    let f = files(host, root);
    let read =
        |rel| -> Result<String> { Ok(f.maybe(rel)?.and_then(|b| String::from_utf8(b).ok()).unwrap_or_default()) };
    let quoted = |w: &str| format!("'{}'", w.replace('\'', "'\\''"));
    let mut out = Vec::new();

    let (list, before) = (read(LIST)?, read(MADE)?);
    let [now, made]: [BTreeSet<&str>; 2] =
        [&list, &before].map(|t| t.lines().filter(|l| !l.starts_with('#')).collect());
    if now != made {
        let (nouns, mut words) = (list::nouns(), BTreeSet::new());
        let mut say = |entry: &Entry| {
            let from = entry.from.trim_start_matches('~');
            // Of a box of a speech, any word that is in few of them; the ones of the world have their own lines.
            let one =
                if entry.is_page() { list::telling(from, &Default::default()) } else { list::telling(from, &nouns) };
            // What Forge has written itself is new in its file already.
            words.extend((!entry.own).then(|| one.to_string()));
        };
        let changed: Vec<Entry> = now.symmetric_difference(&made).filter_map(|l| Entry::read(l)).collect();
        changed.iter().filter(|e| e.around().is_none()).for_each(&mut say);
        // What is said around a word is in the same texts as the word.
        let around: BTreeSet<u8> = changed.iter().filter_map(Entry::around).collect();
        if !around.is_empty() {
            let every = now.union(&made).filter_map(|l| Entry::read(l));
            let with = |e: &Entry| e.around().is_none() && e.word().is_some_and(|word| around.contains(&word));
            every.filter(with).for_each(|e| say(&e));
        }
        let words: String =
            words.into_iter().filter(|w| !w.is_empty()).map(|w| format!(" -e {}", quoted(&w))).collect();
        if !words.is_empty() {
            out.push(format!(
                "grep -rlZF{words} src data 2>/dev/null | grep -zvxF '{NEEDS_OTHERS}.c' | \
                 xargs -0 -r grep -LZF '{GENERATED}' | xargs -0 -r touch -c --; rm -f build/*/{NEEDS_OTHERS}.o"
            ));
        }
        out.push(if now.is_empty() { format!("rm -f {MADE}") } else { format!("mkdir -p build && cp {LIST} {MADE}") });
    }

    let (title, before) = (load(host, root)?.title.unwrap_or_default(), read(NAMED)?);
    if title != before {
        out.push("rm -f poke*.elf".into());
        out.push(if title.is_empty() {
            format!("rm -f {NAMED}")
        } else {
            format!("mkdir -p build && printf %s {} > {NAMED}", quoted(&title))
        });
    }
    Ok((!out.is_empty()).then(|| out.join("; ")))
}

#[cfg(test)]
mod tests;
