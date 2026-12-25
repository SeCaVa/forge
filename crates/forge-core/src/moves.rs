//! The moves: the game's, with what the person changes of them, and new ones that do the same as one of the game's
//! with another name, type, power…
//!
//! What the person says is in `forge/movimientos.json`. It reaches the engine in a file of Forge's own that its
//! table of moves brings in at its end (see [`crate::entries`]). A new move goes in the list of the ones a Pokémon
//! can know, after the last of the game's: the numbers of those, which are in the saved games, do not change.

use crate::entries::{again, bring_in, numbered, text_of, whole, with, Row, Table};
use crate::error::{ForgeError, Result};
use crate::fsx as fs;
use crate::gamedata::Choice;
use crate::host::Host;
use crate::kept::Files;
use crate::names;
use crate::page::{without, Page};
use crate::pokemon::{lines_of, odd_letter, real_moves, MoveInfo, Part};
use crate::scene::{escape, Font};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const FORMAT: u32 = 1;
pub const FILE: &str = "forge/movimientos.json";
/// What the engine's table of moves brings in.
const TABLE: &str = "src/data/forge_moves_info.h";
const INFO: &str = "src/data/moves_info.h";
const NUMBERS: &str = "include/constants/moves.h";
const TYPES: &str = "src/data/types_info.h";
const FIRST: &str = "const struct MoveInfo gMovesInfo[";
/// The settings that decide what a move is like.
const SETTINGS: [&str; 4] =
    ["include/config/general.h", "include/config/battle.h", "include/config/pokemon.h", "include/config/contest.h"];

/// Letters of a move's name.
pub const NAME_LENGTH: usize = 16;
/// The text of a move: its lines, and how wide the page of a Pokémon has room for, in pixels.
pub const LINES: usize = 2;
const WIDTH: u32 = 152;
pub const MAX_POWER: u32 = 250;
pub const MAX_PP: u32 = 40;
/// Moves of the person's own that fit in the game: with these, their numbers still fit where a battle keeps them.
pub const ROOM: usize = 60;

const START: &str = "// SeCaVa Forge >>> Movimientos. No lo edites a mano: Forge lo rehace cada vez.";
const HEAD: &str = "// Generado por SeCaVa Forge. No lo edites a mano: se rehace en cada compilación.\n\n";

// ---------------------------------------------------------------- model

/// How the harm of a move is worked out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Category {
    Physical,
    Special,
    /// It does no harm by itself.
    Status,
}

impl Category {
    fn engine(self) -> &'static str {
        match self {
            Category::Physical => "DAMAGE_CATEGORY_PHYSICAL",
            Category::Special => "DAMAGE_CATEGORY_SPECIAL",
            Category::Status => "DAMAGE_CATEGORY_STATUS",
        }
    }

    fn of(word: &str) -> Category {
        match word {
            "DAMAGE_CATEGORY_PHYSICAL" => Category::Physical,
            "DAMAGE_CATEGORY_SPECIAL" => Category::Special,
            _ => Category::Status,
        }
    }
}

/// What the person says of a move. What is `None` is as in the game, or as in the move a new one does the same as.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Said {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(rename = "type", default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub power: Option<u32>,
    /// Out of a hundred. 0: it never misses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accuracy: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pp: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<Category>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}

/// A move of the person's own.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Own {
    /// What Forge and the engine know it by. It stays when its name changes. Empty in one not saved yet.
    #[serde(default)]
    pub id: String,
    /// Its number among the person's own, so that taking one away does not renumber the rest.
    #[serde(default)]
    pub slot: usize,
    /// The move of the game it does the same as.
    pub base: String,
    #[serde(flatten)]
    pub says: Said,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Saved {
    #[serde(default)]
    format: u32,
    /// The game's, by their constant.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    changed: BTreeMap<String, Said>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    own: Vec<Own>,
}

/// A move of the game, as the game has it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Info {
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
    pub accuracy: u32,
    pub pp: u32,
    pub category: Category,
    pub text: String,
    /// Its power is a number that can be another: some work theirs out in their own way.
    pub powered: bool,
}

/// The moves of the project.
#[derive(Debug, Clone, Default, Serialize)]
pub struct View {
    /// `false` when the engine does not keep its moves the way Forge knows.
    pub available: bool,
    pub moves: Vec<Info>,
    pub types: Vec<Choice>,
    pub changed: BTreeMap<String, Said>,
    pub own: Vec<Own>,
    /// How many of the person's own fit.
    pub room: usize,
    /// Letters of a name and lines of a text.
    pub name_length: usize,
    pub lines: usize,
}

/// How a text will look: its lines, how many there are for it, and a letter the game cannot write.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Shown {
    pub lines: Vec<String>,
    pub most: usize,
    pub bad_char: Option<char>,
}

// ---------------------------------------------------------------- the project

fn files<'a>(host: &'a Host, root: &'a str) -> Files<'a> {
    Files::new(host, root, "move_file")
}

fn load(f: &Files) -> Result<Saved> {
    let saved: Saved = f.own(FILE)?.unwrap_or_default();
    if saved.format > FORMAT {
        return Err(ForgeError::new("project_too_new", FILE));
    }
    Ok(saved)
}

fn store(f: &Files, mut saved: Saved) -> Result<()> {
    saved.format = FORMAT;
    f.write_json(FILE, &saved)
}

/// What the engine calls a move of the person's own.
pub fn constant(id: &str) -> String {
    format!("MOVE_FORGE_{id}")
}

/// The engine's table, with the game's moves as they came.
struct Book {
    table: Table,
    /// The ones a Pokémon can know, in the order of the game.
    moves: Vec<Info>,
}

impl Book {
    fn read(host: &Host, root: &str) -> Result<Book> {
        let _kept = fs::warm(host, root, &[INFO, NUMBERS]);
        let table = Table::read(host, root, INFO, "MOVE_", &SETTINGS)?;
        let real = real_moves(&files(host, root).text(NUMBERS)?);
        let base = crate::project::base_of(host, root);
        let info = |row: &Row| -> Option<Info> {
            let number = |field: &str| table.number(row, field).and_then(|n| n.try_into().ok()).unwrap_or(0);
            let c = Choice { id: row.id.clone(), name: table.told(row, "name"), ..Default::default() };
            let c = names::named(c, base);
            let (power, category) = (number("power"), Category::of(&table.word(row, "category")));
            Some(Info {
                kind: table.word(row, "type"),
                accuracy: number("accuracy"),
                pp: number("pp"),
                text: table.told(row, "description"),
                powered: power > 1 && category != Category::Status,
                power,
                category,
                id: c.id,
                name: c.name,
                english: c.english,
                name_en: c.name_en,
                english_en: c.english_en,
            })
            .filter(|i| real.contains(&i.id) && !i.name.is_empty())
        };
        let moves = table.rows.iter().filter_map(info).collect();
        Ok(Book { table, moves })
    }

    fn of(&self, id: &str) -> Result<&Info> {
        self.moves.iter().find(|m| m.id == id).ok_or_else(|| ForgeError::new("move_invalid", format!("base {id}")))
    }

    fn row(&self, id: &str) -> Result<&Row> {
        self.table.row(id).ok_or_else(|| ForgeError::new("move_invalid", format!("base {id}")))
    }
}

impl Info {
    /// What the game calls it. In a game in English that is not `name`, and giving it that one is a change.
    fn in_the_game(&self) -> &str {
        self.english.as_deref().unwrap_or(&self.name)
    }

    fn called(&self) -> Choice {
        Choice {
            id: self.id.clone(),
            name: self.name.clone(),
            english: self.english.clone(),
            name_en: self.name_en.clone(),
            english_en: self.english_en.clone(),
        }
    }
}

impl Said {
    fn nothing(&self) -> bool {
        *self == Said::default()
    }

    /// Without what is the same as in the game, and without what makes no sense in a move like that one.
    fn tidied(mut self, of: &Info) -> Said {
        self.name = self.name.map(|n| n.split_whitespace().collect::<Vec<_>>().join(" "));
        self.text = self.text.map(|t| t.split_whitespace().collect::<Vec<_>>().join(" "));
        self.name = self.name.filter(|n| *n != of.in_the_game());
        self.text = self.text.filter(|t| *t != of.text);
        self.kind = self.kind.filter(|k| *k != of.kind);
        self.power = self.power.filter(|p| of.powered && *p != of.power);
        self.accuracy = self.accuracy.filter(|a| *a != of.accuracy);
        self.pp = self.pp.filter(|p| *p != of.pp);
        self.category = self.category.filter(|c| of.category != Category::Status && *c != of.category);
        self
    }

    /// What is wrong with it: a key under `datos.moves.issue.*` and what it is about.
    fn problem(&self, font: &Font, types: &[Choice]) -> Option<(&'static str, String)> {
        if let Some(name) = &self.name {
            let n = name.chars().count();
            if n == 0 {
                return Some(("name_empty", String::new()));
            }
            if n > NAME_LENGTH {
                return Some(("name_long", format!("{n}/{NAME_LENGTH}")));
            }
            if let Some(c) = odd_letter(font, name, "\\\"{}$") {
                return Some(("char", c.to_string()));
            }
        }
        if let Some(text) = &self.text {
            let shown = shown(font, text);
            if shown.lines.is_empty() {
                return Some(("text_empty", String::new()));
            }
            if shown.lines.len() > LINES {
                return Some(("text_long", format!("{}/{LINES}", shown.lines.len())));
            }
            if let Some(c) = shown.bad_char {
                return Some(("char", c.to_string()));
            }
        }
        if let Some(kind) = self.kind.as_ref().filter(|k| !types.iter().any(|t| t.id == **k)) {
            return Some(("type", kind.clone()));
        }
        if self.power.is_some_and(|p| !(2..=MAX_POWER).contains(&p)) {
            return Some(("power", MAX_POWER.to_string()));
        }
        if self.accuracy.is_some_and(|a| a > 100) {
            return Some(("accuracy", String::new()));
        }
        if self.pp.is_some_and(|p| !(1..=MAX_PP).contains(&p)) {
            return Some(("pp", MAX_PP.to_string()));
        }
        if self.category == Some(Category::Status) {
            return Some(("category", String::new()));
        }
        None
    }

    /// The fields of the engine's entry it changes.
    fn fields(&self, font: &Font) -> Vec<Part> {
        let mut out = Vec::new();
        let mut put = |field: &str, value: Option<String>| out.extend(value.map(|v| Part::field(field, v)));
        put("name", self.name.as_ref().map(|n| format!("COMPOUND_STRING(\"{}\")", escape(n))));
        put("description", self.text.as_ref().map(|t| text_of(&lines_of(font, t, WIDTH))));
        put("power", self.power.map(|p| p.to_string()));
        put("type", self.kind.clone());
        put("accuracy", self.accuracy.map(|a| a.to_string()));
        put("pp", self.pp.map(|p| p.to_string()));
        put("category", self.category.map(|c| c.engine().to_string()));
        out
    }

    /// The move as it is with what the person says.
    fn over(&self, of: &Info) -> Info {
        let mut c = of.called();
        if let Some(name) = &self.name {
            c.renamed(name.clone());
        }
        Info {
            id: c.id,
            name: c.name,
            english: c.english,
            name_en: c.name_en,
            english_en: c.english_en,
            kind: self.kind.clone().unwrap_or_else(|| of.kind.clone()),
            power: self.power.unwrap_or(of.power),
            accuracy: self.accuracy.unwrap_or(of.accuracy),
            pp: self.pp.unwrap_or(of.pp),
            category: self.category.unwrap_or(of.category),
            text: self.text.clone().unwrap_or_else(|| of.text.clone()),
            powered: of.powered,
        }
    }
}

fn shown(font: &Font, text: &str) -> Shown {
    Shown { lines: lines_of(font, text, WIDTH), most: LINES, bad_char: odd_letter(font, text, "\\{}$") }
}

/// How a text of the person's will look.
pub fn text(host: &Host, root: &str, text: &str) -> Result<Shown> {
    Ok(shown(&Font::load(host, root)?, text))
}

/// The types a move can have.
pub(crate) fn types(host: &Host, root: &str) -> Result<Vec<Choice>> {
    Ok(crate::pokemon::types_of(&files(host, root).text(TYPES)?))
}

/// The moves of the game and the person's.
pub fn view(host: &Host, root: &str) -> Result<View> {
    if !available(host, root)? {
        return Ok(View::default());
    }
    let saved = load(&files(host, root))?;
    Ok(View {
        available: true,
        moves: Book::read(host, root)?.moves,
        types: types(host, root)?,
        changed: saved.changed,
        own: saved.own,
        room: ROOM,
        name_length: NAME_LENGTH,
        lines: LINES,
    })
}

/// What the person has in their project, for whoever offers moves to choose from: the game's get their new name,
/// their type and their power, and the person's own go first.
pub(crate) fn apply(host: &Host, root: &str, moves: &mut Vec<MoveInfo>) -> Result<()> {
    let saved = load(&files(host, root))?;
    if saved.changed.is_empty() && saved.own.is_empty() {
        return Ok(());
    }
    let book = Book::read(host, root)?;
    let told = |id: String, now: Info| MoveInfo {
        id,
        name: now.name,
        english: now.english,
        name_en: now.name_en,
        english_en: now.english_en,
        kind: now.kind,
        power: now.power,
        category: match now.category {
            Category::Physical => "physical",
            Category::Special => "special",
            Category::Status => "status",
        },
    };
    for m in moves.iter_mut() {
        if let (Some(said), Ok(of)) = (saved.changed.get(&m.id), book.of(&m.id)) {
            *m = told(m.id.clone(), said.over(of));
        }
    }
    let own = |o: &Own| {
        let now = o.says.over(book.of(&o.base).ok()?);
        // What it is based on is another move, not what it was called.
        Some(told(constant(&o.id), Info { english: None, name_en: None, english_en: None, ..now }))
    };
    let mut own: Vec<MoveInfo> = saved.own.iter().filter_map(own).collect();
    let taken = moves.iter().map(|m| [m.name.as_str(), m.name_en.as_deref().unwrap_or(&m.name)]).collect();
    names::tell_own(own.iter_mut().map(|m| (&mut m.name, &mut m.name_en)), &taken);
    moves.splice(0..0, own);
    Ok(())
}

/// What the person's own are called and do the same as, by what the engine calls each.
pub fn own(host: &Host, root: &str) -> Result<Vec<Own>> {
    Ok(load(&files(host, root))?.own)
}

fn checked(says: &Said, font: &Font, types: &[Choice]) -> Result<()> {
    match says.problem(font, types) {
        Some((code, detail)) => Err(ForgeError::new("move_invalid", format!("{code} {detail}"))),
        None => Ok(()),
    }
}

/// Changes a move of the game. With nothing said of it, it is as it came. Returns what was kept.
pub fn change(host: &Host, root: &str, id: &str, says: Said) -> Result<Said> {
    fs::together(host, root, || {
        let f = files(host, root);
        let mut saved = load(&f)?;
        let book = Book::read(host, root)?;
        let says = says.tidied(book.of(id)?);
        checked(&says, &Font::load(host, root)?, &types(host, root)?)?;
        if says.nothing() {
            saved.changed.remove(id);
        } else {
            saved.changed.insert(id.to_string(), says.clone());
        }
        store(&f, saved)?;
        Ok(says)
    })
}

/// Saves a move of the person's own, a new one if it has no `id` yet.
pub fn save(host: &Host, root: &str, mut own: Own) -> Result<Own> {
    fs::together(host, root, || {
        let f = files(host, root);
        let mut saved = load(&f)?;
        let book = Book::read(host, root)?;
        // Its name is always its own, even if it is the same.
        let name = own.says.name.take().unwrap_or_default().split_whitespace().collect::<Vec<_>>().join(" ");
        own.says = own.says.tidied(book.of(&own.base)?);
        own.says.name = Some(name.clone());
        checked(&own.says, &Font::load(host, root)?, &types(host, root)?)?;
        match saved.own.iter_mut().find(|o| !own.id.is_empty() && o.id == own.id) {
            Some(before) => {
                own.slot = before.slot;
                *before = own.clone();
            }
            None => {
                own.id = names::id_of(&name, "MOVIMIENTO", |id| saved.own.iter().any(|o| o.id == id));
                own.slot = (0..).find(|n| !saved.own.iter().any(|o| o.slot == *n)).unwrap_or(0);
                if own.slot >= ROOM {
                    return Err(ForgeError::new("moves_full", ROOM.to_string()));
                }
                saved.own.push(own.clone());
            }
        }
        store(&f, saved)?;
        Ok(own)
    })
}

/// Takes one of the person's own away. Nobody learns it any more.
pub fn remove(host: &Host, root: &str, id: &str) -> Result<()> {
    fs::together(host, root, || {
        let f = files(host, root);
        let mut saved = load(&f)?;
        saved.own.retain(|o| o.id != id);
        crate::pokemon::forget_move(host, root, &constant(id))?;
        store(&f, saved)
    })
}

// ---------------------------------------------------------------- writing the engine

fn page(rel: &'static str, text: &str) -> Page {
    Page::new(rel, &without(text, START), START, "move_engine")
}

fn in_numbers(text: &str, own: &[String]) -> Result<String> {
    let mut page = page(NUMBERS, text);
    let at = page.find(0, |l| l.starts_with("MOVES_COUNT_GEN9,"))?;
    page.find(at, |l| l.starts_with("MOVES_COUNT = MOVES_COUNT_GEN9,"))?;
    if !own.is_empty() {
        page.put(at, &own.iter().map(|n| format!("    {n},")).collect::<Vec<_>>());
    }
    Ok(page.text())
}

fn in_info(text: &str) -> Result<String> {
    let mut page = page(INFO, text);
    bring_in(&mut page, FIRST, None, TABLE)?;
    Ok(page.text())
}

/// The engine keeps its moves the way Forge knows.
pub fn available(host: &Host, root: &str) -> Result<bool> {
    let f = files(host, root);
    let read = |rel: &str| Ok::<_, ForgeError>(f.maybe(rel)?.and_then(|b| String::from_utf8(b).ok()));
    Ok(match (read(NUMBERS)?, read(INFO)?) {
        (Some(numbers), Some(info)) => in_numbers(&numbers, &[]).is_ok() && in_info(&info).is_ok(),
        _ => false,
    })
}

/// Writes the moves of the project to the engine. Without any, its files go back to being the engine's.
pub fn sync(host: &Host, root: &str) -> Result<()> {
    fs::together(host, root, || {
        let f = files(host, root);
        let saved = load(&f)?;
        let _kept = fs::warm(host, root, &[NUMBERS, INFO, TABLE]);
        if saved.changed.is_empty() && saved.own.is_empty() {
            for rel in [NUMBERS, INFO] {
                // An engine without these files has nothing of Forge's to take back.
                if let Some(Ok(now)) = f.maybe(rel)?.map(String::from_utf8) {
                    f.write(rel, without(&now, START).as_bytes())?;
                }
            }
            return f.retire(TABLE);
        }
        let (book, font) = (Book::read(host, root)?, Font::load(host, root)?);
        let names = numbered(saved.own.iter().map(|o| (o.slot, o.id.as_str())), "MOVE_");
        let mut table = HEAD.to_string();
        for (id, says) in &saved.changed {
            // One the engine no longer has is left out: nobody can know it.
            if book.of(id).is_ok() {
                table.push_str(&again(id, &says.fields(&font)));
            }
        }
        for (slot, name) in names.iter().enumerate() {
            let own = saved.own.iter().find(|o| o.slot == slot);
            table.push_str(&match own {
                Some(o) => whole(name, &with(book.row(&o.base)?, o.says.fields(&font))),
                None => whole(name, &book.row("MOVE_NONE")?.says),
            });
        }
        f.write(TABLE, table.as_bytes())?;
        f.write(NUMBERS, in_numbers(&f.text(NUMBERS)?, &names)?.as_bytes())?;
        f.write(INFO, in_info(&f.text(INFO)?)?.as_bytes())
    })
}

#[cfg(test)]
mod tests;
