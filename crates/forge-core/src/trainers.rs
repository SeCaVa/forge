//! Trainers the person makes for their story.
//!
//! Someone standing on a map can challenge the player (see [`crate::scene::Does::Battle`]). Their trainer is written
//! to the engine the way the engine writes its own: a block in the file of trainers and a number in the list of
//! opponents. Both are rebuilt from the project's people every time, and a project without trainers of its own gets
//! the engine's two files back exactly as they came.
//!
//! The game remembers who is beaten with a mark for each number, and keeps marks for a few trainers more than it has.
//! Making room for others there would move everything the saved game keeps after them, so a saved game of before would
//! be read wrong. The trainers that come after the last of those marks are given one each of the ones the game does
//! not use, the way the story's are (see [`crate::scene::Names`]), and the engine asks Forge which one it is (see
//! [`crate::hooks`]).

use crate::drawings::{is_own, New};
use crate::error::{ForgeError, Result};
use crate::fsx as fs;
use crate::gamedata::{read_text, Choice};
use crate::host::Host;
use crate::names;
use crate::project::{Base, Game};
use crate::scene::{Does, MapScenes};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;

pub const FORMAT: u32 = 1;
/// Which number each trainer has, so that adding one does not renumber the rest.
pub const SLOTS_FILE: &str = "forge/entrenadores.json";
/// Letters of a trainer's name in battle.
pub const NAME_LENGTH: usize = 10;
/// Pokémon a trainer can carry.
pub const TEAM: usize = 6;
/// How far a trainer can see the player coming, in tiles.
pub const MAX_SIGHT: u32 = 7;

const PREFIX: &str = "TRAINER_FORGE_";
pub(crate) const PICS: &str = "src/data/graphics/trainers.h";
pub(crate) const CLASSES: &str = "src/battle_main.c";
const START: &str = "SeCaVa Forge >>> entrenadores propios. No lo edites a mano: Forge lo rehace cada vez.";
const END: &str = "SeCaVa Forge <<<";
const ORIGINAL: &str = "// original: ";
/// Letters that mean something to the tools that read the file of trainers.
const NOT_IN_NAMES: &str = "\\/*#={}'\"@()|:;";

/// The numbers of the ones who fight on the player's side start after the last mark for a trainer. They have no mark,
/// so with trainers past the marks they start after the last trainer.
const PARTNERS_FILE: &str = "include/constants/opponents.h";
const PARTNERS: [&str; 2] = [
    "#define TRAINER_PARTNER(partner)           (MAX_TRAINERS_COUNT + partner)",
    "#define TRAINER_PARTNER(partner)           (TRAINERS_COUNT + partner)",
];

/// Where a game keeps its trainers.
struct Files {
    party: &'static str,
    header: &'static str,
    count: &'static str,
    max: &'static str,
}

fn files(game: Game) -> Files {
    match game {
        Game::Emerald => Files {
            party: "src/data/trainers.party",
            header: "include/constants/opponents.h",
            count: "TRAINERS_COUNT_EMERALD",
            max: "MAX_TRAINERS_COUNT_EMERALD",
        },
        Game::Firered => Files {
            party: "src/data/trainers_frlg.party",
            header: "include/constants/opponents_frlg.h",
            count: "TRAINERS_COUNT_FRLG",
            max: "MAX_TRAINERS_COUNT_FRLG",
        },
    }
}

/// The file with the trainers of `game`.
pub(crate) fn party_file(game: Game) -> &'static str {
    files(game).party
}

// ---------------------------------------------------------------- model

/// A trainer of the person's own.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Fighter {
    /// Name shown in battle, up to [`NAME_LENGTH`] letters.
    pub name: String,
    /// Picture in battle (`TRAINER_PIC_*`).
    pub pic: String,
    /// What the game calls them (`TRAINER_CLASS_*`).
    pub class: String,
    #[serde(default)]
    pub skill: Skill,
    pub team: Vec<Member>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Member {
    pub species: String,
    pub level: u32,
}

/// How well the trainer fights.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Skill {
    Easy,
    #[default]
    Normal,
    Hard,
}

impl Skill {
    /// What the engine is told: how the trainer thinks and how good their Pokémon are (0 to 31).
    pub(crate) fn engine(self) -> (&'static str, u32) {
        match self {
            Skill::Easy => ("Check Bad Move", 0),
            Skill::Normal => ("Basic Trainer", 15),
            Skill::Hard => ("Smart Trainer", 31),
        }
    }
}

/// A picture a trainer can have in battle.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Pic {
    pub id: String,
    pub name: String,
    /// Its words in English, to look for it by.
    pub english: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name_en: Option<String>,
    /// What the game calls most of its trainers with this picture (`TRAINER_CLASS_*`).
    pub class: Option<String>,
    /// From the other game of the engine (a FireRed picture in an Emerald project, or the other way round).
    pub other_game: bool,
    #[serde(skip)]
    pub(crate) image: String,
    #[serde(skip)]
    pub(crate) palette: Option<String>,
    #[serde(skip)]
    pub(crate) gender: Option<String>,
    #[serde(skip)]
    pub(crate) music: Option<String>,
}

/// What the project offers to make a trainer with.
#[derive(Debug, Clone, Serialize, Default)]
pub struct Kit {
    /// `false` when the project does not keep its trainers the way Forge knows.
    pub available: bool,
    pub pics: Vec<Pic>,
    pub classes: Vec<Choice>,
    /// How many trainers of the person's own the game keeps a «beaten» mark for. The rest take a free one each.
    pub room: usize,
    /// What most of the game's trainers of each kind have as `Gender` and as `Music`.
    #[serde(skip)]
    pub(crate) manners: BTreeMap<String, [Option<String>; 2]>,
}

// ---------------------------------------------------------------- reading the engine

/// The constant the engine's tool makes of a value: `Night Guard M` with `TRAINER_PIC` → `TRAINER_PIC_NIGHT_GUARD_M`.
pub(crate) fn constant_of(prefix: &str, value: &str) -> String {
    let value = value.trim();
    if value.strip_prefix(prefix).is_some_and(|r| r.starts_with('_')) {
        return value.to_string();
    }
    let mut out = format!("{prefix}_");
    for c in value.chars() {
        match c {
            'A'..='Z' | '0'..='9' => out.push(c),
            'a'..='z' => out.push(c.to_ascii_uppercase()),
            '\'' => {}
            _ => out.push('_'),
        }
    }
    out
}

/// First text between quotes of a line.
fn quoted(line: &str) -> Option<&str> {
    let start = line.find('"')? + 1;
    let len = line[start..].find('"')?;
    Some(&line[start..start + len])
}

/// `const u32 gTrainerFrontPic_Hiker[] = INCGFX_U32("graphics/…/hiker.png", ".4bpp.smol");` → name and file.
pub(crate) fn symbols(text: &str, prefix: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for line in text.lines() {
        let Some(at) = line.find(prefix) else { continue };
        let name: String = line[at..].chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
        if !line[at + name.len()..].trim_start().starts_with("[]") {
            continue;
        }
        let Some(file) = quoted(line) else { continue };
        // Older engines name the built file; the picture is next to it.
        let file = match file.find(".4bpp").or_else(|| file.find(".gbapal")) {
            Some(cut) if !file.ends_with(".png") && !file.ends_with(".pal") => {
                format!("{}.{}", &file[..cut], if file[cut..].starts_with(".gbapal") { "pal" } else { "png" })
            }
            _ => file.to_string(),
        };
        out.insert(name, file);
    }
    out
}

/// The pictures of the table of trainer pictures that have a front picture, in the table's order.
fn pics(text: &str) -> Vec<Pic> {
    let images = symbols(text, "gTrainerFrontPic_");
    let palettes = symbols(text, "gTrainerPalette_");
    let mut out: Vec<Pic> = Vec::new();
    let mut current: Option<String> = None;
    for line in text.lines() {
        let t = line.trim();
        if let Some(rest) = t.strip_prefix("[TRAINER_PIC_") {
            current = rest.find(']').map(|end| format!("TRAINER_PIC_{}", &rest[..end]));
        } else if let Some(args) = t.strip_prefix(".frontPic").and_then(|r| r.split_once("TRAINER_FRONT_PIC(")) {
            let mut names = args.1.split([',', ')']).map(str::trim);
            let (Some(id), Some(image), Some(palette)) = (current.take(), names.next(), names.next()) else { continue };
            let Some(image) = images.get(image) else { continue };
            if !image.ends_with(".png") || out.iter().any(|p| p.id == id) {
                continue;
            }
            // A picture that takes its colours from itself needs no other file.
            let palette = palettes.get(palette).filter(|p| p.ends_with(".pal")).cloned();
            let Choice { name, english, name_en, .. } = names::told(|n| &n.portraits, &id, "TRAINER_PIC_");
            out.push(Pic {
                name,
                english,
                name_en,
                other_game: false,
                id,
                class: None,
                image: image.clone(),
                palette,
                gender: None,
                music: None,
            });
        }
    }
    out
}

/// `[TRAINER_CLASS_WALKER] = { _("WALKER"), 10 },` → what the game calls each kind of trainer.
pub(crate) fn classes(text: &str, base: Base) -> Vec<Choice> {
    let mut out: Vec<Choice> = Vec::new();
    for line in text.lines() {
        let Some(rest) = line.trim().strip_prefix("[TRAINER_CLASS_") else { continue };
        let (Some(end), Some(name)) = (rest.find(']'), quoted(rest)) else { continue };
        let id = format!("TRAINER_CLASS_{}", &rest[..end]);
        if name.is_empty() || out.iter().any(|c| c.id == id) {
            continue;
        }
        // The game's two-letter signs, written the way they read.
        let name = name.replace("{PKMN}", "PKMN").replace("{POKEBLOCK}", "POKÉBLOCK");
        let c = Choice { id, name, ..Default::default() };
        out.push(names::named(c, base));
    }
    out
}

/// One trainer of the engine's file of trainers.
#[derive(Debug, Default, Clone, PartialEq)]
struct Block {
    id: String,
    pic: String,
    class: String,
    gender: String,
    music: String,
}

fn blocks(text: &str) -> Vec<Block> {
    let mut out: Vec<Block> = Vec::new();
    for line in text.lines() {
        let t = line.trim();
        if let Some(id) = t.strip_prefix("=== ").and_then(|r| r.strip_suffix(" ===")) {
            out.push(Block { id: id.trim().to_string(), ..Block::default() });
        } else if let (Some(b), Some((key, value))) = (out.last_mut(), t.split_once(':')) {
            let value = value.trim().to_string();
            match key {
                "Pic" => b.pic = value,
                "Class" => b.class = value,
                "Gender" => b.gender = value,
                "Music" => b.music = value,
                _ => {}
            }
        }
    }
    out
}

/// The value most of the game's trainers with a picture have.
fn usual<'a>(of: impl Iterator<Item = &'a str>) -> Option<String> {
    let mut count: BTreeMap<&str, usize> = BTreeMap::new();
    for v in of.filter(|v| !v.is_empty()) {
        *count.entry(v).or_default() += 1;
    }
    count.into_iter().max_by_key(|(_, n)| *n).map(|(v, _)| v.to_string())
}

/// The number a `#define NAME 123` line gives.
fn define(text: &str, name: &str) -> Option<(usize, usize)> {
    text.lines().enumerate().find_map(|(n, l)| {
        let mut p = l.split_whitespace();
        (p.next() == Some("#define") && p.next() == Some(name)).then(|| p.next()?.parse().ok().map(|v| (n, v)))?
    })
}

/// The engine's text without what Forge added to it.
fn without_block(text: &str, open: &str, close: &str) -> (String, Option<String>) {
    let (Some(start), Some(end)) = (text.find(open), text.find(close)) else { return (text.to_string(), None) };
    let Some(after) = text[end..].find('\n').map(|n| end + n + 1) else { return (text.to_string(), None) };
    let block = &text[start..after];
    let original = block.lines().find_map(|l| l.strip_prefix(ORIGINAL)).map(|l| l.trim_end_matches('\r').to_string());
    (format!("{}{}", &text[..start], &text[after..]), original)
}

fn eol(text: &str) -> &'static str {
    if text.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    }
}

/// The header of opponents as the engine has it, with the line that counts the trainers put back.
fn pristine_header(text: &str) -> String {
    let open = format!("// {START}");
    let close = format!("// {END}");
    let Some(start) = text.find(&open) else { return text.to_string() };
    let (rest, original) = without_block(text, &open, &close);
    match original {
        Some(line) => format!("{}{line}{}{}", &rest[..start], eol(text), &rest[start..]),
        None => text.to_string(),
    }
}

/// The file of trainers as the engine has it.
fn pristine_party(text: &str) -> String {
    let open = format!("{}/* {START} */", eol(text));
    without_block(text, &open, &format!("/* {END} */")).0
}

/// What the project offers to make a trainer with: pictures, kinds of trainer and how many fit.
pub fn kit(host: &Host, root: &str, game: Game) -> Result<Kit> {
    let f = files(game);
    let (Ok(pics_h), Ok(classes_c), Ok(party), Ok(header)) = (
        read_text(host, root, PICS),
        read_text(host, root, CLASSES),
        read_text(host, root, f.party),
        read_text(host, root, f.header),
    ) else {
        return Ok(Kit::default());
    };
    let header = pristine_header(&header);
    let (Some((_, count)), Some((_, max))) = (define(&header, f.count), define(&header, f.max)) else {
        return Ok(Kit::default());
    };
    let other_game = |id: &str| id.ends_with("_FRLG") != (game == Game::Firered);
    let mut classes = classes(&classes_c, crate::project::base_of(host, root));
    // Both games have most of them, with the same name: the ones of the project's own go first, and before them the
    // person's own.
    classes.sort_by_key(|c| (!crate::classes::is(&c.id), other_game(&c.id)));
    let game_trainers: Vec<Block> = blocks(&pristine_party(&party))
        .into_iter()
        .map(|b| Block { pic: constant_of("TRAINER_PIC", &b.pic), class: constant_of("TRAINER_CLASS", &b.class), ..b })
        .collect();
    let mut pics = pics(&pics_h);
    let theirs = pics.iter().filter(|p| !is_own(New::Trainer, &p.id));
    let taken = theirs.map(|p| [p.name.as_str(), p.name_en.as_deref().unwrap_or(&p.name)]).collect();
    let mut own = crate::drawings::choices(host, root, New::Trainer, &taken)?;
    for p in &mut pics {
        if let Some(at) = own.iter().position(|c| c.id == p.id) {
            // It is not of any game, and what kind of trainer it is, whoever uses it says.
            let called = own.swap_remove(at);
            (p.name, p.name_en, p.english) = (called.name, called.name_en, None);
            continue;
        }
        let with = || game_trainers.iter().filter(|b| b.pic == p.id);
        p.class = usual(with().map(|b| b.class.as_str())).filter(|c| classes.iter().any(|k| &k.id == c));
        p.gender = usual(with().map(|b| b.gender.as_str()));
        p.music = usual(with().map(|b| b.music.as_str()));
        p.other_game = other_game(&p.id);
    }
    // The person's own first, then the ones of the project's own game, and among them the ones its trainers use.
    pics.sort_by_key(|p| (!is_own(New::Trainer, &p.id), p.other_game, p.class.is_none()));
    let region = if game == Game::Firered { "Hoenn" } else { "Kanto" };
    names::tell_apart(pics.iter_mut().map(|p| (&mut p.name, &mut p.name_en)), [region; 2]);
    let manner = |class: &Choice| {
        let of = || game_trainers.iter().filter(|b| b.class == class.id);
        (class.id.clone(), [usual(of().map(|b| b.gender.as_str())), usual(of().map(|b| b.music.as_str()))])
    };
    let mut manners: BTreeMap<String, [Option<String>; 2]> = classes.iter().map(manner).collect();
    for own in crate::classes::list(host, root)? {
        let like = own.like.and_then(|like| manners.get(&like).cloned()).unwrap_or_default();
        manners.insert(own.id, like);
    }
    let available = !pics.is_empty() && !classes.is_empty();
    Ok(Kit { available, pics, classes, room: max.saturating_sub(count), manners })
}

/// The pictures of the kit as images with a see-through background, to choose from.
pub fn pictures(host: &Host, root: &str, kit: &Kit) -> Vec<(String, Vec<u8>)> {
    let read = |rel: &str| fs::read(host.file(root, rel)).ok();
    // More than a hundred images, each with its colours: all of them in one go.
    let files: Vec<&str> =
        kit.pics.iter().flat_map(|p| [Some(p.image.as_str()), p.palette.as_deref()]).flatten().collect();
    let _kept = fs::warm(host, root, &files);
    let mut out = Vec::new();
    for p in &kit.pics {
        let Some(picture) = read(&p.image).and_then(|b| crate::cover::read_indexed(&b, &p.image).ok()) else {
            continue;
        };
        let own = p.palette.as_deref().and_then(|rel| crate::cover::read_colours(&read(rel)?, rel).ok());
        let colours = own.unwrap_or(picture.colours);
        let mut px = Vec::with_capacity(picture.px.len() * 4);
        for &i in &picture.px {
            let c = colours.get(i as usize).copied().unwrap_or([0, 0, 0]);
            px.extend([c[0], c[1], c[2], if i == 0 { 0 } else { 255 }]);
        }
        if let Ok(png) = crate::cover::write_rgba(&px, picture.w, picture.h) {
            out.push((p.id.clone(), png));
        }
    }
    out
}

// ---------------------------------------------------------------- the project's own trainers

/// The name the engine knows the trainer of a person by.
pub fn constant(map: &str, npc: &str) -> String {
    format!("{PREFIX}{}_{}", map.to_uppercase(), npc.to_uppercase())
}

/// Whether a trainer is one of the project's, going by what the engine calls them.
pub fn named_here(constant: &str) -> bool {
    constant.starts_with(PREFIX)
}

/// A trainer of the project: who they are and what the engine calls them.
pub struct Own<'a> {
    /// `Map/person`.
    pub key: String,
    pub constant: String,
    pub fighter: &'a Fighter,
}

/// Every trainer the people of the project carry, in the order of the maps and of the people on them.
pub fn own(all: &BTreeMap<String, MapScenes>) -> Vec<Own<'_>> {
    let mut out = Vec::new();
    for (map, scenes) in all {
        for npc in &scenes.npcs {
            if let Some(Does::Battle { fighter, .. }) = &npc.does {
                out.push(Own { key: format!("{map}/{}", npc.id), constant: constant(map, &npc.id), fighter });
            }
        }
    }
    out
}

/// A problem of a trainer the person has to fix: a key under `scene.issue.*` and what it is about.
pub fn problems(f: &Fighter, font: &crate::scene::Font, species: &[Choice], kit: &Kit) -> Vec<(&'static str, String)> {
    let mut out = Vec::new();
    let name = f.name.trim();
    if name.is_empty() {
        out.push(("fighter_name_empty", String::new()));
    } else if name.chars().count() > NAME_LENGTH {
        out.push(("fighter_name_long", format!("{}/{NAME_LENGTH}", name.chars().count())));
    }
    if let Some(c) = name.chars().find(|c| NOT_IN_NAMES.contains(*c)).or_else(|| font.unsupported(name)) {
        out.push(("fighter_name_char", c.to_string()));
    }
    if !kit.pics.iter().any(|p| p.id == f.pic) {
        out.push(("fighter_pic_unknown", f.pic.clone()));
    }
    if !kit.classes.iter().any(|c| c.id == f.class) {
        out.push(("fighter_class_unknown", f.class.clone()));
    }
    if !(1..=TEAM).contains(&f.team.len()) {
        out.push(("fighter_team_size", format!("{}/{TEAM}", f.team.len())));
    }
    for m in &f.team {
        if !species.iter().any(|c| c.id == m.species) {
            out.push(("species_unknown", m.species.clone()));
        }
        if !(1..=100).contains(&m.level) {
            out.push(("level_range", m.level.to_string()));
        }
    }
    out
}

#[derive(Debug, Serialize, Deserialize, Default, PartialEq)]
struct Slots {
    #[serde(default)]
    format: u32,
    #[serde(default)]
    slots: BTreeMap<String, usize>,
}

impl Slots {
    fn read(host: &Host, root: &str) -> Option<Slots> {
        fs::read(host.file(root, SLOTS_FILE)).ok().and_then(|b| serde_json::from_slice(&b).ok())
    }

    /// The number of each trainer after the game's own: the one they had, or the lowest that is free.
    fn of(own: &[Own], had: Option<&Slots>) -> Slots {
        let mut slots = had.map(|s| s.slots.clone()).unwrap_or_default();
        slots.retain(|key, _| own.iter().any(|o| &o.key == key));
        let mut taken: BTreeSet<usize> = slots.values().copied().collect();
        for o in own {
            if !slots.contains_key(&o.key) {
                let free = (0..).find(|n| !taken.contains(n)).unwrap_or(0);
                taken.insert(free);
                slots.insert(o.key.clone(), free);
            }
        }
        Slots { format: FORMAT, slots }
    }
}

/// The trainers (`Map/person`) the game keeps no «beaten» mark for: the ones past `room`, which is what the project
/// says in [`Kit::room`].
pub fn past(host: &Host, root: &str, all: &BTreeMap<String, MapScenes>, room: usize) -> BTreeSet<String> {
    let slots = Slots::of(&own(all), Slots::read(host, root).as_ref());
    slots.slots.into_iter().filter(|&(_, n)| n >= room).map(|(key, _)| key).collect()
}

/// One trainer, the way the engine's file of trainers writes them.
fn block(o: &Own, kit: &Kit, eol: &str) -> String {
    let f = o.fighter;
    let pic = kit.pics.iter().find(|p| p.id == f.pic);
    let (ai, ivs) = f.skill.engine();
    let mut s = String::new();
    let mut line = |text: String| {
        s.push_str(&text);
        s.push_str(eol);
    };
    line(format!("=== {} ===", o.constant));
    line(format!("Name: {}", f.name.trim()));
    line(format!("Class: {}", f.class));
    line(format!("Pic: {}", f.pic));
    // A picture none of the game's trainers has says nothing of who they are: the kind of trainer does.
    let [gender, music] = kit.manners.get(&f.class).cloned().unwrap_or_default();
    let gender = pic.and_then(|p| p.gender.clone()).or(gender);
    let of_pic = pic.and_then(|p| p.music.clone());
    // One of the person's own has been given its music.
    let music = if crate::classes::is(&f.class) { music.or(of_pic) } else { of_pic.or(music) };
    line(format!("Gender: {}", gender.as_deref().unwrap_or("Male")));
    line(format!("Music: {}", music.as_deref().unwrap_or("Male")));
    line("Double Battle: No".into());
    line(format!("AI: {ai}"));
    for m in &f.team {
        line(String::new());
        line(m.species.clone());
        line(format!("Level: {}", m.level));
        line(format!("IVs: {ivs} HP / {ivs} Atk / {ivs} Def / {ivs} SpA / {ivs} SpD / {ivs} Spe"));
    }
    s
}

/// Writes the project's own trainers to the engine: their blocks at the end of the file of trainers, and their
/// numbers after the game's own in the list of opponents. Without trainers, both files go back to the engine's.
pub fn sync(host: &Host, root: &str, game: Game, all: &BTreeMap<String, MapScenes>) -> Result<()> {
    fs::together(host, root, || {
        let f = files(game);
        let own = own(all);
        let path = |rel: &str| host.file(root, rel);
        let write = |rel: &str, now: &str, before: &str| -> Result<()> {
            if now == before {
                return Ok(());
            }
            fs::write(path(rel), now).map_err(|e| ForgeError::new("trainers_file", format!("{rel}: {e}")))
        };

        let before = Slots::read(host, root);
        let slots = Slots::of(&own, before.as_ref());
        let save_slots = || -> Result<()> {
            if before.as_ref() == Some(&slots) || (before.is_none() && own.is_empty()) {
                return Ok(());
            }
            if let Some(dir) = path(SLOTS_FILE).parent() {
                fs::create_dir_all(dir)?;
            }
            fs::write(path(SLOTS_FILE), serde_json::to_string_pretty(&slots)? + "\n")
                .map_err(|e| ForgeError::new("trainers_file", format!("{SLOTS_FILE}: {e}")))
        };

        let (Ok(header_now), Ok(party_now)) = (read_text(host, root, f.header), read_text(host, root, f.party)) else {
            // An engine without these files has nothing of Forge's to take back.
            return if own.is_empty() { save_slots() } else { Err(ForgeError::new("trainers_missing", f.party)) };
        };
        let (header, party) = (pristine_header(&header_now), pristine_party(&party_now));
        // The numbers of the partners are in the list of one of the games, for both.
        let partners = |past: bool| -> Result<()> {
            let Ok(now) = read_text(host, root, PARTNERS_FILE) else { return Ok(()) };
            let (from, to) = if past { (PARTNERS[0], PARTNERS[1]) } else { (PARTNERS[1], PARTNERS[0]) };
            if past && !now.contains(from) && !now.contains(to) {
                return Err(ForgeError::new("trainers_missing", PARTNERS_FILE));
            }
            write(PARTNERS_FILE, &now.replacen(from, to, 1), &now)
        };
        if own.is_empty() {
            save_slots()?;
            write(f.header, &header, &header_now)?;
            partners(false)?;
            return write(f.party, &party, &party_now);
        }

        let missing = || ForgeError::new("trainers_missing", f.header);
        let ((line, count), (_, max)) =
            (define(&header, f.count).ok_or_else(missing)?, define(&header, f.max).ok_or_else(missing)?);
        let used = slots.slots.values().max().map_or(0, |n| n + 1);
        let kit = kit(host, root, game)?;
        save_slots()?;

        let nl = eol(&header);
        let mut lines: Vec<String> = header.split('\n').map(|l| l.trim_end_matches('\r').to_string()).collect();
        let mut ours = format!("// {START}{nl}{ORIGINAL}{}{nl}", lines[line]);
        let width = own.iter().map(|o| o.constant.len()).max().unwrap_or(0);
        let mut numbered: Vec<(&Own, usize)> = own.iter().map(|o| (o, slots.slots[&o.key])).collect();
        numbered.sort_by_key(|(_, n)| *n);
        for (o, n) in &numbered {
            let _ = write!(ours, "#define {:width$} {}{nl}", o.constant, count + n);
        }
        let _ = write!(ours, "#define {} {}{nl}// {END}", f.count, count + used);
        lines[line] = ours;
        write(f.header, &lines.join(nl), &header_now)?;
        partners(count + used > max)?;

        let nl = eol(&party);
        let mut text = party.clone();
        let _ = write!(text, "{nl}/* {START} */{nl}");
        for (o, _) in &numbered {
            text.push_str(nl);
            text.push_str(&block(o, &kit, nl));
        }
        let _ = write!(text, "{nl}/* {END} */{nl}");
        write(f.party, &text, &party_now)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::{Font, Npc};

    const PICS_H: &str = "const u32 gTrainerFrontPic_Walker[] = INCGFX_U32(\"graphics/trainers/front_pics/walker.png\", \".4bpp.smol\");\nconst u16 gTrainerPalette_Walker[] = INCGFX_U16(\"graphics/trainers/front_pics/walker.png\", \".gbapal\");\nconst u32 gTrainerFrontPic_BakerFrlg[] = INCGFX_U32(\"graphics/trainers/front_pics/baker_frlg.png\", \".4bpp.smol\");\nconst u16 gTrainerPalette_BakerFrlg[] = INCGFX_U16(\"graphics/trainers/palettes/baker_frlg.pal\", \".gbapal\");\nconst u8 gTrainerBackPic_Hero[] = INCGFX_U8(\"graphics/trainers/back_pics/hero.png\", \".4bpp\");\n\nconst struct TrainerSprite gTrainerSprites[] =\n{\n    [TRAINER_PIC_HERO] =\n    {\n        .backPic = TRAINER_BACK_PIC(4, gTrainerBackPic_Hero, gTrainerBackPicPalette_Hero),\n    },\n    [TRAINER_PIC_WALKER] =\n    {\n        .frontPic = TRAINER_FRONT_PIC(gTrainerFrontPic_Walker, gTrainerPalette_Walker),\n    },\n    [TRAINER_PIC_BAKER_FRLG] =\n    {\n        .frontPic = TRAINER_FRONT_PIC(gTrainerFrontPic_BakerFrlg, gTrainerPalette_BakerFrlg, 0, 4),\n    },\n};\n";
    const CLASSES_C: &str = "const struct TrainerClass gTrainerClasses[TRAINER_CLASS_COUNT] =\n{\n    [TRAINER_CLASS_PKMN_FRIEND_1] = { _(\"{PKMN} FRIEND\") },\n    [TRAINER_CLASS_WALKER] = { _(\"WALKER\"), 10 },\n    [TRAINER_CLASS_BAKER_FRLG] =           { _(\"BAKER\"), 9 },\n};\n";
    const PARTY: &str = "/*\nIt's a comment.\n*/\n\n=== TRAINER_NONE ===\nName:\nClass: Pkmn Friend 1\nPic: Hero\nGender: Male\nMusic: Male\nDouble Battle: No\n\n=== TRAINER_ANNA ===\nName: ANNA\nClass: Walker\nPic: Walker\nGender: Female\nMusic: Girl\nDouble Battle: No\nAI: Check Bad Move\n\nPebblit\nLevel: 5\nIVs: 0 HP / 0 Atk / 0 Def / 0 SpA / 0 SpD / 0 Spe\n\n=== TRAINER_BELLA ===\nName: BELLA\nClass: Walker\nPic: Walker\nGender: Female\nMusic: Girl\nDouble Battle: No\n\nPebblit\nLevel: 6\n";
    const HEADER: &str = "#ifndef GUARD\n#define GUARD\n\n#define TRAINER_NONE     0\n#define TRAINER_ANNA     1\n#define TRAINER_BELLA    2\n\n// NOTE: only space for 3 more\n\n#define TRAINERS_COUNT_EMERALD     3\n#define MAX_TRAINERS_COUNT_EMERALD 6\n\n#define TRAINER_PARTNER(partner)           (MAX_TRAINERS_COUNT + partner)\n\n#endif\n";

    fn project() -> (Host, String, std::path::PathBuf) {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("forge-trainers-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for (rel, text) in [
            (PICS, PICS_H),
            (CLASSES, CLASSES_C),
            ("src/data/trainers.party", PARTY),
            ("include/constants/opponents.h", HEADER),
        ] {
            let p = dir.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        }
        (Host::Native, dir.to_string_lossy().to_string(), dir)
    }

    fn fighter(name: &str) -> Fighter {
        Fighter {
            name: name.into(),
            pic: "TRAINER_PIC_WALKER".into(),
            class: "TRAINER_CLASS_WALKER".into(),
            skill: Skill::Easy,
            team: vec![Member { species: "SPECIES_PEBBLIT".into(), level: 4 }],
        }
    }

    fn person(id: &str, name: &str) -> Npc {
        let mut n: Npc =
            serde_json::from_value(serde_json::json!({ "id": id, "sprite": "OBJ_EVENT_GFX_BOY_1", "x": 1, "y": 1 }))
                .unwrap();
        n.does = Some(Does::Battle {
            fighter: fighter(name),
            sight: 3,
            intro: "Hi".into(),
            defeat: "Oh".into(),
            after: "Bye".into(),
            prize: None,
        });
        n
    }

    fn maps(people: &[(&str, &str, &str)]) -> BTreeMap<String, MapScenes> {
        let mut all: BTreeMap<String, MapScenes> = BTreeMap::new();
        for (map, id, name) in people {
            all.entry(map.to_string()).or_default().npcs.push(person(id, name));
        }
        all
    }

    #[test]
    fn makes_the_constants_the_engines_tool_makes() {
        assert_eq!(constant_of("TRAINER_PIC", "Night Guard M"), "TRAINER_PIC_NIGHT_GUARD_M");
        assert_eq!(constant_of("TRAINER_CLASS", "Pkmn Friend 1"), "TRAINER_CLASS_PKMN_FRIEND_1");
        assert_eq!(constant_of("TRAINER_CLASS", "Baker's Friend"), "TRAINER_CLASS_BAKERS_FRIEND");
        assert_eq!(constant_of("TRAINER_PIC", "TRAINER_PIC_WALKER"), "TRAINER_PIC_WALKER");
        assert_eq!(constant("PuebloForja", "rosa"), "TRAINER_FORGE_PUEBLOFORJA_ROSA");
    }

    #[test]
    fn reads_what_the_project_offers() {
        let (h, root, dir) = project();
        let k = kit(&h, &root, Game::Emerald).unwrap();
        assert!(k.available);
        assert_eq!(k.room, 3);
        // Only pictures with a front picture, the project's own game first.
        assert_eq!(
            k.pics.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(),
            ["TRAINER_PIC_WALKER", "TRAINER_PIC_BAKER_FRLG"]
        );
        let walker = &k.pics[0];
        assert_eq!((walker.name.as_str(), walker.class.as_deref()), ("Walker", Some("TRAINER_CLASS_WALKER")));
        assert_eq!(
            (walker.gender.as_deref(), walker.music.as_deref(), walker.palette.as_deref()),
            (Some("Female"), Some("Girl"), None)
        );
        let baker = &k.pics[1];
        assert!(baker.other_game && baker.class.is_none());
        assert_eq!(baker.palette.as_deref(), Some("graphics/trainers/palettes/baker_frlg.pal"));
        assert_eq!(k.classes[0].name, "PKMN FRIEND");
        assert_eq!(k.classes.len(), 3);
        // An engine that keeps its trainers some other way is left alone.
        std::fs::remove_file(dir.join("include/constants/opponents.h")).unwrap();
        assert!(!kit(&h, &root, Game::Emerald).unwrap().available);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn writes_the_trainers_and_takes_them_back() {
        let (h, root, dir) = project();
        let read = |rel: &str| std::fs::read_to_string(dir.join(rel)).unwrap();
        // Nothing to write: nothing is touched, not even the file of numbers.
        sync(&h, &root, Game::Emerald, &BTreeMap::new()).unwrap();
        assert_eq!(read("src/data/trainers.party"), PARTY);
        assert!(!dir.join(SLOTS_FILE).exists());

        let two = maps(&[("Town", "rosa", "ROSA"), ("Town", "leo", "LEO")]);
        sync(&h, &root, Game::Emerald, &two).unwrap();
        let header = read("include/constants/opponents.h");
        assert!(header.contains("// original: #define TRAINERS_COUNT_EMERALD     3\n#define TRAINER_FORGE_TOWN_ROSA 3\n#define TRAINER_FORGE_TOWN_LEO  4\n#define TRAINERS_COUNT_EMERALD 5\n"));
        assert_eq!(header.lines().filter(|l| l.starts_with("#define TRAINERS_COUNT_EMERALD")).count(), 1);
        assert!(header.ends_with(&HEADER[HEADER.find("#define MAX_TRAINERS_COUNT_EMERALD").unwrap()..]));
        let party = read("src/data/trainers.party");
        assert!(party.starts_with(PARTY));
        assert!(party.contains("\n=== TRAINER_FORGE_TOWN_ROSA ===\nName: ROSA\nClass: TRAINER_CLASS_WALKER\nPic: TRAINER_PIC_WALKER\nGender: Female\nMusic: Girl\nDouble Battle: No\nAI: Check Bad Move\n\nSPECIES_PEBBLIT\nLevel: 4\nIVs: 0 HP / 0 Atk / 0 Def / 0 SpA / 0 SpD / 0 Spe\n\n=== TRAINER_FORGE_TOWN_LEO ==="));
        assert!(party.ends_with("/* SeCaVa Forge <<< */\n"));
        // The kit still reads the game's own numbers and trainers.
        assert_eq!(kit(&h, &root, Game::Emerald).unwrap().room, 3);
        // Doing it again changes nothing.
        sync(&h, &root, Game::Emerald, &two).unwrap();
        assert_eq!((read("include/constants/opponents.h"), read("src/data/trainers.party")), (header, party));

        // Rosa leaves and someone new comes: Leo keeps his number and the newcomer takes the free one.
        let other = maps(&[("Town", "leo", "LEO"), ("Zoo", "ana", "ANA")]);
        sync(&h, &root, Game::Emerald, &other).unwrap();
        let header = read("include/constants/opponents.h");
        assert!(header.contains(
            "#define TRAINER_FORGE_ZOO_ANA  3\n#define TRAINER_FORGE_TOWN_LEO 4\n#define TRAINERS_COUNT_EMERALD 5\n"
        ));
        assert!(!read("src/data/trainers.party").contains("ROSA"));

        // More than the game keeps marks for: the ones past the last mark are told apart, and the ones who fight on
        // the player's side are counted after them.
        let many = maps(&[("Town", "leo", "LEO"), ("Zoo", "a", "A"), ("Zoo", "b", "B"), ("Zoo", "ana", "ANA")]);
        assert_eq!(past(&h, &root, &many, 3), BTreeSet::from(["Zoo/b".to_string()]));
        assert!(past(&h, &root, &other, 3).is_empty());
        sync(&h, &root, Game::Emerald, &many).unwrap();
        let header = read("include/constants/opponents.h");
        assert!(header.contains("#define TRAINER_FORGE_ZOO_ANA  3\n#define TRAINER_FORGE_TOWN_LEO 4\n#define TRAINER_FORGE_ZOO_A    5\n#define TRAINER_FORGE_ZOO_B    6\n#define TRAINERS_COUNT_EMERALD 7\n"), "{header}");
        assert!(header.contains("#define MAX_TRAINERS_COUNT_EMERALD 6\n\n#define TRAINER_PARTNER(partner)           (TRAINERS_COUNT + partner)\n"));
        sync(&h, &root, Game::Emerald, &many).unwrap();
        assert_eq!(read("include/constants/opponents.h"), header);
        // Back to fewer, whoever keeps a number past the marks still needs one.
        let fewer = maps(&[("Zoo", "b", "B")]);
        assert_eq!(past(&h, &root, &fewer, 3), BTreeSet::from(["Zoo/b".to_string()]));

        // Without trainers the engine's files come back to the letter.
        sync(&h, &root, Game::Emerald, &BTreeMap::new()).unwrap();
        assert_eq!(read("include/constants/opponents.h"), HEADER);
        assert_eq!(read("src/data/trainers.party"), PARTY);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// With `FORGE_TEST_DECOMP`: the real engine keeps its trainers the way Forge reads and writes them.
    #[test]
    fn real_trainers() {
        let Ok(decomp) = std::env::var("FORGE_TEST_DECOMP") else { return };
        let from = std::path::Path::new(&decomp);
        let h = Host::Native;
        let text = |rel: &str| std::fs::read_to_string(from.join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"));

        let k = kit(&h, &decomp, Game::Emerald).unwrap();
        assert!(k.available);
        // The engine says so itself: «only space for 9 additional trainers». The rest take a mark nothing uses.
        assert_eq!(k.room, 9);
        let free = |game| crate::scene::free_marks(&h, &decomp, game).unwrap();
        assert!(
            free(Game::Emerald) > 150 && free(Game::Firered) > 150,
            "{} {}",
            free(Game::Emerald),
            free(Game::Firered)
        );
        assert!(text("include/constants/opponents.h").contains("there is only space for 9 additional trainers"));
        assert!(k.pics.len() > 100 && k.classes.len() > 60, "{} pics, {} classes", k.pics.len(), k.classes.len());
        assert!(!k.pics[0].other_game && k.pics[0].class.is_some());
        let youngster = k.pics.iter().find(|p| p.id == "TRAINER_PIC_YOUNGSTER").unwrap();
        assert_eq!(youngster.class.as_deref(), Some("TRAINER_CLASS_YOUNGSTER"));
        assert_eq!((youngster.gender.as_deref(), youngster.music.as_deref()), (Some("Male"), Some("Male")));
        // The kind of trainer is told in Spanish, and with it what a game in English calls it.
        let youngster = k.classes.iter().find(|c| c.id == "TRAINER_CLASS_YOUNGSTER").unwrap();
        assert_eq!(youngster.name, "Joven");
        let called = youngster.english.as_ref().unwrap_or(&youngster.name);
        assert!(text("src/battle_main.c").contains(&format!("[TRAINER_CLASS_YOUNGSTER] = {{ _(\"{called}\"), ")));
        // The ones of the project's own game go first, and no two pictures are called the same.
        assert!(!k.classes[0].id.ends_with("_FRLG") && k.classes.last().unwrap().id.ends_with("_FRLG"));
        let kanto = kit(&h, &decomp, Game::Firered).unwrap();
        assert!(kanto.classes[0].id.ends_with("_FRLG") && !kanto.classes.last().unwrap().id.ends_with("_FRLG"));
        for (k, other) in [(&k, "Kanto"), (&kanto, "Hoenn")] {
            let names: std::collections::HashSet<&str> = k.pics.iter().map(|p| p.name.as_str()).collect();
            assert_eq!(names.len(), k.pics.len());
            let hiker =
                |other_game: bool| k.pics.iter().find(|p| p.id.contains("_HIKER") && p.other_game == other_game);
            assert_eq!(hiker(false).unwrap().name, "Montañero");
            assert_eq!(hiker(true).unwrap().name, format!("Montañero ({other})"));
        }
        // Every picture is there and is the size the battle draws.
        let pictures = pictures(&h, &decomp, &k);
        assert_eq!(pictures.len(), k.pics.len());
        for (id, png) in &pictures {
            let dec = png::Decoder::new(std::io::Cursor::new(png));
            let info = dec.read_info().unwrap_or_else(|e| panic!("{id}: {e}"));
            assert_eq!((info.info().width, info.info().height), (64, 64), "{id}");
        }
        // FireRed keeps them in its own two files and has more room.
        let frlg = kit(&h, &decomp, Game::Firered).unwrap();
        assert_eq!(frlg.room, 144);
        assert!(frlg.pics[0].id.ends_with("_FRLG"));

        // The words Forge writes are words the engine's tool reads.
        let tool = text("tools/trainerproc/main.c");
        let own = Own { key: "Town/rosa".into(), constant: constant("Town", "rosa"), fighter: &fighter("ROSA") };
        let sample = block(&own, &k, "\n");
        for line in sample.lines().filter(|l| l.contains(": ")) {
            let key = line.split(": ").next().unwrap();
            assert!(tool.contains(&format!("is_literal_token(&key, \"{key}\")")), "{key}");
        }
        let constants = text("include/constants/trainers.h");
        let ai = text("include/constants/battle_ai.h");
        for skill in [Skill::Easy, Skill::Normal, Skill::Hard] {
            assert!(ai.contains(&format!("#define {} ", constant_of("AI_FLAG", skill.engine().0))), "{skill:?}");
        }
        for p in &k.pics {
            assert!(constants.contains(&format!("    {},", p.id)), "{}", p.id);
            for (prefix, value) in [("TRAINER_GENDER", &p.gender), ("TRAINER_ENCOUNTER_MUSIC", &p.music)] {
                if let Some(v) = value {
                    // A `#define`, or one of a numbered list in newer engines.
                    let constant = constant_of(prefix, v);
                    let listed = constants.contains(&format!("    {constant},"));
                    assert!(listed || constants.contains(&format!("#define {constant} ")), "{}: {v}", p.id);
                }
            }
        }
        for c in &k.classes {
            assert!(constants.contains(&format!("    {},", c.id)), "{}", c.id);
        }
        // The way Forge makes a constant of a value is the tool's: every picture and class the game's own trainers
        // name is one the engine has.
        for b in blocks(&text("src/data/trainers.party")) {
            for (prefix, value) in [("TRAINER_PIC", &b.pic), ("TRAINER_CLASS", &b.class)] {
                if !value.is_empty() {
                    assert!(constants.contains(&format!("    {},", constant_of(prefix, value))), "{}: {value}", b.id);
                }
            }
        }
        // Raising the count is all a new trainer needs: the table of trainers and the «beaten» marks follow it. Only
        // the partners' numbers and the trainers with a number of the engine's own come after.
        for line in [
            "#define TRAINER_SECRET_BASE                 0xFF00\n",
            "#define TRAINER_LINK_OPPONENT               0xFF01\n",
            "#define TRAINER_UNION_ROOM                  0xFF02\n",
        ] {
            assert!(text("include/constants/trainers.h").contains(line), "{line}");
        }
        assert_eq!(text(PARTNERS_FILE).matches(PARTNERS[0]).count(), 1);
        // Every place of the code that counts on the last mark is one Forge changes when there are trainers past it:
        // any other would be a table too short or a trainer taken for somebody else.
        let mut by_marks = Vec::new();
        for name in std::fs::read_dir(from.join("src")).unwrap().map(|e| e.unwrap().file_name()) {
            let rel = format!("src/{}", name.to_string_lossy());
            if !rel.ends_with(".c") {
                continue;
            }
            for line in text(&rel).lines().filter(|l| l.contains("MAX_TRAINERS_COUNT")) {
                assert!(crate::hooks::tests::for_trainers(&rel, line), "{rel}: {line}");
                by_marks.push(rel.clone());
            }
        }
        by_marks.sort();
        assert_eq!(by_marks, ["src/debug.c", "src/trainer_slide.c"]);
        assert!(
            text("src/trainer_slide.c").contains(" sTrainerSlides[DIFFICULTY_COUNT][TRAINER_PARTNER(PARTNER_COUNT)]")
        );
        assert!(
            text("include/data.h").contains("extern const struct Trainer gTrainers[DIFFICULTY_COUNT][TRAINERS_COUNT];")
        );
        assert!(text("include/constants/flags.h").contains("(TRAINER_FLAGS_START + MAX_TRAINERS_COUNT - 1)"));

        // In a copy of the real files: two trainers go in after the game's own, and come out without a trace.
        let dir = std::env::temp_dir().join(format!("forge-real-trainers-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let kept = [
            PICS,
            CLASSES,
            "src/data/trainers.party",
            "include/constants/opponents.h",
            "src/data/trainers_frlg.party",
            "include/constants/opponents_frlg.h",
        ];
        for rel in kept {
            std::fs::create_dir_all(dir.join(rel).parent().unwrap()).unwrap();
            std::fs::copy(from.join(rel), dir.join(rel)).unwrap();
        }
        let root = dir.to_string_lossy().to_string();
        let read = |rel: &str| std::fs::read_to_string(dir.join(rel)).unwrap();
        let mut two = maps(&[("PuebloForja", "rosa", "Rosa"), ("PuebloForja", "leo", "LEO")]);
        for npc in &mut two.get_mut("PuebloForja").unwrap().npcs {
            if let Some(Does::Battle { fighter, .. }) = &mut npc.does {
                fighter.pic = "TRAINER_PIC_YOUNGSTER".into();
                fighter.class = "TRAINER_CLASS_YOUNGSTER".into();
            }
        }
        sync(&h, &root, Game::Emerald, &two).unwrap();
        let header = read("include/constants/opponents.h");
        assert!(header.contains("#define TRAINER_FORGE_PUEBLOFORJA_ROSA 855\n#define TRAINER_FORGE_PUEBLOFORJA_LEO  856\n#define TRAINERS_COUNT_EMERALD 857\n// SeCaVa Forge <<<\n#define MAX_TRAINERS_COUNT_EMERALD 864\n"), "{}", &header[header.len() - 900..]);
        let party = read("src/data/trainers.party");
        assert!(party.ends_with("=== TRAINER_FORGE_PUEBLOFORJA_LEO ===\nName: LEO\nClass: TRAINER_CLASS_YOUNGSTER\nPic: TRAINER_PIC_YOUNGSTER\nGender: Male\nMusic: Male\nDouble Battle: No\nAI: Check Bad Move\n\nSPECIES_PEBBLIT\nLevel: 4\nIVs: 0 HP / 0 Atk / 0 Def / 0 SpA / 0 SpD / 0 Spe\n\n/* SeCaVa Forge <<< */\n"));
        assert_eq!(kit(&h, &root, Game::Emerald).unwrap().room, 9);
        assert_eq!(read("src/data/trainers_frlg.party"), text("src/data/trainers_frlg.party"));
        sync(&h, &root, Game::Firered, &two).unwrap();
        assert!(read("include/constants/opponents_frlg.h").contains("#define TRAINER_FORGE_PUEBLOFORJA_ROSA 624\n#define TRAINER_FORGE_PUEBLOFORJA_LEO  625\n#define TRAINERS_COUNT_FRLG 626\n"));
        // More than there are marks for, in both games: the partners' numbers, which they share, move after them.
        for (game, marks, past_them) in [(Game::Emerald, 9, 12), (Game::Firered, 144, 150)] {
            let people: Vec<String> = (0..past_them).map(|n| format!("p{n:03}")).collect();
            let people: Vec<_> = people.iter().map(|id| ("PuebloForja", id.as_str(), "Rosa")).collect();
            let mut many = maps(&people);
            for npc in &mut many.get_mut("PuebloForja").unwrap().npcs {
                if let Some(Does::Battle { fighter, .. }) = &mut npc.does {
                    fighter.pic = "TRAINER_PIC_YOUNGSTER".into();
                    fighter.class = "TRAINER_CLASS_YOUNGSTER".into();
                }
            }
            assert_eq!(past(&h, &root, &many, marks).len(), past_them - marks);
            sync(&h, &root, game, &many).unwrap();
            let partners = read(PARTNERS_FILE);
            assert!(partners.contains(PARTNERS[1]) && !partners.contains(PARTNERS[0]));
            sync(&h, &root, game, &BTreeMap::new()).unwrap();
            assert_eq!(read(PARTNERS_FILE), text(PARTNERS_FILE));
        }
        for rel in kept {
            assert_eq!(read(rel), text(rel), "{rel}");
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn names_the_problems_of_a_trainer() {
        let (h, root, dir) = project();
        let k = kit(&h, &root, Game::Emerald).unwrap();
        let font = Font::parse("'A' = BB\n'B' = BC\n'O' = C9\n'R' = CC\n'S' = CD\n' ' = 00\n", "");
        let species = vec![Choice { id: "SPECIES_PEBBLIT".into(), name: "Pebblit".into(), ..Default::default() }];
        let codes = |f: &Fighter| problems(f, &font, &species, &k).into_iter().map(|p| p.0).collect::<Vec<_>>();
        assert!(codes(&fighter("ROSA")).is_empty());
        assert_eq!(codes(&fighter("  ")), ["fighter_name_empty"]);
        assert_eq!(codes(&fighter("ROSA ROSA ROSA")), ["fighter_name_long"]);
        assert_eq!(codes(&fighter("RO/SA")), ["fighter_name_char"]);
        assert_eq!(codes(&fighter("ROSÉ")), ["fighter_name_char"]);
        let mut odd = fighter("ROSA");
        odd.pic = "TRAINER_PIC_NOPE".into();
        odd.class = "TRAINER_CLASS_NOPE".into();
        odd.team = vec![Member { species: "SPECIES_NOPE".into(), level: 0 }];
        assert_eq!(codes(&odd), ["fighter_pic_unknown", "fighter_class_unknown", "species_unknown", "level_range"]);
        odd.team.clear();
        assert!(codes(&odd).contains(&"fighter_team_size"));
        let _ = std::fs::remove_dir_all(dir);
    }
}
