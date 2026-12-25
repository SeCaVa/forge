//! «Menús»: the menu between the title screen and the game, the one the
//! START button opens, and the options a new game starts with.
//!
//! The person's choices live in `forge/menus.json`. Before every build
//! [`sync`] puts their words in the engine's texts and their colour in the
//! first menu's list of colours. The game's own are kept the first time Forge
//! writes over one (the words in `forge/original.json`, next to the ones of
//! the professor's speech; the colours under `forge/original/`), so «como el
//! juego original» always brings them back. When the Pokédex and the PokéNav
//! appear and the options of a new game go through [`crate::hooks`].
//!
//! The words of the options screen and of the menu of a battle are rewritten the same way (see [`wording`]), and the
//! colours of the game's own screens turned towards one of the person's (see [`tones`]).
//!
//! [`preview`] draws a menu the way the game will: with the project's own
//! letters, window frames and colours, at the places the engine's code puts
//! them.

mod rooms;
mod tones;
#[cfg(test)]
mod trial;
mod wording;

pub use tones::{Room, Tinted, ROOMS};
pub use wording::{Issue, Word};

use crate::cover;
use crate::error::{ForgeError, Result};
use crate::fsx as fs;
use crate::hooks::{Menu, StartOptions};
use crate::host::Host;
use crate::kept::Files;
use crate::newgame;
use crate::project::{Game, Project};
use crate::scene::{self, Font};
use crate::words::{self, Kind};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::ops::Range;
use wording::{find, game_form, key, Reader};

pub const FILE: &str = "forge/menus.json";
pub const FORMAT: u32 = 1;
/// The game's own words, kept the first time Forge writes over one. The
/// professor's speech keeps its texts in the same file; the ones of the
/// menus go under names of their own (`menu.…`).
const ORIGINALS: &str = "forge/original.json";

const MAIN_FILE: &str = "src/main_menu.c";
const PAUSE_FILE: &str = "src/strings.c";
const OPTIONS_FILE: &str = "src/option_menu.c";
const BATTLE_FILE: &str = "src/battle_message.c";
/// Colours of the menu that follows the title screen. The first one is what
/// shows behind its windows.
const BACKDROP: &str = "graphics/interface/main_menu_bg.pal";
const FRAMES: &str = "graphics/text_window";
const FRAMES_COUNT: &str = "include/text_window.h";
const SPEEDS: &str = "include/constants/global.h";
/// The game's letters: sixteen to a row, each in a square of sixteen pixels.
const LETTERS: &str = "graphics/fonts/latin_normal.png";
/// Colours of the windows the game opens over the map: the second is their
/// inside, then come the letters and their shadow.
const WINDOW_COLOURS: &str = "graphics/interface/std_menu.pal";

/// Room for a word, in pixels, where the game writes it.
///
/// The first menu: windows of 26 tiles, the text from their left edge.
const MAIN_WIDTH: u32 = 200;
/// The box of the saved game: the name ends at pixel 100 and may be seven wide letters long.
const SAVED_PLAYER_WIDTH: u32 = 44;
/// The time starts at pixel 108 and its figures (`999:59`) end at 208.
const SAVED_TIME_WIDTH: u32 = 60;
/// Four figures end at pixel 100.
const SAVED_POKEDEX_WIDTH: u32 = 72;
/// From pixel 108; one figure ends at 208.
const SAVED_BADGES_WIDTH: u32 = 88;
/// The START menu: a window of 7 tiles, the text 8 pixels in.
const PAUSE_WIDTH: u32 = 48;
/// The options screen: a window of 26 tiles, the text 8 pixels in.
const TITLE_WIDTH: u32 = 200;
/// Its answers begin at pixel 104, and the names of the lines have to end before.
const LINE_WIDTH: u32 = 92;
/// They end at pixel 198, all the ones of a line together.
const ANSWERS_WIDTH: u32 = 94;
/// The one of the frame ends where its number begins.
const FRAME_WORD_WIDTH: u32 = 24;
/// The code copies each answer to a place of sixteen signs: six are the orders for its colours, and one, its end.
const ANSWER_LETTERS: usize = 9;
/// The menu of a battle: the second words of its lines start at pixel 56, after the arrow.
const BATTLE_LEFT_WIDTH: u32 = 48;
/// And the window ends at 96.
const BATTLE_RIGHT_WIDTH: u32 = 40;

fn format() -> u32 {
    FORMAT
}

/// When an entry of the START menu shows up.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum When {
    /// When the story hands it over, as in the original game.
    #[default]
    Story,
    /// From the first step.
    Start,
    Never,
}

/// How fast the text comes out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Speed {
    Slow,
    Mid,
    Fast,
    Instant,
}

impl Speed {
    const ALL: [Speed; 4] = [Speed::Slow, Speed::Mid, Speed::Fast, Speed::Instant];

    fn constant(self) -> &'static str {
        match self {
            Speed::Slow => "OPTIONS_TEXT_SPEED_SLOW",
            Speed::Mid => "OPTIONS_TEXT_SPEED_MID",
            Speed::Fast => "OPTIONS_TEXT_SPEED_FAST",
            Speed::Instant => "OPTIONS_TEXT_SPEED_INSTANT",
        }
    }
}

/// What the person chose. Everything left out is the original game.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Menus {
    #[serde(default = "format")]
    pub format: u32,
    /// Words of the menus the person has rewritten, by id (see [`wording`]).
    #[serde(default)]
    pub words: BTreeMap<String, String>,
    /// Colour behind the menu that follows the title screen, as `#rrggbb`.
    #[serde(default)]
    pub backdrop: Option<String>,
    #[serde(default)]
    pub pokedex: When,
    #[serde(default)]
    pub pokenav: When,
    /// Frame of the windows a new game starts with, counted from 1 like the game's files.
    #[serde(default)]
    pub frame: Option<u8>,
    #[serde(default)]
    pub text_speed: Option<Speed>,
    #[serde(default)]
    pub stereo: bool,
    /// The game does not offer to switch Pokémon when the rival sends another.
    #[serde(default)]
    pub battle_set: bool,
    #[serde(default)]
    pub no_battle_scene: bool,
    /// The colour each of the game's screens turns to, as `#rrggbb`.
    #[serde(default)]
    pub tints: BTreeMap<Room, String>,
}

impl Default for Menus {
    fn default() -> Self {
        Menus {
            format: FORMAT,
            words: BTreeMap::new(),
            backdrop: None,
            pokedex: When::Story,
            pokenav: When::Story,
            frame: None,
            text_speed: None,
            stereo: false,
            battle_set: false,
            no_battle_scene: false,
            tints: BTreeMap::new(),
        }
    }
}

fn files<'a>(host: &'a Host, root: &'a str) -> Files<'a> {
    Files::new(host, root, "menus_file")
}

pub fn load(host: &Host, root: &str) -> Result<Menus> {
    let menus: Menus = files(host, root).own(FILE)?.unwrap_or_default();
    if menus.format > FORMAT {
        return Err(ForgeError::new("project_too_new", FILE));
    }
    Ok(menus)
}

// ---------------------------------------------------------------- colours

/// A colour typed as `#rrggbb`, in the 32 steps a channel has in the game.
fn colour(text: &str) -> Result<[u8; 3]> {
    let bad = || ForgeError::new("menus_bad", format!("colour {text}"));
    let hex = text.trim().strip_prefix('#').filter(|h| h.len() == 6 && h.is_ascii()).ok_or_else(bad)?;
    let mut out = [0; 3];
    for (i, c) in out.iter_mut().enumerate() {
        *c = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).map_err(|_| bad())? >> 3;
    }
    Ok(out)
}

/// A colour of the game the way its lists of colours write it.
fn listed(c: [u8; 3]) -> [u8; 3] {
    c.map(|v| (u16::from(v) * 255 / 31) as u8)
}

fn hex(c: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

fn colours(bytes: &[u8]) -> Result<Vec<[u8; 3]>> {
    let list = cover::read_colours(bytes, BACKDROP).map_err(|e| ForgeError::new("menus_file", e.detail))?;
    if list.is_empty() {
        return Err(ForgeError::new("menus_file", BACKDROP));
    }
    Ok(list)
}

fn colours_of(f: &Files, rel: &str) -> Result<Vec<[u8; 3]>> {
    cover::read_colours(&f.bytes(rel)?, rel).map_err(|e| ForgeError::new("menus_file", e.detail))
}

// ---------------------------------------------------------------- what the engine has

/// The text speeds this engine knows, slowest first.
fn speeds(f: &Files) -> Vec<Speed> {
    let header = f.text(SPEEDS).unwrap_or_default();
    Speed::ALL.into_iter().filter(|s| header.contains(&format!("#define {} ", s.constant()))).collect()
}

/// How many window frames the game has: the ones it counts and whose drawing is there.
fn frame_count(f: &Files) -> usize {
    let header = f.text(FRAMES_COUNT).unwrap_or_default();
    let said = header
        .split("#define WINDOW_FRAMES_COUNT")
        .nth(1)
        .and_then(|rest| rest.split_whitespace().next())
        .and_then(|n| n.parse::<usize>().ok())
        .unwrap_or(0);
    let _kept = warm_frames(f, said.min(MOST_FRAMES));
    (1..=said.min(MOST_FRAMES)).take_while(|n| fs::exists(f.path(&frame_rel(*n)))).count()
}

/// No game has more window frames than this to choose from.
const MOST_FRAMES: usize = 32;

fn frame_rel(n: usize) -> String {
    format!("{FRAMES}/{n}.png")
}

/// The drawing of the frame the windows of the game have when nobody has chosen another.
pub(crate) fn frame_file(host: &Host, root: &str) -> Result<String> {
    let f = files(host, root);
    Ok(frame_rel(usize::from(load(host, root)?.frame.unwrap_or(1)).clamp(1, frame_count(&f).max(1))))
}

/// Everything about the menus in one trip, and what else is asked for: the code with their words, the letters, the
/// frames and the colours of the screens.
fn warm(f: &Files, more: &[&str]) -> fs::Warm {
    let code = [FILE, ORIGINALS, words::LIST, MAIN_FILE, PAUSE_FILE, OPTIONS_FILE, BATTLE_FILE, FRAMES_COUNT, SPEEDS];
    let looks = ["charmap.txt", "src/fonts.c", LETTERS, BACKDROP, WINDOW_COLOURS, tones::OTHER_DEX.0];
    let mut rels: Vec<String> = code.iter().chain(&looks).chain(more).map(|rel| rel.to_string()).collect();
    rels.extend((1..=MOST_FRAMES).map(frame_rel));
    rels.extend(tones::kept_rels(&ROOMS));
    fs::warm(f.host, f.root, &rels)
}

/// Reads the drawings of the first `count` window frames in one go (see [`fs::warm`]).
fn warm_frames(f: &Files, count: usize) -> fs::Warm {
    fs::warm(f.host, f.root, &(1..=count).map(frame_rel).collect::<Vec<_>>())
}

/// The window frames as pictures the interface can show: 24 × 24 pixels,
/// three tiles a side, see-through where the game shows what is behind.
pub fn frames(host: &Host, root: &str) -> Result<Vec<Vec<u8>>> {
    let f = files(host, root);
    let _kept = warm_frames(&f, MOST_FRAMES);
    (1..=frame_count(&f))
        .map(|n| {
            let rel = frame_rel(n);
            let art =
                cover::read_indexed(&f.bytes(&rel)?, &rel).map_err(|e| ForgeError::new("menus_file", e.detail))?;
            let mut px = Vec::with_capacity(art.px.len() * 4);
            for &i in &art.px {
                let c = art.colours.get(i as usize).copied().unwrap_or([0; 3]);
                // The first colour of a list is the see-through one.
                px.extend_from_slice(&[c[0], c[1], c[2], if i == 0 { 0 } else { 255 }]);
            }
            cover::write_rgba(&px, art.w, art.h).map_err(|e| ForgeError::new("menus_file", e.detail))
        })
        .collect()
}

// ---------------------------------------------------------------- view

/// What the interface needs to ask about the menus.
#[derive(Debug, Clone, Serialize)]
pub struct View {
    pub settings: Menus,
    /// `false`: this engine's menus are not the ones Forge knows, and they are left alone.
    pub available: bool,
    pub words: Vec<Word>,
    /// The game's own colour behind the first menu, as `#rrggbb`.
    pub backdrop: Option<String>,
    /// How many window frames the game has.
    pub frames: usize,
    pub speeds: Vec<Speed>,
    /// `false`: this game's story never hands a PokéNav over, and Forge does not ask about it.
    pub pokenav: bool,
    /// The game's screens whose colours can be changed.
    pub rooms: Vec<Tinted>,
}

pub fn view(host: &Host, project: &Project) -> Result<View> {
    let f = files(host, &project.root);
    let _files = warm(&f, &[]);
    let settings = load(host, &project.root)?;
    let words = wording::all(&Reader::new(f, project)?);
    let backdrop = f.original_if(BACKDROP)?.and_then(|b| colours(&b).ok()).map(|list| hex(list[0]));
    Ok(View {
        available: !words.is_empty(),
        words,
        backdrop,
        frames: frame_count(&f),
        speeds: speeds(&f),
        pokenav: project.manifest.game == Game::Emerald,
        rooms: tones::known(&f)?,
        settings,
    })
}

// ---------------------------------------------------------------- preview

pub const SCREEN_WIDTH: usize = 240;
pub const SCREEN_HEIGHT: usize = 160;

/// A colour of the game: 32 steps a channel.
type Rgb = [u8; 3];

/// The first menu paints its own colours over the ones of its list: white
/// windows, dark grey words with a light grey shadow, and the figures of the
/// saved game in blue for a boy and pink for a girl.
const WHITE: Rgb = [31, 31, 31];
const WORD: Rgb = [12, 12, 12];
const SHADOW: Rgb = [26, 26, 25];
const BOY: Rgb = [4, 16, 31];
const GIRL: Rgb = [31, 3, 21];
/// How much the first menu darkens the windows that are not chosen, in sixteenths.
const DIM: u16 = 7;

/// What the previews write where the game writes what the player has done.
const SAMPLE_NAME: &str = "ALEX";
const SAMPLE_TIME: &str = "12:34";
const SAMPLE_POKEDEX: &str = "25";
const SAMPLE_BADGES: &str = "3";

fn unreadable(e: ForgeError) -> ForgeError {
    ForgeError::new("menus_file", e.detail)
}

/// A window of the game, in pixels.
#[derive(Clone, Copy)]
struct Window {
    x: usize,
    y: usize,
    w: usize,
    h: usize,
}

/// The game's letters and where each one is.
struct Letters {
    sheet: cover::Indexed,
    font: Font,
}

impl Letters {
    fn load(f: &Files) -> Result<Letters> {
        let sheet = cover::read_indexed(&f.bytes(LETTERS)?, LETTERS).map_err(unreadable)?;
        Ok(Letters { sheet, font: Font::load(f.host, f.root)? })
    }

    fn width(&self, text: &str) -> usize {
        text.chars().filter_map(|c| self.glyph(c)).map(|(_, w)| w as usize).sum()
    }

    /// Where a letter is in the sheet and how wide it is. The ones of [`wording::SIGNS`] say it themselves.
    fn glyph(&self, c: char) -> Option<(u8, u32)> {
        match (c as u32).checked_sub(wording::SIGNS_FROM).and_then(|code| u8::try_from(code).ok()) {
            Some(code) => Some((code, self.font.wide(code))),
            None => self.font.glyph(c),
        }
    }
}

/// The layer of the game's screen where the windows are; `None` lets see what is behind.
struct Screen {
    px: Vec<Option<Rgb>>,
}

impl Screen {
    fn new() -> Screen {
        Screen { px: vec![None; SCREEN_WIDTH * SCREEN_HEIGHT] }
    }

    fn set(&mut self, x: usize, y: usize, c: Rgb) {
        if x < SCREEN_WIDTH && y < SCREEN_HEIGHT {
            self.px[y * SCREEN_WIDTH + x] = Some(c);
        }
    }

    /// A window the way the game draws it, in tiles of eight pixels: its
    /// inside in one colour and the frame around it. The frame's picture has
    /// nine tiles: corners, sides and a centre the game does not use.
    fn window(
        &mut self,
        frame: &cover::Indexed,
        left: usize,
        top: usize,
        width: usize,
        height: usize,
        inside: Rgb,
    ) -> Window {
        let win = Window { x: left * 8, y: top * 8, w: width * 8, h: height * 8 };
        for y in 0..win.h {
            for x in 0..win.w {
                self.set(win.x + x, win.y + y, inside);
            }
        }
        let part = |i: usize, n: usize| {
            if i == 0 {
                0
            } else if i == n + 1 {
                2
            } else {
                1
            }
        };
        for ty in 0..height + 2 {
            for tx in 0..width + 2 {
                let (col, row) = (part(tx, width), part(ty, height));
                if (col, row) == (1, 1) {
                    continue;
                }
                for py in 0..8 {
                    for px in 0..8 {
                        let i = frame.px.get((row * 8 + py) * frame.w + col * 8 + px).copied().unwrap_or(0);
                        // The first colour of a list is the see-through one.
                        if let Some(c) = frame.colours.get(usize::from(i)).filter(|_| i != 0) {
                            self.set((left + tx - 1) * 8 + px, (top + ty - 1) * 8 + py, c.map(|v| v >> 3));
                        }
                    }
                }
            }
        }
        win
    }

    /// Writes in a window, from a point of it, the way the game does: one
    /// letter after another, each as wide as the game says, and nothing
    /// outside the window. A letter the game lacks is left out.
    fn write(&mut self, letters: &Letters, win: Window, at: (usize, usize), text: &str, ink: Rgb, shadow: Rgb) {
        let mut x = at.0;
        for c in text.chars() {
            let Some((code, width)) = letters.glyph(c) else { continue };
            let (cx, cy) = (usize::from(code % 16) * 16, usize::from(code / 16) * 16);
            for gy in 0..16 {
                for gx in 0..(width as usize).min(16) {
                    let colour = match letters.sheet.px.get((cy + gy) * letters.sheet.w + cx + gx) {
                        Some(1) => ink,
                        Some(2) => shadow,
                        _ => continue,
                    };
                    if x + gx < win.w && at.1 + gy < win.h {
                        self.set(win.x + x + gx, win.y + at.1 + gy, colour);
                    }
                }
            }
            x += width as usize;
        }
    }

    /// The picture the interface shows. `behind`: the colour where no window
    /// is, or nothing to leave it see-through. `lit`: the part the game does
    /// not darken (left, top, right, bottom), if it darkens the rest.
    fn picture(&self, behind: Option<Rgb>, lit: Option<(usize, usize, usize, usize)>) -> Result<Vec<u8>> {
        let mut out = Vec::with_capacity(self.px.len() * 4);
        for (i, px) in self.px.iter().enumerate() {
            let (x, y) = (i % SCREEN_WIDTH, i / SCREEN_WIDTH);
            let dark = lit.is_some_and(|(l, t, r, b)| x < l || x >= r || y < t || y >= b);
            match (px, behind) {
                (Some(c), _) => {
                    let c = if dark { c.map(|v| (u16::from(v) - u16::from(v) * DIM / 16) as u8) } else { *c };
                    out.extend_from_slice(&listed(c));
                    out.push(255);
                }
                (None, Some(c)) => {
                    out.extend_from_slice(&listed(c));
                    out.push(255);
                }
                (None, None) => out.extend_from_slice(&[0; 4]),
            }
        }
        cover::write_rgba(&out, SCREEN_WIDTH, SCREEN_HEIGHT).map_err(unreadable)
    }
}

/// Which menu a preview shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Which {
    /// The one after the title screen, with a saved game.
    First,
    /// The one of the START button. The map behind is left see-through.
    Pause,
    /// The screen of the options.
    Options,
    /// The orders of a battle. The battle is left see-through.
    Battle,
    /// The ones of the Safari Zone.
    Safari,
}

/// How a menu would look with these choices, drawn with the game's own
/// letters, frames and colours: a picture of the game's screen. Nothing is
/// kept, and a word the game could not take is drawn as far as it can be.
pub fn preview(host: &Host, project: &Project, menus: &Menus, which: Which) -> Result<Vec<u8>> {
    let f = files(host, &project.root);
    let letters = Letters::load(&f)?;
    let kit = Reader::new(f, project)?;
    let mut word = |id: &str| kit.read(menus, id);
    if matches!(which, Which::Battle | Which::Safari) {
        let ids = match (which, project.manifest.game) {
            (Which::Battle, _) => ["battle_fight", "battle_bag", "battle_pokemon", "battle_run"],
            (_, Game::Emerald) => ["safari_ball", "safari_block", "safari_near", "safari_run"],
            (_, Game::Firered) => ["safari_ball", "safari_bait", "safari_rock", "safari_run"],
        };
        return rooms::battle(&f, &letters, ids.map(word));
    }
    let n = usize::from(menus.frame.unwrap_or(1)).clamp(1, frame_count(&f).max(1));
    let rel = frame_rel(n);
    let frame = cover::read_indexed(&f.bytes(&rel)?, &rel).map_err(unreadable)?;
    if which == Which::Options {
        return rooms::options(&f, &letters, rooms::Options { word: &mut word, menus, frame: (n, frame) });
    }
    // Who plays, if the person has said so in «Partida nueva».
    let hero = newgame::load(host, &project.root)?.hero;
    let name = hero.as_ref().and_then(|h| h.name.clone()).unwrap_or_else(|| SAMPLE_NAME.into());
    let mut screen = Screen::new();
    match which {
        Which::Options | Which::Battle | Which::Safari => unreachable!("already drawn"),
        Which::First => {
            let figures = if hero.is_some_and(|h| h.girl) { GIRL } else { BOY };
            let behind = match &menus.backdrop {
                Some(typed) => colour(typed)?,
                None => colours(&f.original_if(BACKDROP)?.ok_or_else(|| ForgeError::new("menus_missing", BACKDROP))?)?
                    [0]
                .map(|v| v >> 3),
            };
            let saved = screen.window(&frame, 2, 1, 26, 6, WHITE);
            let new_game = screen.window(&frame, 2, 9, 26, 2, WHITE);
            let option = screen.window(&frame, 2, 13, 26, 2, WHITE);
            screen.write(&letters, saved, (0, 1), &word("continue"), WORD, SHADOW);
            screen.write(&letters, new_game, (0, 1), &word("new_game"), WORD, SHADOW);
            screen.write(&letters, option, (0, 1), &word("option"), WORD, SHADOW);
            // What the player has done: each figure ends where the game ends it.
            let lines: [(&str, usize, &str, usize, usize); 4] = [
                ("saved_player", 0, name.as_str(), 100, 17),
                ("saved_time", 0x6C, SAMPLE_TIME, 0xD0, 17),
                ("saved_pokedex", 0, SAMPLE_POKEDEX, 100, 33),
                ("saved_badges", 0x6C, SAMPLE_BADGES, 0xD0, 33),
            ];
            for (id, x, figure, end, y) in lines {
                // The game does not count a Pokédex the player never has.
                if id == "saved_pokedex" && menus.pokedex == When::Never {
                    continue;
                }
                screen.write(&letters, saved, (x, y), &word(id), figures, SHADOW);
                screen.write(&letters, saved, (end.saturating_sub(letters.width(figure)), y), figure, figures, SHADOW);
            }
            // The chosen window keeps its light, a pixel short of its frame's edge.
            screen.picture(Some(behind), Some((9, 1, 231, 63)))
        }
        Which::Pause => {
            let list = colours_of(&f, WINDOW_COLOURS)?;
            let at = |i: usize| {
                list.get(i).map(|c| c.map(|v| v >> 3)).ok_or_else(|| ForgeError::new("menus_file", WINDOW_COLOURS))
            };
            let (inside, ink, shadow) = (at(1)?, at(2)?, at(3)?);
            let mut entries = Vec::new();
            if menus.pokedex != When::Never {
                entries.push(word("pokedex"));
            }
            entries.extend([word("pokemon"), word("bag")]);
            if menus.pokenav != When::Never && project.manifest.game == Game::Emerald {
                entries.push(word("pokenav"));
            }
            entries.extend([name, word("save"), word("pause_option"), word("exit")]);
            let win = screen.window(&frame, 22, 1, 7, entries.len() * 2 + 2, inside);
            screen.write(&letters, win, (0, 9), "▶", ink, shadow);
            for (i, entry) in entries.iter().enumerate() {
                screen.write(&letters, win, (8, i * 16 + 9), entry, ink, shadow);
            }
            screen.picture(None, None)
        }
    }
}

// ---------------------------------------------------------------- save, build

/// What the engine has to do for these choices.
pub fn hooks(m: &Menus) -> Menu {
    let changed = m.frame.is_some() || m.text_speed.is_some() || m.stereo || m.battle_set || m.no_battle_scene;
    Menu {
        pokedex_from_start: m.pokedex == When::Start,
        pokenav_from_start: m.pokenav == When::Start,
        no_pokedex: m.pokedex == When::Never,
        no_pokenav: m.pokenav == When::Never,
        options: changed.then(|| StartOptions {
            text_speed: m.text_speed.unwrap_or(Speed::Mid).constant().into(),
            frame: m.frame.unwrap_or(1).saturating_sub(1),
            stereo: m.stereo,
            battle_set: m.battle_set,
            no_battle_scene: m.no_battle_scene,
        }),
    }
}

/// A screen of the game with its colours, drawn as many times as faces it has.
#[derive(Debug, Clone, PartialEq)]
pub struct Shown {
    pub id: Room,
    pub pictures: Vec<Vec<u8>>,
}

/// How the game's screens would look with these choices; `only`, the ones asked for.
pub fn screens(host: &Host, project: &Project, menus: &Menus, only: Option<&[Room]>) -> Result<Vec<Shown>> {
    let f = files(host, &project.root);
    let _files = warm(&f, &ROOMS.map(|r| rooms::art(r).to_vec()).concat());
    let wanted = tones::known(&f)?.into_iter().map(|r| r.id).filter(|id| only.is_none_or(|o| o.contains(id)));
    wanted
        .map(|id| {
            let picked = menus.tints.get(&id).map(|c| colour(c)).transpose()?.map(listed);
            let pictures = match id {
                Room::Options => vec![preview(host, project, menus, Which::Options)?],
                _ => rooms::draw(&f, id, picked)?,
            };
            Ok(Shown { id, pictures })
        })
        .collect()
}

/// What the game would show wrong with these words. [`save`] refuses the first of these.
pub fn check(host: &Host, project: &Project, menus: &Menus) -> Result<Vec<Issue>> {
    let mut menus = menus.clone();
    menus.words.retain(|_, text| !text.trim().is_empty());
    Ok(wording::issues(&Reader::new(files(host, &project.root), project)?, &menus))
}

/// Keeps the person's choices, after making sure the game can take them.
/// A word left blank, or typed just as the game has it, stays the game's own;
/// so do the colour, the frame and the speed of the original game.
pub fn save(host: &Host, project: &Project, menus: &Menus) -> Result<Menus> {
    fs::together(host, &project.root, || {
        let f = files(host, &project.root);
        let had = load(host, &project.root)?;
        let mut menus = Menus { format: FORMAT, ..menus.clone() };
        menus.words.retain(|_, text| !text.trim().is_empty());
        if !menus.words.is_empty() {
            let kit = Reader::new(f, project)?;
            let known = wording::all(&kit);
            let mut mine = BTreeMap::new();
            for (id, text) in &menus.words {
                let word = known.iter().find(|w| w.id == id);
                // One of a menu that is not as it was stays as it was kept: the menu may be back some day.
                if word.is_none() && had.words.get(id) != Some(text) {
                    return Err(ForgeError::new("menus_missing", id));
                }
                if word.is_none_or(|w| text.trim() != w.game) {
                    mine.insert(id.clone(), text.trim().to_string());
                }
            }
            menus.words = mine;
            if let Some(issue) = wording::issues(&kit, &menus).into_iter().next() {
                return Err(issue.into());
            }
        }
        menus.tints = tones::checked(&f, &menus.tints, &had.tints)?;
        if let Some(typed) = menus.backdrop.take() {
            let wanted = colour(&typed)?;
            let game = f.original_if(BACKDROP)?.ok_or_else(|| ForgeError::new("menus_missing", BACKDROP))?;
            if listed(wanted) != colours(&game)?[0] {
                menus.backdrop = Some(hex(listed(wanted)));
            }
        }
        if let Some(n) = menus.frame {
            if n == 0 || usize::from(n) > frame_count(&f) {
                return Err(ForgeError::new("menus_bad", format!("frame {n}")));
            }
        }
        menus.frame = menus.frame.filter(|&n| n != 1);
        if let Some(speed) = menus.text_speed {
            if !speeds(&f).contains(&speed) {
                return Err(ForgeError::new("menus_bad", speed.constant()));
            }
        }
        menus.text_speed = menus.text_speed.filter(|&s| s != Speed::Mid);
        let hooks = crate::hooks::Hooks { menu: hooks(&menus), ..Default::default() };
        crate::hooks::check(&hooks)?;
        f.write_json(FILE, &menus)?;
        Ok(menus)
    })
}

/// Puts the person's words and colour in the engine's files, or gives the
/// game's own back.
pub fn sync(host: &Host, project: &Project, menus: &Menus) -> Result<()> {
    fs::together(host, &project.root, || {
        let f = files(host, &project.root);
        write_words(&f, project, menus)?;
        tones::sync(&f, &menus.tints)?;
        match &menus.backdrop {
            Some(typed) => {
                let game = f.original_if(BACKDROP)?.ok_or_else(|| ForgeError::new("menus_missing", BACKDROP))?;
                let mut list = colours(&game)?;
                list[0] = listed(colour(typed)?);
                f.put(BACKDROP, Some(&cover::write_colours(&list)))
            }
            None => f.put(BACKDROP, None),
        }
    })
}

/// A text of the code Forge changes: the name its original is kept under, where it is and what it has to say.
struct Edit {
    file: &'static str,
    key: String,
    id: &'static str,
    finds: Vec<Box<dyn Fn(&str) -> Option<(Range<usize>, String)>>>,
    mine: Option<String>,
    /// Whether the game is not made when there is no place for it.
    needed: bool,
}

/// Leaves each text of the code as the person said, or as the game had it.
fn write_words(f: &Files, project: &Project, menus: &Menus) -> Result<()> {
    let kept: BTreeMap<String, String> = f.own(ORIGINALS)?.unwrap_or_default();
    let mut edits = Vec::new();
    if !menus.words.is_empty() || kept.keys().any(|k| k.starts_with("menu.")) {
        let font = Font::load(f.host, f.root)?;
        for d in wording::of(project.manifest.game) {
            let mine = menus.words.get(d.id).map(|text| game_form(&font, d, text)).transpose()?;
            let finds = d.at.iter().map(|&at| Box::new(move |text: &str| find(text, at)) as _).collect();
            let needed = wording::NEEDED.contains(&d.group);
            edits.push(Edit { file: d.file, key: key(d.id), id: d.id, finds, mine, needed });
        }
    }
    edits.push(Edit {
        file: OPTIONS_FILE,
        key: tones::BACKGROUND_KEY.into(),
        id: "opt_background",
        finds: vec![Box::new(tones::background)],
        mine: menus.tints.get(&Room::Options).map(|c| colour(c)).transpose()?.map(|[r, g, b]| format!("{r}, {g}, {b}")),
        needed: false,
    });
    let mut originals = kept.clone();
    let mut texts: BTreeMap<&str, String> = BTreeMap::new();
    for e in &edits {
        let Some(wanted) = e.mine.as_ref().or_else(|| kept.get(&e.key)) else { continue };
        if !texts.contains_key(e.file) {
            texts.insert(e.file, f.text(e.file)?);
        }
        let text = texts.get_mut(e.file).expect("just read");
        for find in &e.finds {
            match find(text) {
                Some((range, now)) if now != *wanted => {
                    originals.entry(e.key.clone()).or_insert(now);
                    text.replace_range(range, wanted);
                }
                None if e.mine.is_some() && e.needed => return Err(ForgeError::new("menus_missing", e.id)),
                _ => {}
            }
        }
    }
    // First the game's own words, so they are never lost.
    if originals != kept {
        f.write_json(ORIGINALS, &originals)?;
    }
    for (rel, text) in &texts {
        f.write(rel, text.as_bytes())?;
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::wording::{At, Def, WORDS};
    use super::*;
    use crate::kept::KEPT;

    /// The names of the texts that are one word each.
    fn names(d: &Def) -> Vec<&'static str> {
        d.at.iter().filter_map(|at| if let At::Text(name) = at { Some(*name) } else { None }).collect()
    }

    /// A made-up project with the shape of the engine's files, never their words.
    pub(crate) fn fixture(name: &str) -> (std::path::PathBuf, Project) {
        let dir = std::env::temp_dir().join(format!("forge-menus-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let put = |rel: &str, contents: &[u8]| {
            std::fs::create_dir_all(dir.join(rel).parent().unwrap()).unwrap();
            std::fs::write(dir.join(rel), contents).unwrap();
        };
        let main: String = WORDS
            .iter()
            .filter(|d| d.file == MAIN_FILE)
            .flat_map(|d| {
                names(d).into_iter().map(move |n| {
                    format!("static const u8 {n}[] = _(\"{}\");\n", d.id.to_uppercase().replace('_', " "))
                })
            })
            .collect();
        let pause: String = WORDS
            .iter()
            .filter(|d| d.file == PAUSE_FILE)
            .map(|d| format!("const u8 {}[] = _(\"{}\");\n", names(d)[0], &d.id.to_uppercase()[..3]))
            .collect();
        put(MAIN_FILE, format!("#include \"global.h\"\n{main}").as_bytes());
        put(PAUSE_FILE, format!("#include \"global.h\"\n{pause}const u8 gText_Other[] = _(\"OTHER\");\n").as_bytes());
        // The options: words with the shape of the engine's, that begin with the orders for their colours.
        let mut options = "static const u8 gText_Option[]             = _(\"PREFS\");\n".to_string();
        for d in WORDS.iter().filter(|d| d.group == "answers") {
            let (name, says) = (names(d)[0], &d.id.to_uppercase()["opt_".len()..]);
            let says = &says[..says.len().min(6)];
            options += &format!("static const u8 {name}[]   = _(\"{{COLOR GREEN}}{{SHADOW LIGHT_GREEN}}{says}\");\n");
        }
        options += "static const u8 *const sNames[MENUITEM_COUNT] =\n{\n";
        for d in WORDS.iter().filter(|d| d.group == "lines") {
            if let At::Item(item) = d.at[0] {
                options +=
                    &format!("    [{item}]   = COMPOUND_STRING(\"{}\"),\n", &d.id.to_uppercase()["opt_".len()..]);
            }
        }
        options += "};\nstatic const u16 sOptionMenuBg_Pal[] = {RGB(17, 18, 31)};\n";
        put(OPTIONS_FILE, options.as_bytes());
        put(
            BATTLE_FILE,
            b"const u8 gText_BattleMenu[] = _(\"HIT{CLEAR_TO 56}SACK\\nPETS{CLEAR_TO 56}LEAVE\");\n\
              const u8 gText_SafariZoneMenu[] = _(\"SPHERE{CLEAR_TO 56}{POKEBLOCK}\\nCREEP{CLEAR_TO 56}LEAVE\");\n\
              const u8 gText_SafariZoneMenuFrlg[] = _(\"{PALETTE 5}{COLOR_HIGHLIGHT_SHADOW 13 14 15}SPHERE\
              {CLEAR_TO 56}WORM\\nPEBBLE{CLEAR_TO 56}LEAVE\");\n",
        );
        put(
            tones::OPTIONS_TEXT,
            b"JASC-PAL\r\n0100\r\n16\r\n0 0 0\r\n255 255 255\r\n230 148 49\r\n255 222 180\r\n255 74 57\r\n255 180 164\r\n\
              98 98 98\r\n213 213 205\r\n0 0 0\r\n0 0 0\r\n0 0 0\r\n0 0 0\r\n0 0 0\r\n0 0 0\r\n0 0 0\r\n0 0 0\r\n",
        );
        let charmap: String = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyzéáíóúÚñÑ¿?¡!., "
            .chars()
            .enumerate()
            .map(|(i, c)| format!("'{c}' = {:02X}\n", i + 1))
            .collect();
        put("charmap.txt", charmap.as_bytes());
        put("src/fonts.c", format!("gFontNormalLatinGlyphWidths[] = {{{}}};", vec!["6"; 100].join(",")).as_bytes());
        put(BACKDROP, b"JASC-PAL\r\n0100\r\n2\r\n139 148 255\r\n8 8 16\r\n");
        put(FRAMES_COUNT, b"#define WINDOW_FRAMES_COUNT 3\n");
        put(
            SPEEDS,
            b"#define OPTIONS_TEXT_SPEED_SLOW 0\n#define OPTIONS_TEXT_SPEED_MID 1\n#define OPTIONS_TEXT_SPEED_FAST 2\n",
        );
        // Two frames of the three the header counts: a see-through corner and a red rest.
        let mut frame = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut frame, 24, 24);
            enc.set_color(png::ColorType::Indexed);
            enc.set_depth(png::BitDepth::Eight);
            enc.set_palette(vec![0, 255, 0, 255, 0, 0]);
            let mut px = vec![1u8; 24 * 24];
            px[0] = 0;
            enc.write_header().unwrap().write_image_data(&px).unwrap();
        }
        // A sheet of letters with one drawn: the «A» (the second square), a dot of ink and one of shadow.
        let mut sheet = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut sheet, 256, 512);
            enc.set_color(png::ColorType::Indexed);
            enc.set_depth(png::BitDepth::Eight);
            enc.set_palette(vec![144, 200, 255, 56, 56, 56, 216, 216, 216, 255, 255, 255]);
            let mut px = vec![3u8; 256 * 512];
            (px[16], px[17]) = (1, 2);
            enc.write_header().unwrap().write_image_data(&px).unwrap();
        }
        put(LETTERS, &sheet);
        put(WINDOW_COLOURS, b"JASC-PAL\r\n0100\r\n4\r\n0 0 0\r\n255 255 255\r\n98 98 98\r\n213 213 205\r\n");
        put(&format!("{FRAMES}/1.png"), &frame);
        put(&format!("{FRAMES}/2.png"), &frame);
        put(
            crate::project::MANIFEST,
            b"{\"format\":1,\"name\":\"Prueba\",\"game\":\"emerald\",\"engine\":{\"repo\":\"\",\"tag\":\"\"}}",
        );
        let project = crate::project::open(&Host::Native, &dir.to_string_lossy()).unwrap();
        (dir, project)
    }

    #[test]
    fn reads_colours_the_way_people_pick_them() {
        assert_eq!(colour("#8b94ff").unwrap(), [17, 18, 31]);
        assert_eq!(listed([17, 18, 31]), [139, 148, 255]);
        assert_eq!(hex([139, 148, 255]), "#8b94ff");
        for bad in ["8b94ff", "#8b94f", "#8b94fg", "#ñb94ff", "red"] {
            assert_eq!(colour(bad).unwrap_err().code, "menus_bad", "{bad}");
        }
    }

    #[test]
    fn nothing_chosen_asks_nothing_of_the_engine() {
        assert_eq!(hooks(&Menus::default()), Menu::default());
        let some = hooks(&Menus { pokedex: When::Start, pokenav: When::Never, frame: Some(3), ..Default::default() });
        assert!(some.pokedex_from_start && some.no_pokenav && !some.no_pokedex && !some.pokenav_from_start);
        assert_eq!(some.options, Some(StartOptions { frame: 2, ..Default::default() }));
        let fast = hooks(&Menus { text_speed: Some(Speed::Fast), battle_set: true, ..Default::default() });
        let options = fast.options.unwrap();
        assert_eq!(
            (options.text_speed.as_str(), options.frame, options.battle_set),
            ("OPTIONS_TEXT_SPEED_FAST", 0, true)
        );
    }

    #[test]
    fn a_project_takes_the_persons_menus_and_gives_the_games_back() {
        let (dir, p) = fixture("words");
        let host = Host::Native;
        let now = |rel: &str| std::fs::read_to_string(dir.join(rel)).unwrap();
        let (main, pause, pal) = (now(MAIN_FILE), now(PAUSE_FILE), std::fs::read(dir.join(BACKDROP)).unwrap());

        let v = view(&host, &p).unwrap();
        assert!(v.available);
        assert_eq!(v.words.len(), wording::of(Game::Emerald).count());
        assert_eq!(v.settings, Menus::default());
        assert_eq!((v.backdrop.as_deref(), v.frames, v.speeds.len()), (Some("#8b94ff"), 2, 3));
        let game = |id: &str| v.words.iter().find(|w| w.id == id).unwrap().game.clone();
        assert_eq!(
            (game("new_game"), game("mystery_gift"), game("bag")),
            ("NEW GAME".into(), "MYSTERY GIFT".into(), "BAG".into())
        );

        // Nothing chosen: nothing is written.
        sync(&host, &p, &v.settings).unwrap();
        assert_eq!((now(MAIN_FILE), now(PAUSE_FILE)), (main.clone(), pause.clone()));
        assert!(!dir.join(ORIGINALS).exists() && !dir.join(KEPT).exists());

        // The game's own, typed back, is not kept as the person's.
        let mut same = Menus {
            backdrop: Some("#8b94ff".into()),
            frame: Some(1),
            text_speed: Some(Speed::Mid),
            ..Default::default()
        };
        same.words.insert("bag".into(), " BAG ".into());
        same.words.insert("exit".into(), "  ".into());
        assert_eq!(save(&host, &p, &same).unwrap(), Menus::default());

        let mut mine = Menus {
            backdrop: Some("#203040".into()),
            pokedex: When::Start,
            pokenav: When::Never,
            frame: Some(2),
            text_speed: Some(Speed::Fast),
            stereo: true,
            ..Default::default()
        };
        for (id, text) in
            [("new_game", "PARTIDA NUEVA"), ("mystery_gift", " REGALO "), ("bag", "MOCHILA"), ("saved_player", "TÚ")]
        {
            mine.words.insert(id.into(), text.into());
        }
        let mine = save(&host, &p, &mine).unwrap();
        assert_eq!(mine.words["mystery_gift"], "REGALO");
        // The colour is kept as the game will show it: 32 steps a channel.
        assert_eq!(mine.backdrop.as_deref(), Some("#203141"));
        assert_eq!(load(&host, &p.root).unwrap(), mine);
        sync(&host, &p, &mine).unwrap();
        let main_now = now(MAIN_FILE);
        assert!(main_now.contains("static const u8 gText_MainMenuNewGame[] = _(\"PARTIDA NUEVA\");\n"));
        // Both texts that say the same word change.
        assert!(main_now.contains("gText_MainMenuMysteryGift[] = _(\"REGALO\");\nstatic const u8 gText_MainMenuMysteryGift2[] = _(\"REGALO\");\n"));
        assert!(
            main_now.contains("gText_ContinueMenuPlayer[] = _(\"TÚ\");")
                && main_now.contains("gText_MainMenuContinue[] = _(\"CONTINUE\");")
        );
        assert!(now(PAUSE_FILE).contains("const u8 gText_MenuBag[] = _(\"MOCHILA\");\n"));
        assert!(now(PAUSE_FILE).ends_with("const u8 gText_Other[] = _(\"OTHER\");\n"));
        assert_eq!(std::fs::read(dir.join(BACKDROP)).unwrap(), b"JASC-PAL\r\n0100\r\n2\r\n32 49 65\r\n8 8 16\r\n");
        assert_eq!(std::fs::read(dir.join(KEPT).join(BACKDROP)).unwrap(), pal);
        // The interface still shows the game's own next to the person's.
        let v2 = view(&host, &p).unwrap();
        assert_eq!((v2.words, v2.backdrop), (v.words.clone(), v.backdrop.clone()));
        // A second time changes nothing, and another word goes over the first.
        let files = (now(MAIN_FILE), now(PAUSE_FILE), now(ORIGINALS));
        sync(&host, &p, &mine).unwrap();
        assert_eq!((now(MAIN_FILE), now(PAUSE_FILE), now(ORIGINALS)), files);
        let mut other = mine.clone();
        other.words.insert("bag".into(), "BOLSA".into());
        other.words.remove("new_game");
        let other = save(&host, &p, &other).unwrap();
        sync(&host, &p, &other).unwrap();
        assert!(now(PAUSE_FILE).contains("gText_MenuBag[] = _(\"BOLSA\");"));
        assert!(now(MAIN_FILE).contains("gText_MainMenuNewGame[] = _(\"NEW GAME\");"));

        // What the game cannot take is refused before anything is kept.
        let with = |id: &str, text: &str| {
            let mut m = Menus::default();
            m.words.insert(id.into(), text.into());
            m
        };
        assert_eq!(save(&host, &p, &with("bag", "MOCHILITA")).unwrap_err().code, "menus_word_wide");
        assert_eq!(save(&host, &p, &with("bag", "BOL😀")).unwrap_err().code, "menus_word_bad");
        assert_eq!(save(&host, &p, &with("bag", "A{B}")).unwrap_err().code, "menus_word_bad");
        assert_eq!(save(&host, &p, &with("nothing", "HOLA")).unwrap_err().code, "menus_missing");
        for bad in [
            Menus { frame: Some(3), ..Default::default() },
            Menus { frame: Some(0), ..Default::default() },
            Menus { text_speed: Some(Speed::Instant), ..Default::default() },
            Menus { backdrop: Some("azul".into()), ..Default::default() },
        ] {
            assert_eq!(save(&host, &p, &bad).unwrap_err().code, "menus_bad", "{bad:?}");
        }
        assert_eq!(load(&host, &p.root).unwrap(), other);

        // Giving everything back leaves the game as it came.
        let plain = save(&host, &p, &Menus::default()).unwrap();
        sync(&host, &p, &plain).unwrap();
        assert_eq!((now(MAIN_FILE), now(PAUSE_FILE)), (main, pause));
        assert_eq!(std::fs::read(dir.join(BACKDROP)).unwrap(), pal);
        // From then on the colours are the person's to change with another program.
        let theirs = [&pal[..], b"\r\n"].concat();
        std::fs::write(dir.join(BACKDROP), &theirs).unwrap();
        sync(&host, &p, &plain).unwrap();
        assert_eq!(std::fs::read(dir.join(BACKDROP)).unwrap(), theirs);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn frames_come_as_pictures_with_their_see_through_colour() {
        let (dir, p) = fixture("frames");
        let made = frames(&Host::Native, &p.root).unwrap();
        assert_eq!(made.len(), 2);
        let pic = cover::read_picture(&made[0]).unwrap();
        assert_eq!((pic.w, pic.h), (24, 24));
        assert_eq!((pic.px[0], pic.px[1]), ([0, 255, 0, 0], [255, 0, 0, 255]));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn previews_draw_the_menus_as_the_game_does() {
        let (dir, p) = fixture("preview");
        let host = Host::Native;
        let mut m = Menus { pokedex: When::Never, pokenav: When::Never, ..Default::default() };
        m.words.insert("continue".into(), "A😀".into());
        let pic = cover::read_picture(&preview(&host, &p, &m, Which::First).unwrap()).unwrap();
        assert_eq!((pic.w, pic.h), (SCREEN_WIDTH, SCREEN_HEIGHT));
        let at = |pic: &cover::Picture, x: usize, y: usize| pic.px[y * SCREEN_WIDTH + x];
        // The colour of the game behind, also through the see-through corner of the frame.
        assert_eq!((at(&pic, 0, 0), at(&pic, 8, 0)), ([139, 148, 255, 255], [139, 148, 255, 255]));
        // The frame, darker outside the chosen window's light.
        assert_eq!((at(&pic, 9, 0), at(&pic, 9, 1)), ([148, 0, 0, 255], [255, 0, 0, 255]));
        // The person's word, a pixel down from the window's corner: ink, shadow, then the white inside.
        assert_eq!(at(&pic, 16, 9), [98, 98, 98, 255]);
        assert_eq!(at(&pic, 17, 9), [213, 213, 205, 255]);
        assert_eq!(at(&pic, 18, 9), [255, 255, 255, 255]);
        // The windows that are not chosen are darker.
        assert_eq!((at(&pic, 100, 76), at(&pic, 100, 108)), ([148, 148, 148, 255], [148, 148, 148, 255]));
        assert_eq!(at(&pic, 100, 140), [139, 148, 255, 255]);
        // The person's colour and frame show before anything is kept.
        let other = Menus { backdrop: Some("#203040".into()), frame: Some(2), ..Default::default() };
        let other = cover::read_picture(&preview(&host, &p, &other, Which::First).unwrap()).unwrap();
        assert_eq!(at(&other, 0, 0), [32, 49, 65, 255]);
        let bad = Menus { backdrop: Some("azul".into()), ..Default::default() };
        assert_eq!(preview(&host, &p, &bad, Which::First).unwrap_err().code, "menus_bad");

        // The START menu: only its window, as tall as its entries. Six here: no Pokédex, no PokéNav.
        let pause = cover::read_picture(&preview(&host, &p, &m, Which::Pause).unwrap()).unwrap();
        assert_eq!(at(&pause, 0, 0)[3], 0);
        assert_eq!((at(&pause, 180, 8), at(&pause, 180, 119)), ([255, 255, 255, 255], [255, 255, 255, 255]));
        assert_eq!((at(&pause, 180, 120), at(&pause, 180, 128)[3]), ([255, 0, 0, 255], 0));
        let all = cover::read_picture(&preview(&host, &p, &Menus::default(), Which::Pause).unwrap()).unwrap();
        assert_eq!((at(&all, 180, 151), at(&all, 180, 152)), ([255, 255, 255, 255], [255, 0, 0, 255]));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn an_engine_without_these_menus_is_left_alone() {
        let (dir, p) = fixture("other");
        std::fs::write(dir.join(MAIN_FILE), "#include \"global.h\"\n").unwrap();
        let v = view(&Host::Native, &p).unwrap();
        assert!(!v.available && v.words.is_empty());
        let mut m = Menus::default();
        m.words.insert("new_game".into(), "HOLA".into());
        assert_eq!(save(&Host::Native, &p, &m).unwrap_err().code, "menus_missing");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// With `FORGE_TEST_DECOMP`: the real menus are found, rewritten and given back.
    #[test]
    fn real_menus() {
        let Ok(decomp) = std::env::var("FORGE_TEST_DECOMP") else { return };
        let decomp = std::path::Path::new(&decomp);
        let dir = std::env::temp_dir().join(format!("forge-menus-real-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut rels: Vec<String> = [
            MAIN_FILE,
            PAUSE_FILE,
            OPTIONS_FILE,
            BATTLE_FILE,
            BACKDROP,
            FRAMES_COUNT,
            SPEEDS,
            LETTERS,
            WINDOW_COLOURS,
            "charmap.txt",
            "src/fonts.c",
        ]
        .map(String::from)
        .to_vec();
        rels.extend((1..=20).map(|n| format!("{FRAMES}/{n}.png")));
        for rel in &rels {
            std::fs::create_dir_all(dir.join(rel).parent().unwrap()).unwrap();
            std::fs::copy(decomp.join(rel), dir.join(rel)).unwrap();
        }
        std::fs::create_dir_all(dir.join("forge")).unwrap();
        std::fs::write(
            dir.join(crate::project::MANIFEST),
            "{\"format\":1,\"name\":\"Prueba\",\"game\":\"emerald\",\"engine\":{\"repo\":\"\",\"tag\":\"\"}}",
        )
        .unwrap();
        let host = Host::Native;
        let p = crate::project::open(&host, &dir.to_string_lossy()).unwrap();
        let now = |rel: &str| std::fs::read(dir.join(rel)).unwrap();
        let before = |rel: &str| std::fs::read(decomp.join(rel)).unwrap();
        let text = |rel: &str| String::from_utf8(before(rel)).unwrap();

        // Every word of the real menus is found once, and fits where the game writes it.
        let v = view(&host, &p).unwrap();
        assert!(v.available);
        assert_eq!(v.words.len(), wording::of(Game::Emerald).count());
        let font = Font::load(&host, &p.root).unwrap();
        for d in WORDS.iter().filter(|d| ["main", "saved", "pause"].contains(&d.group)) {
            for name in names(d) {
                assert_eq!(text(d.file).matches(&format!("const u8 {name}[] = _(\"")).count(), 1, "{name}");
            }
            let game = &v.words.iter().find(|w| w.id == d.id).unwrap().game;
            assert!(!game.is_empty() && font.measure(game) <= d.width, "{}: {game}", d.id);
            assert_eq!(game_form(&font, d, game).unwrap(), *game, "{}", d.id);
        }
        // The game has what the interface offers: its colour, twenty frames of three tiles a
        // side and the four speeds.
        assert_eq!(v.backdrop.as_deref(), Some("#8b94ff"));
        assert_eq!((v.frames, v.speeds.len()), (20, 4));
        let pictures = frames(&host, &p.root).unwrap();
        assert_eq!(pictures.len(), 20);
        for png in &pictures {
            let pic = cover::read_picture(png).unwrap();
            assert_eq!((pic.w, pic.h), (24, 24));
            assert!(pic.px.iter().any(|px| px[3] == 255));
        }
        // The first frame leaves its corner see-through; the second paints it.
        let corner = |n: usize| cover::read_picture(&pictures[n]).unwrap().px[0][3];
        assert_eq!((corner(0), corner(1)), (0, 255));

        // What the preview draws is what the game's code does.
        let main = text(MAIN_FILE);
        for line in [
            // The colour behind the menu is the first of its list, and its windows take
            // the frame the player has chosen.
            "    LoadPalette(sMainMenuBgPal, BG_PLTT_ID(0), PLTT_SIZE_4BPP);",
            "static const u16 sMainMenuBgPal[] = INCGFX_U16(\"graphics/interface/main_menu_bg.pal\", \".gbapal\");",
            "    LoadBgTiles(bgId, GetWindowFrameTilesPal(gSaveBlock2Ptr->optionsWindowFrameType)->tiles, 0x120, tileOffset);",
            // White windows, dark grey letters with a light grey shadow.
            "        palette = RGB_WHITE;\n        LoadPalette(&palette, BG_PLTT_ID(15) + 10, PLTT_SIZEOF(1));",
            "        palette = RGB(12, 12, 12);\n        LoadPalette(&palette, BG_PLTT_ID(15) + 11, PLTT_SIZEOF(1));",
            "        palette = RGB(26, 26, 25);\n        LoadPalette(&palette, BG_PLTT_ID(15) + 12, PLTT_SIZEOF(1));",
            "static const u8 sTextColor_Headers[] = {TEXT_DYNAMIC_COLOR_1, TEXT_DYNAMIC_COLOR_2, TEXT_DYNAMIC_COLOR_3};",
            // Where each window and each word of the saved game goes.
            "#define MENU_LEFT 2\n",
            "#define MENU_WIDTH 26\n",
            "#define MENU_TOP_WIN2 1\n",
            "#define MENU_HEIGHT_WIN2 6\n",
            "#define MENU_TOP_WIN3 9\n",
            "#define MENU_TOP_WIN4 13\n",
            "    AddTextPrinterParameterized3(2, FONT_NORMAL, 0, 17, sTextColor_MenuInfo, TEXT_SKIP_DRAW, gStringVar4);",
            "    AddTextPrinterParameterized3(2, FONT_NORMAL, GetStringRightAlignXOffset(FONT_NORMAL, gSaveBlock2Ptr->playerName, 100), 17,",
            "    AddTextPrinterParameterized3(2, FONT_NORMAL, 0x6C, 17, sTextColor_MenuInfo, TEXT_SKIP_DRAW, gStringVar4);",
            "    AddTextPrinterParameterized3(2, FONT_NORMAL, 0x6C, 33, sTextColor_MenuInfo, TEXT_SKIP_DRAW, gStringVar4);",
        ] {
            assert!(main.contains(line), "{line}");
        }
        // The START menu: a window of seven tiles at the right, a word every sixteen pixels.
        assert!(text("src/start_menu.c").contains(
            "            AddTextPrinterParameterized(GetStartMenuWindowId(), FONT_NORMAL, gStringVar4, 8, (index << 4) + 9, TEXT_SKIP_DRAW, NULL);"
        ));
        assert!(text("src/menu.c").contains(
            "        sStartMenuWindowId = AddWindowParameterized(0, 22, 1, 7, (numActions * 2) + 2, 15, 0x139);"
        ));

        // Nothing chosen: nothing is written.
        sync(&host, &p, &v.settings).unwrap();
        for rel in &rels {
            assert_eq!(now(rel), before(rel), "{rel}");
        }
        assert!(!dir.join(ORIGINALS).exists() && !dir.join(KEPT).exists());

        // The menus in Spanish, a colour of the person's and other options.
        let mut mine = Menus {
            backdrop: Some("#1c3a5e".into()),
            pokedex: When::Start,
            pokenav: When::Never,
            frame: Some(20),
            text_speed: Some(Speed::Instant),
            battle_set: true,
            no_battle_scene: true,
            ..Default::default()
        };
        for (id, word) in [
            ("continue", "CONTINUAR"),
            ("new_game", "NUEVA PARTIDA"),
            ("option", "OPCIONES"),
            ("mystery_gift", "REGALO MISTERIOSO"),
            ("saved_player", "JUGADOR"),
            ("saved_time", "TIEMPO"),
            ("saved_badges", "MEDALLAS"),
            ("bag", "MOCHILA"),
            ("save", "GUARDAR"),
            ("pause_option", "OPCIONES"),
            ("exit", "SALIR"),
        ] {
            mine.words.insert(id.into(), word.into());
        }
        mine.words.insert("pokedex".into(), v.words.iter().find(|w| w.id == "pokedex").unwrap().game.clone());
        let mine = save(&host, &p, &mine).unwrap();
        // Typed as the game has it: it stays the game's own.
        assert!(!mine.words.contains_key("pokedex"));
        assert_eq!(mine.words.len(), 11);
        sync(&host, &p, &mine).unwrap();
        let main_now = String::from_utf8(now(MAIN_FILE)).unwrap();
        // The game's own word for a name of its code, in whatever language the game is.
        let own = |rel: &str, name: &str| {
            let (all, start) = (text(rel), format!("const u8 {name}[] = _(\""));
            let rest = &all[all.find(&start).unwrap() + start.len()..];
            rest[..rest.find("\");").unwrap()].to_string()
        };
        let untouched = format!(
            "static const u8 gText_MainMenuMysteryEvents[] = _(\"{}\");\n",
            own(MAIN_FILE, "gText_MainMenuMysteryEvents")
        );
        for line in [
            "static const u8 gText_MainMenuNewGame[] = _(\"NUEVA PARTIDA\");\n",
            "static const u8 gText_MainMenuMysteryGift[] = _(\"REGALO MISTERIOSO\");\n",
            "static const u8 gText_MainMenuMysteryGift2[] = _(\"REGALO MISTERIOSO\");\n",
            "static const u8 gText_ContinueMenuBadges[] = _(\"MEDALLAS\");\n",
            // Untouched ones are the game's.
            untouched.as_str(),
        ] {
            assert!(main_now.contains(line), "{line}");
        }
        // Only those lines changed.
        assert_eq!(main_now.lines().count(), main.lines().count());
        assert_eq!(main_now.lines().zip(main.lines()).filter(|(a, b)| a != b).count(), 8);
        let pause_now = String::from_utf8(now(PAUSE_FILE)).unwrap();
        assert!(
            pause_now.contains("const u8 gText_MenuBag[] = _(\"MOCHILA\");\n")
                && pause_now.contains("const u8 gText_MenuExit[] = _(\"SALIR\");\n")
        );
        assert_eq!(pause_now.lines().zip(text(PAUSE_FILE).lines()).filter(|(a, b)| a != b).count(), 4);
        // The colour: the first of the list, the rest as they were, in the file's own form.
        let list = colours(&now(BACKDROP)).unwrap();
        let game_list = colours(&before(BACKDROP)).unwrap();
        assert_eq!(list[0], listed(colour("#1c3a5e").unwrap()));
        assert_eq!(list[1..], game_list[1..]);
        assert_eq!(cover::write_colours(&game_list), before(BACKDROP));
        assert_eq!(std::fs::read(dir.join(KEPT).join(BACKDROP)).unwrap(), before(BACKDROP));
        // The previews, with the game's own letters: the person's colour behind, white where the
        // chosen window has no letter, the words in the game's dark grey and the rest darker.
        let at = |pic: &cover::Picture, x: usize, y: usize| pic.px[y * SCREEN_WIDTH + x];
        let first = cover::read_picture(&preview(&host, &p, &mine, Which::First).unwrap()).unwrap();
        let behind = listed(colour("#1c3a5e").unwrap());
        assert_eq!(at(&first, 0, 159), [behind[0], behind[1], behind[2], 255]);
        assert_eq!((at(&first, 200, 12), at(&first, 200, 76)), ([255, 255, 255, 255], [148, 148, 148, 255]));
        let ink = |pic: &cover::Picture, x0: usize, y0: usize, w: usize, h: usize, c: [u8; 3]| {
            (y0..y0 + h)
                .flat_map(|y| (x0..x0 + w).map(move |x| (x, y)))
                .filter(|&(x, y)| at(pic, x, y)[..3] == c)
                .count()
        };
        // «CONTINUAR» in the window's first line, and the figures of the saved game in blue.
        assert!(ink(&first, 16, 9, 60, 14, [98, 98, 98]) > 80);
        assert!(ink(&first, 16, 25, 208, 30, listed(BOY)) > 200);
        assert_eq!(ink(&first, 16, 9, 208, 14, listed(BOY)), 0);
        let pause = cover::read_picture(&preview(&host, &p, &mine, Which::Pause).unwrap()).unwrap();
        // Seven entries without the PokéNav: the window ends sixteen pixels above the screen's edge.
        assert_eq!(
            (at(&pause, 0, 0)[3], at(&pause, 200, 12), at(&pause, 200, 140)[3], at(&pause, 200, 150)[3]),
            (0, [255; 4], 255, 0)
        );
        assert!(ink(&pause, 184, 17, 48, 112, [98, 98, 98]) > 300);
        // The arrow that points at the first entry.
        assert!(ink(&pause, 176, 17, 8, 16, [98, 98, 98]) > 10);
        let whole = cover::read_picture(&preview(&host, &p, &Menus::default(), Which::Pause).unwrap()).unwrap();
        assert_eq!(at(&whole, 200, 156)[3], 255);

        // What the engine is asked.
        let h = hooks(&mine);
        assert!(h.pokedex_from_start && h.no_pokenav);
        let o = h.options.unwrap();
        assert_eq!(
            (o.text_speed.as_str(), o.frame, o.battle_set, o.no_battle_scene, o.stereo),
            ("OPTIONS_TEXT_SPEED_INSTANT", 19, true, true, false)
        );

        // The professor's speech keeps its own originals in the same file, and neither loses the other's.
        let mut game = crate::newgame::NewGame::default();
        game.speech.insert("boy".into(), "CHICO".into());
        std::fs::create_dir_all(dir.join("data/text")).unwrap();
        std::fs::copy(decomp.join("data/text/birch_speech.inc"), dir.join("data/text/birch_speech.inc")).unwrap();
        let game = crate::newgame::save(&host, &p, &game).unwrap();
        crate::newgame::sync(&host, &p, &game).unwrap();
        sync(&host, &p, &mine).unwrap();
        let kept: BTreeMap<String, String> = serde_json::from_slice(&now(ORIGINALS)).unwrap();
        assert_eq!(
            [&kept["boy"], &kept["menu.bag"], &kept["menu.new_game"]],
            [
                &own(PAUSE_FILE, "gText_Boy"),
                &own(PAUSE_FILE, "gText_MenuBag"),
                &own(MAIN_FILE, "gText_MainMenuNewGame")
            ]
        );
        let both = String::from_utf8(now(PAUSE_FILE)).unwrap();
        assert!(
            both.contains("const u8 gText_Boy[] = _(\"CHICO\");")
                && both.contains("const u8 gText_MenuBag[] = _(\"MOCHILA\");")
        );

        // Giving everything back leaves the game as it came.
        crate::newgame::sync(&host, &p, &crate::newgame::save(&host, &p, &crate::newgame::NewGame::default()).unwrap())
            .unwrap();
        let plain = save(&host, &p, &Menus::default()).unwrap();
        sync(&host, &p, &plain).unwrap();
        for rel in &rels {
            assert_eq!(now(rel), before(rel), "{rel}");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// With `FORGE_TEST_DECOMP`: FireRed has the same two menus, with no PokéNav to ask about.
    #[test]
    fn real_menus_of_firered() {
        let Ok(decomp) = std::env::var("FORGE_TEST_DECOMP") else { return };
        let decomp = std::path::Path::new(&decomp);
        let dir = std::env::temp_dir().join(format!("forge-menus-frlg-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let fixed =
            [MAIN_FILE, PAUSE_FILE, OPTIONS_FILE, BATTLE_FILE, BACKDROP, FRAMES_COUNT, SPEEDS, LETTERS, WINDOW_COLOURS];
        let mut rels: Vec<String> = fixed.into_iter().chain(["charmap.txt", "src/fonts.c"]).map(String::from).collect();
        rels.extend((1..=20).map(|n| format!("{FRAMES}/{n}.png")));
        for rel in &rels {
            std::fs::create_dir_all(dir.join(rel).parent().unwrap()).unwrap();
            std::fs::copy(decomp.join(rel), dir.join(rel)).unwrap();
        }
        std::fs::create_dir_all(dir.join("forge")).unwrap();
        std::fs::write(
            dir.join(crate::project::MANIFEST),
            "{\"format\":1,\"name\":\"Prueba\",\"game\":\"firered\",\"engine\":{\"repo\":\"\",\"tag\":\"\"}}",
        )
        .unwrap();
        let host = Host::Native;
        let p = crate::project::open(&host, &dir.to_string_lossy()).unwrap();
        // The engine makes both menus the same way in the two games: nothing in their code asks which one it is.
        let pause = std::fs::read_to_string(decomp.join("src/start_menu.c")).unwrap();
        let built = &pause[pause.find("static void BuildNormalStartMenu(void)\n{").unwrap()..];
        let built = &built[..built.find("\n}\n").unwrap()];
        assert!(built.contains("AddStartMenuAction(MENU_ACTION_EXIT);") && !built.contains("FRLG"));
        let main = std::fs::read_to_string(decomp.join(MAIN_FILE)).unwrap();
        assert_eq!(main.matches("IS_FRLG").count(), 1);
        assert!(main.contains("            if (IS_FRLG)\n            {\n"));

        let v = view(&host, &p).unwrap();
        assert!(v.available && !v.pokenav && v.backdrop.is_some());
        assert_eq!(v.words.len(), wording::of(Game::Firered).count());
        // A long menu with the Pokédex, and one line less for each thing it never has.
        let height = |menus: &Menus| {
            let screen = cover::read_picture(&preview(&host, &p, menus, Which::Pause).unwrap()).unwrap();
            (0..SCREEN_HEIGHT).rfind(|y| screen.px[y * SCREEN_WIDTH + 200][..3] != screen.px[159 * 240][..3]).unwrap()
        };
        let without = Menus { pokedex: When::Never, ..Default::default() };
        assert_eq!(height(&Menus::default()) - height(&without), 16);
        assert_eq!(height(&Menus::default()), height(&Menus { pokenav: When::Never, ..Default::default() }));

        let mut mine = Menus { pokedex: When::Start, backdrop: Some("#204868".into()), ..Default::default() };
        mine.words.insert("bag".into(), "Zurrón".into());
        mine.words.insert("new_game".into(), "Empezar".into());
        let mine = save(&host, &p, &mine).unwrap();
        sync(&host, &p, &mine).unwrap();
        let h = hooks(&mine);
        assert!(h.pokedex_from_start && !h.no_pokenav && !h.pokenav_from_start);
        let now = |rel: &str| std::fs::read_to_string(dir.join(rel)).unwrap();
        assert!(now(PAUSE_FILE).contains("const u8 gText_MenuBag[] = _(\"Zurrón\");"));
        assert!(now(MAIN_FILE).contains("gText_MainMenuNewGame[] = _(\"Empezar\");"));
        sync(&host, &p, &save(&host, &p, &Menus::default()).unwrap()).unwrap();
        for rel in &rels {
            assert!(std::fs::read(dir.join(rel)).unwrap() == std::fs::read(decomp.join(rel)).unwrap(), "{rel}");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
