//! The trainers the game comes with, in the engine's own file of trainers.
//!
//! Each is a stretch of that file: who they are and, after a blank line each, their Pokémon. Forge changes only the
//! lines that say what the person has changed and leaves the rest: what the engine can say of a trainer is much more
//! than what is asked here.

use crate::error::{ForgeError, Result};
use crate::gamedata::GameData;
use crate::scene::Font;
use crate::trainers::{self, constant_of, Kit, Skill, NAME_LENGTH, TEAM};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::ops::Range;

/// Things a trainer can carry to use in a battle, and moves of a Pokémon.
pub(super) const ITEMS: usize = 4;
pub(super) const MOVES: usize = 4;
/// What comes before the trainers of the person's own, at the end of the file.
const OURS: &str = "/* SeCaVa Forge >>>";

/// A trainer of the game, as Forge shows and changes them.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct Trainer {
    pub name: String,
    /// Picture in battle (`TRAINER_PIC_*`).
    pub pic: String,
    /// What the game calls them (`TRAINER_CLASS_*`).
    pub class: String,
    /// How well they fight. `None`: as the game has it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skill: Option<Skill>,
    /// What they carry to heal their Pokémon in the middle of the battle.
    #[serde(default)]
    pub items: Vec<String>,
    pub team: Vec<Mon>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct Mon {
    pub species: String,
    pub level: u32,
    /// What it holds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item: Option<String>,
    /// Empty: the last ones it learns by its level.
    #[serde(default)]
    pub moves: Vec<String>,
}

/// The constant the engine's tool makes of a name: it forgets the apostrophes and the dots, and takes any other
/// letter that is not one for a space.
fn constant(prefix: &str, name: &str) -> String {
    let whole = |v: &str| v.strip_prefix(prefix).is_some_and(|r| r.starts_with('_'));
    if whole(name.trim()) {
        return name.trim().to_string();
    }
    let mut out = format!("{prefix}_");
    for c in name.trim().chars() {
        match c {
            c if c.is_ascii_alphanumeric() => out.push(c.to_ascii_uppercase()),
            '\'' | '’' | '%' => {}
            'é' | 'É' => out.push('E'),
            '♂' | '♀' => {
                if !out.ends_with('_') {
                    out.push('_');
                }
                out.push(if c == '♂' { 'M' } else { 'F' });
            }
            _ if out.ends_with('_') => {}
            _ => out.push('_'),
        }
    }
    out.trim_end_matches('_').to_string()
}

/// Where each trainer of the game is in the file, without the blank lines that come after.
pub(super) fn blocks(text: &str) -> Vec<(String, Range<usize>)> {
    let end = text.find(OURS).unwrap_or(text.len());
    let mut out: Vec<(String, Range<usize>)> = Vec::new();
    let mut at = 0;
    for line in text[..end].split_inclusive('\n') {
        if let Some(id) = line.trim().strip_prefix("=== ").and_then(|r| r.strip_suffix(" ===")) {
            out.push((id.trim().to_string(), at..at));
        }
        at += line.len();
        if let Some((_, range)) = out.last_mut().filter(|_| !line.trim().is_empty()) {
            range.end = at;
        }
    }
    out
}

/// The stretches of a trainer between blank lines, line by line: first who they are, then each Pokémon.
fn stretches(raw: &str) -> Vec<Vec<&str>> {
    let mut out: Vec<Vec<&str>> = vec![Vec::new()];
    for line in raw.lines() {
        if !line.trim().is_empty() {
            out.last_mut().expect("never empty").push(line);
        } else if !out.last().is_some_and(Vec::is_empty) {
            out.push(Vec::new());
        }
    }
    out.retain(|s| !s.is_empty());
    out
}

fn field<'a>(lines: &[&'a str], key: &str) -> Option<&'a str> {
    lines.iter().find_map(|l| Some(l.trim().strip_prefix(key)?.strip_prefix(':')?.trim()))
}

fn mon(lines: &[&str]) -> Option<Mon> {
    let (who, item) = match lines.first()?.split_once('@') {
        Some((who, item)) => (who.trim(), Some(constant("ITEM", item))),
        None => (lines[0].trim(), None),
    };
    // «Nick (Species) (F)»: what it is called and which one it is go before and between brackets.
    let who = who.strip_suffix("(M)").or(who.strip_suffix("(F)")).unwrap_or(who).trim();
    let who = who.rsplit_once('(').map_or(who, |(_, who)| who.trim_end_matches(')'));
    Some(Mon {
        species: constant("SPECIES", who),
        level: field(lines, "Level").and_then(|v| v.parse().ok()).unwrap_or(100),
        item,
        moves: lines.iter().filter_map(|l| l.trim().strip_prefix("- ")).map(|m| constant("MOVE", m)).collect(),
    })
}

pub(super) fn parse(raw: &str) -> Trainer {
    let all = stretches(raw);
    let head = all.first().cloned().unwrap_or_default();
    let of = |key, prefix| field(&head, key).filter(|v| !v.is_empty()).map(|v| constant_of(prefix, v));
    let items = field(&head, "Items").unwrap_or_default();
    Trainer {
        name: field(&head, "Name").unwrap_or_default().to_string(),
        pic: of("Pic", "TRAINER_PIC").unwrap_or_default(),
        class: of("Class", "TRAINER_CLASS").unwrap_or_default(),
        skill: None,
        items: items.split('/').filter(|i| !i.trim().is_empty()).map(|i| constant("ITEM", i)).collect(),
        team: all.iter().skip(1).filter_map(|s| mon(s)).collect(),
    }
}

/// Whether two trainers are fought at once, or one with two Pokémon out.
pub(super) fn is_double(raw: &str) -> bool {
    stretches(raw).first().and_then(|head| field(head, "Double Battle")).is_some_and(|v| v == "Yes")
}

/// The trainer's stretch of the file with what the person wants. What is as it was keeps its letters.
pub(super) fn made(was: &str, wanted: &Trainer, kit: &Kit) -> String {
    let game = parse(was);
    if game == *wanted {
        return was.to_string();
    }
    let nl = if was.contains("\r\n") { "\r\n" } else { "\n" };
    let all = stretches(was);
    let mut out: Vec<String> = Vec::new();
    let pic = kit.pics.iter().find(|p| p.id == wanted.pic).filter(|_| wanted.pic != game.pic);
    let line = |key: &str, now: Option<String>, changed: bool, l: &str, out: &mut Vec<String>| {
        if changed {
            out.extend(now.map(|v| format!("{key}: {v}")));
        } else {
            out.push(l.to_string());
        }
    };
    let engine = wanted.skill.map(|s| s.engine());
    for l in all.first().into_iter().flatten() {
        let key = l.split(':').next().unwrap_or_default().trim();
        // The music and who the trainer is go with the picture.
        let (now, changed) = match key {
            "Name" => (Some(wanted.name.trim().to_string()), wanted.name.trim() != game.name),
            "Class" => (Some(wanted.class.clone()), wanted.class != game.class),
            "Pic" => (Some(wanted.pic.clone()), wanted.pic != game.pic),
            "Gender" => (pic.and_then(|p| p.gender.clone()), pic.is_some_and(|p| p.gender.is_some())),
            "Music" => (pic.and_then(|p| p.music.clone()), pic.is_some_and(|p| p.music.is_some())),
            "AI" => (engine.map(|e| e.0.to_string()), engine.is_some()),
            "Items" => (Some(wanted.items.join(" / ")).filter(|i| !i.is_empty()), wanted.items != game.items),
            _ => (None, false),
        };
        line(key, now, changed, l, &mut out);
    }
    let has = |key: &str| all.first().is_some_and(|head| field(head, key).is_some());
    if !has("Items") && !wanted.items.is_empty() {
        out.push(format!("Items: {}", wanted.items.join(" / ")));
    }
    if let Some((ai, _)) = engine.filter(|_| !has("AI")) {
        out.push(format!("AI: {ai}"));
    }
    let mut left: Vec<Option<&Vec<&str>>> = all.iter().skip(1).map(Some).collect();
    for (i, m) in wanted.team.iter().enumerate() {
        // The one it was: the same one if it is still in the team, whatever place it has now.
        let same = |n: &usize| left.get(*n).is_some_and(Option::is_some) && game.team.get(*n) == Some(m);
        let from = Some(i).filter(same).or_else(|| (0..left.len()).find(same));
        // Of the one it takes the place of, what is not asked here stays.
        let kin = || Some(i).filter(|n| game.team.get(*n).is_some_and(|g| g.species == m.species));
        let whole = from.is_some();
        let lines = from.or_else(kin).and_then(|n| left[n].take());
        out.push(String::new());
        if let Some(lines) = lines.filter(|_| whole && engine.is_none()) {
            out.extend(lines.iter().map(|l| l.to_string()));
            continue;
        }
        let ivs = match engine {
            Some((_, n)) => Some(format!("IVs: {n} HP / {n} Atk / {n} Def / {n} SpA / {n} SpD / {n} Spe")),
            // A new one is as good as the others.
            None => all.iter().skip(1).flatten().rfind(|l| l.trim().starts_with("IVs:")).map(|l| l.to_string()),
        };
        write_mon(m, lines.map(Vec::as_slice), ivs, engine.is_some(), &mut out);
    }
    out.join(nl) + nl
}

fn write_mon(m: &Mon, was: Option<&[&str]>, ivs: Option<String>, all_ivs: bool, out: &mut Vec<String>) {
    let item = m.item.as_ref().map(|i| format!(" @ {i}")).unwrap_or_default();
    let old = was.unwrap_or_default();
    let same = was.and_then(mon).is_some_and(|w| w.species == m.species && w.item == m.item);
    out.push(if same { old[0].to_string() } else { format!("{}{item}", m.species) });
    out.push(format!("Level: {}", m.level));
    let own = field(old, "IVs").is_some() && !all_ivs;
    out.extend(ivs.filter(|_| !own));
    let skip = |l: &str| {
        let l = l.trim();
        l.starts_with("Level:") || l.starts_with("- ") || (l.starts_with("IVs:") && !own)
    };
    out.extend(old.iter().skip(1).filter(|l| !skip(l)).map(|l| l.to_string()));
    let known = |l: &&&str| l.trim().strip_prefix("- ").map(|m| constant("MOVE", m));
    out.extend(m.moves.iter().map(|m| match old.iter().find(|l| known(l).as_ref() == Some(m)) {
        Some(l) => l.to_string(),
        None => format!("- {m}"),
    }));
}

/// What has two names in the engine, one of them only for whoever writes it: a Pokémon with several shapes called by
/// none of them, a move or a thing by its old name. Each with the one it can be chosen by.
pub(super) type Names = HashMap<String, String>;

/// The files that say it.
pub(super) const NAMES: [&str; 3] =
    ["include/constants/species.h", "include/constants/moves.h", "include/constants/items.h"];

/// The second names of a file of constants: `MOVE_FAINT_ATTACK = MOVE_FEINT_ATTACK`.
pub(super) fn second_names(text: &str) -> impl Iterator<Item = (String, String)> + '_ {
    text.lines().filter_map(|l| {
        let l = l.trim().trim_start_matches("#define").trim_start();
        let (name, real) = l.split_once([' ', '='])?;
        let real = real.trim_start_matches([' ', '=']).split([',', ' ', '/']).next()?;
        let kind = ["SPECIES_", "MOVE_", "ITEM_"].into_iter().find(|k| name.starts_with(k))?;
        real.starts_with(kind).then(|| (name.to_string(), real.to_string()))
    })
}

fn each_name(t: &mut Trainer) -> impl Iterator<Item = &mut String> {
    let team = t.team.iter_mut().flat_map(|m| m.item.iter_mut().chain([&mut m.species]).chain(&mut m.moves));
    t.items.iter_mut().chain(team)
}

/// The trainer with everything by the name it can be chosen by.
pub(super) fn known_by(mut t: Trainer, names: &Names) -> Trainer {
    each_name(&mut t).for_each(|n| *n = names.get(n).unwrap_or(n).clone());
    t
}

/// The other way about: what the game had is called what the game called it.
pub(super) fn as_called(mut t: Trainer, was: &str, names: &Names) -> Trainer {
    let mut game = parse(was);
    let theirs: Names = each_name(&mut game).filter_map(|n| Some((names.get(n)?.clone(), n.clone()))).collect();
    each_name(&mut t).for_each(|n| *n = theirs.get(n).unwrap_or(n).clone());
    t
}

/// Something of a trainer the person has to fix: a key under `base.issue.*` and what it is about.
pub(super) fn problems(
    t: &Trainer,
    game: &Trainer,
    double: bool,
    known: &Known,
) -> Result<Vec<(&'static str, String)>> {
    // What the person's own trainers have to be, the game's do too. A shape of its own, so that the two can grow apart.
    let fighter = serde_json::json!({
        "name": t.name, "pic": t.pic, "class": t.class,
        "team": t.team.iter().map(|m| serde_json::json!({"species": m.species, "level": m.level})).collect::<Vec<_>>(),
    });
    let mut out = trainers::problems(&serde_json::from_value(fighter)?, known.font, &known.data.species, known.kit);
    // The game itself has some things nobody can choose: left as they were, they are right.
    out.retain(|(code, _)| match *code {
        "fighter_name_empty" | "fighter_name_long" | "fighter_name_char" => t.name != game.name,
        "fighter_pic_unknown" => t.pic != game.pic,
        "fighter_class_unknown" => t.class != game.class,
        _ => true,
    });
    let of_game = |s: &str| game.team.iter().any(|m| m.species == s);
    out.retain(|(code, what)| *code != "species_unknown" || !of_game(what));
    if double && t.team.len() < 2 {
        out.push(("double_team", t.team.len().to_string()));
    }
    if t.items.len() > ITEMS {
        out.push(("many_items", format!("{}/{ITEMS}", t.items.len())));
    }
    let held = game.team.iter().filter_map(|m| m.item.as_ref());
    let theirs: HashSet<&String> = game.items.iter().chain(held).collect();
    let item = |i: &&String| !theirs.contains(i) && !known.data.items.iter().any(|c| c.id == **i);
    let carried = t.items.iter().chain(t.team.iter().filter_map(|m| m.item.as_ref()));
    out.extend(carried.filter(item).map(|i| ("item_unknown", i.clone())));
    for m in &t.team {
        if m.moves.len() > MOVES {
            out.push(("many_moves", format!("{}/{MOVES}", m.moves.len())));
        }
        let old = |id: &String| game.team.iter().any(|g| g.moves.contains(id));
        let strange = m.moves.iter().filter(|id| !known.moves.contains(id.as_str()) && !old(id));
        out.extend(strange.map(|id| ("move_unknown", id.clone())));
        let twice = m.moves.iter().enumerate().find(|(i, id)| m.moves[..*i].contains(id));
        out.extend(twice.map(|(_, id)| ("move_twice", id.clone())));
    }
    Ok(out)
}

/// What there is in the project to make a trainer with.
pub(super) struct Known<'a> {
    pub font: &'a Font,
    pub data: &'a GameData,
    pub kit: &'a Kit,
    pub moves: HashSet<&'a str>,
}

/// Which time each trainer that battles again and again is met: 1 is the first of the ones after the first battle.
pub(super) fn rematches(battle_setup: &str) -> HashMap<String, (String, u32)> {
    let mut out = HashMap::new();
    for line in battle_setup.lines() {
        let Some((_, row)) = line.split_once("REMATCH(").filter(|(before, _)| before.trim_start().starts_with('['))
        else {
            continue;
        };
        let mut row: Vec<&str> = row.split([',', ')']).map(str::trim).filter(|w| w.starts_with("TRAINER_")).collect();
        row.dedup();
        for (n, id) in row.iter().enumerate().skip(1) {
            out.entry(id.to_string()).or_insert((row[0].to_string(), n as u32));
        }
    }
    out
}

/// The ones who are called what the player has called their rival: their own name is never seen.
pub(super) fn named_by_player(class: &str) -> bool {
    ["TRAINER_CLASS_RIVAL_EARLY_FRLG", "TRAINER_CLASS_RIVAL_LATE_FRLG", "TRAINER_CLASS_CHAMPION_FRLG"].contains(&class)
}

/// The limits of the screens.
pub(super) fn limits() -> (usize, usize, usize, usize) {
    (NAME_LENGTH, TEAM, ITEMS, MOVES)
}

pub(super) fn gone(id: &str) -> ForgeError {
    ForgeError::new("base_trainer_gone", id)
}
