//! The pictures of a scene, as the console shows them: squares of 8×8 points of 256 colours and a map that says where
//! each one goes.
//!
//! A picture that moves needs more of it than the screen shows, so what is painted here is a canvas: the screen and
//! what goes past each of its sides. The pictures of one scene share their list of colours, and their squares too if
//! all of them fit in the memory at once: then going from one to the next is only another map.

use crate::cover::{closest, merge, read_picture, shown, shrink, Picture, SCREEN};
use crate::error::{ForgeError, Result};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap};

pub(super) type Colour = [u8; 3];

/// Colours there are for the pictures. The first of the list is what is seen where there is nothing, and the last
/// two rows of sixteen are the letters' and their box's.
pub(super) const ROOM: usize = 223;
/// Squares that fit in the memory together with the maps and the letters.
pub(super) const MOST_TILES: usize = 800;
/// Points of a square, and what it takes in the game.
pub(super) const TILE: usize = 64;
/// Rows of the map, and places in a piece of it.
const ROWS: i32 = 32;
const PIECE: usize = 32 * 32;

/// How much of a picture goes past each side of the screen.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Margins {
    pub left: usize,
    pub right: usize,
    pub up: usize,
    pub down: usize,
}

impl Margins {
    pub fn width(&self) -> usize {
        SCREEN.0 + self.left + self.right
    }

    pub fn height(&self) -> usize {
        SCREEN.1 + self.up + self.down
    }

    /// The columns of squares from the one of the left edge of the screen, and the same with the rows.
    fn squares(&self) -> [std::ops::Range<i32>; 2] {
        let from = |past: usize| -(past.div_ceil(8) as i32);
        let to = |side: usize, past: usize| (side + past).div_ceil(8) as i32;
        [from(self.left)..to(SCREEN.0, self.right), from(self.up)..to(SCREEN.1, self.down)]
    }

    /// The map needs two pieces side by side: with one, the columns past an edge would come back by the other.
    pub fn wide(&self) -> bool {
        self.squares()[0].len() > 32
    }
}

/// How the person's picture ended up on the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Took {
    /// Size of the person's image.
    pub from_width: usize,
    pub from_height: usize,
    /// It does not have the shape of the screen: what is over is left out.
    pub cut: bool,
    /// It is smaller than the screen, and its points are made bigger.
    pub bigger: bool,
    /// It has exactly the points of the screen: when it moves, its edge is drawn again and again.
    pub edges: bool,
}

/// What is seen in a scene behind everything else.
pub(super) struct Painted {
    pub margins: Margins,
    /// The squares, one after another, 64 bytes each. One block for every picture if they do not fit together.
    pub blocks: Vec<Vec<u8>>,
    /// Which block each picture is made with, and its map.
    pub views: Vec<(usize, Vec<u16>)>,
    /// With the 5 bits a channel of the game. The first one is seen where there is nothing.
    pub colours: Vec<Colour>,
    pub took: Vec<Took>,
    /// There were more colours than the game can show at once: the closest ones were merged.
    pub fewer_colours: bool,
}

/// The points of a canvas, row by row.
struct Canvas {
    w: usize,
    px: Vec<Colour>,
    took: Took,
}

/// How many times the picture is the screen, if every point of the screen is a square of its points of one colour.
fn times(pic: &Picture) -> Option<usize> {
    let k = pic.w / SCREEN.0;
    let same = k > 0
        && (pic.w, pic.h) == (SCREEN.0 * k, SCREEN.1 * k)
        && (0..pic.w * pic.h).all(|i| {
            let (x, y) = (i % pic.w, i / pic.w);
            pic.px[i] == pic.px[y / k * k * pic.w + x / k * k]
        });
    same.then_some(k)
}

/// The biggest part of a picture that has the shape of the canvas, from its middle: left, top, width and height.
fn middle((w, h): (usize, usize), (cw, ch): (usize, usize)) -> (usize, usize, usize, usize) {
    let (pw, ph) = if w * ch >= h * cw {
        (((h * cw + ch / 2) / ch).clamp(1, w), h)
    } else {
        (w, ((w * ch + cw / 2) / cw).clamp(1, h))
    };
    ((w - pw) / 2, (h - ph) / 2, pw, ph)
}

/// Fills the canvas with the person's image. One made for the screen, point by point, stays as it is and its edges go
/// on past it; of any other one, more of it is seen.
fn canvas(bytes: &[u8], margins: Margins) -> Result<Canvas> {
    let mut pic = read_picture(bytes).map_err(|e| match e.code {
        "logo_big" => ForgeError::new("movie_picture_big", e.detail),
        _ => ForgeError::new("movie_picture_bad", e.detail),
    })?;
    // What is see-through lets the black behind everything be seen.
    for p in &mut pic.px {
        let solid = p[3] as u32;
        let [r, g, b] = [p[0], p[1], p[2]].map(|v| ((v as u32 * solid + 127) / 255) as u8);
        *p = [r, g, b, 255];
    }
    let (w, h) = (margins.width(), margins.height());
    let mut took = Took { from_width: pic.w, from_height: pic.h, cut: false, bigger: false, edges: false };
    let px: Vec<Colour> = if let Some(k) = times(&pic) {
        took.edges = margins != Margins::default();
        let near = |at: usize, before: usize, side: usize| (at.saturating_sub(before)).min(side - 1);
        (0..w * h)
            .map(|i| (near(i % w, margins.left, SCREEN.0), near(i / w, margins.up, SCREEN.1)))
            .map(|(x, y)| pic.px[y * k * pic.w + x * k])
            .map(|p| [p[0], p[1], p[2]])
            .collect()
    } else {
        let from = middle((pic.w, pic.h), (w, h));
        took.cut = (from.2, from.3) != (pic.w, pic.h);
        took.bigger = from.2 < w || from.3 < h;
        if took.bigger {
            let at = |x: usize, y: usize| pic.px[(from.1 + y * from.3 / h) * pic.w + from.0 + x * from.2 / w];
            (0..w * h).map(|i| at(i % w, i / w)).map(|p| [p[0], p[1], p[2]]).collect()
        } else {
            shrink(&pic, from, (w, h)).into_iter().map(|p| p.unwrap_or_default()).collect()
        }
    };
    Ok(Canvas { w, px: px.into_iter().map(|c| c.map(|v| v >> 3)).collect(), took })
}

/// Squares, each of them only once, however it is turned.
#[derive(Default)]
struct Block {
    tiles: Vec<u8>,
    /// What a map says to show each one.
    known: HashMap<[u8; TILE], u16>,
}

/// What a map adds to the number of a square to show it as in a mirror, and upside down.
const FLIPS: [u16; 4] = [0, 0x400, 0x800, 0xC00];

fn flipped(tile: &[u8; TILE], flip: u16) -> [u8; TILE] {
    std::array::from_fn(|i| {
        let x = if flip & FLIPS[1] != 0 { 7 - i % 8 } else { i % 8 };
        let y = if flip & FLIPS[2] != 0 { 7 - i / 8 } else { i / 8 };
        tile[y * 8 + x]
    })
}

impl Block {
    /// With the empty one, that the places of a map nobody sees show.
    fn new() -> Block {
        let mut block = Block::default();
        block.put([0; TILE]);
        block
    }

    fn put(&mut self, tile: [u8; TILE]) -> u16 {
        if let Some(there) = self.known.get(&tile) {
            return *there;
        }
        let n = (self.tiles.len() / TILE) as u16;
        self.tiles.extend(tile);
        for flip in FLIPS.into_iter().rev() {
            self.known.insert(flipped(&tile, flip), n | flip);
        }
        n
    }

    /// The map of a canvas, as numbers of colours, with its squares put here.
    fn map(&mut self, px: &[u8], margins: Margins) -> Vec<u16> {
        let (w, h) = (margins.width(), margins.height());
        let [columns, rows] = margins.squares();
        let across = if margins.wide() { 2 } else { 1 };
        let mut map = vec![0u16; PIECE * across];
        for row in rows {
            for column in columns.clone() {
                // The last square of a side may go past the canvas, where nobody looks.
                let near =
                    |at: i32, before: usize, most: usize| (at + before as i32).clamp(0, most as i32 - 1) as usize;
                let tile = std::array::from_fn(|i| {
                    let x = near(column * 8 + i as i32 % 8, margins.left, w);
                    let y = near(row * 8 + i as i32 / 8, margins.up, h);
                    px[y * w + x]
                });
                let (x, y) = (column.rem_euclid(32 * across as i32) as usize, row.rem_euclid(ROWS) as usize);
                map[x / 32 * PIECE + y * 32 + x % 32] = self.put(tile);
            }
        }
        map
    }
}

/// Paints the pictures of a scene, or one colour if there is none.
pub(super) fn paint(pictures: &[&[u8]], colour: Colour, margins: Margins) -> Result<Painted> {
    let mut all = Vec::with_capacity(pictures.len());
    for bytes in pictures {
        all.push(canvas(bytes, margins)?);
    }
    let took = all.iter().map(|c| c.took).collect();
    if all.is_empty() {
        let (w, h) = (margins.width(), margins.height());
        let took = Took { from_width: 0, from_height: 0, cut: false, bigger: false, edges: false };
        all.push(Canvas { w, px: vec![colour.map(|v| v >> 3); w * h], took });
    }
    let mut count: BTreeMap<Colour, u32> = BTreeMap::new();
    for c in all.iter().flat_map(|c| &c.px) {
        *count.entry(*c).or_default() += 1;
    }
    let fewer_colours = count.len() > ROOM;
    let list = if fewer_colours { merge(&count, ROOM) } else { count.keys().copied().collect() };
    let number: HashMap<Colour, u8> = count.keys().map(|c| (*c, closest(&list, *c) as u8 + 1)).collect();
    let points: Vec<Vec<u8>> = all.iter().map(|c| c.px.iter().map(|c| number[c]).collect()).collect();

    let mut block = Block::new();
    let maps: Vec<Vec<u16>> = points.iter().map(|px| block.map(px, margins)).collect();
    let together = block.tiles.len() / TILE <= MOST_TILES;
    let (blocks, views) = if together {
        (vec![block.tiles], maps.into_iter().map(|map| (0, map)).collect())
    } else {
        let apart = points.iter().enumerate().map(|(n, px)| {
            let mut block = Block::new();
            let map = block.map(px, margins);
            (block.tiles, (n, map))
        });
        apart.unzip()
    };
    debug_assert!(all.iter().all(|c| c.w == margins.width()));
    debug_assert!(blocks.iter().all(|b| b.len() / TILE <= MOST_TILES));
    let colours = std::iter::once([0; 3]).chain(list).collect();
    Ok(Painted { margins, blocks, views, colours, took, fewer_colours })
}

impl Painted {
    /// The canvas of one of the pictures as the console makes it, from its squares and its map: the numbers of its
    /// colours.
    pub fn canvas(&self, view: usize) -> Vec<u8> {
        let (block, map) = &self.views[view];
        let (tiles, m) = (&self.blocks[*block], self.margins);
        let across = map.len() / PIECE * 256;
        let at = |x: i32, y: i32| {
            let (x, y) = (x.rem_euclid(across as i32) as usize, y.rem_euclid(256) as usize);
            let place = map[x / 256 * PIECE + y / 8 * 32 + x % 256 / 8];
            let flipped = |at: usize, flip: u16| if place & flip != 0 { 7 - at % 8 } else { at % 8 };
            tiles[(place & 0x3FF) as usize * TILE + flipped(y, FLIPS[2]) * 8 + flipped(x, FLIPS[1])]
        };
        (0..m.width() * m.height())
            .map(|i| at((i % m.width()) as i32 - m.left as i32, (i / m.width()) as i32 - m.up as i32))
            .collect()
    }

    /// The same as red, green, blue and a solid fourth byte per point.
    pub fn seen(&self, view: usize) -> Vec<u8> {
        self.canvas(view).iter().flat_map(|&n| shown(self.colours[n as usize]).into_iter().chain([255])).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cover::tests::image;

    fn still(pictures: &[&[u8]]) -> Painted {
        paint(pictures, [0; 3], Margins::default()).unwrap()
    }

    #[test]
    fn a_picture_made_for_the_screen_stays_point_by_point_and_its_edges_go_on() {
        let made = |k: usize| image(240 * k, 160 * k, |x, y| [(x / k) as u8 & 0xF0, (y / k) as u8 & 0xF0, 8, 255]);
        let margins = Margins { right: 6, up: 3, ..Default::default() };
        for k in [1, 2] {
            let p = paint(&[&made(k)], [0; 3], margins).unwrap();
            assert_eq!(
                p.took,
                [Took { from_width: 240 * k, from_height: 160 * k, cut: false, bigger: false, edges: true }]
            );
            let px = p.canvas(0);
            let at = |x: i32, y: i32| p.colours[px[(y + 3) as usize * 246 + x as usize] as usize];
            for (x, y) in [(0, 0), (239, 159), (17, 90)] {
                assert_eq!(at(x, y), [x as u8 >> 4 << 1, y as u8 >> 4 << 1, 1]);
            }
            assert_eq!((at(245, 80), at(100, -3)), (at(239, 80), at(100, 0)));
            // The square of the last column only has six points of its own.
            assert!(!p.fewer_colours && p.views[0].1.len() == 1024 && !margins.wide());
        }
        // A photo of the same shape: there is more of it to see, and nothing is drawn twice.
        let photo = image(480, 320, |x, y| [(x / 2) as u8, 0, (y % 2) as u8 * 8, 255]);
        let p = paint(&[&photo], [0; 3], Margins { right: 40, ..Default::default() }).unwrap();
        assert!(p.margins.wide() && p.views[0].1.len() == 2048 && !p.took[0].edges && p.took[0].cut);
        let row = &p.canvas(0)[..280];
        assert_eq!((p.colours[row[0] as usize], p.colours[row[279] as usize]), ([0; 3], [29, 0, 0]));
    }

    #[test]
    fn what_goes_past_each_side_is_where_the_console_looks_for_it() {
        // Each square of the screen is of a colour of its own.
        let picture =
            image(240, 160, |x, y| [(x / 8) as u8 * 8, (y / 8) as u8 * 8, if x + y == 0 { 255 } else { 0 }, 255]);
        for margins in [
            Margins::default(),
            Margins { left: 40, ..Default::default() },
            Margins { left: 4, right: 4, up: 4, down: 4 },
            Margins { down: 40, ..Default::default() },
        ] {
            let p = paint(&[&picture], [0; 3], margins).unwrap();
            let want = canvas(&picture, margins).unwrap();
            let list = &p.colours;
            // Six hundred colours are too many: what is compared is that each point has the closest one.
            for (n, c) in p.canvas(0).iter().zip(&want.px) {
                assert_eq!(*n as usize, closest(&list[1..], *c) + 1);
            }
            assert!(p.fewer_colours && p.blocks[0].len() / 64 <= MOST_TILES, "{margins:?}");
        }
    }

    #[test]
    fn pictures_that_share_squares_are_kept_together_and_the_others_apart() {
        let base = |x: usize, y: usize| [(x / 8 * 8) as u8, (y / 8 * 8) as u8, 0, 255];
        let one = image(240, 160, base);
        let beam = image(240, 160, |x, y| if x < 40 { [255; 4] } else { base(x, y) });
        let p = still(&[&one, &beam]);
        assert_eq!((p.blocks.len(), p.views[0].0, p.views[1].0), (1, 0, 0));
        assert!(p.views[0].1 != p.views[1].1);
        // Two with nothing in common do not fit.
        let noise =
            |seed: usize| image(240, 160, move |x, y| [((x * 7 + y * 13 + x * y * seed) % 251) as u8, 0, 0, 255]);
        let p = still(&[&noise(3), &noise(5)]);
        assert_eq!((p.blocks.len(), p.views[1].0), (2, 1));
        assert!(p.seen(0) != p.seen(1));
        // One colour takes two squares: the empty one and its own.
        let p = paint(&[], [255, 0, 0], Margins::default()).unwrap();
        assert_eq!((p.blocks[0].len(), p.took.len(), &p.colours[..]), (128, 0, &[[0; 3], [31, 0, 0]][..]));
        assert_eq!(&p.seen(0)[..4], [255, 0, 0, 255]);
    }

    #[test]
    fn a_square_and_its_mirror_are_one() {
        let half = |x: usize| if x < 120 { x } else { 239 - x };
        let p = still(&[&image(240, 160, |x, y| [half(x) as u8, y as u8 / 2, 0, 255])]);
        // The rows of squares are equal two by two.
        assert_eq!(p.blocks[0].len() / 64, 1 + 15 * 10);
        let row = &p.seen(0)[..240 * 4];
        assert_eq!(row[..4], row[239 * 4..]);
    }

    #[test]
    fn what_cannot_be_read_is_said() {
        assert_eq!(canvas(b"no", Margins::default()).err().unwrap().code, "movie_picture_bad");
        // What is see-through is black, and a small one is made bigger.
        let p = still(&[&image(3, 2, |x, _| if x == 0 { [255, 255, 255, 0] } else { [0, 255, 0, 255] })]);
        assert!(p.took[0].bigger && !p.took[0].cut);
        assert_eq!((&p.seen(0)[..4], &p.seen(0)[80 * 4..81 * 4]), (&[0, 0, 0, 255][..], &[0, 255, 0, 255][..]));
    }
}
