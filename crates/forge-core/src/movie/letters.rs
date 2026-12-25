//! The words of a scene, already written with the game's letters: squares of 8×8 points and where each one goes. The
//! box behind them is the one the windows of the game have.

use super::{Place, Scene};
use crate::cover::{read_indexed, Indexed, SCREEN};
use crate::error::{ForgeError, Result};
use crate::fsx as fs;
use crate::kept::Files;
use crate::scene::{escape, Font, PLAYER_TAG, RIVAL_TAG};
use std::collections::HashMap;

/// The game's letters: sixteen to a row, each in a square of sixteen points.
const LETTERS: &str = "graphics/fonts/latin_normal.png";
/// Height of a line, and how many there can be.
const LINE: usize = 16;
pub(super) const MOST_LINES: usize = 4;
/// Points a line can take, by itself and in the box.
pub(super) const WIDTH: u32 = 224;
const BOXED_WIDTH: u32 = 216;
/// Points of a square, and bytes it takes.
const TILE: usize = 64;
pub(super) const TILE_BYTES: usize = 32;
/// Squares that fit in the memory: four lines of the widest and a frame.
pub(super) const MOST_TILES: usize = 256;
/// The rows of the list of colours that belong to the words and to the frame of their box.
const WORDS_ROW: u16 = 14;
const FRAME_ROW: u16 = 15;
/// The number of the first square, for the map: before it, in the same piece of the memory, there are squares of the
/// picture.
pub(super) const FIRST_TILE: u16 = 64;

type Colour = [u8; 3];

const BLACK: Colour = [0, 0, 0];
const WHITE: Colour = [31, 31, 31];
/// Letters over a picture, and what goes around them: light, and dark.
const LIGHT: [Colour; 2] = [WHITE, [4, 4, 6]];
const DARK: [Colour; 2] = [[4, 4, 7], [28, 28, 28]];
/// The ones of the game's windows.
const BOXED: [Colour; 2] = [[12, 12, 12], [26, 26, 25]];

/// What the words are written with: read once for a whole movie.
pub(super) struct Kit {
    font: Font,
    sheet: Indexed,
    frame: Indexed,
}

impl Kit {
    pub fn load(f: &Files, frame: &str) -> Result<Kit> {
        let _kept = fs::warm(f.host, f.root, &[LETTERS, frame, "charmap.txt", "src/fonts.c"]);
        let read = |rel: &str| read_indexed(&f.bytes(rel)?, rel).map_err(|e| f.bad(e.detail));
        Ok(Kit { font: Font::load(f.host, f.root)?, sheet: read(LETTERS)?, frame: read(frame)? })
    }
}

/// The words of a scene, ready for the console.
pub(super) struct Written {
    /// Squares of 16 colours, the empty one first.
    pub tiles: Vec<u8>,
    /// The rows of the screen, of 32 places each.
    pub map: Vec<u16>,
    /// The two rows of colours they have.
    pub colours: [Colour; 32],
    /// The numbers of the colours, point by point: 0 where the picture is seen.
    pub px: Vec<u8>,
    /// Where the arrow goes when the scene waits for a button.
    pub arrow: (usize, usize),
    /// The points that are ink, to tell whether they can be read over the picture. Empty in a box.
    pub ink: Vec<usize>,
    /// Where the feet of whoever is in front go for the box not to hide them.
    pub floor: usize,
}

/// The lines of the text as they are seen: the ones the person wrote, cut where they do not fit.
pub(super) fn lines(font: &Font, text: &str, width: u32) -> Result<Vec<String>> {
    if [PLAYER_TAG, RIVAL_TAG].iter().any(|tag| text.contains(tag)) {
        return Err(ForgeError::new("movie_tag", ""));
    }
    if let Some(c) = font.unsupported(text).or_else(|| text.chars().find(|c| "\\${}".contains(*c))) {
        return Err(ForgeError::new("movie_letter", c));
    }
    let mut out = Vec::new();
    for typed in escape(text.trim()).lines() {
        let mut line = String::new();
        for word in typed.split_whitespace() {
            let longer = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
            if font.measure(&longer) <= width {
                line = longer;
                continue;
            }
            if font.measure(word) > width {
                return Err(ForgeError::new("movie_word_long", word));
            }
            out.push(std::mem::replace(&mut line, word.to_string()));
        }
        // An empty line between two is a line too.
        if !line.is_empty() || typed.trim().is_empty() {
            out.push(line);
        }
    }
    if out.len() > MOST_LINES {
        return Err(ForgeError::new("movie_text_long", format!("{}/{MOST_LINES}", out.len())));
    }
    Ok(out)
}

/// The layer of the letters: the row of colours and the number of the colour of each point.
struct Layer {
    px: Vec<(u16, u8)>,
}

impl Layer {
    fn set(&mut self, x: usize, y: usize, row: u16, n: u8) {
        if x < SCREEN.0 && y < SCREEN.1 {
            self.px[y * SCREEN.0 + x] = (row, n);
        }
    }

    /// A window of the game: white inside and with its frame around, from that square and of so many.
    fn window(&mut self, frame: &Indexed, (left, top): (usize, usize), (width, height): (usize, usize)) {
        let part = |i: usize, n: usize| if i == 0 { 0 } else { 1 + usize::from(i > n) };
        for ty in 0..height + 2 {
            for tx in 0..width + 2 {
                let (column, row) = (part(tx, width), part(ty, height));
                for i in 0..TILE {
                    let (x, y) = ((left + tx - 1) * 8 + i % 8, (top + ty - 1) * 8 + i / 8);
                    if (column, row) == (1, 1) {
                        self.set(x, y, WORDS_ROW, 3);
                    } else {
                        let at = (row * 8 + i / 8) * frame.w + column * 8 + i % 8;
                        self.set(x, y, FRAME_ROW, frame.px.get(at).map_or(0, |n| n & 15));
                    }
                }
            }
        }
    }

    /// Writes a line the way the game does. Returns where it ends.
    fn write(&mut self, kit: &Kit, (left, top): (usize, usize), line: &str) -> usize {
        let mut x = left;
        for c in line.chars() {
            let Some((code, width)) = kit.font.glyph(c) else { continue };
            let (cx, cy) = (usize::from(code % 16) * 16, usize::from(code / 16) * 16);
            for y in 0..16 {
                for gx in 0..(width as usize).min(16) {
                    if let Some(n @ (1 | 2)) = kit.sheet.px.get((cy + y) * kit.sheet.w + cx + gx) {
                        self.set(x + gx, top + y, WORDS_ROW, *n);
                    }
                }
            }
            x += width as usize;
        }
        x
    }

    /// Without a box, a dark edge around light letters makes them be read over any picture.
    fn edge(&mut self) {
        let ink: Vec<usize> = (0..self.px.len()).filter(|&i| self.px[i] == (WORDS_ROW, 1)).collect();
        for i in ink {
            let (x, y) = (i % SCREEN.0, i / SCREEN.0);
            for ny in y.saturating_sub(1)..(y + 2).min(SCREEN.1) {
                for nx in x.saturating_sub(1)..(x + 2).min(SCREEN.0) {
                    let near = &mut self.px[ny * SCREEN.0 + nx];
                    if near.1 == 0 {
                        *near = (WORDS_ROW, 2);
                    }
                }
            }
        }
    }
}

/// Writes the words of a scene. `None` if it has none.
pub(super) fn write(kit: &Kit, scene: &Scene) -> Result<Option<Written>> {
    let lines = lines(&kit.font, &scene.text, if scene.boxed { BOXED_WIDTH } else { WIDTH })?;
    if lines.is_empty() {
        return Ok(None);
    }
    let (sw, sh) = SCREEN;
    let mut layer = Layer { px: vec![(0, 0); sw * sh] };
    let tall = lines.len() * 2;
    let free = sh / 8 - tall;
    // In squares: one of margin, that in the box is its frame.
    let top = match scene.place {
        Place::Top => 1,
        Place::Middle => free / 2,
        Place::Bottom => free - 1,
    };
    if scene.boxed {
        layer.window(&kit.frame, (1, top), (sw / 8 - 2, tall));
    }
    let mut end = (0, 0);
    for (n, line) in lines.iter().enumerate() {
        let wide = kit.font.measure(line) as usize;
        let left = if scene.boxed { 12 } else { (sw - wide.min(sw)) / 2 };
        end = (layer.write(kit, (left, top * 8 + n * LINE), line), top * 8 + n * LINE);
    }
    if !scene.boxed {
        layer.edge();
    }
    let ink = (0..layer.px.len()).filter(|&i| !scene.boxed && layer.px[i] == (WORDS_ROW, 1)).collect();

    let mut tiles = vec![0u8; TILE_BYTES];
    let mut known: HashMap<Vec<u8>, u16> = HashMap::from([(tiles.clone(), 0)]);
    let mut map = vec![FIRST_TILE; 32 * sh / 8];
    for row in 0..sh / 8 {
        for column in 0..sw / 8 {
            let at = |i: usize| layer.px[(row * 8 + i / 8) * sw + column * 8 + i % 8];
            // Every point of a square has its colour from the same row.
            let list = (0..TILE).map(at).find(|(_, n)| *n != 0).map_or(WORDS_ROW, |(list, _)| list);
            let tile: Vec<u8> = (0..TILE).step_by(2).map(|i| at(i).1 | at(i + 1).1 << 4).collect();
            let next = known.len() as u16;
            let n = *known.entry(tile).or_insert_with_key(|tile| {
                tiles.extend(tile);
                next
            });
            map[row * 32 + column] = FIRST_TILE + n | list << 12;
        }
    }
    if known.len() > MOST_TILES {
        return Err(ForgeError::new("movie_text_long", format!("{} squares", known.len())));
    }
    let [ink_colour, shade] = if scene.boxed {
        BOXED
    } else if scene.dark {
        DARK
    } else {
        LIGHT
    };
    let mut colours = [BLACK; 32];
    colours[1..4].copy_from_slice(&[ink_colour, shade, WHITE]);
    for (place, c) in colours[16..].iter_mut().zip(&kit.frame.colours) {
        *place = c.map(|v| v >> 3);
    }
    let px = layer.px.iter().map(|&(row, n)| if n == 0 { 0 } else { ((row - WORDS_ROW) * 16) as u8 + n }).collect();
    let floor = match scene.place {
        Place::Bottom if scene.boxed => (top - 1) * 8,
        Place::Middle if scene.boxed => sh,
        _ => usize::from(super::floor()),
    };
    Ok(Some(Written { tiles, map, colours, px, arrow: ((end.0 + 3).min(sw - 12), end.1 + 5), ink, floor }))
}

impl Written {
    /// As red, green, blue and how solid each point is.
    pub fn seen(&self) -> Vec<u8> {
        let one = |n: &u8| match n {
            0 => [0; 4],
            n => {
                let [r, g, b] = crate::cover::shown(self.colours[*n as usize]);
                [r, g, b, 255]
            }
        };
        self.px.iter().flat_map(one).collect()
    }
}
