//! A picture of the person's behind the logo of the title screen, whichever the game.
//!
//! It takes the whole screen, and every one of its 600 tiles is different, so it goes in a background of 256
//! colours whose list it shares with the logo. The engine has no such picture: Forge adds a file of code that puts
//! the tiles and their map in place (see [`crate::hooks`]).

use crate::cover::{closest, merge, read_picture, shown, shrink, write_indexed, Indexed, SCREEN};
use crate::error::Result;
use serde::Serialize;
use std::collections::BTreeMap;

/// Where the tiles go. The engine's own files are left alone.
pub(crate) const FILE: &str = "graphics/forge/portada_fondo.png";
/// Colours the logo is left with when it shares the list with a picture.
pub(crate) const LOGO_ROOM: usize = 96;

/// How the person's picture ended up on the screen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Filled {
    /// Size of the person's image.
    pub from_width: usize,
    pub from_height: usize,
    /// It does not have the shape of the screen: what is over is left out on both sides.
    pub cut: bool,
    /// It is smaller than the screen, and its points are made bigger.
    pub bigger: bool,
    /// It had more colours than the game can show at once: the closest ones were merged.
    pub fewer_colours: bool,
}

pub(crate) struct Behind {
    /// One number per point of the screen: the place in `colours`.
    pub(crate) px: Vec<u8>,
    /// With the 5 bits a channel of the game.
    pub(crate) colours: Vec<[u8; 3]>,
    pub(crate) filled: Filled,
}

/// The part of an image that has the shape of the screen, from its middle: left, top, width and height.
fn middle(w: usize, h: usize) -> (usize, usize, usize, usize) {
    let (sw, sh) = SCREEN;
    let (cw, ch) = if w * sh >= h * sw {
        (((h * sw + sh / 2) / sh).clamp(1, w), h)
    } else {
        (w, ((w * sh + sw / 2) / sw).clamp(1, h))
    };
    ((w - cw) / 2, (h - ch) / 2, cw, ch)
}

/// Fills the screen with the person's image, with `room` colours at most.
pub(crate) fn fill(bytes: &[u8], room: usize) -> Result<Behind> {
    let mut pic = read_picture(bytes)?;
    // What is see-through lets the black behind everything be seen.
    for p in &mut pic.px {
        let solid = p[3] as u32;
        let [r, g, b] = [p[0], p[1], p[2]].map(|v| ((v as u32 * solid + 127) / 255) as u8);
        *p = [r, g, b, 255];
    }
    let (sw, sh) = SCREEN;
    let from = middle(pic.w, pic.h);
    let bigger = from.2 < sw || from.3 < sh;
    let small: Vec<[u8; 3]> = if bigger || (from.2, from.3) == SCREEN {
        let at = |x: usize, y: usize| pic.px[(from.1 + y * from.3 / sh) * pic.w + from.0 + x * from.2 / sw];
        (0..sw * sh).map(|i| at(i % sw, i / sw)).map(|p| [p[0], p[1], p[2]]).collect()
    } else {
        shrink(&pic, from, SCREEN).into_iter().map(|p| p.unwrap_or_default()).collect()
    };
    let game: Vec<[u8; 3]> = small.iter().map(|c| c.map(|v| v >> 3)).collect();
    let mut count: BTreeMap<[u8; 3], u32> = BTreeMap::new();
    for c in &game {
        *count.entry(*c).or_default() += 1;
    }
    let fewer_colours = count.len() > room;
    let colours: Vec<[u8; 3]> = if fewer_colours { merge(&count, room) } else { count.keys().copied().collect() };
    let number: BTreeMap<[u8; 3], u8> = count.keys().map(|c| (*c, closest(&colours, *c) as u8)).collect();
    Ok(Behind {
        px: game.iter().map(|c| number[c]).collect(),
        colours,
        filled: Filled {
            from_width: pic.w,
            from_height: pic.h,
            cut: (from.2, from.3) != (pic.w, pic.h),
            bigger,
            fewer_colours,
        },
    })
}

impl Behind {
    /// The tiles, one under the other as the game keeps them, with the number `first` for its first colour. Before
    /// them goes an empty one, which is what the backgrounds that share their place in the memory show.
    pub(crate) fn tiles(&self, first: usize) -> Result<Vec<u8>> {
        let (sw, sh) = SCREEN;
        let mut px = vec![0u8; 64];
        for tile in 0..sw / 8 * (sh / 8) {
            let (left, top) = (tile % (sw / 8) * 8, tile / (sw / 8) * 8);
            for y in 0..8 {
                px.extend(self.px[(top + y) * sw + left..][..8].iter().map(|n| *n + first as u8));
            }
        }
        // The colours are there for whoever opens the file: the game takes them from the logo's list.
        let mut colours = vec![[0; 3]; first];
        colours.extend(self.colours.iter().map(|c| shown(*c)));
        write_indexed(&Indexed { w: 8, h: px.len() / 8, px, colours })
    }
}

/// Leaves a logo with `room` colours at most, numbered from 1 on, so that the rest of the list is for the picture.
/// Answers how many it has.
pub(crate) fn squeeze(logo: &mut Indexed, room: usize) -> usize {
    let seen = |colours: &[[u8; 3]], n: u8| colours.get(n as usize).copied().unwrap_or_default().map(|v| v >> 3);
    let mut count: BTreeMap<[u8; 3], u32> = BTreeMap::new();
    for &n in logo.px.iter().filter(|n| **n != 0) {
        *count.entry(seen(&logo.colours, n)).or_default() += 1;
    }
    let colours = if count.len() > room { merge(&count, room) } else { count.keys().copied().collect::<Vec<_>>() };
    let number: BTreeMap<[u8; 3], u8> = count.keys().map(|c| (*c, closest(&colours, *c) as u8 + 1)).collect();
    for n in logo.px.iter_mut().filter(|n| **n != 0) {
        *n = number[&seen(&logo.colours, *n)];
    }
    for (place, c) in logo.colours.iter_mut().skip(1).zip(&colours) {
        *place = shown(*c);
    }
    colours.len()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cover::read_indexed;
    use crate::cover::tests::image;

    #[test]
    fn a_picture_fills_the_screen_without_changing_its_shape() {
        assert_eq!(middle(240, 160), (0, 0, 240, 160));
        assert_eq!(middle(1920, 1080), (150, 0, 1620, 1080));
        assert_eq!(middle(1000, 2000), (0, 666, 1000, 667));
        assert_eq!(middle(30, 20), (0, 0, 30, 20));
        assert_eq!(middle(1, 900), (0, 449, 1, 1));
        // A wide one twice as high as the screen: a band is lost on each side, and every point is four of it.
        let wide = image(600, 320, |x, _| if (60..540).contains(&x) { [0, 0, 255, 255] } else { [255, 0, 0, 255] });
        let made = fill(&wide, 200).unwrap();
        assert_eq!(made.colours, [[0, 0, 31]]);
        assert!(made.filled.cut && !made.filled.bigger && !made.filled.fewer_colours);
        assert_eq!((made.filled.from_width, made.filled.from_height), (600, 320));
        // A small one: its points are eight times bigger and stay sharp. What is see-through is black.
        let small =
            image(30, 20, |x, y| if (x, y) == (29, 19) { [255; 4] } else { [0, 255, 0, if x == 0 { 0 } else { 255 }] });
        let made = fill(&small, 200).unwrap();
        assert!(made.filled.bigger && !made.filled.cut);
        let at = |x: usize, y: usize| made.colours[made.px[y * 240 + x] as usize];
        assert_eq!((at(0, 0), at(7, 159), at(8, 0)), ([0; 3], [0; 3], [0, 31, 0]));
        assert_eq!(
            (at(231, 159), at(232, 151), at(232, 152), at(239, 159)),
            ([0, 31, 0], [0, 31, 0], [31; 3], [31; 3])
        );
    }

    #[test]
    fn the_tiles_go_one_under_the_other_after_an_empty_one() {
        // A colour for each tile, and room for 142.
        let made = fill(&image(240, 160, |x, y| [(x / 8 * 8) as u8, (y / 8 * 8) as u8, 0, 255]), 142).unwrap();
        assert!(made.filled.fewer_colours && made.colours.len() == 142);
        let sheet = read_indexed(&made.tiles(97).unwrap(), FILE).unwrap();
        assert_eq!((sheet.w, sheet.h, sheet.colours.len()), (8, 601 * 8, 97 + 142));
        assert!(sheet.px[..64].iter().all(|&n| n == 0) && sheet.px[64..].iter().all(|&n| (97..239).contains(&n)));
        // The tile of the second row and third column of the screen.
        let tile = 1 + 30 + 2;
        assert_eq!(sheet.px[tile * 64..][..64], [made.px[8 * 240 + 16] + 97; 64]);
        assert_eq!(sheet.colours[97 + made.px[0] as usize], shown(made.colours[made.px[0] as usize]));
    }

    #[test]
    fn a_logo_makes_room_for_the_picture() {
        let mut colours = vec![[0u8; 3]; 224];
        for (i, c) in colours.iter_mut().enumerate().skip(1) {
            *c = shown([(i % 32) as u8, (i / 32) as u8, 9]);
        }
        colours[223] = colours[1];
        let mut logo = Indexed { w: 223, h: 1, px: (1..224).map(|n| n as u8).collect(), colours };
        logo.px[0] = 0;
        let mut same = logo.clone();
        // With room for all of them only the numbers change, and two alike become one.
        assert_eq!(squeeze(&mut same, 223), 222);
        for (new, old) in same.px.iter().zip(&logo.px).skip(1) {
            assert_eq!(same.colours[*new as usize], logo.colours[*old as usize]);
        }
        assert_eq!(same.px[0], 0);
        let left = squeeze(&mut logo, 96);
        assert!((64..=96).contains(&left), "{left}");
        assert!(logo.px[1..].iter().all(|n| (1..=left).contains(&(*n as usize))) && logo.px[0] == 0);
    }
}
