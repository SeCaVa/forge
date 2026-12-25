//! The rules of the game: how hard the rivals are, up to what level one goes with each badge, who gets the
//! experience, whether the machines wear out…
//!
//! The person's choices live in `forge/reglas.json`, and what they leave out stays as the original game has it. Some
//! are settings of the engine, whose line is changed here ([`sync`]); the engine has no setting for the rest, and
//! they go through [`crate::hooks`]. Nothing of it is a mark of the saved game: the rules are the game's, not the
//! player's, and a game already begun goes on with the new ones.

use crate::error::{ForgeError, Result};
use crate::fsx as fs;
use crate::hooks::{self, Needs};
use crate::host::Host;
use crate::kept::Files;
use crate::page::{without, Page};
use crate::project::Game;
use crate::scene;
use serde::{Deserialize, Serialize};

pub const FORMAT: u32 = 1;
pub const FILE: &str = "forge/reglas.json";
const START: &str = "// SeCaVa Forge >>> Reglas de la partida. No lo edites a mano: Forge lo rehace cada vez.";
const BATTLE: &str = "include/config/battle.h";
const CAPS: &str = "include/config/caps.h";
const ITEM: &str = "include/config/item.h";
const WORLD: &str = "include/config/overworld.h";
const POKEMON: &str = "include/config/pokemon.h";
const TOUCHED: [&str; 5] = [BATTLE, CAPS, ITEM, WORLD, POKEMON];
/// The engine's setting for the mark that says the whole team gets experience.
const SHARE_FLAG: &str = "I_EXP_SHARE_FLAG";

/// How many times more a rival's Pokémon can go up or down, in a hundred.
const LEVELS: std::ops::RangeInclusive<i32> = -50..=100;
/// One shiny Pokémon in this many, and the times the game tries again for that.
const SHINY: [(u32, u32); 4] = [(4096, 1), (1024, 7), (512, 15), (128, 63)];
/// The levels of the leaders of each game, with none of its badges, with one… and before the last fight.
const LEADERS: [u32; 9] = [15, 19, 24, 29, 31, 33, 42, 46, 58];
const LEADERS_FRLG: [u32; 9] = [14, 21, 24, 29, 43, 43, 47, 50, 63];

// ---------------------------------------------------------------- model

/// How the rivals choose what to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Wits {
    /// They only leave out what would do nothing.
    Simple,
    /// They look for the move that does the most harm, and switch in time.
    Clever,
    /// They guess what the player is about to do too.
    Expert,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Rivals {
    /// `None`: each one as the game says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wits: Option<Wits>,
    /// They never use an item.
    #[serde(default, skip_serializing_if = "is_no")]
    pub no_items: bool,
    /// How much more level their Pokémon have, in a hundred. Below zero, less.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub level: i32,
}

/// The level nobody goes past.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cap {
    /// With no badge, with one… and with the eight of them. After the League there is none.
    pub levels: [u32; 9],
    /// On reaching it they still get experience, but very little. If not, none.
    #[serde(default)]
    pub little: bool,
}

/// Who gets experience, besides the ones who fight.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Share {
    /// The whole team, from the start.
    Team,
    /// The whole team, while the player has the Exp. Share on: it is used from the bag.
    Item,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Poison {
    /// Until they have one point left.
    UpToOne,
    /// Until they faint.
    Faint,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Speed {
    Fast,
    Fastest,
}

/// The person's choices. What is not here is as in the original game.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Rules {
    #[serde(default)]
    pub format: u32,
    #[serde(default, skip_serializing_if = "Rivals::nothing")]
    pub rivals: Rivals,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cap: Option<Cap>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub share: Option<Share>,
    /// The free mark of the engine that remembers whether the item is on. Forge finds it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub share_flag: Option<String>,
    /// The bag stays shut in the fights with trainers.
    #[serde(default, skip_serializing_if = "is_no")]
    pub no_bag: bool,
    /// The hidden moves are used without anybody who knows them: having the machine is enough.
    #[serde(default, skip_serializing_if = "is_no")]
    pub free_hms: bool,
    /// A hidden move can be forgotten like any other.
    #[serde(default, skip_serializing_if = "is_no")]
    pub forget_hms: bool,
    /// The machines do not wear out.
    #[serde(default, skip_serializing_if = "is_no")]
    pub lasting_machines: bool,
    /// The poison goes on out of the fights.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub poison: Option<Poison>,
    /// One shiny Pokémon in this many.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shiny: Option<u32>,
    /// Nobody runs inside a house.
    #[serde(default, skip_serializing_if = "is_no")]
    pub walk_indoors: bool,
    /// The maps look the same at any hour: they do not get dark at night.
    #[serde(default, skip_serializing_if = "is_no")]
    pub same_light: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speed: Option<Speed>,
    /// The first Pokémon goes behind the hero, or does not. It is kept with the drawings, where it is asked too.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub follow: Option<bool>,
}

fn is_no(on: &bool) -> bool {
    !*on
}

fn is_zero(n: &i32) -> bool {
    *n == 0
}

impl Rivals {
    fn nothing(&self) -> bool {
        *self == Rivals::default()
    }
}

/// What can be asked, by the name each has here.
pub const ASKED: [&str; 15] = [
    "wits",
    "items",
    "level",
    "cap",
    "share",
    "no_bag",
    "free_hms",
    "forget_hms",
    "lasting_machines",
    "poison",
    "shiny",
    "walk_indoors",
    "same_light",
    "speed",
    "follow",
];

#[derive(Debug, Clone, Default, Serialize)]
pub struct View {
    pub rules: Rules,
    /// The ones this engine has, out of [`ASKED`].
    pub available: Vec<&'static str>,
    /// The levels of the leaders of the game, as they came.
    pub leaders: Vec<u32>,
    /// One shiny in how many: what there is to choose from.
    pub shinies: Vec<u32>,
    /// Whether the first Pokémon goes behind the hero in the engine as it came.
    pub follows: bool,
}

// ---------------------------------------------------------------- the settings of the engine

/// A setting and what is put in it.
type Setting = (&'static str, &'static str, String);

impl Rules {
    fn nothing(&self) -> bool {
        Rules { format: 0, ..self.clone() } == Rules::default()
    }

    /// The settings that change.
    fn settings(&self) -> Vec<Setting> {
        let mut out: Vec<Setting> = Vec::new();
        let mut put = |rel, name, value: &str| out.push((rel, name, value.to_string()));
        if let Some(speed) = self.speed {
            put(BATTLE, "B_FAST_INTRO_NO_SLIDE", "TRUE");
            put(BATTLE, "B_WAIT_TIME_MULTIPLIER", if speed == Speed::Fast { "8" } else { "4" });
        }
        if let Some(cap) = &self.cap {
            put(CAPS, "B_EXP_CAP_TYPE", if cap.little { "EXP_CAP_SOFT" } else { "EXP_CAP_HARD" });
            // The engine wants to know there is a list. Which one it is, it is told in its code.
            put(CAPS, "B_LEVEL_CAP_TYPE", "LEVEL_CAP_FLAG_LIST");
            put(CAPS, "B_RARE_CANDY_CAP", "TRUE");
        }
        if let (Some(Share::Item), Some(flag)) = (self.share, &self.share_flag) {
            put(ITEM, SHARE_FLAG, flag);
            put(ITEM, "I_EXP_SHARE_ITEM", "GEN_6");
        }
        if self.lasting_machines {
            put(ITEM, "I_REUSABLE_TMS", "TRUE");
        }
        if self.walk_indoors {
            put(WORLD, "OW_RUNNING_INDOORS", "GEN_3");
        }
        if self.same_light {
            put(WORLD, "OW_ENABLE_DNS", "FALSE");
        }
        if let Some(poison) = self.poison {
            put(WORLD, "OW_POISON_DAMAGE", if poison == Poison::Faint { "GEN_3" } else { "GEN_4" });
        }
        if self.forget_hms {
            put(POKEMON, "P_CAN_FORGET_HIDDEN_MOVE", "TRUE");
        }
        out
    }

    /// What the engine's changed lines read (see [`crate::hooks`]). Every name is always there: with nothing chosen,
    /// it says what the engine said.
    pub(crate) fn header(&self) -> String {
        let mut s = String::new();
        let mut put = |name: &str, value: &str| s.push_str(&format!("#define {name} {value}\n"));
        put(
            "FORGE_CONTRARIOS_PIENSAN(suyas)",
            match self.rivals.wits {
                None => "(suyas)",
                Some(Wits::Simple) => "((void)(suyas), AI_FLAG_CHECK_BAD_MOVE)",
                Some(Wits::Clever) => "((suyas) | AI_FLAG_SMART_TRAINER)",
                Some(Wits::Expert) => "((suyas) | AI_FLAG_SMART_TRAINER | AI_FLAG_PREDICTION)",
            },
        );
        put("FORGE_CONTRARIOS_OBJETOS", if self.rivals.no_items { "FALSE" } else { "TRUE" });
        let level = match self.rivals.level {
            0 => "(nivel)".to_string(),
            // To the nearest one, and always one a Pokémon can have.
            more => format!("min(max(((nivel) * {} + 50) / 100, 1), MAX_LEVEL)", 100 + more),
        };
        put("FORGE_CONTRARIOS_NIVEL(nivel)", &level);
        put("FORGE_TOPE", if self.cap.is_some() { "1" } else { "0" });
        if let Some(cap) = &self.cap {
            let levels = cap.levels.map(|n| n.to_string()).join(", ");
            put("FORGE_TOPE_NIVELES", &format!("{{{levels}}}"));
        }
        put("FORGE_EXP_EQUIPO", if self.share == Some(Share::Team) { "TRUE" } else { "FALSE" });
        let tries = self.shiny.and_then(|n| SHINY.iter().find(|(one_in, _)| *one_in == n)).map_or(0, |(_, t)| *t);
        put("FORGE_VARIOCOLOR_INTENTOS", &tries.to_string());
        put("FORGE_MOCHILA(regla)", if self.no_bag { "((void)(regla), NO_BAG_AGAINST_TRAINER)" } else { "(regla)" });
        s.push_str(if self.free_hms {
            "struct Pokemon;\nbool8 ForgeSabeMO(struct Pokemon *mon, u32 movimiento);\nvoid ForgeAnadeMO(struct Pokemon *mon, u8 *acciones, u8 *cuantas, u32 primera);\n#define FORGE_SABE_MO(mon, movimiento) ForgeSabeMO(mon, movimiento)\n#define FORGE_ANADE_MO(mon, acciones, cuantas, primera) ForgeAnadeMO(mon, acciones, cuantas, primera)\n"
        } else {
            "#define FORGE_SABE_MO(mon, movimiento) MonKnowsMove(mon, movimiento)\n#define FORGE_ANADE_MO(mon, acciones, cuantas, primera)\n"
        });
        s
    }

    pub(crate) fn wants(&self, needs: Needs) -> bool {
        match needs {
            Needs::RivalWits => self.rivals.wits.is_some(),
            Needs::RivalItems => self.rivals.no_items,
            Needs::RivalLevel => self.rivals.level != 0,
            Needs::Cap => self.cap.is_some(),
            Needs::ShareTeam => self.share == Some(Share::Team),
            Needs::Shiny => self.shiny.is_some(),
            Needs::NoBag => self.no_bag,
            Needs::FreeHms => self.free_hms,
            _ => false,
        }
    }

    /// What it has of each thing that is asked.
    fn asks(&self) -> Vec<&'static str> {
        let said = [
            self.rivals.wits.is_some(),
            self.rivals.no_items,
            self.rivals.level != 0,
            self.cap.is_some(),
            self.share.is_some(),
            self.no_bag,
            self.free_hms,
            self.forget_hms,
            self.lasting_machines,
            self.poison.is_some(),
            self.shiny.is_some(),
            self.walk_indoors,
            self.same_light,
            self.speed.is_some(),
            self.follow.is_some(),
        ];
        ASKED.into_iter().zip(said).filter(|(_, on)| *on).map(|(name, _)| name).collect()
    }

    /// What is wrong with it: a key under `datos.rules.issue.*`.
    fn problem(&self) -> Option<&'static str> {
        if !LEVELS.contains(&self.rivals.level) {
            return Some("level");
        }
        if let Some(cap) = &self.cap {
            if cap.levels.iter().any(|n| !(2..=100).contains(n)) {
                return Some("cap_level");
            }
            // With a badge more nobody can do less than before.
            if cap.levels.windows(2).any(|w| w[0] > w[1]) {
                return Some("cap_order");
            }
        }
        if self.shiny.is_some_and(|n| !SHINY.iter().any(|(one_in, _)| *one_in == n)) {
            return Some("shiny");
        }
        None
    }
}

/// A file of settings of the engine as it was before the rules of the project.
pub(crate) fn as_it_came(text: &str) -> String {
    without(text, START)
}

/// `#define NAME value` with whatever goes between them.
fn is_setting(line: &str, name: &str) -> bool {
    let rest = line.strip_prefix("#define ").and_then(|l| l.trim_start().strip_prefix(name));
    rest.is_some_and(|r| r.starts_with([' ', '\t']))
}

/// A file of settings with the ones of the person's in place of the engine's.
fn in_settings(rel: &'static str, text: &str, settings: &[Setting]) -> Result<String> {
    let mut page = Page::new(rel, &without(text, START), START, "rules_engine");
    for (_, name, value) in settings.iter().filter(|(of, ..)| *of == rel) {
        let at = page.find(0, |l| is_setting(l, name))?;
        page.swap(at, &[format!("#define {name} {value}")]);
    }
    Ok(page.text())
}

// ---------------------------------------------------------------- the project

fn files<'a>(host: &'a Host, root: &'a str) -> Files<'a> {
    Files::new(host, root, "rules_file")
}

/// The rules as they are kept, without the one that goes with the drawings.
fn kept(f: &Files) -> Result<Rules> {
    let rules: Rules = f.own(FILE)?.unwrap_or_default();
    if rules.format > FORMAT {
        return Err(ForgeError::new("project_too_new", FILE));
    }
    Ok(rules)
}

/// The rules of the project.
pub fn load(host: &Host, root: &str) -> Result<Rules> {
    let mut rules = kept(&files(host, root))?;
    rules.follow = crate::drawings::following(host, root)?.filter(|(now, engine)| now != engine).map(|(now, _)| now);
    Ok(rules)
}

/// The mark the engine has in use because of the rules. Nobody else can have it.
pub(crate) fn flag(host: &Host, root: &str) -> Result<Option<String>> {
    Ok(kept(&files(host, root))?.share_flag)
}

/// What each thing that is asked needs of the engine.
fn needs(name: &str) -> (Vec<&'static str>, Vec<Needs>) {
    // The same as the person would choose: the settings it touches are the ones it needs.
    let mut one = Rules::default();
    match name {
        "wits" => one.rivals.wits = Some(Wits::Clever),
        "items" => one.rivals.no_items = true,
        "level" => one.rivals.level = 10,
        "cap" => one.cap = Some(Cap { levels: LEADERS, little: false }),
        "share" => (one.share, one.share_flag) = (Some(Share::Item), Some("0".into())),
        "no_bag" => one.no_bag = true,
        "free_hms" => one.free_hms = true,
        "forget_hms" => one.forget_hms = true,
        "lasting_machines" => one.lasting_machines = true,
        "poison" => one.poison = Some(Poison::Faint),
        "shiny" => one.shiny = Some(SHINY[0].0),
        "walk_indoors" => one.walk_indoors = true,
        "same_light" => one.same_light = true,
        "speed" => one.speed = Some(Speed::Fast),
        _ => {}
    }
    let mut code: Vec<Needs> = Needs::RULES.into_iter().filter(|n| one.wants(*n)).collect();
    if name == "share" {
        code.push(Needs::ShareTeam);
    }
    (one.settings().iter().map(|(_, name, _)| *name).collect(), code)
}

fn available(host: &Host, root: &str, follows: bool) -> Result<Vec<&'static str>> {
    let f = files(host, root);
    let _kept = fs::warm(host, root, &TOUCHED);
    let mut settings = String::new();
    for rel in TOUCHED {
        if let Some(Ok(text)) = f.maybe(rel)?.map(String::from_utf8) {
            settings.push_str(&text);
        }
    }
    let mut out = Vec::new();
    for name in ASKED {
        let (names, code) = needs(name);
        let there = |name: &&str| settings.lines().any(|l| is_setting(l.trim(), name));
        let ok = if name == "follow" { follows } else { names.iter().all(there) && hooks::fits(host, root, &code)? };
        if ok {
            out.push(name);
        }
    }
    Ok(out)
}

/// The rules of the project and what can be asked in its engine.
pub fn view(host: &Host, root: &str, game: Game) -> Result<View> {
    let follow = crate::drawings::following(host, root)?;
    let leaders = if game == Game::Firered { LEADERS_FRLG } else { LEADERS };
    Ok(View {
        rules: load(host, root)?,
        available: available(host, root, follow.is_some())?,
        leaders: leaders.to_vec(),
        shinies: SHINY.iter().map(|(one_in, _)| *one_in).collect(),
        follows: follow.is_some_and(|(_, engine)| engine),
    })
}

/// Keeps the person's choices. Returns them as they are kept.
pub fn save(host: &Host, root: &str, game: Game, mut rules: Rules) -> Result<Rules> {
    if rules.asks().is_empty() && !load(host, root)?.asks().is_empty() {
        // All of theirs go at once. They have said that they want it: if no copy can be made, the list of them says why.
        let _ = crate::copies::before(host, root, crate::copies::RULES);
    }
    fs::together(host, root, || {
        if let Some(code) = rules.problem() {
            return Err(ForgeError::new("rules_bad", code));
        }
        let f = files(host, root);
        let before = kept(&f)?;
        let follow = crate::drawings::following(host, root)?;
        let there = available(host, root, follow.is_some())?;
        if let Some(name) = rules.asks().into_iter().find(|name| !there.contains(name)) {
            return Err(ForgeError::new("rules_engine", name));
        }
        rules.format = FORMAT;
        // The mark is found once: with another, a game already begun would forget whether the item was on.
        rules.share_flag = before.share_flag;
        if rules.share == Some(Share::Item) && rules.share_flag.is_none() {
            let free = scene::spare_flag(host, root, game)?;
            rules.share_flag = Some(free.ok_or_else(|| ForgeError::new("rules_full", ""))?);
        }
        if let Some((now, engine)) = follow {
            let wanted = rules.follow.unwrap_or(engine);
            if wanted != now {
                crate::drawings::follow(host, root, wanted)?;
            }
            rules.follow = Some(wanted).filter(|on| *on != engine);
        }
        f.write_json(FILE, &Rules { follow: None, ..rules.clone() })?;
        Ok(rules)
    })
}

/// Writes the settings of the project to the engine. Without any, its files go back to being the engine's. Returns
/// the rules, for the ones that go through [`crate::hooks`].
pub fn sync(host: &Host, root: &str) -> Result<Rules> {
    fs::together(host, root, || {
        let f = files(host, root);
        let rules = kept(&f)?;
        let settings = rules.settings();
        let _kept = fs::warm(host, root, &TOUCHED);
        for rel in TOUCHED {
            match f.maybe(rel)?.map(String::from_utf8) {
                Some(Ok(now)) => f.write(rel, in_settings(rel, &now, &settings)?.as_bytes())?,
                // An engine without the file has nothing of Forge's to take back.
                _ if rules.nothing() => {}
                _ => return Err(ForgeError::new("rules_engine", rel)),
            }
        }
        Ok(rules)
    })
}

/// What [`crate::hooks::RULES_FILE`] holds: the hidden moves without anybody who knows them.
pub(crate) const CODE: &str = r#"// Generado por SeCaVa Forge. No lo edites a mano: se rehace en cada compilación.
// Las reglas de la partida que el motor no hace por sí solo.
#include "global.h"
#include "field_move.h"
#include "item.h"
#include "party_menu.h"
#include "pokemon.h"
#include "start_menu.h"
#include "forge.h"
#include "constants/items.h"
#include "constants/moves.h"
#include "constants/pokemon.h"

// Un Pokémon puede usar una MO si la sabe o si quien juega la lleva en la mochila. Un huevo, nunca.
bool8 ForgeSabeMO(struct Pokemon *mon, u32 movimiento)
{
    u32 objeto;

    if (MonKnowsMove(mon, movimiento))
        return TRUE;
    if (GetMonData(mon, MON_DATA_IS_EGG))
        return FALSE;
    objeto = GetTMHMItemIdFromMoveId(movimiento);
    return objeto >= ITEM_HM01 && objeto <= ITEM_HM08 && CheckBagHasItem(objeto, 1);
}

// Las dos que solo se usan desde el menú del equipo: volar e iluminar una cueva. En el menú caben ocho cosas, y
// después de estas van otras tres.
void ForgeAnadeMO(struct Pokemon *mon, u8 *acciones, u8 *cuantas, u32 primera)
{
    static const u8 sDelMenu[] = {FIELD_MOVE_FLY, FIELD_MOVE_FLASH};
    u32 i;

    if (GetMonData(mon, MON_DATA_IS_EGG))
        return;
    for (i = 0; i < ARRAY_COUNT(sDelMenu) && *cuantas < 5; i++)
    {
        u32 movimiento = FieldMove_GetMoveId(sDelMenu[i]);

        if (FieldMove_IsVisible(sDelMenu[i]) && !MonKnowsMove(mon, movimiento) && ForgeSabeMO(mon, movimiento))
            AppendToList(acciones, cuantas, primera + sDelMenu[i]);
    }
}
"#;

#[cfg(test)]
pub(crate) mod tests;
