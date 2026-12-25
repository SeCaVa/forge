//! Kinds of trainer of the person's own: what the game calls whoever is one of them in a battle, how much money they
//! give and which music they come with, that is the one of a kind the game already has.
//!
//! The engine has them in a list with a name, the money and the ball they throw; the music it works out from the
//! constant of the kind, so one of the person's own goes there by the one it is like.

use crate::error::{ForgeError, Result};
use crate::fsx as fs;
use crate::host::Host;
use crate::kept::Files;
use crate::names;
use crate::page::{self, Page};
use crate::pokemon::odd_letter;
use crate::scene::Font;
use crate::trainers::CLASSES;
use serde::{Deserialize, Serialize};

pub const FORMAT: u32 = 1;
pub const FILE: &str = "forge/clases.json";
/// What their constants begin with.
pub(crate) const PREFIX: &str = "TRAINER_CLASS_FORGE_";
const KIND: &str = "TRAINER_CLASS_";
const LIST: &str = "include/constants/trainers.h";
const MUSIC: &str = "src/pokemon.c";
const CODE: &str = "src/forge_clases.c";
const START: &str =
    "// SeCaVa Forge >>> Las clases de entrenador del proyecto. No lo edites a mano: Forge lo rehace cada vez.";
/// Letters that fit in the engine.
pub const NAME_LENGTH: usize = 12;
/// A trainer has a byte to say which one theirs is, and the engine has more than a hundred.
pub const ROOM: usize = 100;

/// How much they give when they lose.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Money {
    /// Like a child of the first routes.
    Little,
    #[default]
    Normal,
    /// Like the leader of a gym.
    Much,
}

impl Money {
    /// The engine gives four times this for each level of the last Pokémon.
    fn engine(self) -> u8 {
        match self {
            Money::Little => 4,
            Money::Normal => 10,
            Money::Much => 25,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Class {
    /// `TRAINER_CLASS_FORGE_*`. Empty in one that is new.
    #[serde(default)]
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub money: Money,
    /// The one of the game that lends it its music (`TRAINER_CLASS_*`). `None`: the one of any trainer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub like: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Saved {
    #[serde(default)]
    format: u32,
    #[serde(default)]
    classes: Vec<Class>,
}

/// One of them, and the maps where somebody is of it.
#[derive(Debug, Clone, Serialize)]
pub struct Used {
    #[serde(flatten)]
    pub class: Class,
    pub maps: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct View {
    /// This engine has where to put them.
    pub available: bool,
    pub classes: Vec<Used>,
    /// How many more fit, and how many letters its name can have.
    pub room: usize,
    pub name_length: usize,
}

fn files<'a>(host: &'a Host, root: &'a str) -> Files<'a> {
    Files::new(host, root, "class_file")
}

fn load(f: &Files) -> Result<Saved> {
    let saved: Saved = f.own(FILE)?.unwrap_or_default();
    if saved.format > FORMAT {
        return Err(ForgeError::new("project_too_new", FILE));
    }
    Ok(saved)
}

/// It is one of the person's own.
pub(crate) fn is(constant: &str) -> bool {
    constant.starts_with(PREFIX)
}

/// The person's own, for who has to choose one of them.
pub fn list(host: &Host, root: &str) -> Result<Vec<Class>> {
    Ok(load(&files(host, root))?.classes)
}

pub fn view(host: &Host, root: &str) -> Result<View> {
    let f = files(host, root);
    let classes = load(&f)?.classes;
    let ids: Vec<String> = classes.iter().map(|c| c.id.clone()).collect();
    let mut uses = crate::drawings::uses(host, root, &ids)?;
    let texts = [f.maybe(LIST)?, f.maybe(CLASSES)?, f.maybe(MUSIC)?].map(|b| b.and_then(|b| String::from_utf8(b).ok()));
    let any = [Class {
        id: format!("{PREFIX}A"),
        name: "A".into(),
        like: Some("TRAINER_CLASS_B".into()),
        ..Class::default()
    }];
    let available = matches!(&texts, [Some(list), Some(names), Some(music)] if {
        let [list, names, music] = [list, names, music].map(|t| page::without(t, START));
        in_list(&list, &any).is_ok() && in_names(&names, &any).is_ok() && in_music(&music, &any).is_ok()
    });
    Ok(View {
        available,
        room: ROOM - classes.len().min(ROOM),
        name_length: NAME_LENGTH,
        classes: classes.into_iter().map(|c| Used { maps: uses.remove(&c.id).unwrap_or_default(), class: c }).collect(),
    })
}

/// Keeps one: a new one if it has no id. Returns it as it was kept.
pub fn save(host: &Host, root: &str, mut one: Class) -> Result<Class> {
    fs::together(host, root, || {
        let f = files(host, root);
        let mut saved = load(&f)?;
        one.name = one.name.split_whitespace().collect::<Vec<_>>().join(" ");
        match one.name.chars().count() {
            0 => return Err(ForgeError::new("class_name_empty", "")),
            n if n > NAME_LENGTH => return Err(ForgeError::new("class_name_long", format!("{n}/{NAME_LENGTH}"))),
            _ => {}
        }
        if let Some(c) = odd_letter(&Font::load(host, root)?, &one.name, "\\\"{}$") {
            return Err(ForgeError::new("class_letter", c.to_string()));
        }
        if let Some(like) = &one.like {
            let known = f.text(LIST)?.lines().any(|l| l.trim().trim_end_matches(',') == like);
            if is(like) || !like.starts_with(KIND) || !known {
                return Err(ForgeError::new("class_like", like.clone()));
            }
        }
        match saved.classes.iter().position(|c| c.id == one.id) {
            Some(at) => saved.classes[at] = one.clone(),
            None if !one.id.is_empty() => return Err(f.bad(&one.id)),
            None if saved.classes.len() >= ROOM => return Err(ForgeError::new("class_full", ROOM.to_string())),
            None => {
                let taken = |id: &str| saved.classes.iter().any(|c| c.id == format!("{PREFIX}{id}"));
                one.id = format!("{PREFIX}{}", names::id_of(&one.name, "NUEVA", taken));
                saved.classes.push(one.clone());
            }
        }
        store(&f, &mut saved)?;
        Ok(one)
    })
}

/// Takes one away, if nobody is of it.
pub fn remove(host: &Host, root: &str, id: &str) -> Result<()> {
    fs::together(host, root, || {
        let f = files(host, root);
        let mut saved = load(&f)?;
        let at = saved.classes.iter().position(|c| c.id == id).ok_or_else(|| f.bad(id))?;
        if let Some(maps) = crate::drawings::uses(host, root, &[id.to_string()])?.remove(id) {
            return Err(ForgeError::new("class_used", maps.join(", ")));
        }
        saved.classes.remove(at);
        store(&f, &mut saved)
    })
}

fn store(f: &Files, saved: &mut Saved) -> Result<()> {
    if saved.classes.is_empty() {
        f.retire(FILE)?;
    } else {
        saved.format = FORMAT;
        f.write_json(FILE, saved)?;
    }
    write(f, &saved.classes)
}

/// Leaves the engine as the project says.
pub fn sync(host: &Host, root: &str) -> Result<()> {
    fs::together(host, root, || {
        let f = files(host, root);
        let saved = load(&f)?;
        write(&f, &saved.classes)
    })
}

// ---------------------------------------------------------------- in the engine

fn write(f: &Files, all: &[Class]) -> Result<()> {
    type Put = fn(&str, &[Class]) -> Result<String>;
    for (rel, put) in [(LIST, in_list as Put), (CLASSES, in_names), (MUSIC, in_music)] {
        // An engine without one of them only matters if there is something to put in it.
        let Some(bytes) = f.maybe(rel)? else {
            if all.is_empty() {
                continue;
            }
            return Err(ForgeError::new("class_engine", rel));
        };
        let text = String::from_utf8(bytes).map_err(|_| f.bad(rel))?;
        let plain = page::without(&text, START);
        let new = if all.is_empty() { plain } else { put(&plain, all)? };
        f.write(rel, new.as_bytes())?;
    }
    if all.iter().any(|c| c.like.is_some()) {
        f.write(CODE, code(all).as_bytes())
    } else {
        f.retire(CODE)
    }
}

fn in_list(text: &str, all: &[Class]) -> Result<String> {
    let mut page = Page::new(LIST, text, START, "class_engine");
    let end = page.find(0, |l| l == "TRAINER_CLASS_COUNT,")?;
    let rows: Vec<String> = all.iter().map(|c| format!("    {},", c.id)).collect();
    page.put(end, &rows);
    Ok(page.text())
}

const ASK: &str = "enum TrainerClassID ForgeClaseComo(enum TrainerClassID clase);";

/// Their names and their money, and the music when they lose.
fn in_names(text: &str, all: &[Class]) -> Result<String> {
    let mut page = Page::new(CLASSES, text, START, "class_engine");
    if all.iter().any(|c| c.like.is_some()) {
        let won = page.find(0, |l| l.starts_with("static void HandleEndTurn_BattleWon(void)") && !l.ends_with(';'))?;
        let ask = page.find(won, |l| l == "switch (GetTrainerClassFromId(TRAINER_BATTLE_PARAM.opponentA))")?;
        let new =
            page.lines[ask].replacen("(GetTrainerClassFromId(", "(ForgeClaseComo(GetTrainerClassFromId(", 1) + ")";
        page.swap(ask, &[new]);
        page.put(won, &[ASK.to_string()]);
    }
    let table = page.find(0, |l| l.starts_with("const struct TrainerClass gTrainerClasses["))?;
    let open = page.find(table, |l| l == "{")?;
    let row = |c: &Class| format!("    [{}] = {{ _(\"{}\"), {} }},", c.id, c.name, c.money.engine());
    page.put(open + 1, &all.iter().map(row).collect::<Vec<_>>());
    Ok(page.text())
}

/// The music of the battle.
fn in_music(text: &str, all: &[Class]) -> Result<String> {
    if all.iter().all(|c| c.like.is_none()) {
        return Ok(text.to_string());
    }
    let mut page = Page::new(MUSIC, text, START, "class_engine");
    let ask = page.find(0, |l| l == "switch (trainerClass)")?;
    page.put(ask, &["        trainerClass = ForgeClaseComo(trainerClass);".to_string()]);
    // Far from the function that asks: its first line has another one in its place when the battles have own songs.
    let top = page.find(0, |l| l.starts_with("extern ") || l.starts_with("static "))?;
    page.put(top, &[ASK.to_string()]);
    Ok(page.text())
}

fn code(all: &[Class]) -> String {
    let mut out = String::from(
        "// Las clases de entrenador del proyecto. No lo edites a mano: SeCaVa Forge lo rehace cada vez.\n\
         #include \"global.h\"\n#include \"constants/trainers.h\"\n\n",
    );
    out += ASK;
    out += "\n\n// La clase del juego que le presta la música.\n";
    out += "enum TrainerClassID ForgeClaseComo(enum TrainerClassID clase)\n{\n    switch (clase)\n    {\n";
    for c in all {
        if let Some(like) = &c.like {
            out += &format!("    case {}:\n        return {like};\n", c.id);
        }
    }
    out + "    default:\n        return clase;\n    }\n}\n"
}

#[cfg(test)]
mod tests;
