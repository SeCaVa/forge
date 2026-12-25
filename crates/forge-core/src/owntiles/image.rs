//! An image of the person's on the squares of a map, 16 points a side each. One that moves is a strip with its poses
//! side by side, all of the same size.

use super::colours::{Colour, Points};
use super::Result;
use crate::cover::{self, Picture};
use crate::error::ForgeError;
use crate::map;

/// Most squares an image can take on each side.
pub const SIDE: usize = 16;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Cut {
    /// Size in squares.
    pub width: usize,
    pub height: usize,
    /// One pose or more. Of each, row by row: the colour as the game keeps it, or nothing where it is see-through.
    pub poses: Vec<Points>,
    /// The square of the image its first one is, for an image of whole squares.
    pub from: Option<(usize, usize)>,
}

pub(super) fn game_colour(p: &[u8; 4]) -> Colour {
    [p[0] >> 3, p[1] >> 3, p[2] >> 3]
}

/// Whether the image has no see-through part and its four corners are one colour: then that colour may well be a
/// background to take away.
pub(super) fn plain_background(pic: &Picture) -> bool {
    let at = |x: usize, y: usize| game_colour(&pic.px[y * pic.w + x]);
    let (r, b) = (pic.w - 1, pic.h - 1);
    pic.px.iter().all(|p| p[3] >= 128) && [at(r, 0), at(0, b), at(r, b)].iter().all(|&c| c == at(0, 0))
}

/// Takes away the colour of the corner, only where it reaches the edge: a window of the same colour stays.
fn without_background(px: &mut Points, w: usize, h: usize) {
    let back = px[0];
    let mut todo: Vec<usize> = (0..w * h)
        .filter(|i| (i % w == 0 || i % w == w - 1 || i / w == 0 || i / w == h - 1) && px[*i] == back)
        .collect();
    while let Some(i) = todo.pop() {
        if px[i].is_none() || px[i] != back {
            continue;
        }
        px[i] = None;
        let (x, y) = (i % w, i / w);
        let near =
            [(x > 0).then(|| i - 1), (x + 1 < w).then(|| i + 1), (y > 0).then(|| i - w), (y + 1 < h).then(|| i + w)];
        todo.extend(near.into_iter().flatten());
    }
}

/// Puts the image on the squares of a map. One whose sides are whole squares stays where its author drew it; any
/// other is centred, standing on the bottom. Empty squares around it are left out, unless it is `whole`: then the
/// squares are the ones the image has.
pub(super) fn cut(pic: &Picture, poses: usize, no_background: bool, whole: bool) -> Result<Cut> {
    if poses == 0 || pic.w % poses != 0 {
        return Err(ForgeError::new("tiles_strip", format!("{} / {poses}", pic.w)));
    }
    let (w, h) = (pic.w / poses, pic.h);
    let drawn: Vec<Points> = (0..poses)
        .map(|n| {
            let mut px: Points = (0..w * h)
                .map(|i| &pic.px[i / w * pic.w + n * w + i % w])
                .map(|p| (p[3] >= 128).then(|| game_colour(p)))
                .collect();
            if no_background {
                without_background(&mut px, w, h);
            }
            px
        })
        .collect();
    let seen = |x: usize, y: usize| drawn.iter().any(|px| px[y * w + x].is_some());
    let xs: Vec<usize> = (0..w).filter(|&x| (0..h).any(|y| seen(x, y))).collect();
    let ys: Vec<usize> = (0..h).filter(|&y| (0..w).any(|x| seen(x, y))).collect();
    let (Some(&x0), Some(&x1), Some(&y0), Some(&y1)) = (xs.first(), xs.last(), ys.first(), ys.last()) else {
        return Err(ForgeError::new("tiles_image_empty", ""));
    };
    // The part of the image that is kept, and where it goes on the squares.
    let squares = w % 16 == 0 && h % 16 == 0;
    let (left, top, wide, tall, dx, dy, width, height) = if squares && whole {
        (0, 0, w, h, 0, 0, w / 16, h / 16)
    } else if squares {
        let (left, top) = (x0 / 16 * 16, y0 / 16 * 16);
        let (wide, tall) = ((x1 / 16 + 1) * 16 - left, (y1 / 16 + 1) * 16 - top);
        (left, top, wide, tall, 0, 0, wide / 16, tall / 16)
    } else {
        let (wide, tall) = (x1 - x0 + 1, y1 - y0 + 1);
        let (width, height) = (wide.div_ceil(16), tall.div_ceil(16));
        (x0, y0, wide, tall, (width * 16 - wide) / 2, height * 16 - tall, width, height)
    };
    if width > SIDE || height > SIDE {
        return Err(ForgeError::new("tiles_image_big", format!("{}×{}", width * 16, height * 16)));
    }
    let poses = drawn
        .iter()
        .map(|px| {
            let mut out = vec![None; width * 16 * height * 16];
            for y in 0..tall {
                for x in 0..wide {
                    out[(dy + y) * width * 16 + dx + x] = px[(top + y) * w + left + x];
                }
            }
            out
        })
        .collect();
    Ok(Cut { width, height, poses, from: squares.then_some((left / 16, top / 16)) })
}

impl Cut {
    /// The points of one of its squares, pose by pose.
    pub(super) fn square(&self, cell: usize) -> Vec<Points> {
        let (cx, cy, w) = (cell % self.width, cell / self.width, self.width * 16);
        let of = |px: &Points| (0..256).map(|i| px[(cy * 16 + i / 16) * w + cx * 16 + i % 16]).collect();
        self.poses.iter().map(of).collect()
    }

    /// Its tiles of 8 × 8, pose after pose: a square after another, and the four of each together.
    pub(super) fn tiles(&self) -> Vec<Points> {
        (0..self.width * self.height).flat_map(|cell| self.square(cell)).flat_map(|px| quarters(&px)).collect()
    }

    /// The same image with other tiles, in the order of [`Cut::tiles`].
    pub(super) fn with(&self, tiles: &[Points]) -> Cut {
        let mut out = self.clone();
        let (n, w) = (self.poses.len(), self.width * 16);
        for (t, tile) in tiles.iter().enumerate() {
            let (cell, pose, q) = (t / 4 / n, t / 4 % n, t % 4);
            let (x, y) = (cell % self.width * 16 + q % 2 * 8, cell / self.width * 16 + q / 2 * 8);
            for (i, &c) in tile.iter().enumerate() {
                out.poses[pose][(y + i / 8) * w + x + i % 8] = c;
            }
        }
        out
    }

    /// Its poses side by side, in the colours the game will show.
    pub(super) fn png(&self) -> Result<Vec<u8>> {
        let (w, h, n) = (self.width * 16, self.height * 16, self.poses.len());
        let mut img = map::canvas(w * n, h, [0, 0, 0, 0]);
        for (p, px) in self.poses.iter().enumerate() {
            for (i, c) in px.iter().enumerate().filter_map(|(i, c)| Some((i, (*c)?))) {
                let [r, g, b] = cover::shown(c);
                let o = (i / w * w * n + p * w + i % w) * 4;
                img[o..o + 4].copy_from_slice(&[r, g, b, 255]);
            }
        }
        map::encode_png(&img, w * n, h)
    }
}

/// The four tiles of a square.
pub(super) fn quarters(px: &Points) -> [Points; 4] {
    [0, 1, 2, 3].map(|q| (0..64).map(|i| px[(q / 2 * 8 + i / 8) * 16 + q % 2 * 8 + i % 8]).collect())
}

#[cfg(test)]
mod tests {
    use super::super::tests::{drawn, squares};
    use super::*;

    #[test]
    fn an_image_of_whole_squares_stays_where_it_was_drawn() {
        let c = cut(&squares(&["....", ".rb.", ".r..", "...."]), 1, false, false).unwrap();
        assert_eq!((c.width, c.height), (2, 2));
        let at = |x: usize, y: usize| c.poses[0][y * 32 + x];
        assert_eq!(
            (at(0, 0), at(16, 0), at(0, 16), at(31, 31)),
            (Some([31, 0, 0]), Some([0, 0, 31]), Some([31, 0, 0]), None)
        );
    }

    #[test]
    fn any_other_image_is_centred_and_stands_on_the_bottom() {
        // 20 points wide and 10 tall, with an empty margin around: two squares by one.
        let mut rows = vec![".".repeat(26); 14];
        for row in rows.iter_mut().skip(2).take(10) {
            *row = format!("...{}...", "r".repeat(20));
        }
        let c = cut(&drawn(&rows.iter().map(String::as_str).collect::<Vec<_>>()), 1, false, false).unwrap();
        assert_eq!((c.width, c.height), (2, 1));
        let row = |y: usize| -> String {
            (0..32).map(|x| if c.poses[0][y * 32 + x].is_some() { 'r' } else { '.' }).collect()
        };
        assert_eq!(row(5), ".".repeat(32));
        assert_eq!(row(6), format!("......{}......", "r".repeat(20)));
        assert_eq!(row(15), row(6));
    }

    #[test]
    fn the_background_goes_but_not_what_it_has_inside() {
        // A red frame with a white window, on white.
        let pic = drawn(&["wwwwww", "wrrrrw", "wrwwrw", "wrrrrw", "wwwwww"]);
        assert!(plain_background(&pic));
        assert!(!plain_background(&drawn(&["wwww", "wrr.", "wwww"])));
        assert!(!plain_background(&drawn(&["wwwr", "wrrw", "wwww"])));
        let c = cut(&pic, 1, true, false).unwrap();
        assert_eq!((c.width, c.height), (1, 1));
        let kinds: Vec<usize> = [None, Some([31, 0, 0]), Some([31, 31, 31])]
            .iter()
            .map(|k| c.poses[0].iter().filter(|p| *p == k).count())
            .collect();
        assert_eq!(kinds, [256 - 12, 10, 2]);
        assert_eq!(cut(&drawn(&["....", "...."]), 1, false, false).unwrap_err().code, "tiles_image_empty");
        assert_eq!(cut(&squares(&["r".repeat(17).as_str()]), 1, false, false).unwrap_err().code, "tiles_image_big");
    }

    /// A strip of two poses of one square and a half: both are cut the same way, by what is seen in either of them.
    #[test]
    fn the_poses_of_a_strip_stay_together() {
        let rows = vec!["rr......bbbbbbbb"; 8];
        let c = cut(&drawn(&rows), 2, false, false).unwrap();
        assert_eq!((c.width, c.height, c.poses.len()), (1, 1, 2));
        let row = |p: usize| c.poses[p][15 * 16..].iter().map(|c| c.map_or('.', |c| if c[0] > 0 { 'r' } else { 'b' }));
        assert_eq!(row(0).collect::<String>(), "....rr..........");
        assert_eq!(row(1).collect::<String>(), "....bbbbbbbb....");
        assert_eq!(cut(&drawn(&rows), 3, false, false).unwrap_err().code, "tiles_strip");
        // Its tiles go and come back.
        assert_eq!(c.with(&c.tiles()), c);
    }

    /// Another program that says what is on each square counts also the empty ones.
    #[test]
    fn an_image_can_keep_its_empty_squares() {
        let pic = squares(&["....", ".rb."]);
        let c = cut(&pic, 1, false, true).unwrap();
        assert_eq!((c.width, c.height, c.from), (4, 2, Some((0, 0))));
    }
}
