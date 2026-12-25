//! The items: the game's, with what the person changes of them, and new ones: some do the same as one of the game's
//! with another name, price…, and some do nothing (a letter, a key) and are there for somebody to ask for them.
//!
//! What the person says is in `forge/objetos.json`. It reaches the engine in two files of Forge's own that its table
//! of items brings in (see [`crate::entries`]). A new item goes after the last of the game's: the numbers of those,
//! which are in the saved games, do not change.

use crate::cpre::{args, closes};
use crate::drawings::{self, Subject};
use crate::entries::{again, bring_in, numbered, text_of, whole, with, Row, Table};
use crate::error::{ForgeError, Result};
use crate::fsx as fs;
use crate::gamedata::{item_named, Choice};
use crate::host::Host;
use crate::kept::{Files, KEPT};
use crate::names;
use crate::page::{without, Page};
use crate::pokemon::{lines_of, odd_letter, Part};
use crate::project::Base;
use crate::scene::{escape, Font};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

pub const FORMAT: u32 = 1;
pub const FILE: &str = "forge/objetos.json";
/// What the engine's table of items brings in: before it, what its entries point at, and at its end, the entries.
const PARTS: &str = "src/data/forge_items.h";
const TABLE: &str = "src/data/forge_items_info.h";
const INFO: &str = "src/data/items.h";
const EFFECTS: &str = "src/data/pokemon/item_effects.h";
const NUMBERS: &str = "include/constants/items.h";
const FIRST: &str = "const struct ItemInfo gItemsInfo[";
/// The settings that decide what an item is like.
const SETTINGS: [&str; 4] =
    ["include/config/general.h", "include/config/battle.h", "include/config/item.h", "include/config/pokemon.h"];

/// Letters of an item's name, alone and when there are several.
pub const NAME_LENGTH: usize = 19;
pub const PLURAL_LENGTH: usize = 21;
/// The text of an item: its lines, and how wide the bag has room for, in pixels.
pub const LINES: usize = 3;
const WIDTH: u32 = 102;
pub const MAX_PRICE: u32 = 999_999;
/// Above this the engine means «everything», «half»…
pub const MAX_AMOUNT: u32 = 250;
/// Items of the person's own that fit in the game: a Pokémon keeps in ten bits the number of the one it carries.
pub const ROOM: usize = 100;
/// How something that does nothing looks, if nothing is said.
const LETTER: &str = "ITEM_LETTER";

const START: &str = "// SeCaVa Forge >>> Objetos. No lo edites a mano: Forge lo rehace cada vez.";
const HEAD: &str = "// Generado por SeCaVa Forge. No lo edites a mano: se rehace en cada compilación.\n\n";

// ---------------------------------------------------------------- model

/// What an item is for, as the person knows them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Medicine,
    Ball,
    Battle,
    /// For a Pokémon to carry.
    Held,
    /// It makes a Pokémon stronger.
    Train,
    Stone,
    /// Used while walking.
    Field,
    Treasure,
    Berry,
    Machine,
    Key,
    Other,
}

/// What an item does so much of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Unit {
    /// Health it gives back.
    Heal,
    /// Steps it lasts.
    Steps,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Amount {
    pub unit: Unit,
    pub n: u32,
}

/// What the person says of an item. What is `None` is as in the game, or as in the item a new one is like.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Said {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// What several are called. Without it, Forge works it out from the name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plural: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub price: Option<u32>,
    /// How much it heals or how many steps it lasts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub amount: Option<u32>,
}

/// An item of the person's own.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Own {
    /// What Forge and the engine know it by. It stays when its name changes. Empty in one not saved yet.
    #[serde(default)]
    pub id: String,
    /// Its number among the person's own, so that taking one away does not renumber the rest.
    #[serde(default)]
    pub slot: usize,
    /// The item of the game it does the same as. `None`: it does nothing, and it is kept with the important ones.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base: Option<String>,
    /// The item it looks like until it is drawn. `None`: the one it does the same as.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub look: Option<String>,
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

/// An item of the game, as the game has it.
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
    pub plural: String,
    pub text: String,
    pub price: u32,
    pub kind: Kind,
    /// How much it does, if it can be another number.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub amount: Option<Amount>,
    /// A new one can do the same: what it does is said in its entry, and does not go by which item it is.
    pub copies: bool,
    /// Its name can be another. The berries have theirs in other places too, and the machines go by number.
    pub named: bool,
    /// It can be bought and sold.
    pub priced: bool,
    /// Some Pokémon turns into another with this one, and only with this one: with a new one like it, the ones the
    /// person says.
    pub evolves: bool,
}

impl Info {
    /// What the game calls it. In a game in English that is not `name`, and giving it that one is a change.
    fn in_the_game(&self) -> &str {
        self.english.as_deref().unwrap_or(&self.name)
    }
}

/// The items of the project.
#[derive(Debug, Clone, Default, Serialize)]
pub struct View {
    /// `false` when the engine does not keep its items the way Forge knows.
    pub available: bool,
    pub items: Vec<Info>,
    pub changed: BTreeMap<String, Said>,
    pub own: Vec<Own>,
    /// How many of the person's own fit.
    pub room: usize,
    /// Letters of a name, alone and of several, and lines of a text.
    pub name_length: usize,
    pub plural_length: usize,
    pub lines: usize,
    pub max_amount: u32,
    pub max_price: u32,
}

/// How a text will look and what several of something are called.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Shown {
    pub lines: Vec<String>,
    pub most: usize,
    pub bad_char: Option<char>,
    pub plural: String,
}

// ---------------------------------------------------------------- words

/// Cut short before what they go with: `Gran Bola`, `Buen Pan`. And what they end in with several.
const SHORT: [(&str, &str); 5] = [("gran", "des"), ("buen", "os"), ("mal", "os"), ("primer", "os"), ("tercer", "os")];

/// What several of something are called, as far as it can be told: `Poción Grande de Oro` → `Pociones Grandes de Oro`,
/// `Piedra Fuego` → `Piedras Fuego`, and in a game in English `Fire Stone` → `Fire Stones`. The person can say otherwise.
pub fn plural(name: &str, base: Base) -> String {
    if base == Base::Ingles {
        let many = names::several_in_english(name);
        return if many.chars().count() <= PLURAL_LENGTH { many } else { name.to_string() };
    }
    const BEFORE: [&str; 6] = ["super", "ultra", "mega", "híper", "hiper", "mini"];
    const LINKS: [&str; 6] = ["para", "sobre", "entre", "desde", "hacia", "contra"];
    let words: Vec<&str> = name.split_whitespace().collect();
    let last = |w: &str| w.to_lowercase().chars().last().unwrap_or(' ');
    let Some(first) = words.iter().position(|w| !BEFORE.contains(&w.to_lowercase().as_str())) else {
        return name.to_string();
    };
    // In `Buen Pan` it is the second one that says what it is.
    let short = |w: &str| SHORT.iter().any(|(cut, _)| *cut == w.to_lowercase());
    let head = if short(words[first]) && first + 1 < words.len() { first + 1 } else { first };
    // What goes with it ends like it: `Carta Rota`, but not `Piedra Sol`.
    let goes = |w: &str| match last(words[head]) {
        'a' => "ae".contains(last(w)),
        'o' => "oe".contains(last(w)),
        _ => "aoe".contains(last(w)),
    };
    let with = words[head + 1..].iter().take_while(|w| w.chars().count() > 2 && !LINKS.contains(w) && goes(w));
    let after = head - first + with.count();
    // As many words as fit: a name too long for the game is of no use.
    (0..=after)
        .rev()
        .map(|n| {
            let said = words.iter().enumerate();
            let said = said.map(|(i, w)| if (first..=first + n).contains(&i) { several(w) } else { w.to_string() });
            said.collect::<Vec<_>>().join(" ")
        })
        .find(|p| p.chars().count() <= PLURAL_LENGTH)
        .unwrap_or_else(|| name.to_string())
}

fn several(word: &str) -> String {
    let lower = word.to_lowercase();
    let cut = |n: usize| word.chars().take(word.chars().count() - n).collect::<String>();
    let Some(last) = lower.chars().last().filter(|c| c.is_alphabetic()) else { return word.to_string() };
    if lower.chars().count() < 2 {
        return word.to_string();
    }
    if let Some((_, end)) = SHORT.iter().find(|(short, _)| *short == lower) {
        return format!("{word}{end}");
    }
    // The ones that lose their accent: `Poción`, `Compás`.
    for (end, plain) in
        [("án", "an"), ("én", "en"), ("ín", "in"), ("ón", "on"), ("ún", "un"), ("és", "es"), ("ás", "as")]
    {
        if lower.ends_with(end) {
            return format!("{}{plain}es", cut(2));
        }
    }
    match last {
        'a' | 'e' | 'i' | 'o' | 'u' | 'á' | 'é' | 'ó' => format!("{word}s"),
        'í' | 'ú' => format!("{word}es"),
        'z' => format!("{}ces", cut(1)),
        's' | 'x' => word.to_string(),
        // `Ball` and other words that are not from here.
        _ if lower.ends_with("ll") || matches!(last, 'k' | 't' | 'c' | 'p' | 'm' | 'g' | 'b' | 'h' | 'w' | 'y') => {
            format!("{word}s")
        }
        _ => format!("{word}es"),
    }
}

/// `Restaura 20 PS`, with another number in place of 20.
fn with_number(text: &str, old: u32, new: u32) -> String {
    let old = old.to_string();
    let mut out = String::new();
    let mut digits = String::new();
    for c in text.chars().chain(['\0']) {
        if c.is_ascii_digit() {
            digits.push(c);
            continue;
        }
        out.push_str(if digits == old { new.to_string() } else { std::mem::take(&mut digits) }.as_str());
        digits.clear();
        out.push(c);
    }
    out.pop();
    out
}

// ---------------------------------------------------------------- the project

fn files<'a>(host: &'a Host, root: &'a str) -> Files<'a> {
    Files::new(host, root, "item_file")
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

/// What the engine calls an item of the person's own.
pub fn constant(id: &str) -> String {
    format!("ITEM_FORGE_{id}")
}

/// Where the picture of one of the person's own is, and its colours.
fn icon(id: &str) -> (String, String) {
    let at = |end: &str| format!("graphics/items/forge/{}.{end}", id.to_lowercase());
    (at("png"), at("pal"))
}

/// The pictures of the person's own, for them to be drawn like the rest.
pub(crate) fn icons(f: &Files) -> Result<Vec<(String, String, String)>> {
    let own = load(&files(f.host, f.root))?.own;
    let icon = |o: Own| {
        let (picture, colours) = icon(&o.id);
        (constant(&o.id), picture, colours)
    };
    Ok(own.into_iter().map(icon).collect())
}

/// The engine's table, with the game's items as they came.
struct Book {
    table: Table,
    /// The language of the game.
    base: Base,
    /// What the ones that are used on a Pokémon do to it, by the name of the list that says so.
    effects: HashMap<String, Vec<String>>,
    items: Vec<Info>,
}

/// What the ones do that some Pokémon turns into another with: the stones, and the ones it carries for that.
const TURNS: [&str; 2] = ["ItemUseOutOfBattle_EvolutionStone", "EVO_HELD_ITEM_FIELD_FUNC"];

/// Some do what they do because of which item they are: another one like them would not.
const ALONE: [&str; 8] = [
    "ITEM_EVERSTONE",
    "ITEM_DESTINY_KNOT",
    "ITEM_MIRROR_HERB",
    "ITEM_LIGHT_BALL",
    "ITEM_HONEY",
    "ITEM_BOTTLE_CAP",
    "ITEM_GOLD_BOTTLE_CAP",
    "ITEM_SAFARI_BALL",
];

fn kind(pocket: &str, sort: &str) -> Kind {
    match pocket {
        "POCKET_POKE_BALLS" => return Kind::Ball,
        "POCKET_BERRIES" => return Kind::Berry,
        "POCKET_TM_HM" => return Kind::Machine,
        "POCKET_KEY_ITEMS" => return Kind::Key,
        _ => {}
    }
    match sort.trim_start_matches("ITEM_TYPE_") {
        "HEALTH_RECOVERY" | "STATUS_RECOVERY" | "PP_RECOVERY" => Kind::Medicine,
        "X_ITEM" | "BATTLE_ITEM" => Kind::Battle,
        "HELD_ITEM" | "TYPE_BOOST_HELD_ITEM" | "EV_BOOST_HELD_ITEM" | "GEM" => Kind::Held,
        "STAT_BOOST_DRINK" | "STAT_BOOST_FEATHER" | "STAT_BOOST_MOCHI" | "LEVEL_UP_ITEM" => Kind::Train,
        "EVOLUTION_STONE" => Kind::Stone,
        "FIELD_USE" => Kind::Field,
        "SELLABLE" | "RELIC" => Kind::Treasure,
        _ => Kind::Other,
    }
}

fn effects(text: &str) -> HashMap<String, Vec<String>> {
    let mut out = HashMap::new();
    let mut rest = text;
    while let Some(at) = rest.find("gItemEffect_") {
        rest = &rest[at..];
        let name: String = rest.chars().take_while(|c| crate::cpre::is_word(*c)).collect();
        let open = rest.find('{').filter(|o| rest[..*o].contains('=') && !rest[..*o].contains(';'));
        let Some((open, len)) = open.and_then(|o| Some((o, closes(&rest[o..])?))) else {
            rest = &rest[name.len()..];
            continue;
        };
        let says = args(&rest[open + 1..open + len - 1]);
        out.insert(name, says.iter().map(|a| a.trim().to_string()).filter(|a| !a.is_empty()).collect());
        rest = &rest[open + len..];
    }
    out
}

impl Book {
    fn read(host: &Host, root: &str) -> Result<Book> {
        let _kept = fs::warm(host, root, &[INFO, EFFECTS]);
        let table = Table::read(host, root, INFO, "ITEM_", &SETTINGS)?;
        let effects = effects(&table.defs.clone().read(&files(host, root).text(EFFECTS)?));
        let base = crate::project::base_of(host, root);
        let mut book = Book { table, base, effects, items: Vec::new() };
        book.items = book.table.rows.iter().filter_map(|row| book.info(row)).collect();
        Ok(book)
    }

    fn info(&self, row: &Row) -> Option<Info> {
        let table = &self.table;
        let c = Choice { id: row.id.clone(), name: table.told(row, "name"), ..Default::default() };
        // The empty one, and the ones the engine has not finished, have no name.
        if c.name.is_empty() || c.name.starts_with('?') || c.id == "ITEM_NONE" {
            return None;
        }
        let plural = table.told(row, "pluralName");
        let plural = if plural.is_empty() { format!("{}s", c.name) } else { plural };
        let c = item_named(c, self.base);
        let kind = kind(&table.word(row, "pocket"), &table.word(row, "sortType"));
        Some(Info {
            copies: !matches!(kind, Kind::Berry | Kind::Machine | Kind::Key | Kind::Other)
                && !ALONE.contains(&c.id.as_str()),
            named: !matches!(kind, Kind::Berry | Kind::Machine),
            priced: kind != Kind::Key,
            evolves: TURNS.contains(&row.value("fieldUseFunc")),
            price: table.number(row, "price").and_then(|n| n.try_into().ok()).unwrap_or(0),
            text: table.told(row, "description"),
            amount: self.amount(row),
            plural,
            kind,
            id: c.id,
            name: c.name,
            english: c.english,
            name_en: c.name_en,
            english_en: c.english_en,
        })
    }

    fn amount(&self, row: &Row) -> Option<Amount> {
        let fair = |n: i64| u32::try_from(n).ok().filter(|n| (1..=MAX_AMOUNT).contains(n));
        let does = row.value("fieldUseFunc");
        if ["ItemUseOutOfBattle_Repel", "ItemUseOutOfBattle_Lure"].contains(&does) {
            let n = self.table.number(row, "holdEffectParam").and_then(fair)?;
            return Some(Amount { unit: Unit::Steps, n });
        }
        let effect = self.effects.get(row.value("effect"))?;
        let heals = effect.iter().any(|e| squeezed(e) == "[4]=ITEM4_HEAL_HP");
        let n = effect.iter().find_map(|e| e.strip_prefix("[6]")?.trim_start().strip_prefix('='))?;
        // «Everything», «half»… are not a number that can be read: they are written as below zero.
        Some(Amount { unit: Unit::Heal, n: self.table.defs.number(n).and_then(fair).filter(|_| heals)? })
    }

    fn of(&self, id: &str) -> Result<&Info> {
        self.items.iter().find(|m| m.id == id).ok_or_else(|| ForgeError::new("item_invalid", format!("base {id}")))
    }

    fn row(&self, id: &str) -> Result<&Row> {
        self.table.row(id).ok_or_else(|| ForgeError::new("item_invalid", format!("base {id}")))
    }

    /// The fields of the engine's entry the person's words change, and what has to be said before the table for them.
    /// `name` is what the engine calls the item.
    fn fields(&self, says: &Said, name: &str, base: Option<&Info>, font: &Font) -> Result<(Vec<Part>, String)> {
        let mut out = Vec::new();
        let mut before = String::new();
        if let Some(name) = &says.name {
            out.push(Part::field("name", format!("COMPOUND_STRING(\"{}\")", escape(name))));
        }
        if let Some(several) = says.several(self.base) {
            out.push(Part::field("pluralName", format!("COMPOUND_STRING(\"{}\")", escape(&several))));
        }
        if let Some(text) = says.text_now(base) {
            out.push(Part::field("description", text_of(&lines_of(font, &text, WIDTH))));
        }
        if let Some(price) = says.price {
            out.push(Part::field("price", price));
        }
        if let (Some(n), Some(base)) = (says.amount, base) {
            let row = self.row(&base.id)?;
            let was = base.amount;
            // Some who heal say how much twice: for the bag and for who carries them.
            if was.is_some_and(|a| self.table.number(row, "holdEffectParam") == Some(a.n.into())) {
                out.push(Part::field("holdEffectParam", n));
            }
            if was.is_some_and(|a| a.unit == Unit::Heal) {
                let list = format!("sForgeEfecto_{}", name.trim_start_matches("ITEM_"));
                let effect = self.effects.get(row.value("effect")).into_iter().flatten();
                let effect = effect.map(|e| if e.starts_with("[6]") { format!("[6] = {n}") } else { e.clone() });
                let size = 10;
                before = format!(
                    "static const u8 {list}[{size}] =\n{{\n{}}};\n\n",
                    effect.map(|e| format!("    {e},\n")).collect::<String>()
                );
                out.push(Part::field("effect", list));
            }
        }
        Ok((out, before))
    }
}

fn squeezed(text: &str) -> String {
    text.split_whitespace().collect()
}

fn tidy(text: String) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

impl Said {
    fn nothing(&self) -> bool {
        *self == Said::default()
    }

    /// What several are called, if the name is not the game's or if it was said.
    fn several(&self, language: Base) -> Option<String> {
        self.plural.clone().or_else(|| self.name.as_deref().map(|n| plural(n, language)))
    }

    /// Its text, if it is not the game's: one that says how much the item does says the new number.
    fn text_now(&self, base: Option<&Info>) -> Option<String> {
        self.text.clone().or_else(|| {
            let (base, new) = (base?, self.amount?);
            Some(with_number(&base.text, base.amount?.n, new))
        })
    }

    /// Without what is the same as in the game, and without what makes no sense in an item like that one.
    fn tidied(mut self, of: Option<&Info>, language: Base) -> Said {
        self.name = self.name.map(tidy);
        self.plural = self.plural.map(tidy).filter(|p| !p.is_empty());
        self.text = self.text.map(tidy);
        let Some(of) = of else {
            return Said { price: None, amount: None, ..self };
        };
        self.name = self.name.filter(|n| of.named && *n != of.in_the_game());
        self.plural = self.plural.filter(|p| of.named && if self.name.is_some() { true } else { *p != of.plural });
        self.price = self.price.filter(|p| of.priced && *p != of.price);
        self.amount = self.amount.filter(|n| of.amount.is_some_and(|a| a.n != *n));
        let text = Said { text: None, ..self.clone() }.text_now(Some(of)).unwrap_or_else(|| of.text.clone());
        self.text = self.text.filter(|t| *t != text);
        // The one that would be worked out anyway does not have to be kept.
        self.plural = self.plural.filter(|p| self.name.as_deref().is_none_or(|n| plural(n, language) != *p));
        self
    }

    /// What is wrong with it: a key under `datos.items.issue.*` and what it is about.
    fn problem(&self, font: &Font, base: Option<&Info>, language: Base) -> Option<(&'static str, String)> {
        for (word, most, empty, long) in [
            (&self.name, NAME_LENGTH, "name_empty", "name_long"),
            (&self.several(language), PLURAL_LENGTH, "plural_empty", "plural_long"),
        ] {
            let Some(word) = word else { continue };
            let n = word.chars().count();
            if n == 0 {
                return Some((empty, String::new()));
            }
            if n > most {
                return Some((long, format!("{n}/{most}")));
            }
            if let Some(c) = odd_letter(font, word, "\\\"{}$") {
                return Some(("char", c.to_string()));
            }
        }
        if let Some(text) = self.text_now(base) {
            let lines = lines_of(font, &text, WIDTH);
            if lines.is_empty() {
                return Some(("text_empty", String::new()));
            }
            if lines.len() > LINES && self.text.is_some() {
                return Some(("text_long", format!("{}/{LINES}", lines.len())));
            }
            if let Some(c) = odd_letter(font, &text, "\\{}$").filter(|_| self.text.is_some()) {
                return Some(("char", c.to_string()));
            }
        }
        if self.price.is_some_and(|p| p > MAX_PRICE) {
            return Some(("price", MAX_PRICE.to_string()));
        }
        if self.amount.is_some_and(|n| !(1..=MAX_AMOUNT).contains(&n)) {
            return Some(("amount", MAX_AMOUNT.to_string()));
        }
        None
    }
}

/// How a text of the person's will look, and what several of what has that name are called.
pub fn text(host: &Host, root: &str, name: &str, text: &str) -> Result<Shown> {
    let font = Font::load(host, root)?;
    Ok(Shown {
        lines: lines_of(&font, text, WIDTH),
        most: LINES,
        bad_char: odd_letter(&font, text, "\\{}$"),
        plural: plural(&tidy(name.to_string()), crate::project::base_of(host, root)),
    })
}

/// The items of the game and the person's.
pub fn view(host: &Host, root: &str) -> Result<View> {
    if !available(host, root)? {
        return Ok(View::default());
    }
    let saved = load(&files(host, root))?;
    Ok(View {
        available: true,
        items: Book::read(host, root)?.items,
        changed: saved.changed,
        own: saved.own,
        room: ROOM,
        name_length: NAME_LENGTH,
        plural_length: PLURAL_LENGTH,
        lines: LINES,
        max_amount: MAX_AMOUNT,
        max_price: MAX_PRICE,
    })
}

/// What the person has in their project, for whoever offers items to choose from: the game's get their new name, and
/// the person's own go first.
pub(crate) fn apply(host: &Host, root: &str, items: &mut Vec<Choice>) -> Result<()> {
    let saved = load(&files(host, root))?;
    for c in items.iter_mut() {
        if let Some(name) = saved.changed.get(&c.id).and_then(|s| s.name.clone()) {
            c.renamed(name);
        }
    }
    let named =
        |o: &Own| Choice { id: constant(&o.id), name: o.says.name.clone().unwrap_or_default(), ..Default::default() };
    let mut own: Vec<Choice> = saved.own.iter().map(named).collect();
    let taken = items.iter().collect();
    names::tell_own(own.iter_mut().map(Choice::both), &taken);
    items.splice(0..0, own);
    Ok(())
}

/// Puts on a list of prices the ones the person has changed and those of their own items. One that does nothing is
/// not sold, so it has none.
pub(crate) fn price(host: &Host, root: &str, prices: &mut BTreeMap<String, u32>) -> Result<()> {
    let saved = load(&files(host, root))?;
    let sold = || saved.own.iter().filter_map(|own| Some((own, own.base.as_deref()?)));
    // Without a price of its own it has the one its item came with, whatever that one costs now (see [`sync`]).
    let copied = sold().any(|(own, _)| own.says.price.is_none());
    let book = copied.then(|| Book::read(host, root)).transpose()?;
    for (own, base) in sold() {
        let came = || Some(book.as_ref()?.of(base).ok()?.price);
        if let Some(price) = own.says.price.or_else(came) {
            prices.insert(constant(&own.id), price);
        }
    }
    let changed = saved.changed.into_iter().filter_map(|(id, said)| Some((id, said.price?)));
    prices.extend(changed);
    Ok(())
}

/// The person's own that do the same as one of these, by what the engine calls them.
pub(crate) fn like(host: &Host, root: &str, bases: &[String]) -> Result<Vec<String>> {
    let own = load(&files(host, root))?.own;
    Ok(own.iter().filter(|o| o.base.as_ref().is_some_and(|b| bases.contains(b))).map(|o| constant(&o.id)).collect())
}

fn checked(says: &Said, font: &Font, base: Option<&Info>, language: Base) -> Result<()> {
    match says.problem(font, base, language) {
        Some((code, detail)) => Err(ForgeError::new("item_invalid", format!("{code} {detail}"))),
        None => Ok(()),
    }
}

/// Changes an item of the game. With nothing said of it, it is as it came. Returns what was kept.
pub fn change(host: &Host, root: &str, id: &str, says: Said) -> Result<Said> {
    fs::together(host, root, || {
        let f = files(host, root);
        let mut saved = load(&f)?;
        let book = Book::read(host, root)?;
        let of = book.of(id)?;
        let says = says.tidied(Some(of), book.base);
        checked(&says, &Font::load(host, root)?, Some(of), book.base)?;
        if says.nothing() {
            saved.changed.remove(id);
        } else {
            saved.changed.insert(id.to_string(), says.clone());
        }
        store(&f, saved)?;
        Ok(says)
    })
}

/// Leaves in the place of one of the person's own the picture of the item it looks like.
fn paint(f: &Files, own: &Own) -> Result<()> {
    let like = own.look.as_deref().or(own.base.as_deref()).unwrap_or(LETTER);
    let there = drawings::things::items(f)?;
    let from = there.into_iter().find(|(id, ..)| id == like && *id != constant(&own.id));
    let (_, picture, colours) = from.ok_or_else(|| ForgeError::new("item_invalid", format!("look {like}")))?;
    let (to_picture, to_colours) = icon(&own.id);
    f.write(&to_picture, &f.bytes(&picture)?)?;
    f.write(&to_colours, &f.bytes(&colours)?)
}

/// Takes away the picture of one of the person's own, and what Forge kept of it.
fn unpaint(f: &Files, id: &str) -> Result<()> {
    let (picture, colours) = icon(id);
    for rel in [picture, colours] {
        f.retire(&rel)?;
        f.retire(&format!("{KEPT}/{rel}"))?;
    }
    Ok(())
}

/// Saves an item of the person's own, a new one if it has no `id` yet.
pub fn save(host: &Host, root: &str, mut own: Own) -> Result<Own> {
    fs::together(host, root, || {
        let f = files(host, root);
        let mut saved = load(&f)?;
        let book = Book::read(host, root)?;
        let base = own.base.as_deref().map(|b| book.of(b)).transpose()?;
        if let Some(base) = base.filter(|b| !b.copies) {
            return Err(ForgeError::new("item_invalid", format!("base {}", base.id)));
        }
        // Its name is always its own, even if it is the same.
        let name = tidy(own.says.name.take().unwrap_or_default());
        let several = own.says.plural.take().map(tidy).filter(|p| !p.is_empty() && *p != plural(&name, book.base));
        own.says = Said { name: Some(name.clone()), plural: several, ..own.says.tidied(base, book.base) };
        if base.is_none() && own.says.text.is_none() {
            own.says.text = Some(String::new());
        }
        checked(&own.says, &Font::load(host, root)?, base, book.base)?;
        let known = saved.own.iter_mut().find(|o| !own.id.is_empty() && o.id == own.id);
        let looked = |o: &Own| o.look.clone().or_else(|| o.base.clone());
        let mut repaint = true;
        match known {
            Some(before) => {
                own.slot = before.slot;
                // What it looks like may have been drawn since: it stays unless it is to look like something else.
                repaint = looked(before) != looked(&own);
                *before = own.clone();
            }
            None => {
                own.id = names::id_of(&name, "OBJETO", |id| saved.own.iter().any(|o| o.id == id));
                own.slot = (0..).find(|n| !saved.own.iter().any(|o| o.slot == *n)).unwrap_or(0);
                if own.slot >= ROOM {
                    return Err(ForgeError::new("items_full", ROOM.to_string()));
                }
                saved.own.push(own.clone());
            }
        }
        store(&f, saved)?;
        if repaint {
            drawings::forget(host, root, &Subject::Item { id: constant(&own.id) })?;
            unpaint(&f, &own.id)?;
            paint(&f, &own)?;
        }
        Ok(own)
    })
}

/// Takes one of the person's own away.
pub fn remove(host: &Host, root: &str, id: &str) -> Result<()> {
    fs::together(host, root, || {
        let f = files(host, root);
        let mut saved = load(&f)?;
        saved.own.retain(|o| o.id != id);
        drawings::forget(host, root, &Subject::Item { id: constant(id) })?;
        store(&f, saved)?;
        unpaint(&f, id)
    })
}

// ---------------------------------------------------------------- writing the engine

fn page(rel: &'static str, text: &str) -> Page {
    Page::new(rel, &without(text, START), START, "item_engine")
}

fn in_numbers(text: &str, own: &[String]) -> Result<String> {
    let mut page = page(NUMBERS, text);
    let at = page.find(0, |l| l.starts_with("ITEMS_COUNT,"))?;
    page.find(at, |l| l.starts_with("ITEM_FIELD_ARROW = ITEMS_COUNT,"))?;
    if !own.is_empty() {
        page.put(at, &own.iter().map(|n| format!("    {n},")).collect::<Vec<_>>());
    }
    Ok(page.text())
}

fn in_info(text: &str) -> Result<String> {
    let mut page = page(INFO, text);
    bring_in(&mut page, FIRST, Some(PARTS), TABLE)?;
    Ok(page.text())
}

/// The engine keeps its items the way Forge knows.
pub fn available(host: &Host, root: &str) -> Result<bool> {
    let f = files(host, root);
    let read = |rel: &str| Ok::<_, ForgeError>(f.maybe(rel)?.and_then(|b| String::from_utf8(b).ok()));
    Ok(match (read(NUMBERS)?, read(INFO)?) {
        (Some(numbers), Some(info)) => in_numbers(&numbers, &[]).is_ok() && in_info(&info).is_ok(),
        _ => false,
    })
}

/// The entry of one that does nothing: it is kept with the important ones, and nobody buys it.
fn inert() -> Vec<Part> {
    let says = [
        ("price", "0"),
        ("importance", "2"),
        ("pocket", "POCKET_KEY_ITEMS"),
        ("type", "ITEM_USE_BAG_MENU"),
        ("fieldUseFunc", "ItemUseOutOfBattle_CannotUse"),
    ];
    says.iter().map(|(field, value)| Part::field(field, value)).collect()
}

/// Writes the items of the project to the engine. Without any, its files go back to being the engine's.
pub fn sync(host: &Host, root: &str) -> Result<()> {
    fs::together(host, root, || {
        let f = files(host, root);
        let saved = load(&f)?;
        let _kept = fs::warm(host, root, &[NUMBERS, INFO, PARTS, TABLE]);
        if saved.changed.is_empty() && saved.own.is_empty() {
            for rel in [NUMBERS, INFO] {
                // An engine without these files has nothing of Forge's to take back.
                if let Some(Ok(now)) = f.maybe(rel)?.map(String::from_utf8) {
                    f.write(rel, without(&now, START).as_bytes())?;
                }
            }
            f.retire(PARTS)?;
            return f.retire(TABLE);
        }
        let (book, font) = (Book::read(host, root)?, Font::load(host, root)?);
        let names = numbered(saved.own.iter().map(|o| (o.slot, o.id.as_str())), "ITEM_");
        let (mut parts, mut table) = (HEAD.to_string(), HEAD.to_string());
        for (id, says) in &saved.changed {
            // One the engine no longer has is left out: nobody can have it.
            if let Ok(of) = book.of(id) {
                let (fields, before) = book.fields(says, id, Some(of), &font)?;
                parts.push_str(&before);
                table.push_str(&again(id, &fields));
            }
        }
        for (slot, name) in names.iter().enumerate() {
            let Some(own) = saved.own.iter().find(|o| o.slot == slot) else {
                table.push_str(&whole(name, &book.row("ITEM_NONE")?.says));
                continue;
            };
            let base = own.base.as_deref().map(|b| book.of(b)).transpose()?;
            let (mut fields, before) = book.fields(&own.says, name, base, &font)?;
            let (picture, colours) = icon(&own.id);
            if f.maybe(&picture)?.is_none() || f.maybe(&colours)?.is_none() {
                paint(&f, own)?;
            }
            let (pic, pal) = (format!("sForgeIcono_{}", own.id), format!("sForgeColores_{}", own.id));
            parts.push_str(&format!(
                "static const u32 {pic}[] = INCGFX_U32(\"{picture}\", \".4bpp.smol\");\n\
                 static const u16 {pal}[] = INCGFX_U16(\"{colours}\", \".gbapal\");\n\n{before}"
            ));
            fields.extend([Part::field("iconPic", pic), Part::field("iconPalette", pal)]);
            let entry = match base {
                Some(base) => with(book.row(&base.id)?, fields),
                None => {
                    fields.extend(inert());
                    fields
                }
            };
            table.push_str(&whole(name, &entry));
        }
        f.write(PARTS, parts.as_bytes())?;
        f.write(TABLE, table.as_bytes())?;
        f.write(NUMBERS, in_numbers(&f.text(NUMBERS)?, &names)?.as_bytes())?;
        f.write(INFO, in_info(&f.text(INFO)?)?.as_bytes())
    })
}

#[cfg(test)]
mod tests;
