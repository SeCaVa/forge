//! Whole things to paint a map with (a house, the gym, a tree, a fountain),
//! found in the game's own maps: the tiles that go together there.
//!
//! Nothing is drawn or named by hand. A thing is made of the cells that stand
//! on the ground (they stop the player, are drawn over the player or are a
//! door), and two of them next to each other belong to the same thing when the
//! maps nearly always have them like that: the left wall of a house always has
//! the rest of the house on its right, while the tree beside it is next to a
//! thousand other things.

use serde::Serialize;
use std::collections::{HashMap, HashSet};

/// Bits of a block that say which tile it is.
const TILE: u16 = 0x3FF;

/// A thing to paint in one go.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Piece {
    /// Size in tiles.
    pub width: usize,
    pub height: usize,
    /// Row by row: the whole block to paint (tile, collision and elevation),
    /// or -1 where the piece has nothing and the map keeps what it had.
    pub blocks: Vec<i32>,
    /// It has a door, stairs or another way out.
    pub door: bool,
    /// It is drawn with tiles of the map's second tileset: it belongs to this kind of place.
    pub local: bool,
    /// How many times the game's maps have it.
    pub times: u32,
    /// The name the person gave it, when it is made from an image of theirs.
    pub mine: Option<String>,
    /// How it is told from the others of theirs, to change it.
    pub id: Option<String>,
}

/// The drawing of one of the game's maps.
pub(crate) struct Grid {
    pub width: usize,
    pub height: usize,
    /// Whole blocks, row by row; `None` where the tile is not one the map
    /// being painted can use.
    pub cells: Vec<Option<u16>>,
}

/// What the tilesets say about each tile.
pub(crate) struct Tiles<'a> {
    /// The player can leave the map from it.
    pub door: &'a dyn Fn(u16) -> bool,
    /// It is drawn over the player: a roof, the top of a tree.
    pub over: &'a dyn Fn(u16) -> bool,
    /// The first tile of the second tileset.
    pub first_local: u16,
}

/// Two tiles go together when one of them has the other on that side this
/// much of the time…
const MOSTLY: f32 = 0.75;
/// …and the other has it back at least this much,
const BACK: f32 = 0.2;
/// or when each has the other this much (two corners that come in two kinds).
const BOTH: f32 = 0.4;
/// A tile goes with itself when it is next to itself this much (a wide roof).
const REPEATS: f32 = 0.3;
/// The biggest piece worth offering, in tiles per side: more than that is a
/// stretch of forest or of cliff, not a thing.
const BIGGEST: usize = 14;
/// Without a door, a piece with more cells than this per kind of tile is a
/// pattern (a row of trees, a fence), which the brush already repeats.
const PATTERN: f32 = 2.5;
/// Without a door, a piece must fill this much of its rectangle: less is a
/// bend of cliff or of fence.
const FILLS: f32 = 0.6;
/// How many pieces without a door are offered at most.
const MOST_LOOSE: usize = 60;

fn solid(block: u16) -> bool {
    (block >> 10) & 3 != 0
}

/// The left, right, top and bottom of the cells of a piece on each row and column.
struct Reach {
    rows: HashMap<usize, (usize, usize)>,
    columns: HashMap<usize, (usize, usize)>,
}

impl Reach {
    fn of(cells: &HashSet<usize>, width: usize) -> Reach {
        let (mut rows, mut columns) = (HashMap::new(), HashMap::new());
        for &i in cells {
            let (x, y) = (i % width, i / width);
            let r = rows.entry(y).or_insert((x, x));
            *r = (r.0.min(x), r.1.max(x));
            let c = columns.entry(x).or_insert((y, y));
            *c = (c.0.min(y), c.1.max(y));
        }
        Reach { rows, columns }
    }

    /// On how many of its four sides a cell has the piece.
    fn sides(&self, x: usize, y: usize) -> usize {
        let row = self.rows.get(&y).copied().unwrap_or((x, x));
        let column = self.columns.get(&x).copied().unwrap_or((y, y));
        usize::from(row.0 < x) + usize::from(row.1 > x) + usize::from(column.0 < y) + usize::from(column.1 > y)
    }

    fn bounds(&self) -> (usize, usize, usize, usize) {
        let (x0, x1) =
            (self.columns.keys().min().copied().unwrap_or(0), self.columns.keys().max().copied().unwrap_or(0));
        let (y0, y1) = (self.rows.keys().min().copied().unwrap_or(0), self.rows.keys().max().copied().unwrap_or(0));
        (x0, x1, y0, y1)
    }
}

/// A piece as it was found, before knowing how often.
#[derive(Default)]
struct Found {
    /// With collision and elevation → times.
    ways: HashMap<Vec<i32>, u32>,
    /// Seen at least once with nothing unknown around it.
    whole: bool,
}

/// The tiles of a piece, without collision or elevation.
fn tiles_of(blocks: &[i32]) -> Vec<i32> {
    blocks.iter().map(|&b| if b < 0 { b } else { b & i32::from(TILE) }).collect()
}

/// Whether piece `a` is a part of piece `b`: all its tiles are in `b`, in the same places.
fn part_of(a: &Piece, b: &Piece) -> bool {
    let count = |p: &Piece| p.blocks.iter().filter(|&&t| t >= 0).count();
    if a.width > b.width || a.height > b.height || count(a) >= count(b) {
        return false;
    }
    let (at, bt) = (tiles_of(&a.blocks), tiles_of(&b.blocks));
    (0..=b.height - a.height).any(|dy| {
        (0..=b.width - a.width).any(|dx| {
            at.iter().enumerate().all(|(i, &t)| t < 0 || t == bt[(i / a.width + dy) * b.width + i % a.width + dx])
        })
    })
}

/// The pieces found in `grids`.
pub(crate) fn find(grids: &[Grid], tiles: &Tiles) -> Vec<Piece> {
    // How often each tile is seen, and with which one on its right and below it.
    let mut seen: HashMap<u16, u32> = HashMap::new();
    let mut pairs: HashMap<(u16, u16, bool), u32> = HashMap::new();
    for g in grids {
        let tile = |x: usize, y: usize| g.cells[y * g.width + x].map(|b| b & TILE);
        for y in 0..g.height {
            for x in 0..g.width {
                let Some(a) = tile(x, y) else { continue };
                *seen.entry(a).or_default() += 1;
                if x + 1 < g.width {
                    if let Some(b) = tile(x + 1, y) {
                        *pairs.entry((a, b, false)).or_default() += 1;
                    }
                }
                if y + 1 < g.height {
                    if let Some(b) = tile(x, y + 1) {
                        *pairs.entry((a, b, true)).or_default() += 1;
                    }
                }
            }
        }
    }
    // Whether a cell stands on the ground: the ground itself is never part of a thing.
    let stands =
        |block: Option<u16>| block.is_some_and(|b| solid(b) || (tiles.over)(b & TILE) || (tiles.door)(b & TILE));
    // Whether block `a` with `b` on its right (or below it) are parts of one thing.
    let together = |a: u16, b: u16, down: bool| -> bool {
        let (a, b) = (a & TILE, b & TILE);
        let n = pairs.get(&(a, b, down)).copied().unwrap_or(0) as f32;
        let (of_a, of_b) = (n / seen[&a] as f32, n / seen[&b] as f32);
        let (more, less) = (of_a.max(of_b), of_a.min(of_b));
        if a == b {
            return more >= REPEATS;
        }
        (more >= MOSTLY && less >= BACK) || less >= BOTH
    };

    // Tiles only (what makes two of them the same thing) → how it was found.
    let mut found: HashMap<(usize, Vec<i32>), Found> = HashMap::new();
    for g in grids {
        let w = g.width;
        // The groups of cells joined by such pairs.
        let mut group = vec![usize::MAX; g.cells.len()];
        let mut groups: Vec<Vec<usize>> = Vec::new();
        for start in 0..g.cells.len() {
            if group[start] != usize::MAX || !stands(g.cells[start]) {
                continue;
            }
            let id = groups.len();
            group[start] = id;
            let mut cells = vec![start];
            let mut next = 0;
            while next < cells.len() {
                let i = cells[next];
                next += 1;
                let (x, y) = (i % w, i / w);
                let a = g.cells[i].unwrap_or_default();
                let mut join = |n: usize, joined: &dyn Fn(u16) -> bool| {
                    if group[n] == usize::MAX && stands(g.cells[n]) && g.cells[n].is_some_and(joined) {
                        group[n] = id;
                        cells.push(n);
                    }
                };
                if x + 1 < w {
                    join(i + 1, &|b| together(a, b, false));
                }
                if x > 0 {
                    join(i - 1, &|b| together(b, a, false));
                }
                if y + 1 < g.height {
                    join(i + w, &|b| together(a, b, true));
                }
                if y > 0 {
                    join(i - w, &|b| together(b, a, true));
                }
            }
            groups.push(cells);
        }

        // The biggest first: a group in the hollow of another (the middle of
        // a roof, of tiles many houses share) is part of it.
        let mut order: Vec<usize> = (0..groups.len()).collect();
        order.sort_by_key(|&i| (std::cmp::Reverse(groups[i].len()), i));
        let mut taken = vec![false; groups.len()];
        for &id in &order {
            if taken[id] || groups[id].len() < 2 {
                continue;
            }
            let mut cells: HashSet<usize> = groups[id].iter().copied().collect();
            let mut reach = Reach::of(&cells, w);
            let (x0, x1, y0, y1) = reach.bounds();
            // Cut by the edge of the map, it may be half a thing.
            let cut = x0 == 0 || y0 == 0 || x1 + 1 == w || y1 + 1 == g.height;
            if cut || x1 - x0 >= BIGGEST || y1 - y0 >= BIGGEST {
                continue;
            }
            loop {
                let mut inside: Vec<usize> = Vec::new();
                for y in y0..=y1 {
                    for x in x0..=x1 {
                        let other = group[y * w + x];
                        if other != usize::MAX
                            && other != id
                            && !taken[other]
                            && !cells.contains(&(y * w + x))
                            && !inside.contains(&other)
                        {
                            inside.push(other);
                        }
                    }
                }
                inside.retain(|&other| groups[other].iter().all(|&i| reach.sides(i % w, i / w) >= 3));
                if inside.is_empty() {
                    break;
                }
                for other in inside {
                    taken[other] = true;
                    cells.extend(groups[other].iter().copied());
                }
                reach = Reach::of(&cells, w);
            }
            let (pw, ph) = (x1 - x0 + 1, y1 - y0 + 1);
            let mut blocks = vec![-1i32; pw * ph];
            for &i in &cells {
                blocks[(i / w - y0) * pw + (i % w - x0)] = i32::from(g.cells[i].unwrap_or_default());
            }
            let kinds: HashSet<i32> = tiles_of(&blocks).into_iter().filter(|&t| t >= 0).collect();
            // All of one tile: a patch of something, which «Rellenar» paints better.
            if kinds.len() < 2 {
                continue;
            }
            let door = kinds.iter().any(|&t| (tiles.door)(t as u16));
            let n = cells.len() as f32;
            if !door && (n / kinds.len() as f32 > PATTERN || n / ((pw * ph) as f32) < FILLS) {
                continue;
            }
            // Next to a tile the map being painted does not have, the thing
            // may go on with tiles of that kind: it only counts if it is also
            // found whole somewhere.
            let beside = |i: usize| {
                let (x, y) = (i % w, i / w);
                (x > 0 && g.cells[i - 1].is_none())
                    || (x + 1 < w && g.cells[i + 1].is_none())
                    || (y > 0 && g.cells[i - w].is_none())
                    || (y + 1 < g.height && g.cells[i + w].is_none())
            };
            let whole = !cells.iter().any(|&i| beside(i));
            let entry = found.entry((pw, tiles_of(&blocks))).or_default();
            *entry.ways.entry(blocks).or_default() += 1;
            entry.whole |= whole;
        }
    }

    let mut out: Vec<Piece> = found
        .into_iter()
        .filter(|(_, f)| f.whole)
        .map(|((width, kinds), f)| {
            let times = f.ways.values().sum();
            // The way the maps have it most often; the same one every run on a tie.
            let blocks = f
                .ways
                .into_iter()
                .max_by(|a, b| a.1.cmp(&b.1).then_with(|| b.0.cmp(&a.0)))
                .map(|(b, _)| b)
                .unwrap_or_default();
            let has = |f: &dyn Fn(u16) -> bool| kinds.iter().any(|&t| t >= 0 && f(t as u16));
            Piece {
                width,
                height: kinds.len() / width,
                door: has(tiles.door),
                local: has(&|t| t >= tiles.first_local),
                times,
                blocks,
                mine: None,
                id: None,
            }
        })
        // Without a door, only what the maps repeat or what belongs to this kind of place.
        .filter(|p| p.door || p.local || p.times >= 2)
        .collect();

    // A piece that is part of another one: the one the maps have less often
    // is the odd one (a house cut by a tree, or a house with its fence).
    let mut odd = vec![false; out.len()];
    for a in 0..out.len() {
        for b in 0..out.len() {
            if a != b && part_of(&out[a], &out[b]) {
                match out[a].times.cmp(&out[b].times) {
                    std::cmp::Ordering::Less => odd[a] = true,
                    std::cmp::Ordering::Greater => odd[b] = true,
                    std::cmp::Ordering::Equal => {}
                }
            }
        }
    }
    let mut keep = odd.iter().map(|o| !o);
    out.retain(|_| keep.next().unwrap_or(true));

    // Buildings first, those of this kind of place before the ones every map
    // has, and the biggest at the top; then by what they are made of, so the
    // order never changes between runs.
    out.sort_by(|a, b| {
        (b.door, b.local, b.width * b.height, b.times)
            .cmp(&(a.door, a.local, a.width * a.height, a.times))
            .then_with(|| a.blocks.cmp(&b.blocks))
    });
    let mut loose = 0;
    out.retain(|p| {
        loose += usize::from(!p.door);
        p.door || loose <= MOST_LOOSE
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const GRASS: u16 = 0x3001;
    const TREE: u16 = 0x0402;
    const DOOR: u16 = 0x3014;

    /// A map drawn with letters: `.` grass, `T` a tree, `D` a door the player
    /// walks into, `?` a tile the map being painted does not have, a small
    /// letter a solid tile of its own (`a` is 0x410, `b` 0x411…) and a digit
    /// a tile of the second tileset (`0` is 0x600).
    fn grid(rows: &[&str]) -> Grid {
        let cells = rows
            .iter()
            .flat_map(|r| r.chars())
            .map(|c| match c {
                '.' => Some(GRASS),
                'T' => Some(TREE),
                'D' => Some(DOOR),
                '?' => None,
                '0'..='9' => Some(0x0400 | (0x200 + c as u16 - '0' as u16)),
                _ => Some(0x0400 | (0x10 + c as u16 - 'a' as u16)),
            })
            .collect();
        Grid { width: rows[0].len(), height: rows.len(), cells }
    }

    fn found(grids: &[Grid]) -> Vec<Piece> {
        find(grids, &Tiles { door: &|t| t == DOOR & TILE, over: &|_| false, first_local: 0x200 })
    }

    /// A wood, so that trees are known to stand next to anything.
    fn wood() -> Grid {
        grid(&["........", ".T.T.T..", "........", "..T.T.T.", "........", ".T.T.T..", "........"])
    }

    #[test]
    fn finds_a_house_whatever_stands_beside_it() {
        let maps = [
            grid(&[".......", ".abc.T.", ".dDe...", "......."]),
            grid(&["......", ".Tabc.", "..dDe.", "..T...", "......"]),
            grid(&["........", "..abcT..", ".TdDe...", "........"]),
            wood(),
        ];
        let house = Piece {
            width: 3,
            height: 2,
            blocks: vec![0x410, 0x411, 0x412, 0x413, i32::from(DOOR), 0x414],
            door: true,
            local: false,
            times: 3,
            mine: None,
            id: None,
        };
        assert_eq!(found(&maps), [house]);
    }

    #[test]
    fn keeps_the_shape_and_the_way_the_maps_have_it() {
        // A tower with nothing at its top corners; once its base is one step higher.
        let mut odd = grid(&[".....", "..a..", ".bDc.", "....."]);
        odd.cells[11] = Some(0x1411);
        let maps =
            [grid(&[".....", "..a..", ".bDc.", "....."]), grid(&["......", "...a..", "..bDc.", "......"]), odd, wood()];
        let pieces = found(&maps);
        assert_eq!(pieces.len(), 1);
        assert_eq!((pieces[0].width, pieces[0].height, pieces[0].times), (3, 2, 3));
        // the corners are left to the map, and the base is as high as it is twice out of three
        assert_eq!(pieces[0].blocks, [-1, 0x410, -1, 0x411, i32::from(DOOR), 0x412]);
    }

    #[test]
    fn a_shared_tile_in_the_hollow_of_a_house_is_part_of_it() {
        // Six different houses with the same tile `z` in the middle of the roof:
        // `z` is not found next to any of them often enough, but it is inside them.
        let maps: Vec<Grid> = (0..6u16)
            .map(|n| {
                let t = |k: u16| Some(0x0400 | (0x40 + n * 8 + k));
                let (g, z) = (Some(GRASS), Some(0x0400 | 0x39));
                let door = Some(0x3000 | (0x40 + n * 8 + 7));
                #[rustfmt::skip]
                let cells = vec![
                    g, g,    g,    g,    g,
                    g, t(0), z,    t(1), g,
                    g, t(2), door, t(3), g,
                    g, g,    g,    g,    g,
                ];
                Grid { width: 5, height: 4, cells }
            })
            .collect();
        let door = |t: u16| t >= 0x40 && t % 8 == 7;
        let pieces = find(&maps, &Tiles { door: &door, over: &|_| false, first_local: 0x200 });
        assert_eq!(pieces.len(), 6);
        for p in &pieces {
            assert_eq!((p.width, p.height, p.door, p.times), (3, 2, true, 1));
            assert_eq!(p.blocks[1], 0x0400 | 0x39, "{:x?}", p.blocks);
            assert!(p.blocks.iter().all(|&b| b >= 0));
        }
    }

    #[test]
    fn a_roof_over_the_player_is_part_of_the_house_and_the_ground_is_not() {
        // The top row lets the player walk behind it (collision 0) and is drawn over them.
        let top = |g: &mut Grid, at: usize| {
            g.cells[at] = Some(0x3020);
            g.cells[at + 1] = Some(0x3021);
        };
        let mut a = grid(&["....", ".xy.", ".aD.", "...."]);
        top(&mut a, 5);
        let mut b = grid(&[".....", "..xy.", "..aD.", "....."]);
        top(&mut b, 7);
        let over = |t: u16| t == 0x20 || t == 0x21;
        let pieces = find(&[a, b, wood()], &Tiles { door: &|t| t == DOOR & TILE, over: &over, first_local: 0x200 });
        assert_eq!(pieces.len(), 1);
        assert_eq!(pieces[0].blocks, [0x3020, 0x3021, 0x410, i32::from(DOOR)]);
    }

    #[test]
    fn half_a_thing_is_not_offered() {
        // Cut by the edge of the map, and with a corner drawn with a tile the map does not have.
        let maps = [grid(&["abc...", "dDe...", "......"]), grid(&[".....", ".?bc.", ".dDe.", "....."]), wood()];
        assert_eq!(found(&maps), []);
        // …unless it is also found whole: then it is the same house, three times
        let whole = grid(&[".....", ".abc.", ".dDe.", "....."]);
        let again = grid(&["......", "..abc.", "..dDe.", "......"]);
        let maps = [whole, again, grid(&[".....", ".abc?", ".dDe.", "....."]), wood()];
        let pieces = found(&maps);
        assert_eq!((pieces.len(), pieces[0].times), (1, 3));
    }

    #[test]
    fn the_odd_one_goes_when_a_piece_is_part_of_another() {
        // Three houses, and a fourth with a statue of its own against its wall.
        let plain = |shift: usize| {
            let pad = ".".repeat(shift);
            grid(&[&format!("{pad}......"), &format!("{pad}..abc."), &format!("{pad}..dDe."), &format!("{pad}......")])
        };
        let maps = [plain(0), plain(1), plain(2), grid(&["......", ".xabc.", "..dDe.", "......"]), wood()];
        let pieces = found(&maps);
        assert_eq!(pieces.len(), 1, "{pieces:?}");
        assert_eq!((pieces[0].width, pieces[0].times), (3, 3));
    }

    #[test]
    fn without_a_door_only_what_repeats_or_belongs_to_the_place() {
        let maps = [
            // a rock of two tiles twice, a statue once, a fountain of the place once
            grid(&["..........", ".ab..ab...", "..........", "...fg.....", "..........", ".01.......", ".........."]),
            // a fence is a pattern, a wood is a patch
            grid(&["..........", ".hihihihi.", "..........", ".TTTT.....", ".TTTT.....", ".........."]),
            wood(),
        ];
        let pieces = found(&maps);
        let seen: Vec<(Vec<i32>, bool, u32)> = pieces.into_iter().map(|p| (p.blocks, p.local, p.times)).collect();
        // the one of the place first
        assert_eq!(seen, [(vec![0x600, 0x601], true, 1), (vec![0x410, 0x411], false, 2)]);
    }

    #[test]
    fn says_what_is_part_of_what() {
        let piece = |width: usize, blocks: &[i32]| Piece {
            width,
            height: blocks.len() / width,
            blocks: blocks.to_vec(),
            door: false,
            local: false,
            times: 1,
            mine: None,
            id: None,
        };
        let house = piece(3, &[1, 2, 3, 4, 5, 6]);
        assert!(part_of(&piece(2, &[2, 3, 5, 6]), &house));
        assert!(part_of(&piece(3, &[-1, 2, 3, 4, 5, 6]), &house));
        // collision and elevation do not count
        assert!(part_of(&piece(2, &[0x3002, 0x0403]), &house));
        assert!(!part_of(&piece(2, &[2, 3, 6, 5]), &house));
        assert!(!part_of(&house, &house));
        assert!(!part_of(&house, &piece(2, &[2, 3, 5, 6])));
    }
}
