//! Letters for the signs that are drawn: the ones of the game, or some of Forge's own for the signs whose letters the
//! game does not have. These are drawn as bones (where the strokes go), and each sign says how thick and how wide.

use crate::cover::{read_indexed, Indexed};
use crate::error::Result;
use crate::kept::Files;
use crate::scene::Font;
use std::collections::{BTreeSet, HashMap};

/// The bones of some letters, one line for each: the letter and its rows, from the top one.
#[derive(Debug, Clone, Copy)]
pub(super) struct Bones(&'static str);

/// Where the strokes of a letter go: at which point each column and each row of the bones begins, how thick they are,
/// and how much is left between two letters.
#[derive(Debug, Clone, Copy)]
pub(super) struct Cut {
    pub columns: &'static [usize],
    pub rows: &'static [usize],
    pub pen: (usize, usize),
    pub gap: usize,
}

/// What a sign can be written with.
#[derive(Debug, Clone, Copy)]
pub(super) enum Letters {
    /// The ones of a font of the game, by its name in the code and by its file.
    Game(&'static str, &'static str),
    Own(Bones, Cut),
}

/// A point of a letter: the ink, or the shadow that the letters of the game have.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Dot {
    Ink,
    Shadow,
}

/// Something written: how wide it is, and its points from the top of the capital letters (the accents are above it).
#[derive(Debug, Default)]
pub(super) struct Written {
    pub wide: usize,
    pub dots: Vec<(usize, isize, Dot)>,
}

/// The fonts of the game that have been needed so far.
pub(super) struct Kit<'a> {
    f: Files<'a>,
    fonts: HashMap<&'static str, (Font, Indexed)>,
}

/// The mark over a letter.
#[derive(Clone, Copy)]
enum Mark {
    Acute,
    Grave,
    Hat,
    Tilde,
    Dots,
}

/// A capital letter without its mark.
fn plain(c: char) -> (char, Option<Mark>) {
    use Mark::*;
    match c {
        'Á' => ('A', Some(Acute)),
        'É' => ('E', Some(Acute)),
        'Í' => ('I', Some(Acute)),
        'Ó' => ('O', Some(Acute)),
        'Ú' => ('U', Some(Acute)),
        'À' => ('A', Some(Grave)),
        'È' => ('E', Some(Grave)),
        'Ì' => ('I', Some(Grave)),
        'Ò' => ('O', Some(Grave)),
        'Ù' => ('U', Some(Grave)),
        'Â' => ('A', Some(Hat)),
        'Ê' => ('E', Some(Hat)),
        'Î' => ('I', Some(Hat)),
        'Ô' => ('O', Some(Hat)),
        'Û' => ('U', Some(Hat)),
        'Ñ' => ('N', Some(Tilde)),
        'Ä' => ('A', Some(Dots)),
        'Ë' => ('E', Some(Dots)),
        'Ï' => ('I', Some(Dots)),
        'Ö' => ('O', Some(Dots)),
        'Ü' => ('U', Some(Dots)),
        'Ç' => ('C', None),
        c => (c, None),
    }
}

impl Bones {
    /// The rows of a letter. What is not a letter is the same with all of them: a stroke at the bottom, in the middle
    /// or at the top, or two.
    fn of(self, c: char, high: usize) -> Option<Vec<Vec<bool>>> {
        let stroke = |wide: usize, at: usize| (0..high).map(|y| vec![y == at; wide]).collect();
        match c {
            '.' => return Some(stroke(1, high - 1)),
            ':' => return Some((0..high).map(|y| vec![y == 1 || y == high - 2]).collect()),
            '-' => return Some(stroke(2, high / 2)),
            '\'' | '’' => return Some(stroke(1, 0)),
            _ => {}
        }
        let of = |line: &'static str| line.trim().strip_prefix(c)?.strip_prefix(' ').map(str::trim);
        let rows = self.0.lines().find_map(of)?;
        Some(rows.split(' ').map(|row| row.chars().map(|p| p == '#').collect()).collect())
    }
}

impl Cut {
    /// Where a column begins. The widest letters have one more than the rest.
    fn column(&self, n: usize) -> usize {
        let last = self.columns.len() - 1;
        let step = self.columns[last] - self.columns[last - 1];
        self.columns.get(n).copied().unwrap_or_else(|| self.columns[last] + (n - last) * step)
    }
}

/// How wide an empty space is: as two strokes.
fn space(cut: &Cut) -> usize {
    cut.pen.0.max(2)
}

/// `None` if there is nothing to write. What is not a letter, a number or one of a few marks is left out.
fn own(bones: Bones, cut: &Cut, text: &str) -> Option<Written> {
    let text = text.replace('Œ', "OE");
    let has = |c: char| c == ' ' || bones.of(plain(c).0, cut.rows.len()).is_some();
    let words = text.split(' ').map(|word| word.chars().filter(|c| has(*c)).collect::<String>());
    let text = words.filter(|word| !word.is_empty()).collect::<Vec<_>>().join(" ");
    let (mut out, mut x) = (Written::default(), 0);
    for c in text.chars() {
        if x > 0 {
            x += cut.gap;
        }
        if c == ' ' {
            x += space(cut);
            continue;
        }
        let (c, mark) = plain(c);
        let rows = bones.of(c, cut.rows.len())?;
        let wide = cut.column(rows[0].len() - 1) + cut.pen.0;
        let mut dots = vec![false; wide * (cut.rows[cut.rows.len() - 1] + cut.pen.1)];
        let on = |x: usize, y: usize| rows.get(y).and_then(|r| r.get(x)).is_some_and(|p| *p);
        for (y, row) in rows.iter().enumerate() {
            for a in (0..row.len()).filter(|a| row[*a]) {
                // A stroke goes on up to the next point of the bones, if there is one beside it or under it.
                let right = if on(a + 1, y) { cut.column(a + 1) } else { cut.column(a) };
                // In a letter that has been made taller, one that goes on at an angle comes down to the next one.
                let beside = |b: usize| on(b, y + 1) && !on(b, y);
                let down = match cut.rows.get(y + 1) {
                    Some(next) if on(a, y + 1) => *next,
                    Some(next) if beside(a + 1) || a > 0 && beside(a - 1) => (next - cut.pen.1).max(cut.rows[y]),
                    _ => cut.rows[y],
                };
                let across = (cut.column(a)..=right).map(|px| (px, cut.rows[y]));
                let along = (cut.rows[y]..=down).map(|py| (cut.column(a), py));
                for (px, py) in across.chain(along) {
                    for (dx, dy) in (0..cut.pen.0).flat_map(|dx| (0..cut.pen.1).map(move |dy| (dx, dy))) {
                        dots[(py + dy) * wide + px + dx] = true;
                    }
                }
            }
        }
        let points = dots.iter().enumerate().filter(|(_, on)| **on);
        out.dots.extend(points.map(|(i, _)| (x + i % wide, (i / wide) as isize, Dot::Ink)));
        let pen = cut.pen.0.min(wide);
        let over: Vec<usize> = match mark {
            None => Vec::new(),
            Some(Mark::Acute) => (wide / 2..(wide / 2 + pen).min(wide)).collect(),
            Some(Mark::Grave) => (wide.div_ceil(2).saturating_sub(pen)..wide.div_ceil(2)).collect(),
            Some(Mark::Hat) => (wide / 3..wide - wide / 3).collect(),
            Some(Mark::Tilde) => (0..wide).collect(),
            Some(Mark::Dots) => (0..pen).chain(wide - pen..wide).collect(),
        };
        out.dots.extend(over.into_iter().map(|a| (x + a, -1, Dot::Ink)));
        x += wide;
    }
    out.wide = x;
    // The shadow falls as the one of the letters of the game: to the right and down.
    let ink: BTreeSet<(usize, isize)> = out.dots.iter().map(|d| (d.0, d.1)).collect();
    let fallen = ink.iter().flat_map(|(x, y)| [(x + 1, *y), (*x, y + 1), (x + 1, y + 1)]);
    let shadow: BTreeSet<_> = fallen.filter(|dot| !ink.contains(dot)).collect();
    out.dots.extend(shadow.into_iter().map(|(x, y)| (x, y, Dot::Shadow)));
    Some(out).filter(|out| out.wide > 0)
}

impl<'a> Kit<'a> {
    pub fn new(f: Files<'a>) -> Kit<'a> {
        Kit { f, fonts: HashMap::new() }
    }

    fn font(&mut self, name: &'static str, file: &'static str) -> Result<&(Font, Indexed)> {
        if !self.fonts.contains_key(name) {
            let rel = format!("graphics/fonts/latin_{file}.png");
            let sheet = read_indexed(&self.f.bytes(&rel)?, &rel).map_err(|e| self.f.bad(e.detail))?;
            self.fonts.insert(name, (Font::of(self.f.host, self.f.root, name)?, sheet));
        }
        Ok(&self.fonts[name])
    }

    /// A text with these letters, or `None` if one of them is missing.
    pub fn write(&mut self, letters: &Letters, text: &str) -> Result<Option<Written>> {
        let (name, file) = match letters {
            Letters::Own(bones, cut) => return Ok(own(*bones, cut, text)),
            Letters::Game(name, file) => (name, file),
        };
        let (font, sheet) = self.font(name, file)?;
        // The capital letters of the small ones begin a row further down.
        let top = if name.starts_with("Small") { 4 } else { 3 };
        let (mut out, mut x) = (Written::default(), 0);
        for c in text.chars() {
            let Some((code, wide)) = font.glyph(c) else { return Ok(None) };
            let cell = (usize::from(code) % 16 * 16, usize::from(code) / 16 * 16);
            for (dx, dy) in (0..16).flat_map(|dy| (0..(wide as usize).min(16)).map(move |dx| (dx, dy))) {
                let dot = match sheet.px.get((cell.1 + dy) * sheet.w + cell.0 + dx) {
                    Some(1) => Dot::Ink,
                    Some(2) => Dot::Shadow,
                    _ => continue,
                };
                out.dots.push((x + dx, dy as isize - top, dot));
            }
            x += wide as usize;
        }
        // What is left after the last letter is not of the text.
        out.wide = out.dots.iter().map(|(x, _, _)| x + 1).max().unwrap_or(0);
        Ok(Some(out))
    }
}

/// Five by seven.
pub(super) const TALL: Bones = Bones(
    "A ##### #...# #...# ##### #...# #...# #...#
     B ####. #...# #...# ####. #...# #...# ####.
     C ##### #...# #.... #.... #.... #...# #####
     D ####. #...# #...# #...# #...# #...# ####.
     E ##### #.... #.... ##### #.... #.... #####
     F ##### #.... #.... ##### #.... #.... #....
     G ##### #...# #.... #.### #...# #...# #####
     H #...# #...# #...# ##### #...# #...# #...#
     I # # # # # # #
     J ....# ....# ....# ....# #...# #...# #####
     K #...# #...# #..#. ###.. #..#. #...# #...#
     L #.... #.... #.... #.... #.... #.... #####
     M #...# ##.## ##### #.#.# #...# #...# #...#
     N ####. #...# #...# #...# #...# #...# #...#
     O ##### #...# #...# #...# #...# #...# #####
     P ####. #...# #...# ####. #.... #.... #....
     Q ##### #...# #...# #...# #...# ##### ...##
     R ####. #...# #...# ####. #...# #...# #...#
     S ##### #...# #.... ##### ....# #...# #####
     T ##### ..#.. ..#.. ..#.. ..#.. ..#.. ..#..
     U #...# #...# #...# #...# #...# #...# #####
     V #...# #...# #...# #...# .#.#. .#.#. ..#..
     W #...# #...# #...# #.#.# ##### ##.## #...#
     X #...# #...# .#.#. ..#.. .#.#. #...# #...#
     Y #...# #...# #...# .#.#. ..#.. ..#.. ..#..
     Z ##### ....# ...#. ..#.. .#... #.... #####
     0 ##### #...# #...# #...# #...# #...# #####
     1 .# ## .# .# .# .# .#
     2 ##### ....# ....# ##### #.... #.... #####
     3 ##### ....# ....# ..### ....# ....# #####
     4 #...# #...# #...# ##### ....# ....# ....#
     5 ##### #.... #.... ##### ....# ....# #####
     6 ##### #.... #.... ##### #...# #...# #####
     7 ##### ....# ....# ...#. ..#.. ..#.. ..#..
     8 ##### #...# #...# ##### #...# #...# #####
     9 ##### #...# #...# ##### ....# ....# #####",
);

/// Four by six.
pub(super) const FOUR: Bones = Bones(
    "A .##. #..# #..# #### #..# #..#
     B ###. #..# ###. #..# #..# ###.
     C .### #... #... #... #... .###
     D ###. #..# #..# #..# #..# ###.
     E #### #... ###. #... #... ####
     F #### #... ###. #... #... #...
     G .### #... #.## #..# #..# .###
     H #..# #..# #### #..# #..# #..#
     I # # # # # #
     J ...# ...# ...# ...# #..# .##.
     K #..# #.#. ##.. ##.. #.#. #..#
     L #... #... #... #... #... ####
     M #...# ##.## #.#.# #...# #...# #...#
     N #..# ##.# ##.# #.## #.## #..#
     O .##. #..# #..# #..# #..# .##.
     P ###. #..# #..# ###. #... #...
     Q .##. #..# #..# #..# #.#. .#.#
     R ###. #..# #..# ###. #.#. #..#
     S .### #... .##. ...# ...# ###.
     T ##### ..#.. ..#.. ..#.. ..#.. ..#..
     U #..# #..# #..# #..# #..# .##.
     V #...# #...# #...# .#.#. .#.#. ..#..
     W #...# #...# #...# #.#.# ##.## #...#
     X #..# #..# .##. .##. #..# #..#
     Y #...# .#.#. ..#.. ..#.. ..#.. ..#..
     Z #### ...# ..#. .#.. #... ####
     0 .##. #..# #..# #..# #..# .##.
     1 .# ## .# .# .# .#
     2 ###. ...# ..#. .#.. #... ####
     3 ###. ...# .##. ...# ...# ###.
     4 #..# #..# #### ...# ...# ...#
     5 #### #... ###. ...# ...# ###.
     6 .### #... ###. #..# #..# .##.
     7 #### ...# ..#. ..#. .#.. .#..
     8 .##. #..# .##. #..# #..# .##.
     9 .##. #..# #..# .### ...# ###.",
);

/// Three by six.
pub(super) const THREE: Bones = Bones(
    "A .#. #.# #.# ### #.# #.#
     B ##. #.# ##. #.# #.# ##.
     C .## #.. #.. #.. #.. .##
     D ##. #.# #.# #.# #.# ##.
     E ### #.. ##. #.. #.. ###
     F ### #.. ##. #.. #.. #..
     G .## #.. #.. #.# #.# .##
     H #.# #.# ### #.# #.# #.#
     I # # # # # #
     J ..# ..# ..# ..# #.# .#.
     K #.# #.# ##. ##. #.# #.#
     L #.. #.. #.. #.. #.. ###
     M #.# ### ### #.# #.# #.#
     N ##. #.# #.# #.# #.# #.#
     O ### #.# #.# #.# #.# ###
     P ##. #.# #.# ##. #.. #..
     Q ### #.# #.# #.# ### ..#
     R ##. #.# #.# ##. #.# #.#
     S .## #.. .#. ..# ..# ##.
     T ### .#. .#. .#. .#. .#.
     U #.# #.# #.# #.# #.# ###
     V #.# #.# #.# #.# #.# .#.
     W #.# #.# #.# ### ### #.#
     X #.# #.# .#. .#. #.# #.#
     Y #.# #.# #.# .#. .#. .#.
     Z ### ..# .#. .#. #.. ###
     0 ### #.# #.# #.# #.# ###
     1 .# ## .# .# .# .#
     2 ##. ..# ..# .#. #.. ###
     3 ##. ..# .#. ..# ..# ##.
     4 #.# #.# #.# ### ..# ..#
     5 ### #.. ##. ..# ..# ##.
     6 .## #.. ### #.# #.# ###
     7 ### ..# ..# .#. .#. .#.
     8 ### #.# ### #.# #.# ###
     9 ### #.# #.# ### ..# ##.",
);

/// Three by five, as in the signs of the shops.
pub(super) const SHOP: Bones = Bones(
    "A .#. #.# ### #.# #.#
     B ##. #.# ##. #.# ##.
     C .## #.. #.. #.. .##
     D ##. #.# #.# #.# ##.
     E ### #.. ##. #.. ###
     F ### #.. ##. #.. #..
     G .## #.. #.# #.# .##
     H #.# #.# ### #.# #.#
     I # # # # #
     J ..# ..# ..# #.# .#.
     K #.# #.# ##. #.# #.#
     L #.. #.. #.. #.. ###
     M #.# ### ### #.# #.#
     N ##. #.# #.# #.# #.#
     O ### #.# #.# #.# ###
     P ##. #.# ##. #.. #..
     Q ### #.# #.# ### ..#
     R ##. #.# ##. #.# #.#
     S .## #.. .#. ..# ##.
     T ### .#. .#. .#. .#.
     U #.# #.# #.# #.# ###
     V #.# #.# #.# #.# .#.
     W #.# #.# ### ### #.#
     X #.# #.# .#. #.# #.#
     Y #.# #.# .#. .#. .#.
     Z ### ..# .#. #.. ###
     0 ### #.# #.# #.# ###
     1 .# ## .# .# .#
     2 ##. ..# .#. #.. ###
     3 ##. ..# .#. ..# ##.
     4 #.# #.# ### ..# ..#
     5 ### #.. ##. ..# ##.
     6 .## #.. ### #.# ###
     7 ### ..# .#. .#. .#.
     8 ### #.# ### #.# ###
     9 ### #.# ### ..# ##.",
);

/// Three by four.
pub(super) const LOW: Bones = Bones(
    "A .#. #.# ### #.#
     B ##. ### #.# ###
     C ### #.. #.. ###
     D ##. #.# #.# ##.
     E ### ##. #.. ###
     F ### #.. ##. #..
     G ### #.. #.# ###
     H #.# ### #.# #.#
     I # # # #
     J ..# ..# #.# ###
     K #.# ##. ##. #.#
     L #.. #.. #.. ###
     M ### ### #.# #.#
     N ##. #.# #.# #.#
     O ### #.# #.# ###
     P ### #.# ### #..
     Q ### #.# ### ..#
     R ### #.# ##. #.#
     S .## #.. ..# ##.
     T ### .#. .#. .#.
     U #.# #.# #.# ###
     V #.# #.# #.# .#.
     W #.# #.# ### ###
     X #.# .#. .#. #.#
     Y #.# #.# .#. .#.
     Z ### ..# #.. ###
     0 ### #.# #.# ###
     1 .# ## .# .#
     2 ##. ..# .#. ###
     3 ### .## ..# ###
     4 #.# #.# ### ..#
     5 ### ##. ..# ##.
     6 #.. ### #.# ###
     7 ### ..# .#. .#.
     8 ### ### #.# ###
     9 ### ### ..# ##.",
);

/// Three by three: the least a letter can have. The game has them in the smallest signs.
pub(super) const TINY: Bones = Bones(
    "A .#. ### #.#
     B ##. ### ###
     C ### #.. ###
     D ##. #.# ##.
     E ### ##. ###
     F ### ##. #..
     G ##. #.# ###
     H #.# ### #.#
     I # # #
     J ..# #.# ###
     K #.# ##. #.#
     L #.. #.. ###
     M ### ### #.#
     N ##. #.# #.#
     O ### #.# ###
     P ### ### #..
     Q ### ### ..#
     R ### ##. #.#
     S .## .#. ##.
     T ### .#. .#.
     U #.# #.# ###
     V #.# #.# .#.
     W #.# ### ###
     X #.# .#. #.#
     Y #.# .#. .#.
     Z ##. .#. .##
     0 ### #.# ###
     1 .# ## .#
     2 ##. .#. .##
     3 ### .## ###
     4 #.# ### ..#
     5 .## .#. ##.
     6 #.. ### ###
     7 ### ..# ..#
     8 ### ### ###
     9 ### ### ..#",
);

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    const THIN: Cut = Cut { columns: &[0, 1, 2], rows: &[0, 1, 2, 3, 4, 5], pen: (1, 1), gap: 1 };

    fn drawn(w: &Written) -> Vec<String> {
        let top = w.dots.iter().map(|d| d.1).min().unwrap().min(0);
        let rows = w.dots.iter().filter(|d| d.2 == Dot::Ink).map(|d| d.1).max().unwrap() - top + 1;
        let at = |x: usize, y: isize| w.dots.contains(&(x, y + top, Dot::Ink));
        (0..rows).map(|y| (0..w.wide).map(|x| if at(x, y) { '#' } else { '.' }).collect()).collect()
    }

    #[test]
    fn every_letter_has_all_its_rows() {
        for (bones, high) in [(TALL, 7), (FOUR, 6), (THREE, 6), (SHOP, 5), (LOW, 4), (TINY, 3)] {
            // No two letters are the same.
            let every: HashSet<_> = ('A'..='Z').map(|c| bones.of(c, high)).collect();
            assert_eq!(every.len(), 26);
            for c in ('A'..='Z').chain('0'..='9') {
                let rows = bones.of(c, high).unwrap_or_else(|| panic!("{c}"));
                assert!(rows.len() == high && rows.iter().all(|r| r.len() == rows[0].len()), "{c}: {rows:?}");
                let cut = Cut { rows: &[0, 1, 2, 3, 4, 5, 6][..high], ..THIN };
                assert!(own(bones, &cut, &c.to_string()).unwrap().wide <= 5, "{c}");
            }
        }
    }

    #[test]
    fn thin_and_thick() {
        let says = |cut: &Cut, text| drawn(&own(THREE, cut, text).unwrap());
        assert_eq!(says(&THIN, "ÑI"), ["###..", "##..#", "#.#.#", "#.#.#", "#.#.#", "#.#.#", "#.#.#"]);
        let thick = Cut { columns: &[0, 1, 3], pen: (2, 1), ..THIN };
        assert_eq!(says(&thick, "L."), ["##......", "##......", "##......", "##......", "##......", "#####.##"]);
        assert_eq!(says(&THIN, "I:"), ["#..", "#.#", "#..", "#..", "#.#", "#.."]);
        // Taller than its bones, no stroke of it comes loose.
        let tall = Cut { rows: &[0, 1, 3, 4, 6, 8], ..THIN };
        assert_eq!(says(&tall, "C"), [".##", "#..", "#..", "#..", "#..", "#..", "#..", "#..", ".##"]);
        // What is not a letter is left out, with its place.
        assert_eq!(says(&THIN, "¡L & I!"), says(&THIN, "L I"));
        assert!(own(THREE, &THIN, "?").is_none());
        assert_eq!(says(&THIN, "ŒI"), says(&THIN, "OEI"));
    }
}
