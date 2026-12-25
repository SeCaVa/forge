//! What the title screen says to start («PULSA START»), written by the person.
//!
//! The game has those words drawn as a picture and no letters to write others with, so these are letters of
//! Forge's own: thick, with a black edge and going from white down to grey, which is how both games draw theirs.
//! They fill one row of tiles.

use crate::error::{ForgeError, Result};

/// Height of the drawing.
pub(crate) const HEIGHT: usize = 8;
/// The colour of the edge, by its number in the list of either game.
const EDGE: u8 = 1;
/// The colour of each row of a letter: white, light grey and grey. The first row only has accents.
const SHADES: [u8; HEIGHT] = [5, 5, 5, 4, 4, 3, 3, 3];
/// Points between two letters, and between them when the words are too long for that.
const APART: usize = 2;
const CLOSE: usize = 1;

/// The words as they are drawn: a number of colour per point, 0 where there is nothing.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Words {
    pub(crate) w: usize,
    pub(crate) px: Vec<u8>,
}

/// A letter, from its first row to its last. A letter without an accent stands on the same row as one with it.
#[rustfmt::skip]
fn letter(c: char) -> Option<&'static [&'static str]> {
    Some(match c {
        'A' => &["", ".####.", "##..##", "##..##", "######", "##..##", "##..##"],
        'B' => &["", "#####.", "##..##", "#####.", "##..##", "##..##", "#####."],
        'C' => &["", ".#####", "##....", "##....", "##....", "##....", ".#####"],
        'D' => &["", "#####.", "##..##", "##..##", "##..##", "##..##", "#####."],
        'E' => &["", "######", "##....", "#####.", "##....", "##....", "######"],
        'F' => &["", "######", "##....", "#####.", "##....", "##....", "##...."],
        'G' => &["", ".#####", "##....", "##.###", "##..##", "##..##", ".#####"],
        'H' => &["", "##..##", "##..##", "######", "##..##", "##..##", "##..##"],
        'I' => &["", "##", "##", "##", "##", "##", "##"],
        'J' => &["", "....##", "....##", "....##", "....##", "##..##", ".####."],
        'K' => &["", "##..##", "##.##.", "####..", "####..", "##.##.", "##..##"],
        'L' => &["", "##....", "##....", "##....", "##....", "##....", "######"],
        'M' => &["", "##...##", "###.###", "#######", "##.#.##", "##...##", "##...##"],
        'N' => &["", "##..##", "###.##", "######", "##.###", "##..##", "##..##"],
        'O' => &["", ".####.", "##..##", "##..##", "##..##", "##..##", ".####."],
        'P' => &["", "#####.", "##..##", "##..##", "#####.", "##....", "##...."],
        'Q' => &["", ".####.", "##..##", "##..##", "##..##", "##.##.", ".###.#"],
        'R' => &["", "#####.", "##..##", "##..##", "#####.", "##.##.", "##..##"],
        'S' => &["", ".#####", "##....", ".####.", "....##", "....##", "#####."],
        'T' => &["", "######", "..##..", "..##..", "..##..", "..##..", "..##.."],
        'U' => &["", "##..##", "##..##", "##..##", "##..##", "##..##", ".####."],
        'V' => &["", "##..##", "##..##", "##..##", "##..##", ".####.", "..##.."],
        'W' => &["", "##...##", "##...##", "##.#.##", "#######", "###.###", "##...##"],
        'X' => &["", "##..##", ".####.", "..##..", "..##..", ".####.", "##..##"],
        'Y' => &["", "##..##", "##..##", ".####.", "..##..", "..##..", "..##.."],
        'Z' => &["", "######", "....##", "...##.", "..##..", ".##...", "######"],
        'Á' => &["...##.", "", ".####.", "##..##", "######", "##..##", "##..##"],
        'É' => &["...##.", "", "######", "##....", "#####.", "##....", "######"],
        'Í' => &[".##", "", "##.", "##.", "##.", "##.", "##."],
        'Ó' => &["...##.", "", ".####.", "##..##", "##..##", "##..##", ".####."],
        'Ú' => &["...##.", "", "##..##", "##..##", "##..##", "##..##", ".####."],
        'Ü' => &["##..##", "", "##..##", "##..##", "##..##", "##..##", ".####."],
        'Ñ' => &[".#.##.", "", "##..##", "###.##", "######", "##.###", "##..##"],
        '0' => &["", ".####.", "##..##", "##.###", "###.##", "##..##", ".####."],
        '1' => &["", ".##.", "###.", ".##.", ".##.", ".##.", "####"],
        '2' => &["", "#####.", "....##", "..###.", ".##...", "##....", "######"],
        '3' => &["", "#####.", "....##", "..###.", "....##", "....##", "#####."],
        '4' => &["", "...##.", "..###.", ".#.##.", "######", "...##.", "...##."],
        '5' => &["", "######", "##....", "#####.", "....##", "....##", "#####."],
        '6' => &["", ".####.", "##....", "#####.", "##..##", "##..##", ".####."],
        '7' => &["", "######", "....##", "...##.", "..##..", "..##..", "..##.."],
        '8' => &["", ".####.", "##..##", ".####.", "##..##", "##..##", ".####."],
        '9' => &["", ".####.", "##..##", "##..##", ".#####", "....##", ".####."],
        '!' => &["", "##", "##", "##", "##", "", "##"],
        '¡' => &["", "##", "", "##", "##", "##", "##"],
        '?' => &["", "#####.", "....##", "..###.", "..##..", "......", "..##.."],
        '¿' => &["", "..##..", "......", "..##..", ".###..", "##....", ".#####"],
        '.' => &["", "", "", "", "", "", "##"],
        ',' => &["", "", "", "", "", "##", "#."],
        ':' => &["", "", "##", "", "", "##", ""],
        '\'' => &["", "##", "#.", "", "", "", ""],
        '-' => &["", "", "", "", "####", "", ""],
        ' ' => &["..."],
        _ => return None,
    })
}

/// The words with the letters there are: capitals, and one space where there were several.
pub(crate) fn tidy(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ").to_uppercase()
}

/// Draws the words, `most` points wide at most. The error says which letter there is no drawing for, or how much
/// is over.
pub(crate) fn draw(text: &str, most: usize) -> Result<Words> {
    let text = tidy(text);
    let mut letters = Vec::new();
    for c in text.chars() {
        letters.push(letter(c).ok_or_else(|| ForgeError::new("cover_letter", c))?);
    }
    if letters.is_empty() {
        return Ok(Words { w: 0, px: Vec::new() });
    }
    let wide = |rows: &[&str]| rows.iter().map(|r| r.len()).max().unwrap_or(0);
    // The edge takes a point on each side.
    let whole = |gap: usize| letters.iter().map(|l| wide(l)).sum::<usize>() + (letters.len() - 1) * gap + 2;
    let Some(gap) = [APART, CLOSE].into_iter().find(|gap| whole(*gap) <= most) else {
        return Err(ForgeError::new("cover_words_long", format!("{}/{most}", whole(CLOSE))));
    };
    let w = whole(gap);
    let mut ink = vec![false; w * HEIGHT];
    let mut at = 1;
    for l in &letters {
        for (y, row) in l.iter().enumerate() {
            for (x, _) in row.bytes().enumerate().filter(|(_, b)| *b == b'#') {
                ink[y * w + at + x] = true;
            }
        }
        at += wide(l) + gap;
    }
    let near = |x: usize, y: usize| {
        (y.saturating_sub(1)..(y + 2).min(HEIGHT))
            .any(|y| (x.saturating_sub(1)..(x + 2).min(w)).any(|x| ink[y * w + x]))
    };
    let px = (0..w * HEIGHT).map(|i| match (ink[i], near(i % w, i / w)) {
        (true, _) => SHADES[i / w],
        (false, true) => EDGE,
        _ => 0,
    });
    Ok(Words { w, px: px.collect() })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(w: &Words) -> Vec<String> {
        w.px.chunks(w.w.max(1)).map(|r| r.iter().map(|n| char::from(b'0' + n)).collect()).collect()
    }

    #[test]
    fn letters_have_an_edge_and_go_from_white_to_grey() {
        assert_eq!(
            seen(&draw("ñi", 100).unwrap()),
            [
                "015155101111",
                "111111111551",
                "155115511551",
                "144414411441",
                "144444411441",
                "133133311331",
                "133113311331",
                "111111111111",
            ]
            .map(|r| r.to_string())
        );
    }

    #[test]
    fn every_letter_is_well_drawn() {
        let all = "ABCDEFGHIJKLMNOPQRSTUVWXYZÁÉÍÓÚÜÑ0123456789!¡?¿.,:'- ";
        let mut seen = std::collections::BTreeSet::new();
        for c in all.chars() {
            let rows = letter(c).unwrap_or_else(|| panic!("{c}"));
            assert!(rows.len() < HEIGHT, "{c}: el borde de abajo no cabe");
            assert!(rows.iter().all(|r| r.bytes().all(|b| b == b'#' || b == b'.')), "{c}");
            let wide = rows.iter().map(|r| r.len()).max().unwrap();
            assert!((2..=7).contains(&wide), "{c}");
            assert!(rows.iter().all(|r| r.is_empty() || r.len() == wide), "{c}: filas de distinto ancho");
            // Each one is different from all the others.
            assert!(seen.insert(rows.iter().map(|r| r.trim_end_matches('.')).collect::<Vec<_>>().join("/")), "{c}");
        }
    }

    #[test]
    fn long_words_close_up_before_they_are_refused() {
        // Eight letters of 6 points and seven gaps, with the edge.
        assert_eq!(draw("COMENZAR", 200).unwrap().w, 7 * 6 + 7 + 7 * 2 + 2);
        assert_eq!(draw("COMENZAR", 60).unwrap().w, 7 * 6 + 7 + 7 + 2);
        let e = draw("COMENZAR", 57).unwrap_err();
        assert_eq!((e.code, e.detail.as_str()), ("cover_words_long", "58/57"));
        let e = draw("PULSA ♥", 200).unwrap_err();
        assert_eq!((e.code, e.detail.as_str()), ("cover_letter", "♥"));
        assert_eq!(tidy("  pulsa   start\n"), "PULSA START");
        assert_eq!(draw("   ", 100).unwrap(), Words { w: 0, px: vec![] });
    }
}
