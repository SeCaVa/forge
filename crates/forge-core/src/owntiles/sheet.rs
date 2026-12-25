//! A set of the person's graphics as the files of the engine have it, and the seat it takes in a map.

use super::colours::{Colour, Lists, COLOURS};
#[cfg(test)]
use super::write;
use super::{Ctx, Limits, Result};
use crate::cover;
use crate::error::ForgeError;
use crate::map;
use std::collections::HashMap;

/// Lists of colours the game has for a map, and tiles and squares of its two sets together.
const LISTS: usize = 13;
const TOTAL: usize = 1024;
/// The last tiles are not for a set that goes with one of the game's: the game draws on them its door that is opening
/// (`DOOR_TILE_START_SIZE2`). With nothing of the game's there is no such door.
const DOORS: usize = 16;
/// Tiles in a row of the picture the engine keeps a set in.
const ROW: usize = 16;

/// Which part of what a map is drawn with a set is: its first tile, square and list, and how many there can be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Seat {
    pub tile: usize,
    pub square: usize,
    pub list: usize,
    pub tiles: usize,
    pub squares: usize,
    pub lists: usize,
}

impl Seat {
    /// The first of the two sets: the basic one.
    pub(super) fn basic(limits: Limits) -> Seat {
        Seat { tile: 0, square: 0, list: 0, tiles: limits.tiles, squares: limits.metatiles, lists: limits.pals }
    }

    /// The second one, the one of the place. The very last square is the one the game has for «nothing here».
    pub(super) fn place(limits: Limits, with_the_games: bool) -> Seat {
        Seat {
            tile: limits.tiles,
            square: limits.metatiles,
            list: limits.pals,
            tiles: TOTAL - limits.tiles - if with_the_games { DOORS } else { 0 },
            squares: TOTAL - limits.metatiles - 1,
            lists: LISTS - limits.pals,
        }
    }
}

/// A set of the person's graphics, as the files of the engine have it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(super) struct Sheet {
    /// Its tiles in use: 8 × 8 numbers of a list of colours each, 0 for see-through.
    pub tiles: Vec<[u8; 64]>,
    /// Its lists of colours, without the see-through one that goes first.
    pub colours: Lists,
    /// Its squares: four tiles under and four over.
    pub squares: Vec<[u16; 8]>,
    /// What the game does on each square (`MB_*`) and how it draws it (`METATILE_LAYER_TYPE_*`).
    pub ways: Vec<(u16, u8)>,
}

impl Sheet {
    /// A set with nothing but a square of floor: `ground` is what the map has under its things.
    #[cfg(test)]
    pub(super) fn new(ground: [u16; 4]) -> Sheet {
        let square = [ground[0], ground[1], ground[2], ground[3], 0, 0, 0, 0];
        Sheet { tiles: vec![[0; 64]], colours: Vec::new(), squares: vec![square], ways: vec![(0, super::does::NORMAL)] }
    }

    pub(super) fn read(c: &Ctx, dir: &str, limits: Limits) -> Result<Sheet> {
        let words = |rel: &str| -> Result<Vec<u16>> {
            Ok(c.read(rel)?.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect())
        };
        let squares: Vec<[u16; 8]> = words(&format!("{dir}/metatiles.bin"))?
            .chunks_exact(8)
            .map(|s| [s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7]])
            .collect();
        let bytes = c.read(&format!("{dir}/metatile_attributes.bin"))?;
        let wide = !squares.is_empty() && bytes.len() >= squares.len() * 4;
        let ways = bytes
            .chunks_exact(if wide { 4 } else { 2 })
            .map(|a| {
                let low = u16::from_le_bytes([a[0], a[1]]);
                if wide {
                    (low & 0x1FF, (a[3] >> 5) & 3)
                } else {
                    (low & 0xFF, a[1] >> 4)
                }
            })
            .collect();
        let mut tiles = map::read_tiles(c, &format!("{dir}/tiles.png"))?;
        // The picture ends in a whole row: only the tiles a square uses count,
        // and of each list the colours those tiles use.
        let (mut used, mut inked) = (1, vec![0usize; LISTS - limits.pals]);
        for &e in squares.iter().flatten() {
            let Some(t) = ((e & 0x3FF) as usize).checked_sub(limits.tiles) else { continue };
            used = used.max(t + 1);
            let most = tiles.get(t).map_or(0, |px| px.iter().copied().max().unwrap_or(0) as usize);
            if let Some(n) = ((e >> 12) as usize).checked_sub(limits.pals).and_then(|l| inked.get_mut(l)) {
                *n = (*n).max(most);
            }
        }
        tiles.resize(used, [0; 64]);
        let mut colours = Vec::new();
        for (l, &n) in inked.iter().enumerate() {
            let list = map::read_jasc(c, &format!("{dir}/palettes/{:02}.pal", limits.pals + l))?;
            colours.push(list[1..=n.min(COLOURS)].iter().map(|c| [c[0] >> 3, c[1] >> 3, c[2] >> 3]).collect());
        }
        while colours.last().is_some_and(Vec::is_empty) {
            colours.pop();
        }
        Ok(Sheet { tiles, colours, squares, ways })
    }

    /// The files of the engine it is, by their names in the folder of the set.
    pub(super) fn files(&self, seat: Seat, wide: bool) -> Result<Vec<(String, Vec<u8>)>> {
        let mut out = vec![("tiles.png".to_string(), picture(&self.tiles)?)];
        for i in 0..16usize {
            let list = i.checked_sub(seat.list).and_then(|l| self.colours.get(l));
            let mut text = String::from("JASC-PAL\r\n0100\r\n16\r\n");
            for slot in 0..16usize {
                let [r, g, b] = slot.checked_sub(1).and_then(|s| list?.get(s)).map_or([0; 3], |&c| cover::shown(c));
                text.push_str(&format!("{r} {g} {b}\r\n"));
            }
            out.push((format!("palettes/{i:02}.pal"), text.into_bytes()));
        }
        out.push(("metatiles.bin".into(), self.squares.iter().flatten().flat_map(|e| e.to_le_bytes()).collect()));
        let ways = self.ways.iter().flat_map(|&(does, drawn)| {
            if wide {
                (does as u32 | (drawn as u32) << 29).to_le_bytes().to_vec()
            } else {
                (does | (drawn as u16) << 12).to_le_bytes().to_vec()
            }
        });
        out.push(("metatile_attributes.bin".into(), ways.collect()));
        Ok(out)
    }

    #[cfg(test)]
    pub(super) fn write(&self, c: &Ctx, dir: &str, seat: Seat, wide: bool) -> Result<()> {
        self.files(seat, wide)?.iter().try_for_each(|(name, bytes)| write(c, &format!("{dir}/{name}"), bytes))
    }
}

/// Tiles in a picture of the engine's kind: four bits a point, sixteen tiles a row.
pub(super) fn picture(tiles: &[[u8; 64]]) -> Result<Vec<u8>> {
    let rows = tiles.len().div_ceil(ROW).max(1);
    let mut px = vec![0u8; rows * 8 * ROW * 4];
    for (t, tile) in tiles.iter().enumerate() {
        for (i, &v) in tile.iter().enumerate() {
            let (x, y) = ((t % ROW) * 8 + i % 8, (t / ROW) * 8 + i / 8);
            px[y * ROW * 4 + x / 2] |= if x % 2 == 0 { v << 4 } else { v };
        }
    }
    let mut png = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut png, (ROW * 8) as u32, (rows * 8) as u32);
        enc.set_color(png::ColorType::Indexed);
        enc.set_depth(png::BitDepth::Four);
        // The game takes the colours from the lists, not from the picture.
        enc.set_palette((0..16u8).flat_map(|i| [i * 17; 3]).collect::<Vec<u8>>());
        let err = |e: png::EncodingError| ForgeError::new("map_write", format!("tiles.png: {e}"));
        enc.write_header().map_err(err)?.write_image_data(&px).map_err(err)?;
    }
    Ok(png)
}

pub(super) fn flipped(tile: &[u8; 64], across: bool, down: bool) -> [u8; 64] {
    let mut out = [0; 64];
    for (i, v) in out.iter_mut().enumerate() {
        let (x, y) = (i % 8, i / 8);
        *v = tile[(if down { 7 - y } else { y }) * 8 + if across { 7 - x } else { x }];
    }
    out
}

/// The ways a square can turn a tile over, by the bits it says it with.
const TURNS: [(u16, bool, bool); 4] =
    [(0, false, false), (0x400, true, false), (0x800, false, true), (0xC00, true, true)];

/// The tiles of a set, not to have one twice, even turned over. One that moves is known by all its poses.
#[derive(Debug, Clone, Default)]
pub(super) struct Known {
    entries: HashMap<Vec<[u8; 64]>, u16>,
}

impl Known {
    /// How a square calls a tile, if it is there.
    pub(super) fn get(&self, poses: &[[u8; 64]]) -> Option<u16> {
        self.entries.get(poses).copied()
    }

    pub(super) fn learn(&mut self, number: u16, poses: &[[u8; 64]]) {
        for (bits, across, down) in TURNS {
            let turned = poses.iter().map(|p| flipped(p, across, down)).collect();
            self.entries.entry(turned).or_insert(number | bits);
        }
    }
}

/// The colours and points of the four tiles of a square, as a picture of 16 × 16.
pub(super) fn points(sheet: &Sheet, seat: Seat, entries: &[u16]) -> Vec<Option<Colour>> {
    let mut out = vec![None; 256];
    for (q, &e) in entries.iter().enumerate().take(4) {
        let tile = ((e & 0x3FF) as usize).checked_sub(seat.tile).and_then(|t| sheet.tiles.get(t));
        let list = ((e >> 12) as usize).checked_sub(seat.list).and_then(|l| sheet.colours.get(l));
        let (Some(tile), Some(list)) = (tile, list) else { continue };
        for (i, &v) in flipped(tile, e & 0x400 != 0, e & 0x800 != 0).iter().enumerate().filter(|(_, &v)| v > 0) {
            out[(q / 2 * 8 + i / 8) * 16 + q % 2 * 8 + i % 8] = list.get(v as usize - 1).copied();
        }
    }
    out
}
