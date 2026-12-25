//! What the people of the game say, the way a person types it.
//!
//! A text of the game has more than letters: where each box ends, the name of the player, the name of a thing that is
//! only known while playing, a colour, a pause. On screen each of those is a word between braces that says what it
//! is; only the ones a text came with can be used in it, so nothing can be broken by typing.

use super::scripts::{command, label_of, Named, Scripts};
use crate::error::{ForgeError, Result};
use crate::scene::{self, Font, LINE_WIDTH, MAX_MESSAGE_BYTES, PLAYER_TAG, RIVAL_TAG};
use serde::Serialize;
use std::ops::Range;

/// Room for a word of a list to choose from, in pixels.
const WORD_WIDTH: u32 = 120;
/// Letters of the private use area: one stands for each special thing of a text while it is put into lines.
const STAND_IN: u32 = 0xE000;
/// Bytes the game may put where something is only known while playing.
const SAID_BYTES: usize = 20;
/// Letters the name of who plays can have, and the one of their rival.
const NAME_BYTES: usize = 7;
/// What a tag has after its name.
const NUMBERED: [char; 10] = [' ', '2', '3', '4', '5', '6', '7', '8', '9', '}'];

/// Something in a text that is not letters.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Tag {
    /// The way it is typed: `{OBJETO}`.
    pub tag: String,
    /// What it is: a key under `base.tags.*`.
    pub kind: &'static str,
    /// What the game has in its place.
    #[serde(skip)]
    pub code: String,
    /// The room it takes in a line, in pixels.
    #[serde(skip)]
    width: u32,
}

/// What each special thing of the game is, as it is typed, what it is and how wide.
fn meaning(code: &str) -> (&'static str, &'static str, u32) {
    let inner = code.trim_matches(['{', '}']);
    let (name, value) = inner.split_once(' ').unwrap_or((inner, ""));
    match name {
        "PLAYER" => ("JUGADOR", "player", 56),
        "RIVAL" => ("RIVAL", "rival", 56),
        "PKMN" => ("PKMN", "pkmn", 12),
        "POKEBLOCK" => ("POKÉCUBO", "pokeblock", 50),
        "PLUS" => ("MÁS", "plus", 8),
        "LEFT_ARROW" => ("FLECHA IZQUIERDA", "arrow", 8),
        "RIGHT_ARROW" => ("FLECHA DERECHA", "arrow", 8),
        "UP_ARROW" => ("FLECHA ARRIBA", "arrow", 8),
        "DOWN_ARROW" => ("FLECHA ABAJO", "arrow", 8),
        "COLOR" | "COLOR_HIGHLIGHT_SHADOW" => (
            match value.split(' ').next().unwrap_or_default() {
                "BLUE" => "AZUL",
                "LIGHT_BLUE" => "AZUL CLARO",
                "RED" => "ROJO",
                "LIGHT_RED" => "ROJO CLARO",
                "GREEN" => "VERDE",
                "LIGHT_GREEN" => "VERDE CLARO",
                "WHITE" => "BLANCO",
                "LIGHT_GRAY" => "GRIS CLARO",
                "DARK_GRAY" => "COLOR NORMAL",
                _ => "COLOR",
            },
            "colour",
            0,
        ),
        "SHADOW" | "HIGHLIGHT" => ("COLOR", "colour", 0),
        "FONT_MALE" => ("LETRA AZUL", "font", 0),
        "FONT_FEMALE" => ("LETRA ROJA", "font", 0),
        "FONT_NORMAL" => ("LETRA NORMAL", "font", 0),
        _ if name.starts_with("FONT") => ("LETRA PEQUEÑA", "font", 0),
        "PAUSE" => ("PAUSA", "pause", 0),
        "PAUSE_UNTIL_PRESS" => ("ESPERAR BOTÓN", "press", 0),
        "PAUSE_MUSIC" => ("PARAR MÚSICA", "music", 0),
        "RESUME_MUSIC" => ("SEGUIR MÚSICA", "music", 0),
        "PLAY_BGM" => ("MÚSICA", "music", 0),
        "PLAY_SE" => ("SONIDO", "sound", 0),
        _ if name.starts_with("MUS_") => ("MÚSICA", "music", 0),
        _ if name.starts_with("SE_") => ("SONIDO", "sound", 0),
        "CLEAR_TO" | "SKIP" | "CLEAR" => ("HUECO", "gap", 0),
        "REGION" => ("REGIÓN", "region", 40),
        _ => ("DATO", "data", 72),
    }
}

/// What the game puts in one of its three slots for words, going by the command that fills it.
fn slot(command: &str) -> Option<(&'static str, &'static str, u32)> {
    Some(match command {
        "bufferitemname" | "bufferitemnameplural" => ("OBJETO", "item", 96),
        "bufferspeciesname" | "bufferleadmonspeciesname" | "bufferpartymonspecies" => ("POKÉMON", "species", 72),
        "bufferpartymonnick" | "bufferpartymonnickname" => ("MOTE", "nickname", 72),
        "buffermovename" => ("MOVIMIENTO", "move", 96),
        "buffernumberstring" => ("NÚMERO", "number", 24),
        "buffertrainername" => ("ENTRENADOR", "trainer", 60),
        "buffertrainerclassname" => ("TIPO DE ENTRENADOR", "trainer_class", 72),
        "bufferdecorationname" => ("ADORNO", "decoration", 96),
        "bufferboxname" => ("CAJA", "box", 56),
        "bufferstdstring" | "bufferstring" | "vbufferstring" => ("PALABRA", "word", 72),
        _ => return None,
    })
}

/// Where the lines with the letters of a text are, from where its label ends, and all the letters together without the
/// mark that ends it. `None`: the game puts it together from pieces, or it is no text.
pub(super) fn string_at(text: &str, mut at: usize) -> Option<(Range<usize>, String)> {
    let mut from = None;
    let mut out = String::new();
    for line in text[at..].split_inclusive('\n') {
        let t = line.trim();
        if let Some(said) = t.strip_prefix(".string \"") {
            from.get_or_insert(at);
            // Nothing the game says has a quote of these: the first one ends it, whatever note comes after.
            out.push_str(&said[..said.find('"')?]);
            if out.ends_with('$') {
                out.pop();
                return Some((from?..at + line.len(), out));
            }
        } else if from.is_some() || !(t.is_empty() || t.starts_with(['@', '.']) || label_of(t).is_some()) {
            return None;
        }
        at += line.len();
    }
    None
}

/// The same, by the name of the text.
pub(super) fn string_of(text: &str, label: &str) -> Option<(Range<usize>, String)> {
    let mut at = 0;
    for line in text.split_inclusive('\n') {
        at += line.len();
        if label_of(line) == Some(label) {
            return string_at(text, at);
        }
    }
    None
}

/// The pieces a text of the game is made of.
#[derive(Debug, Clone, PartialEq)]
enum Piece<'a> {
    Letters(&'a str),
    /// `\n`, `\l` and `\p`.
    Break(char),
    /// `{…}`, and the ones that come right after it and are not seen either.
    Code(&'a str),
}

fn pieces(body: &str) -> Vec<Piece<'_>> {
    let mut out = Vec::new();
    let mut rest = body;
    while !rest.is_empty() {
        let taken = if let Some(code) = rest.strip_prefix('\\') {
            let c = code.chars().next().unwrap_or('n');
            out.push(Piece::Break(c));
            (1 + c.len_utf8()).min(rest.len())
        } else if rest.starts_with('{') {
            let one = |s: &str| s.find('}').map_or(s.len(), |i| i + 1);
            let mut end = one(rest);
            // A colour is two or three orders in a row, and a song an order and its name.
            let unseen = |code: &str| matches!(meaning(code).1, "colour" | "font" | "music" | "sound" | "pause");
            while unseen(&rest[..one(rest)]) && rest[end..].starts_with('{') {
                let next = end + one(&rest[end..]);
                if !unseen(&rest[end..next]) {
                    break;
                }
                end = next;
            }
            out.push(Piece::Code(&rest[..end]));
            end
        } else {
            let end = rest.find(['\\', '{']).unwrap_or(rest.len());
            out.push(Piece::Letters(&rest[..end]));
            end
        };
        rest = &rest[taken..];
    }
    out
}

/// A text of the game, ready to be shown and changed.
pub(super) struct Words {
    /// Letter by letter, as the game has it.
    pub body: String,
    pub tags: Vec<Tag>,
    /// A word of a list or a piece that goes inside another text: one line and no more.
    pub word: bool,
}

/// The first of a tag's code: what it is goes by it.
fn first(code: &str) -> &str {
    &code[..code.find('}').map_or(code.len(), |i| i + 1)]
}

impl Words {
    /// `fills`: the command that puts something in each of the three slots, if it is known.
    fn of(body: String, fills: [Option<&str>; 3], word: bool) -> Words {
        let mut tags: Vec<Tag> = Vec::new();
        for piece in pieces(&body[..body.len() - ending(&body).len()]) {
            let Piece::Code(code) = piece else { continue };
            // An ending the letters of other languages have and these do not.
            if tags.iter().any(|t| t.code == code) || code == "{KUN}" {
                continue;
            }
            let filled = code.strip_prefix("{STR_VAR_").and_then(|r| r.chars().next()?.to_digit(10));
            let (name, kind, width) = match filled {
                Some(n) => fills.get(n as usize - 1).copied().flatten().and_then(slot).unwrap_or(meaning("")),
                None => meaning(first(code)),
            };
            let same = tags.iter().filter(|t| t.tag[1..].trim_end_matches(NUMBERED) == name);
            let tag = match same.count() {
                0 => format!("{{{name}}}"),
                n => format!("{{{name} {}}}", n + 1),
            };
            tags.push(Tag { tag, kind, code: code.to_string(), width });
        }
        Words { body, tags, word }
    }

    /// The text of a label, with what the scripts say of it.
    pub fn read(scripts: &Scripts, named: &Named, label: &str, body: String) -> Words {
        let uses = named.uses(label);
        let word = uses.iter().any(|u| u.command.starts_with("dynmulti") || u.command.starts_with("bufferstring"));
        let fills = uses.first().map_or([None; 3], |u| {
            let mut fills = [None; 3];
            // The nearest command before it, up to where the script begins.
            for n in (0..u.line).rev().take(60) {
                let Some(text) = scripts.files[u.file].line(n) else { break };
                if let Some((name, args)) = command(text) {
                    let at = args.first().and_then(|a| a.strip_prefix("STR_VAR_")?.parse::<usize>().ok());
                    if let Some(slot) = at.and_then(|n| fills.get_mut(n - 1)).filter(|s| s.is_none()) {
                        *slot = Some(name);
                    }
                }
            }
            fills
        });
        Words::of(body, fills, word)
    }

    fn tag_of(&self, code: &str) -> &str {
        self.tags.iter().find(|t| t.code == code).map_or("", |t| &t.tag)
    }

    /// The text as a person types it: a line break only where the game breaks a line that had room for more, and a
    /// blank line between boxes.
    pub fn typed(&self, font: &Font) -> String {
        let shown = &self.body[..self.body.len() - ending(&self.body).len()];
        let mut out = String::new();
        let mut line = String::new();
        let all = pieces(shown);
        for (i, piece) in all.iter().enumerate() {
            match piece {
                Piece::Letters(s) => line.push_str(s),
                Piece::Code(code) => line.push_str(self.tag_of(code)),
                Piece::Break('p') => {
                    out.push_str(line.trim());
                    out.push_str("\n\n");
                    line.clear();
                }
                Piece::Break(_) => {
                    let mut next = String::new();
                    for p in &all[i + 1..] {
                        match p {
                            Piece::Letters(s) => next.push_str(s),
                            Piece::Code(code) => next.push_str(self.tag_of(code)),
                            Piece::Break(_) => break,
                        }
                    }
                    let word = next.split_whitespace().next().unwrap_or_default();
                    // Some lines of the game are a little longer than the ones Forge makes: with some room to spare.
                    let fits = self.measure(font, &format!("{} {word}", line.trim())) + 12 <= LINE_WIDTH;
                    out.push_str(line.trim());
                    out.push(if fits { '\n' } else { ' ' });
                    line.clear();
                }
            }
        }
        out.push_str(line.trim());
        let tidy = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
        let full = |s: &String| !s.is_empty();
        let boxes = out.split("\n\n").map(|b| b.split('\n').map(tidy).filter(full).collect::<Vec<_>>().join("\n"));
        boxes.filter(full).collect::<Vec<_>>().join("\n\n")
    }

    /// How wide a piece of typed text is.
    fn measure(&self, font: &Font, text: &str) -> u32 {
        let (text, stand) = self.stand_in(text);
        self.width(font, &text, &stand)
    }

    fn width(&self, font: &Font, text: &str, stand: &[&Tag]) -> u32 {
        let letters: String = text.chars().filter(|c| stood(*c).is_none()).collect();
        let tags: u32 = text.chars().filter_map(stood).filter_map(|n| stand.get(n)).map(|t| t.width).sum();
        font.measure(&letters) + tags
    }

    /// The typed text with one letter for each tag, and the tag each letter is.
    fn stand_in(&self, text: &str) -> (String, Vec<&Tag>) {
        let mut out = text.to_string();
        let mut stand = Vec::new();
        for tag in self.tags.iter().chain(names()) {
            if out.contains(&tag.tag) {
                let letter = char::from_u32(STAND_IN + stand.len() as u32).unwrap_or_default();
                out = out.replace(&tag.tag, &letter.to_string());
                stand.push(tag);
            }
        }
        (out, stand)
    }

    /// The typed text in lines and boxes, or why the game cannot take it.
    fn lines(&self, font: &Font, text: &str) -> Result<(Vec<Vec<String>>, Vec<&Tag>)> {
        let bad = |code, detail: String| Err(ForgeError::new(code, detail));
        let (text, stand) = self.stand_in(text.trim());
        if text.trim().is_empty() {
            return bad("base_text_empty", String::new());
        }
        if let Some(at) = text.find(['{', '}']) {
            let odd = &text[at..];
            return bad("base_text_tag", odd[..odd.find('}').map_or(odd.len().min(1), |i| i + 1)].to_string());
        }
        let letters: String = text.chars().filter(|c| stood(*c).is_none()).collect();
        if let Some(c) = font.unsupported(&letters) {
            return bad("base_text_char", c.to_string());
        }
        // A quote opens and the next one closes, whatever the line they are in.
        let mut open = true;
        let text: String = text
            .chars()
            .map(|c| {
                if c != '"' {
                    c
                } else {
                    open = !open;
                    if open {
                        '”'
                    } else {
                        '“'
                    }
                }
            })
            .collect();
        let mut boxes = Vec::new();
        for para in text.split("\n\n").map(str::trim).filter(|p| !p.is_empty()) {
            let mut lines: Vec<String> = Vec::new();
            for typed in para.split('\n') {
                let mut line = String::new();
                for word in typed.split_whitespace() {
                    let longer = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
                    if !line.is_empty() && self.width(font, &longer, &stand) > LINE_WIDTH {
                        lines.push(std::mem::replace(&mut line, word.to_string()));
                    } else {
                        line = longer;
                    }
                }
                if !line.is_empty() {
                    lines.push(line);
                }
            }
            boxes.push(lines);
        }
        if self.word && (boxes.len() != 1 || boxes[0].len() != 1 || self.width(font, &boxes[0][0], &stand) > WORD_WIDTH)
        {
            let width = self.width(font, &boxes.concat().join(" "), &stand);
            return bad("base_text_wide", format!("{width}/{WORD_WIDTH}"));
        }
        Ok((boxes, stand))
    }

    /// The typed text as the game keeps it.
    pub fn made(&self, font: &Font, text: &str) -> Result<String> {
        let (boxes, stand) = self.lines(font, text)?;
        let mut out = String::new();
        for (b, lines) in boxes.iter().enumerate() {
            out.push_str(if b > 0 { "\\p" } else { "" });
            for (l, line) in lines.iter().enumerate() {
                out.push_str(["", "\\n", "\\l"][l.min(2)]);
                out.push_str(&scene::escape(line));
            }
        }
        for (n, tag) in stand.iter().enumerate() {
            out = out.replace(char::from_u32(STAND_IN + n as u32).unwrap_or_default(), &tag.code);
        }
        out.push_str(ending(&self.body));
        // Some of the game's are longer than what Forge lets write: as long as they were, they still fit.
        let (bytes, most) = (bytes(&out), bytes(&self.body).max(MAX_MESSAGE_BYTES));
        if bytes > most {
            return Err(ForgeError::new("base_text_long", format!("{bytes}/{most}")));
        }
        Ok(out)
    }

    /// How it will look in the game, box by box, from what the game keeps (see [`Words::made`]).
    pub fn shown(&self, made: &str) -> Vec<Vec<String>> {
        let mut boxes = vec![vec![String::new()]];
        for piece in pieces(&made[..made.len() - ending(made).len()]) {
            let lines = boxes.last_mut().expect("one");
            match piece {
                Piece::Break('p') => boxes.push(vec![String::new()]),
                Piece::Break(_) => lines.push(String::new()),
                Piece::Letters(s) => lines.last_mut().expect("one").push_str(s),
                Piece::Code(code) => {
                    let tag = self.tags.iter().chain(names()).find(|t| t.code == code);
                    lines.last_mut().expect("one").push_str(tag.map_or("", seen));
                }
            }
        }
        boxes
    }

    /// The same of one that the game cannot take yet: what there is of it.
    pub fn typing(&self, font: &Font, text: &str) -> Vec<Vec<String>> {
        let Ok((mut boxes, stand)) = self.lines(font, text) else { return Vec::new() };
        for line in boxes.iter_mut().flatten() {
            for (n, tag) in stand.iter().enumerate() {
                *line = line.replace(char::from_u32(STAND_IN + n as u32).unwrap_or_default(), seen(tag));
            }
        }
        boxes
    }
}

/// What is seen of a tag in the game: nothing, of some. Whoever shows the rest does it without its braces, that are what
/// tells it from what is said.
fn seen(tag: &Tag) -> &str {
    match tag.kind {
        "player" => PLAYER_TAG,
        _ if tag.width > 0 => &tag.tag,
        _ => "",
    }
}

/// The names any text can have, whatever it came with.
fn names() -> &'static [Tag; 2] {
    static NAMES: std::sync::OnceLock<[Tag; 2]> = std::sync::OnceLock::new();
    NAMES.get_or_init(|| {
        [(PLAYER_TAG, "{PLAYER}"), (RIVAL_TAG, "{RIVAL}")].map(|(tag, code)| {
            let (_, kind, width) = meaning(code);
            Tag { tag: tag.to_string(), kind, code: code.to_string(), width }
        })
    })
}

fn stood(c: char) -> Option<usize> {
    (STAND_IN..0xF8FF).contains(&(c as u32)).then(|| (c as u32 - STAND_IN) as usize)
}

/// What a text ends with that is not said: a box more, a wait for a button. The code that shows it may count on it.
fn ending(body: &str) -> &str {
    let mut rest = body;
    loop {
        let before = rest;
        for code in ["\\p", "\\n", "\\l"] {
            rest = rest.strip_suffix(code).unwrap_or(rest);
        }
        if let Some(at) = rest.rfind("{PAUSE").filter(|&at| rest[at..].find('}') == Some(rest.len() - at - 1)) {
            // Not the one that stops the music.
            if !rest[at..].starts_with("{PAUSE_MUSIC") {
                rest = &rest[..at];
            }
        }
        if rest == before {
            return &body[rest.len()..];
        }
    }
}

/// Bytes a text takes once the game has put in it what is only known while playing.
pub(crate) fn bytes(made: &str) -> usize {
    let one = |p: &Piece| match p {
        Piece::Letters(s) => s.chars().count(),
        Piece::Break(_) => 1,
        Piece::Code("{PLAYER}" | "{RIVAL}") => NAME_BYTES,
        // These are letters of the game, and nothing else is put in their place.
        Piece::Code("{UP_ARROW}" | "{DOWN_ARROW}" | "{LEFT_ARROW}" | "{RIGHT_ARROW}") => 1,
        Piece::Code("{PKMN}" | "{PLUS}") => 2,
        Piece::Code("{POKEBLOCK}") => 5,
        Piece::Code(code) if meaning(first(code)).2 > 0 => SAID_BYTES,
        Piece::Code(code) => 4 * code.matches('{').count(),
    };
    pieces(made).iter().map(one).sum::<usize>() + 1
}

/// A text as the lines of the file it goes in, one for each line of the box.
pub(super) fn string_lines(made: &str, eol: &str) -> String {
    let mut out = String::new();
    let mut line = String::new();
    for piece in pieces(made) {
        match piece {
            Piece::Letters(s) | Piece::Code(s) => line.push_str(s),
            Piece::Break(c) => {
                out.push_str(&format!("\t.string \"{line}\\{c}\"{eol}"));
                line.clear();
            }
        }
    }
    out.push_str(&format!("\t.string \"{line}$\"{eol}"));
    out
}
