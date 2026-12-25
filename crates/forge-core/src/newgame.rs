//! What happens when the player starts a new game: the professor's speech,
//! where the player appears and what they carry.
//!
//! The person's choices live in `forge/juego.json`. Whatever they leave out
//! stays as the original game has it, and reaches the engine before every
//! build: the texts here ([`sync`]), the rest through [`crate::hooks`].

use crate::error::{ForgeError, Result};
use crate::fsx as fs;
use crate::hooks::{Hooks, Spot, MAX_MONEY, NAME_LENGTH, ORIGINAL_MONEY};
use crate::host::Host;
use crate::project::{Game, Project};
use crate::scene::{self, Font};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::ops::Range;
use std::path::PathBuf;

pub const FILE: &str = "forge/juego.json";
pub const FORMAT: u32 = 1;
/// The game's own texts, kept the first time Forge writes over one, so the
/// person can always go back to them.
const ORIGINALS: &str = "forge/original.json";
const SPEECH_FILE: &str = "data/text/birch_speech.inc";
/// Where FireRed keeps its professor's speech.
const SPEECH_FILE_FRLG: &str = "data/text/new_game_intro_frlg.inc";
pub(crate) const WORDS_FILE: &str = "src/strings.c";
/// Room for a word of the «boy or girl» menu, in pixels.
const WORD_WIDTH: u32 = 40;
/// The same in FireRed, whose menu is wider.
const WORD_WIDTH_FRLG: u32 = 56;

fn format() -> u32 {
    FORMAT
}

/// A tile of a map, by the name of the map's folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Start {
    pub map: String,
    pub x: i64,
    pub y: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FirstMon {
    /// Species constant, e.g. `SPECIES_TORCHIC`.
    pub species: String,
    pub level: u8,
}

/// The player of a game that starts without the professor. In the speech
/// the player says who they are; without it, the person decides.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hero {
    pub girl: bool,
    /// The player's name. `None`: the player types it on the game's own
    /// screen for names, right after choosing «New game».
    #[serde(default)]
    pub name: Option<String>,
    /// The rival's name, in FireRed: its speech is where the player gives them one. `None`: the player types
    /// it too, after their own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rival: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewGame {
    #[serde(default = "format")]
    pub format: u32,
    /// Where the player appears. `None`: the original opening.
    #[serde(default)]
    pub start: Option<Start>,
    /// Money at the start. `None`: the original amount.
    #[serde(default)]
    pub money: Option<u32>,
    /// The player can run from the first step.
    #[serde(default)]
    pub running_shoes: bool,
    /// A Pokémon the player has from the start.
    #[serde(default)]
    pub first_mon: Option<FirstMon>,
    /// Texts of the professor's speech the person has rewritten, by id (see
    /// [`BIRCH`] and [`OAK`]). The rest are the game's own.
    #[serde(default)]
    pub speech: BTreeMap<String, String>,
    /// Set when the game starts without the professor's speech: who the
    /// player is. `None`: the professor asks, as in the original game.
    #[serde(default)]
    pub hero: Option<Hero>,
}

impl Default for NewGame {
    fn default() -> Self {
        NewGame {
            format: FORMAT,
            start: None,
            money: None,
            running_shoes: false,
            first_mon: None,
            speech: BTreeMap::new(),
            hero: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Place {
    /// A message of the speech: a label of the speech's file.
    Message(&'static str),
    /// A word of a menu: a string of [`WORDS_FILE`], and the room it has, in pixels.
    Word(&'static str, u32),
    /// A message of the speech that is kept with the words, as one string of [`WORDS_FILE`].
    Line(&'static str),
}

impl Place {
    /// Which of the two files it is in: the speech's (0) or [`WORDS_FILE`] (1).
    fn file(self) -> usize {
        usize::from(!matches!(self, Place::Message(_)))
    }
}

/// What a professor says when a new game starts.
struct Speech {
    /// The text file with the messages.
    file: &'static str,
    /// The texts, in the order the player reads them.
    texts: &'static [(&'static str, Place)],
    /// The professor asks for the rival's name too.
    rival: bool,
}

/// Emerald's speech. What the professor says of his Pokémon is `gText_ThisIsAPokemon`: the speech file has a
/// `gText_Birch_Pokemon` too, which the game never shows.
const BIRCH: Speech = Speech { file: SPEECH_FILE, texts: TEXTS, rival: false };
const TEXTS: &[(&str, Place)] = &[
    ("welcome", Place::Message("gText_Birch_Welcome")),
    ("pokemon", Place::Line("gText_ThisIsAPokemon")),
    ("world", Place::Message("gText_Birch_MainSpeech")),
    ("and_you", Place::Message("gText_Birch_AndYouAre")),
    ("boy_or_girl", Place::Message("gText_Birch_BoyOrGirl")),
    ("boy", Place::Word("gText_Boy", WORD_WIDTH)),
    ("girl", Place::Word("gText_Girl", WORD_WIDTH)),
    ("your_name", Place::Message("gText_Birch_WhatsYourName")),
    ("so_its", Place::Message("gText_Birch_SoItsPlayer")),
    ("youre", Place::Message("gText_Birch_YourePlayer")),
    ("ready", Place::Message("gText_Birch_AreYouReady")),
];

/// FireRed's speech.
const OAK: Speech = Speech {
    file: SPEECH_FILE_FRLG,
    texts: &[
        ("welcome", Place::Message("gOakSpeech_Text_WelcomeToTheWorld")),
        ("this_world", Place::Message("gOakSpeech_Text_ThisWorld")),
        ("inhabited", Place::Message("gOakSpeech_Text_IsInhabitedFarAndWide")),
        ("study", Place::Message("gOakSpeech_Text_IStudyPokemon")),
        ("yourself", Place::Message("gOakSpeech_Text_TellMeALittleAboutYourself")),
        ("boy_or_girl", Place::Message("gOakSpeech_Text_AskPlayerGender")),
        ("boy", Place::Word("gText_Boy", WORD_WIDTH_FRLG)),
        ("girl", Place::Word("gText_Girl", WORD_WIDTH_FRLG)),
        ("your_name", Place::Message("gOakSpeech_Text_YourNameWhatIsIt")),
        ("so_its", Place::Message("gOakSpeech_Text_SoYourNameIsPlayer")),
        ("rival", Place::Message("gOakSpeech_Text_WhatWasHisName")),
        ("rival_again", Place::Message("gOakSpeech_Text_YourRivalsNameWhatWasIt")),
        ("rival_sure", Place::Message("gOakSpeech_Text_ConfirmRivalName")),
        ("rival_right", Place::Message("gOakSpeech_Text_RememberRivalsName")),
        ("ready", Place::Message("gOakSpeech_Text_LetsGo")),
    ],
    rival: true,
};

struct Files<'a> {
    host: &'a Host,
    root: &'a str,
}

impl Files<'_> {
    fn path(&self, rel: &str) -> PathBuf {
        self.host.file(self.root, rel)
    }
    fn text(&self, rel: &str) -> Result<String> {
        fs::read_to_string(self.path(rel)).map_err(|e| ForgeError::new("new_game_file", format!("{rel}: {e}")))
    }
    /// A file of Forge's own, or `None` if it has not been written yet.
    fn own<T: serde::de::DeserializeOwned>(&self, rel: &str) -> Result<Option<T>> {
        match fs::read_to_string(self.path(rel)) {
            Ok(s) => Ok(Some(serde_json::from_str(&s)?)),
            Err(e) if fs::absent(&e) => Ok(None),
            Err(e) => Err(e.into()),
        }
    }
    /// An unchanged file keeps its date, and `make` does not rebuild what uses it.
    fn write(&self, rel: &str, contents: &str) -> Result<()> {
        let p = self.path(rel);
        if fs::read_to_string(&p).ok().as_deref() == Some(contents) {
            return Ok(());
        }
        if let Some(dir) = p.parent() {
            fs::create_dir_all(dir)?;
        }
        fs::write(&p, contents).map_err(|e| ForgeError::new("new_game_file", format!("{rel}: {e}")))
    }
    fn write_json<T: Serialize>(&self, rel: &str, v: &T) -> Result<()> {
        self.write(rel, &(serde_json::to_string_pretty(v)? + "\n"))
    }
}

pub fn load(host: &Host, root: &str) -> Result<NewGame> {
    let game: NewGame = Files { host, root }.own(FILE)?.unwrap_or_default();
    if game.format > FORMAT {
        return Err(ForgeError::new("project_too_new", FILE));
    }
    Ok(game)
}

// ---------------------------------------------------------------- texts

/// The lines of a message in a text file of the engine: where they are, and
/// what they say without the final `$`.
fn message(text: &str, label: &str) -> Option<(Range<usize>, String)> {
    let head = format!("{label}::");
    let mut at = 0;
    let mut lines = text.split_inclusive('\n');
    loop {
        let line = lines.next()?;
        at += line.len();
        if line.trim_end() == head {
            break;
        }
    }
    let start = at;
    let mut body = String::new();
    for line in lines {
        let Some(said) = line.trim().strip_prefix(".string \"").and_then(|l| l.strip_suffix('"')) else { break };
        body.push_str(said);
        at += line.len();
    }
    Some((start..at, body.strip_suffix('$')?.to_string()))
}

/// A word in the engine's C texts: `const u8 name[] = _("…");`.
pub(crate) fn word(text: &str, name: &str) -> Option<(Range<usize>, String)> {
    let head = format!("const u8 {name}[] = _(\"");
    let start = text.find(&head)? + head.len();
    let len = text[start..].find("\");")?;
    Some((start..start + len, text[start..start + len].to_string()))
}

fn find(text: &str, place: Place) -> Option<(Range<usize>, String)> {
    match place {
        Place::Message(label) => message(text, label),
        Place::Word(name, _) | Place::Line(name) => word(text, name),
    }
}

/// The message Forge first took for what the professor says of his Pokémon, and the name its original was
/// kept under in [`ORIGINALS`]: the id of that text, which now keeps its own under [`kept_as`].
const UNSEEN: (&str, &str) = ("gText_Birch_Pokemon", "pokemon");

/// The name a text's original is kept under in [`ORIGINALS`].
fn kept_as(id: &str) -> &str {
    if id == UNSEEN.1 {
        "pokemon_shown"
    } else {
        id
    }
}

/// The pauses a message ends with: `\p` (wait for a button) and `{PAUSE n}` (wait a moment). The code that
/// shows each message counts on them (the professor's Pokémon comes out at one), so they stay whatever
/// the text says.
fn ending(body: &str) -> &str {
    let mut rest = body;
    loop {
        if let Some(r) = ["\\p", "\\n", "\\l"].iter().find_map(|code| rest.strip_suffix(code)) {
            rest = r;
        } else if let Some(at) = rest.rfind("{PAUSE ").filter(|&at| rest[at..].find('}') == Some(rest.len() - at - 1)) {
            rest = &rest[..at];
        } else {
            break;
        }
    }
    &body[rest.len()..]
}

/// A text of the game the way a person would type it: flowing lines, a blank
/// line between boxes, and the names of the player and the rival as Forge writes them.
fn plain(body: &str) -> String {
    let mut out = String::new();
    let mut rest = &body[..body.len() - ending(body).len()];
    while let Some(c) = rest.chars().next() {
        if let Some(r) = rest.strip_prefix("\\p") {
            out.push_str("\n\n");
            rest = r;
        } else if c == '\\' {
            // `\n` and `\l` break the line where the box ends; any other code has no place in a typed text.
            out.push(' ');
            let code = 1 + rest[1..].chars().next().map_or(0, char::len_utf8);
            rest = &rest[code..];
        } else if c == '{' {
            let end = rest.find('}').map_or(rest.len(), |i| i + 1);
            if let Some((tag, _)) = scene::NAME_TAGS.iter().find(|(_, code)| &rest[..end] == *code) {
                out.push_str(tag);
            }
            rest = &rest[end..];
        } else {
            out.push(c);
            rest = &rest[c.len_utf8()..];
        }
    }
    let boxes = out.split("\n\n").map(|b| b.split_whitespace().collect::<Vec<_>>().join(" "));
    boxes.filter(|b| !b.is_empty()).collect::<Vec<_>>().join("\n\n")
}

/// A message in game form as the lines of the text file it goes in: one per line of the box. What ends a
/// message that waits for a button goes on a line of its own or not, as the rest of that file has it.
fn string_lines(game: &str, file: &str) -> String {
    let mut out = String::new();
    let mut line = String::new();
    let mut chars = game.chars();
    while let Some(c) = chars.next() {
        line.push(c);
        if c == '\\' {
            if let Some(code) = chars.next() {
                line.push(code);
                out.push_str(&format!("\t.string \"{line}\"\n"));
                line.clear();
            }
        }
    }
    if line.is_empty() && file.contains("\\p$\"") && out.ends_with("\"\n") {
        out.truncate(out.len() - "\"\n".len());
        out.push_str("$\"\n");
    } else {
        out.push_str(&format!("\t.string \"{line}$\"\n"));
    }
    out
}

/// What a typed text becomes in the game's files, or why the game cannot take it.
fn game_form(font: &Font, id: &str, place: Place, text: &str, game_now: &str) -> Result<String> {
    let bad = |why: String| ForgeError::new("speech_bad", format!("{id}: {why}"));
    if let Some(c) = font.unsupported(text) {
        return Err(bad(format!("«{c}»")));
    }
    match place {
        Place::Message(_) | Place::Line(_) => {
            let made = format!("{}{}", scene::wrap(font, text), ending(game_now));
            let bytes = crate::base::bytes(&made);
            if bytes > scene::MAX_MESSAGE_BYTES {
                return Err(bad(format!("{bytes}/{}", scene::MAX_MESSAGE_BYTES)));
            }
            Ok(made)
        }
        Place::Word(_, room) => {
            let made = scene::escape(text.trim());
            let width = font.measure(text.trim());
            if text.trim().contains('\n') || width > room {
                return Err(bad(format!("{width}/{room}")));
            }
            Ok(made)
        }
    }
}

/// A text of the game's files as the interface shows it.
fn typed(place: Place, body: &str) -> String {
    match place {
        Place::Message(_) | Place::Line(_) => plain(body),
        Place::Word(..) => body.to_string(),
    }
}

/// A text in game form as `file`, where it goes, has it.
fn rendered(place: Place, game: &str, file: &str) -> String {
    match place {
        Place::Message(_) => string_lines(game, file),
        Place::Word(..) | Place::Line(_) => game.to_string(),
    }
}

/// The file with what the professor of a game says.
pub(crate) fn speech_file(game: Game) -> &'static str {
    match game {
        Game::Emerald => BIRCH.file,
        Game::Firered => OAK.file,
    }
}

/// What he says that is not there but with the words of the menus, from the file of those.
pub(crate) fn said_apart(game: Game, words: &str) -> Vec<String> {
    let lines = |speech: &Speech| -> Vec<Place> {
        speech.texts.iter().map(|(_, place)| *place).filter(|p| matches!(p, Place::Line(_))).collect()
    };
    let lines = lines(if game == Game::Emerald { &BIRCH } else { &OAK });
    lines.into_iter().filter_map(|place| find(words, place)).map(|(_, text)| text).collect()
}

/// What the professor of this project's game says.
fn speech_of(project: &Project) -> &'static Speech {
    match project.manifest.game {
        Game::Emerald => &BIRCH,
        Game::Firered => &OAK,
    }
}

/// Puts the person's texts in the engine's files. A text they have not
/// touched, or have given back, is the game's own.
pub fn sync(host: &Host, project: &Project, game: &NewGame) -> Result<()> {
    fs::together(host, &project.root, || {
        let f = Files { host, root: &project.root };
        let mut originals: BTreeMap<String, String> = f.own(ORIGINALS)?.unwrap_or_default();
        if game.speech.is_empty() && originals.is_empty() {
            return Ok(());
        }
        let speech = speech_of(project);
        let font = Font::load(host, &project.root)?;
        let mut files = [f.text(speech.file)?, f.text(WORDS_FILE)?];
        let kept = originals.clone();
        // What was once written over the message the game never shows goes back to what it was.
        if let Some(original) = originals.remove(UNSEEN.1) {
            if let Some((range, _)) = message(&files[0], UNSEEN.0) {
                let lines = string_lines(&original, &files[0]);
                files[0].replace_range(range, &lines);
            }
        }
        for &(id, place) in speech.texts {
            let file = &mut files[place.file()];
            let Some((range, now)) = find(file, place) else {
                if game.speech.contains_key(id) {
                    return Err(ForgeError::new("speech_missing", id));
                }
                continue;
            };
            let original = originals.get(kept_as(id)).cloned();
            let wanted = match (game.speech.get(id), &original) {
                (Some(text), _) => game_form(&font, id, place, text, original.as_deref().unwrap_or(&now))?,
                (None, Some(original)) => original.clone(),
                (None, None) => continue,
            };
            if wanted != now {
                originals.entry(kept_as(id).to_string()).or_insert(now);
                let made = rendered(place, &wanted, file);
                file.replace_range(range, &made);
            }
        }
        // First the game's own texts, so they are never lost.
        if originals != kept {
            f.write_json(ORIGINALS, &originals)?;
        }
        f.write(speech.file, &files[0])?;
        f.write(WORDS_FILE, &files[1])
    })
}

// ---------------------------------------------------------------- view

/// A text of the speech as the original game has it.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct SpeechText {
    pub id: &'static str,
    /// The way a person would type it.
    pub game: String,
    /// Widest it can be, in pixels, when it is a word of a menu.
    pub max_width: Option<u32>,
}

/// What the interface needs to ask about a new game.
#[derive(Debug, Clone, Serialize)]
pub struct View {
    pub settings: NewGame,
    /// Empty when this engine's speech cannot be rewritten.
    pub speech: Vec<SpeechText>,
    /// This game's professor asks for the rival's name too: without him, somebody has to give them one.
    pub rival: bool,
    pub original_money: u32,
    pub max_money: u32,
    /// Letters of the player's name, at most.
    pub name_length: usize,
}

pub fn view(host: &Host, project: &Project) -> Result<View> {
    let f = Files { host, root: &project.root };
    let settings = load(host, &project.root)?;
    let mut speech = Vec::new();
    let said = speech_of(project);
    let originals: BTreeMap<String, String> = f.own(ORIGINALS)?.unwrap_or_default();
    let files = [f.text(said.file).unwrap_or_default(), f.text(WORDS_FILE).unwrap_or_default()];
    for &(id, place) in said.texts {
        let now = find(&files[place.file()], place).map(|(_, body)| body);
        let Some(body) = originals.get(kept_as(id)).cloned().or(now) else {
            // An engine without this text: the speech is left alone.
            speech.clear();
            break;
        };
        let max_width = match place {
            Place::Word(_, room) => Some(room),
            Place::Message(_) | Place::Line(_) => None,
        };
        speech.push(SpeechText { id, game: typed(place, &body), max_width });
    }
    Ok(View {
        settings,
        speech,
        rival: said.rival,
        original_money: ORIGINAL_MONEY,
        max_money: MAX_MONEY,
        name_length: NAME_LENGTH,
    })
}

// ---------------------------------------------------------------- save

fn map_name_ok(name: &str) -> bool {
    !name.is_empty() && name.len() <= 80 && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// The start as the engine names it, if the map is in the game and the tile is one of it that the player can
/// stand on: a game that starts on a map it does not have stops there, and one that starts inside a wall
/// leaves the player unable to take a step.
fn spot(f: &Files, start: &Start) -> Result<Spot> {
    let bad = || ForgeError::new("start_bad", format!("{} {},{}", start.map, start.x, start.y));
    if !map_name_ok(&start.map) {
        return Err(bad());
    }
    let map: Value = serde_json::from_str(&f.text(&format!("data/maps/{}/map.json", start.map)).map_err(|_| bad())?)?;
    if !crate::project::game_of(f.host, f.root).has(&map) {
        return Err(bad());
    }
    let layouts: Value = serde_json::from_str(&f.text("data/layouts/layouts.json")?)?;
    let layout =
        layouts["layouts"].as_array().into_iter().flatten().find(|l| l["id"] == map["layout"]).ok_or_else(bad)?;
    let (w, h) = (layout["width"].as_i64().unwrap_or(0), layout["height"].as_i64().unwrap_or(0));
    let id = map["id"].as_str().ok_or_else(bad)?;
    if start.x < 0 || start.y < 0 || start.x >= w || start.y >= h {
        return Err(bad());
    }
    // Each tile of the drawing is two bytes, and bits 10 and 11 say whether it stops whoever walks into it.
    let blocks = fs::read(f.path(layout["blockdata_filepath"].as_str().ok_or_else(bad)?)).map_err(|_| bad())?;
    let at = ((start.y * w + start.x) * 2) as usize;
    let tile = blocks.get(at..at + 2).map(|b| u16::from_le_bytes([b[0], b[1]])).ok_or_else(bad)?;
    if (tile >> 10) & 3 != 0 {
        return Err(bad());
    }
    Ok(Spot { map: id.to_string(), x: start.x, y: start.y })
}

/// The player as the engine needs it, and the rival in the game that asks for them: the names in the game's
/// letters, and empty the ones that the player types.
fn hero(host: &Host, project: &Project, hero: &Hero) -> Result<crate::hooks::Hero> {
    let letters = |name: &Option<String>, bad: fn(&str) -> ForgeError| -> Result<Vec<u8>> {
        let Some(name) = name.as_deref().map(str::trim) else { return Ok(Vec::new()) };
        let letters = Font::load(host, &project.root)?.encode(name).ok_or_else(|| bad(name))?;
        if letters.is_empty() || letters.len() > NAME_LENGTH {
            return Err(bad(name));
        }
        Ok(letters)
    };
    let name = letters(&hero.name, |name| ForgeError::new("hero_name_bad", name))?;
    let rival = || letters(&hero.rival, |name| ForgeError::new("rival_name_bad", name));
    Ok(crate::hooks::Hero { girl: hero.girl, name, rival: speech_of(project).rival.then(rival).transpose()? })
}

/// What the engine has to do for these choices. Fails if the start is not a
/// tile of a map of the project any more, or the game cannot write the name.
pub fn hooks(host: &Host, project: &Project, game: &NewGame) -> Result<Hooks> {
    let f = Files { host, root: &project.root };
    let h = Hooks {
        test: false,
        start: game.start.as_ref().map(|s| spot(&f, s)).transpose()?,
        money: game.money,
        running_shoes: game.running_shoes,
        first_mon: game.first_mon.as_ref().map(|m| (m.species.clone(), m.level)),
        hero: game.hero.as_ref().map(|who| hero(host, project, who)).transpose()?,
        // Not part of a new game: the build takes it from the title screen's choices.
        title: Default::default(),
        // Nor are the menus: the build takes them from their own stage.
        menu: Default::default(),
        // Nor what the scenes ask for: the build knows once it has written them.
        scenes: Default::default(),
        // Nor the rules, which are of every game of it.
        rules: Default::default(),
        people_gone: false,
        seams: false,
        maps: None,
        quiet: None,
        words: false,
        // Only a test has one.
        situation: None,
    };
    crate::hooks::check(&h)?;
    Ok(h)
}

/// Keeps the person's choices, after making sure the game can take them.
/// A text left blank, or typed just as the game has it, stays the game's own.
pub fn save(host: &Host, project: &Project, game: &NewGame) -> Result<NewGame> {
    fs::together(host, &project.root, || {
        let f = Files { host, root: &project.root };
        let mut game = game.clone();
        game.format = FORMAT;
        game.speech.retain(|_, text| !text.trim().is_empty());
        if let Some(who) = &mut game.hero {
            who.name = who.name.take().map(|n| n.trim().to_string());
            // Emerald's rival has the name the game gives them.
            who.rival = who.rival.take().filter(|_| speech_of(project).rival).map(|n| n.trim().to_string());
        }
        hooks(host, project, &game)?;
        if !game.speech.is_empty() {
            let speech = speech_of(project);
            let font = Font::load(host, &project.root)?;
            let originals: BTreeMap<String, String> = f.own(ORIGINALS)?.unwrap_or_default();
            let files = [f.text(speech.file)?, f.text(WORDS_FILE)?];
            let mut mine = BTreeMap::new();
            for (id, text) in &game.speech {
                let missing = || ForgeError::new("speech_missing", id.clone());
                let known = speech.texts.iter().find(|(known, _)| known == id);
                let place = known.map(|&(_, place)| place).ok_or_else(missing)?;
                let now = find(&files[place.file()], place).map(|(_, body)| body);
                let body = originals.get(kept_as(id.as_str())).cloned().or(now).ok_or_else(missing)?;
                if text.trim() == typed(place, &body) {
                    continue;
                }
                game_form(&font, id, place, text, &body)?;
                mine.insert(id.clone(), text.clone());
            }
            game.speech = mine;
        }
        f.write_json(FILE, &game)?;
        Ok(game)
    })
}

// ---------------------------------------------------------------- maps that change

/// The tile a new game starts on, if it is on this map.
pub(crate) fn start_on(host: &Host, root: &str, map: &str) -> Result<Option<(i64, i64)>> {
    Ok(load(host, root)?.start.filter(|s| s.map == map).map(|s| (s.x, s.y)))
}

/// Moves the start with its map when the map changes size.
pub(crate) fn move_start(host: &Host, root: &str, map: &str, to: (i64, i64)) -> Result<()> {
    fs::together(host, root, || {
        let mut game = load(host, root)?;
        match &mut game.start {
            Some(s) if s.map == map && (s.x, s.y) != to => (s.x, s.y) = to,
            _ => return Ok(()),
        }
        Files { host, root }.write_json(FILE, &game)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // Made-up lines with the shape of the game's file, never its text.
    const SPEECH: &str = "gText_Birch_Welcome::\n\t.string \"Hello! What a long wait!\\p\"\n\t.string \"People around here call me the SAMPLE\\n\"\n\t.string \"TEACHER.\\p\"\n\t.string \"$\"\n\ngText_Birch_Pokemon::\n\t.string \"We call this one a “SAMPLE.”\\p\"\n\t.string \"\\n\"\n\t.string \"$\"\n\ngText_Birch_SoItsPlayer::\n\t.string \"Is it {PLAYER}{KUN}, then?$\"\n";

    fn font() -> Font {
        let charmap: String = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyzéáñ¿?¡!.,' “”"
            .chars()
            .enumerate()
            .map(|(i, c)| format!("'{c}' = {:02X}\n", i + 1))
            .collect();
        Font::parse(&charmap, &format!("gFontNormalLatinGlyphWidths[] = {{{}}};", vec!["6"; 100].join(",")))
    }

    #[test]
    fn reads_messages_the_way_people_type() {
        let (range, body) = message(SPEECH, "gText_Birch_Welcome").unwrap();
        assert!(SPEECH[range].starts_with("\t.string \"Hello!") && body.ends_with("TEACHER.\\p"));
        assert_eq!(ending(&body), "\\p");
        assert_eq!(plain(&body), "Hello! What a long wait!\n\nPeople around here call me the SAMPLE TEACHER.");
        let (_, pokemon) = message(SPEECH, "gText_Birch_Pokemon").unwrap();
        assert_eq!(ending(&pokemon), "\\p\\n");
        assert_eq!(plain(&pokemon), "We call this one a “SAMPLE.”");
        let (_, so) = message(SPEECH, "gText_Birch_SoItsPlayer").unwrap();
        assert_eq!((ending(&so), plain(&so).as_str()), ("", "Is it {JUGADOR}, then?"));
        assert!(message(SPEECH, "gText_Birch_Nothing").is_none());
    }

    #[test]
    fn reads_words() {
        let c = "const u8 gText_Boy[] = _(\"BOY\");\nconst u8 gText_Girl[] = _(\"GIRL\");\n";
        let (range, body) = word(c, "gText_Girl").unwrap();
        assert_eq!((&c[range], body.as_str()), ("GIRL", "GIRL"));
        assert!(word(c, "gText_Other").is_none());
    }

    #[test]
    fn writes_messages_with_the_pauses_of_the_game() {
        let f = font();
        let made = game_form(
            &f,
            "welcome",
            Place::Message("gText_Birch_Welcome"),
            "¡Hola, {JUGADOR}!\n\nBienvenido a mi juego, donde todo es nuevo y nada es lo que parece.",
            "Hi!\\p",
        )
        .unwrap();
        assert_eq!(made, "¡Hola, {PLAYER}!\\pBienvenido a mi juego, donde todo\\nes nuevo y nada es lo que parece.\\p");
        assert_eq!(
            string_lines(&made, SPEECH),
            "\t.string \"¡Hola, {PLAYER}!\\p\"\n\t.string \"Bienvenido a mi juego, donde todo\\n\"\n\t.string \"es nuevo y nada es lo que parece.\\p\"\n\t.string \"$\"\n"
        );
        // What Forge writes reads back as what was typed.
        let file = format!("x::\n{}", string_lines(&made, SPEECH));
        let (_, body) = message(&file, "x").unwrap();
        assert_eq!(body, made);
        // A file that ends its messages on the last line of the text gets them like that.
        let inline = "y::\n\t.string \"Yes?\\p$\"\n";
        let lines = string_lines(&made, inline);
        assert!(lines.ends_with("\t.string \"es nuevo y nada es lo que parece.\\p$\"\n") && !lines.contains("\"$\""));
        assert_eq!(message(&format!("x::\n{lines}"), "x").unwrap().1, made);
        assert_eq!(string_lines("Yes?", inline), "\t.string \"Yes?$\"\n");
        assert_eq!(
            plain(&body),
            "¡Hola, {JUGADOR}!\n\nBienvenido a mi juego, donde todo es nuevo y nada es lo que parece."
        );
    }

    #[test]
    fn refuses_what_the_game_cannot_show() {
        let f = font();
        let place = Place::Message("gText_Birch_Welcome");
        assert_eq!(game_form(&f, "welcome", place, "Hola 😀", "").unwrap_err().code, "speech_bad");
        assert!(game_form(&f, "welcome", place, &"palabra ".repeat(200), "").is_err());
        let menu = Place::Word("gText_Boy", WORD_WIDTH);
        assert_eq!(game_form(&f, "boy", menu, " CHICO ", "BOY").unwrap(), "CHICO");
        assert!(game_form(&f, "boy", menu, "MUCHACHO", "BOY").is_err());
        // FireRed's menu has more room.
        assert!(game_form(&f, "boy", Place::Word("gText_Boy", WORD_WIDTH_FRLG), "MUCHACHO", "BOY").is_ok());
    }

    fn project(dir: &std::path::Path, game: &str) -> Project {
        std::fs::create_dir_all(dir.join("forge")).unwrap();
        let manifest = format!(
            "{{\"format\":1,\"name\":\"Prueba\",\"game\":\"{game}\",\"engine\":{{\"repo\":\"\",\"tag\":\"\"}}}}"
        );
        std::fs::write(dir.join(crate::project::MANIFEST), manifest).unwrap();
        crate::project::open(&Host::Native, &dir.to_string_lossy()).unwrap()
    }

    /// With `FORGE_TEST_DECOMP`: the real speech is rewritten and given back, and
    /// the start is checked against the real maps.
    #[test]
    fn real_speech_and_start() {
        let Ok(decomp) = std::env::var("FORGE_TEST_DECOMP") else { return };
        let decomp = std::path::Path::new(&decomp);
        let dir = std::env::temp_dir().join(format!("forge-newgame-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for rel in [
            SPEECH_FILE,
            WORDS_FILE,
            "charmap.txt",
            "src/fonts.c",
            "data/layouts/layouts.json",
            "data/layouts/Route119/map.bin",
            "data/maps/Route119/map.json",
            "data/maps/LittlerootTown/map.json",
            "data/maps/PalletTown_Frlg/map.json",
        ] {
            std::fs::create_dir_all(dir.join(rel).parent().unwrap()).unwrap();
            std::fs::copy(decomp.join(rel), dir.join(rel)).unwrap();
        }
        let host = Host::Native;
        let p = project(&dir, "emerald");
        let now = |rel: &str| std::fs::read_to_string(dir.join(rel)).unwrap();
        let before = |rel: &str| std::fs::read_to_string(decomp.join(rel)).unwrap();

        // Every text of the real game is found and reads without game codes.
        let v = view(&host, &p).unwrap();
        assert_eq!(v.speech.len(), TEXTS.len());
        assert!(!v.rival);
        assert_eq!(v.settings, NewGame::default());
        for t in &v.speech {
            assert!(!t.game.is_empty() && !t.game.contains('\\') && !t.game.contains('$'), "{}: {}", t.id, t.game);
        }
        let text = |id: &str| v.speech.iter().find(|t| t.id == id).unwrap().game.clone();
        // The player's name reads as people type it, and the greeting comes in several boxes.
        assert!(
            text("so_its").contains("{JUGADOR}")
                && !text("so_its").contains("{PLAYER}")
                && !text("so_its").contains("{KUN}")
        );
        // The two words of the question are the game's own, whatever language it is in.
        let (boy, girl) = (text("boy"), text("girl"));
        assert!(boy != girl && before(WORDS_FILE).contains(&format!("const u8 gText_Boy[] = _(\"{boy}\");")));
        assert!(before(WORDS_FILE).contains(&format!("const u8 gText_Girl[] = _(\"{girl}\");")));
        assert!(text("welcome").split("\n\n").count() >= 3, "{}", text("welcome"));
        // Nothing chosen: nothing is written.
        sync(&host, &p, &v.settings).unwrap();
        assert_eq!(now(SPEECH_FILE), before(SPEECH_FILE));
        assert!(!dir.join(ORIGINALS).exists());

        // The game's own texts, typed back, are not kept as the person's: the game's files
        // stay as they came, with the line breaks their writers chose.
        let mut same = NewGame::default();
        for t in &v.speech {
            same.speech.insert(t.id.to_string(), format!(" {} ", t.game));
        }
        let same = save(&host, &p, &same).unwrap();
        assert!(same.speech.is_empty());
        sync(&host, &p, &same).unwrap();
        assert_eq!(now(SPEECH_FILE), before(SPEECH_FILE));
        assert_eq!(now(WORDS_FILE), before(WORDS_FILE));
        assert!(!dir.join(ORIGINALS).exists());

        // A speech in Spanish, a start on a tall map and the rest of the choices.
        let mut mine = NewGame {
            start: Some(Start { map: "Route119".into(), x: 20, y: 130 }),
            money: Some(500),
            running_shoes: true,
            first_mon: Some(FirstMon { species: "SPECIES_MUDKIP".into(), level: 7 }),
            ..Default::default()
        };
        mine.speech.insert(
            "welcome".into(),
            "¡Hola! Perdona la espera.\n\n¡Te doy la bienvenida a la región de Forja!".into(),
        );
        mine.speech.insert("so_its".into(), "¿Así que te llamas {JUGADOR}?".into());
        mine.speech
            .insert("pokemon".into(), "Y esta criatura es una de las que viven en el mundo que vas a conocer.".into());
        mine.speech.insert("boy".into(), "CHICO".into());
        mine.speech.insert("girl".into(), "CHICA".into());
        mine.speech.insert("world".into(), "   ".into());
        let mine = save(&host, &p, &mine).unwrap();
        assert!(!mine.speech.contains_key("world"));
        assert_eq!(load(&host, &p.root).unwrap(), mine);
        sync(&host, &p, &mine).unwrap();
        let speech = now(SPEECH_FILE);
        assert!(speech.contains("gText_Birch_Welcome::\n\t.string \"¡Hola! Perdona la espera.\\p\"\n\t.string \"¡Te doy la bienvenida a la región de\\n\"\n\t.string \"Forja!\\p\"\n\t.string \"$\"\n\ngText_Birch_Pokemon::"));
        assert!(speech.contains("gText_Birch_SoItsPlayer::\n\t.string \"¿Así que te llamas {PLAYER}?$\"\n"));
        // The texts that were not touched are byte for byte the game's.
        let (_, main_now) = message(&speech, "gText_Birch_MainSpeech").unwrap();
        assert_eq!(main_now, message(&before(SPEECH_FILE), "gText_Birch_MainSpeech").unwrap().1);
        let words = now(WORDS_FILE);
        assert!(words.contains("const u8 gText_Boy[] = _(\"CHICO\");\nconst u8 gText_Girl[] = _(\"CHICA\");\n"));
        // What the professor says of his Pokémon is the text the game shows, which is kept with the words. It
        // still ends with the pause at which the Pokémon comes out, and the message of the speech file that
        // the game never shows is left alone.
        let (_, shown) = word(&before(WORDS_FILE), "gText_ThisIsAPokemon").unwrap();
        assert!(shown.ends_with("{PAUSE 96}\\p") && text("pokemon") == plain(&shown), "{shown}");
        let mine_shown = "Y esta criatura es una de las que viven\\nen el mundo que vas a conocer.{PAUSE 96}\\p";
        assert!(words.contains(&format!("const u8 gText_ThisIsAPokemon[] = _(\"{mine_shown}\");\n")));
        let unseen = |file: &str| message(file, UNSEEN.0).unwrap().1;
        assert_eq!(unseen(&speech), unseen(&before(SPEECH_FILE)));
        // Only those three texts changed.
        assert_eq!(
            words.len() + boy.len() + girl.len() + shown.len(),
            before(WORDS_FILE).len() + "CHICO".len() + "CHICA".len() + mine_shown.len()
        );
        // The interface still shows the game's own words next to the person's.
        let v2 = view(&host, &p).unwrap();
        assert_eq!(v2.speech, v.speech);
        assert_eq!(v2.settings.speech["boy"], "CHICO");
        let h = hooks(&host, &p, &mine).unwrap();
        assert_eq!(h.start, Some(Spot { map: "MAP_ROUTE119".into(), x: 20, y: 130 }));
        assert_eq!((h.money, h.running_shoes), (Some(500), true));
        assert_eq!(h.first_mon, Some(("SPECIES_MUDKIP".into(), 7)));
        assert_eq!(h.hero, None);

        // No professor: the person says who the player is. The name goes in the game's own
        // letters, accents and all, and no longer than the game's names.
        let hero = |girl, name: Option<&str>| NewGame {
            hero: Some(Hero { girl, name: name.map(str::to_string), rival: None }),
            ..mine.clone()
        };
        let named = save(&host, &p, &hero(true, Some(" Ñandú "))).unwrap();
        assert_eq!(named.hero, Some(Hero { girl: true, name: Some("Ñandú".into()), rival: None }));
        // (the engine's letters: Ñ 14, a D5, n E2, d D8, ú 27)
        let made = hooks(&host, &p, &named).unwrap().hero.unwrap();
        assert_eq!((made.girl, made.name, made.rival), (true, vec![0x14, 0xD5, 0xE2, 0xD8, 0x27], None));
        // Emerald's rival has a name already: one given here is not kept, and the project's file says nothing of it.
        let mut rival = hero(true, Some("Ñandú"));
        rival.hero.as_mut().unwrap().rival = Some("NOMBRE DEMASIADO LARGO".into());
        assert_eq!(save(&host, &p, &rival).unwrap(), named);
        assert!(!now(FILE).contains("rival"));
        let typed = save(&host, &p, &hero(false, None)).unwrap();
        let player_types = crate::hooks::Hero { girl: false, name: vec![], rival: None };
        assert_eq!(hooks(&host, &p, &typed).unwrap().hero, Some(player_types));
        // The person's texts stay kept while the professor is away.
        assert_eq!(typed.speech, mine.speech);
        for bad in [Some("OCHOLETR"), Some(""), Some("   "), Some("A😀"), Some("{A}"), Some("A$B")] {
            assert_eq!(save(&host, &p, &hero(false, bad)).unwrap_err().code, "hero_name_bad", "{bad:?}");
        }
        assert_eq!(load(&host, &p.root).unwrap(), typed);
        let mine = save(&host, &p, &mine).unwrap();

        // What the game cannot take is refused before anything is kept.
        for bad in [
            NewGame { start: Some(Start { map: "Route119".into(), x: 40, y: 0 }), ..Default::default() },
            NewGame { start: Some(Start { map: "NoExiste".into(), x: 0, y: 0 }), ..Default::default() },
            NewGame { start: Some(Start { map: "../LittlerootTown".into(), x: 0, y: 0 }), ..Default::default() },
            // a tree: nobody could take a step from it
            NewGame { start: Some(Start { map: "Route119".into(), x: 0, y: 0 }), ..Default::default() },
            // a town of the other game the engine carries, which is not in this one
            NewGame { start: Some(Start { map: "PalletTown_Frlg".into(), x: 5, y: 5 }), ..Default::default() },
        ] {
            assert_eq!(save(&host, &p, &bad).unwrap_err().code, "start_bad", "{:?}", bad.start);
        }
        let mut emoji = NewGame::default();
        emoji.speech.insert("welcome".into(), "Hola 😀".into());
        assert_eq!(save(&host, &p, &emoji).unwrap_err().code, "speech_bad");
        let mut unknown = NewGame::default();
        unknown.speech.insert("nothing".into(), "Hola".into());
        assert_eq!(save(&host, &p, &unknown).unwrap_err().code, "speech_missing");
        assert_eq!(load(&host, &p.root).unwrap(), mine);

        // The start moves with its map.
        assert_eq!(start_on(&host, &p.root, "Route119").unwrap(), Some((20, 130)));
        assert_eq!(start_on(&host, &p.root, "LittlerootTown").unwrap(), None);
        move_start(&host, &p.root, "Route119", (22, 131)).unwrap();
        assert_eq!(start_on(&host, &p.root, "Route119").unwrap(), Some((22, 131)));

        // Giving everything back leaves the game as it came.
        let plain_again = save(&host, &p, &NewGame::default()).unwrap();
        sync(&host, &p, &plain_again).unwrap();
        assert_eq!(now(SPEECH_FILE), before(SPEECH_FILE));
        assert_eq!(now(WORDS_FILE), before(WORDS_FILE));

        // A project of when Forge wrote that text over the message the game never shows: the message goes back
        // to what it was, and the person's words are at last where the game reads them.
        let (range, original) = message(&before(SPEECH_FILE), UNSEEN.0).unwrap();
        let mut old_speech = before(SPEECH_FILE);
        old_speech.replace_range(range, &string_lines("Mira qué criatura.\\p\\n", SPEECH));
        std::fs::write(dir.join(SPEECH_FILE), old_speech).unwrap();
        std::fs::write(dir.join(ORIGINALS), serde_json::to_string(&BTreeMap::from([(UNSEEN.1, &original)])).unwrap())
            .unwrap();
        let mut old = NewGame::default();
        old.speech.insert("pokemon".into(), "Mira qué criatura.".into());
        std::fs::write(dir.join(FILE), serde_json::to_string(&old).unwrap()).unwrap();
        let old = load(&host, &p.root).unwrap();
        assert_eq!(view(&host, &p).unwrap().speech, v.speech);
        sync(&host, &p, &old).unwrap();
        assert_eq!(now(SPEECH_FILE), before(SPEECH_FILE));
        assert!(now(WORDS_FILE).contains("const u8 gText_ThisIsAPokemon[] = _(\"Mira qué criatura.{PAUSE 96}\\p\");\n"));
        let kept: BTreeMap<String, String> = serde_json::from_str(&now(ORIGINALS)).unwrap();
        assert_eq!(kept, BTreeMap::from([(kept_as("pokemon").to_string(), shown.clone())]));
        // and it is given back like any other
        sync(&host, &p, &save(&host, &p, &NewGame::default()).unwrap()).unwrap();
        assert_eq!((now(SPEECH_FILE), now(WORDS_FILE)), (before(SPEECH_FILE), before(WORDS_FILE)));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// With `FORGE_TEST_DECOMP`: the same in FireRed, whose professor asks for the rival's name too.
    #[test]
    fn real_speech_and_start_of_firered() {
        let Ok(decomp) = std::env::var("FORGE_TEST_DECOMP") else { return };
        let decomp = std::path::Path::new(&decomp);
        let dir = std::env::temp_dir().join(format!("forge-newgame-frlg-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for rel in [
            SPEECH_FILE,
            SPEECH_FILE_FRLG,
            WORDS_FILE,
            "charmap.txt",
            "src/fonts.c",
            "src/oak_speech.c",
            "data/layouts/layouts.json",
            "data/maps/PalletTown_Frlg/map.json",
            "data/layouts/PalletTown_Frlg/map.bin",
            "data/maps/LittlerootTown/map.json",
        ] {
            std::fs::create_dir_all(dir.join(rel).parent().unwrap()).unwrap();
            std::fs::copy(decomp.join(rel), dir.join(rel)).unwrap();
        }
        let host = Host::Native;
        let p = project(&dir, "firered");
        let now = |rel: &str| std::fs::read_to_string(dir.join(rel)).unwrap();
        let before = |rel: &str| std::fs::read_to_string(decomp.join(rel)).unwrap();

        // Every text the professor says is found, reads without game codes, and is one the game shows.
        let v = view(&host, &p).unwrap();
        assert_eq!(v.speech.len(), OAK.texts.len());
        assert!(v.rival);
        for t in &v.speech {
            assert!(!t.game.is_empty() && !t.game.contains('\\') && !t.game.contains('$'), "{}: {}", t.id, t.game);
        }
        // Forge writes a message just as the file has it, which is how it gives them back.
        for file in [SPEECH_FILE, SPEECH_FILE_FRLG] {
            let text = before(file);
            for (_, place) in BIRCH.texts.iter().chain(OAK.texts) {
                if let Some((range, body)) = find(&text, *place) {
                    assert_eq!(rendered(*place, &body, &text), text[range], "{place:?}");
                }
            }
        }
        let shown = before("src/oak_speech.c");
        for (id, place) in OAK.texts {
            let (Place::Message(name) | Place::Word(name, _) | Place::Line(name)) = place;
            assert!(shown.contains(name), "{id}");
        }
        // Nothing the professor says is left out.
        let said = before(SPEECH_FILE_FRLG).lines().filter(|l| l.starts_with("gOakSpeech_Text_")).count();
        assert_eq!(said, OAK.texts.iter().filter(|(_, place)| matches!(place, Place::Message(_))).count());
        // The menu of the two words is this wide, and they start 8 pixels into it.
        let menu = &shown[shown.find("    [WIN_INTRO_BOYGIRL] =\n").unwrap()..];
        assert!(menu[..menu.find('}').unwrap()].contains("        .width = 9,\n"));
        assert!(shown.contains("tMenuWindowId, FONT_NORMAL, 8, 17, sOakSpeechResources->textColor, 0, gText_Girl);"));
        assert_eq!(9 * 8 - 8, WORD_WIDTH_FRLG + 8);
        let text = |id: &str| v.speech.iter().find(|t| t.id == id).unwrap().game.clone();
        assert!(text("so_its").contains("{JUGADOR}") && text("ready").contains("{JUGADOR}"));
        assert!(text("rival_sure").contains("{RIVAL}") && text("rival_right").contains("{RIVAL}"));

        // The game's own texts, typed back, change nothing.
        let mut same = NewGame::default();
        for t in &v.speech {
            same.speech.insert(t.id.to_string(), t.game.clone());
        }
        let same = save(&host, &p, &same).unwrap();
        assert!(same.speech.is_empty());
        sync(&host, &p, &same).unwrap();
        assert!(now(SPEECH_FILE_FRLG) == before(SPEECH_FILE_FRLG) && now(WORDS_FILE) == before(WORDS_FILE));
        assert!(!dir.join(ORIGINALS).exists());

        let mut mine =
            NewGame { start: Some(Start { map: "PalletTown_Frlg".into(), x: 5, y: 9 }), ..Default::default() };
        mine.speech.insert("welcome".into(), "¡Hola! Perdona la espera.\n\n¡Te doy la bienvenida!".into());
        mine.speech.insert("this_world".into(), "En este mundo…".into());
        mine.speech.insert("rival_sure".into(), "¿Se llamaba {RIVAL}?".into());
        mine.speech.insert("ready".into(), "¡{JUGADOR}!\n\n¡{RIVAL} te espera!".into());
        mine.speech.insert("boy".into(), "MUCHACHO".into());
        let mine = save(&host, &p, &mine).unwrap();
        sync(&host, &p, &mine).unwrap();
        let speech = now(SPEECH_FILE_FRLG);
        let end = if before(SPEECH_FILE_FRLG).contains("\\p$\"") { "$" } else { "\"\n\t.string \"$" };
        for made in [
            &format!("gOakSpeech_Text_WelcomeToTheWorld::\n\t.string \"¡Hola! Perdona la espera.\\p\"\n\t.string \"¡Te doy la bienvenida!\\p{end}\"\n\ngOakSpeech_Text_ThisWorld::\n\t.string \"En este mundo…$\"\n"),
            "gOakSpeech_Text_ConfirmRivalName::\n\t.string \"¿Se llamaba {RIVAL}?$\"\n",
            "gOakSpeech_Text_LetsGo::\n\t.string \"¡{PLAYER}!\\p\"\n\t.string \"¡{RIVAL} te espera!$\"\n",
        ] {
            assert!(speech.contains(made), "{made}");
        }
        // The rest is byte for byte the game's: the other texts of the file and Emerald's speech.
        for (id, place) in OAK.texts.iter().filter(|(id, _)| !mine.speech.contains_key(*id)) {
            let file = [SPEECH_FILE_FRLG, WORDS_FILE][place.file()];
            assert_eq!(find(&now(file), *place).unwrap().1, find(&before(file), *place).unwrap().1, "{id}");
        }
        let first = |text: &str| text[..text.find("gOakSpeech_Text_AskPlayerGender::").unwrap()].to_string();
        assert_eq!(first(&speech), first(&before(SPEECH_FILE_FRLG)));
        assert!(now(WORDS_FILE).contains("const u8 gText_Boy[] = _(\"MUCHACHO\");\n"));
        assert_eq!(now(SPEECH_FILE), before(SPEECH_FILE));
        assert_eq!(view(&host, &p).unwrap().speech, v.speech);
        assert_eq!(hooks(&host, &p, &mine).unwrap().start.unwrap().map, "MAP_PALLET_TOWN");

        // No professor: the player and the rival, each with a name of the person's or one the player types.
        let hero = |name: Option<&str>, rival: Option<&str>| NewGame {
            hero: Some(Hero { girl: true, name: name.map(str::to_string), rival: rival.map(str::to_string) }),
            ..mine.clone()
        };
        let both = save(&host, &p, &hero(Some("Ana"), Some(" Ñandú "))).unwrap();
        assert_eq!(both.hero.as_ref().unwrap().rival.as_deref(), Some("Ñandú"));
        assert_eq!(load(&host, &p.root).unwrap(), both);
        let made = hooks(&host, &p, &both).unwrap().hero.unwrap();
        assert_eq!((made.name, made.rival), (vec![0xBB, 0xE2, 0xD5], Some(vec![0x14, 0xD5, 0xE2, 0xD8, 0x27])));
        let typed = save(&host, &p, &hero(None, None)).unwrap();
        let made = hooks(&host, &p, &typed).unwrap().hero.unwrap();
        assert_eq!((made.name, made.rival), (vec![], Some(vec![])));
        assert_eq!(save(&host, &p, &hero(None, Some("OCHOLETR"))).unwrap_err().code, "rival_name_bad");
        assert_eq!(save(&host, &p, &hero(Some("A😀"), None)).unwrap_err().code, "hero_name_bad");
        // A town of the other game is not in this one.
        let far = NewGame { start: Some(Start { map: "LittlerootTown".into(), x: 5, y: 5 }), ..Default::default() };
        assert_eq!(save(&host, &p, &far).unwrap_err().code, "start_bad");

        // Giving everything back leaves the game as it came.
        sync(&host, &p, &save(&host, &p, &NewGame::default()).unwrap()).unwrap();
        assert!(now(SPEECH_FILE_FRLG) == before(SPEECH_FILE_FRLG) && now(WORDS_FILE) == before(WORDS_FILE));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
