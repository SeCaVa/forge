//! The big pictures of the films are walls of squares of 8×8 points: a file with every different square, and maps that
//! say which one goes where, seen in a mirror or not, and with which list of colours. Only so many different squares
//! fit, so the same one is never kept twice.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap, HashMap, HashSet};

/// Points of a side of a square.
pub(super) const SIDE: usize = 8;
/// The number of a square in a map, and what goes after it.
const TILE: u16 = 0x3FF;
const FLIP: u16 = 10;
const LIST: u16 = 12;

pub(super) type Points = [u8; SIDE * SIDE];

/// What is seen in one place of a map.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(super) struct Look {
    /// Colours of its list, or of all of them if there is a single one of 256. 0 is see-through.
    pub points: Points,
    pub list: u8,
}

impl Look {
    /// One with nothing drawn is the same whatever its list.
    pub(super) fn new(points: Points, list: u8) -> Look {
        Look { points, list: if points == [0; SIDE * SIDE] { 0 } else { list } }
    }
}

/// How a square is turned: 1, from side to side; 2, upside down; 3, both.
pub(super) fn turned(points: &Points, how: u16) -> Points {
    let at = |i: usize| {
        let (x, y) = (i % SIDE, i / SIDE);
        let x = if how & 1 != 0 { SIDE - 1 - x } else { x };
        (if how & 2 != 0 { SIDE - 1 - y } else { y }) * SIDE + x
    };
    std::array::from_fn(|i| points[at(i)])
}

/// What a place of a map shows, with these squares. `deep`: the maps with a single list of 256 only have the number.
/// Past the edge of the screen there are some whose square is not there: nothing is drawn.
pub(super) fn seen(squares: &[Points], entry: u16, deep: bool) -> Look {
    let points = squares.get(number(entry, deep)).copied().unwrap_or([0; SIDE * SIDE]);
    if deep {
        Look::new(points, 0)
    } else {
        Look::new(turned(&points, entry >> FLIP & 3), (entry >> LIST) as u8)
    }
}

/// The number of the square of a place of a map.
pub(super) fn number(entry: u16, deep: bool) -> usize {
    if deep {
        entry as usize
    } else {
        (entry & TILE) as usize
    }
}

/// A picture and its maps: as the game came with them, and how they have to look.
pub(super) struct Wall {
    /// The squares of the game.
    pub squares: Vec<Points>,
    /// How many there are in a row of the file: it is always made of whole rows.
    pub across: usize,
    /// How many fit.
    pub most: usize,
    pub deep: bool,
    /// The ones that have to stay where they are, because the code or another screen use them.
    pub keep: HashSet<usize>,
    /// Numbers that no square can have: the game has something else of its own there. From one to before another.
    pub held: Vec<[usize; 2]>,
    /// Every place of every map, with what the game has there.
    pub entries: Vec<u16>,
    /// What has to be seen in each.
    pub wanted: Vec<Look>,
}

/// How to have it: the squares that change, how many there are now, and what goes in each place.
#[derive(Debug, PartialEq)]
pub(super) struct Built {
    pub new: BTreeMap<usize, Look>,
    pub count: usize,
    pub entries: Vec<u16>,
}

/// Where each square that there is can be found, turned in any way.
struct Index {
    at: HashMap<Points, u16>,
    deep: bool,
}

impl Index {
    fn add(&mut self, n: usize, points: &Points) {
        for how in 0..if self.deep { 1 } else { 4 } {
            self.at.entry(turned(points, how)).or_insert(n as u16 | how << FLIP);
        }
    }

    /// What goes in a map to see that.
    fn entry(&self, look: &Look) -> Option<u16> {
        let list = if self.deep { 0 } else { (look.list as u16) << LIST };
        self.at.get(&look.points).map(|at| at | list)
    }
}

impl Wall {
    fn index(&self) -> Index {
        Index { at: HashMap::new(), deep: self.deep }
    }

    /// The numbers a square can have, with whole rows.
    fn room(&self) -> impl Iterator<Item = usize> + '_ {
        let last = (self.most - self.most % self.across).max(self.squares.len());
        (0..last).filter(|n| !self.held.iter().any(|[from, to]| (from..to).contains(&n)))
    }

    /// How many different squares it takes, and how many fit.
    pub(super) fn needed(&self) -> (usize, usize) {
        let mut index = self.index();
        self.keep.iter().filter_map(|&n| Some((n, self.squares.get(n)?))).for_each(|(n, p)| index.add(n, p));
        let mut count = self.keep.len();
        for look in &self.wanted {
            if index.entry(look).is_none() {
                index.add(0, &look.points);
                count += 1;
            }
        }
        (count, self.room().count())
    }

    /// The squares and the maps. What looks as the game had it stays as the game has it, and what does not goes where
    /// nobody uses a square any more, or after the last one. If it does not fit like that, everything is put again.
    pub(super) fn build(&self) -> Option<Built> {
        let same = |i: usize| seen(&self.squares, self.entries[i], self.deep) == self.wanted[i];
        self.put(same).or_else(|| self.put(|_| false))
    }

    fn put(&self, same: impl Fn(usize) -> bool) -> Option<Built> {
        let mut used = self.keep.clone();
        let mut entries = self.entries.clone();
        let mut left: Vec<usize> = Vec::new();
        for i in 0..entries.len() {
            if same(i) {
                used.insert(number(entries[i], self.deep));
            } else {
                left.push(i);
            }
        }
        let mut index = self.index();
        // In order, so that the same project always gives the same files.
        for (n, points) in self.squares.iter().enumerate().filter(|(n, _)| used.contains(n)) {
            index.add(n, points);
        }
        // A square of the game that nobody uses any more may be the one that is wanted.
        let mut idle = self.index();
        for (n, points) in self.squares.iter().enumerate().filter(|(n, _)| !used.contains(n)) {
            idle.add(n, points);
        }
        left.retain(|&i| {
            let look = &self.wanted[i];
            let there = index.entry(look).or_else(|| {
                let entry = idle.entry(look)?;
                let n = number(entry, self.deep);
                used.insert(n);
                index.add(n, &self.squares[n]);
                Some(entry)
            });
            entries[i] = there.unwrap_or(entries[i]);
            there.is_none()
        });
        let (mut new, mut free) = (BTreeMap::new(), self.room());
        for i in left {
            let look = self.wanted[i];
            if index.entry(&look).is_none() {
                let n = free.find(|n| !used.contains(n))?;
                index.add(n, &look.points);
                new.insert(n, look);
            }
            entries[i] = index.entry(&look)?;
        }
        let last = new.keys().last().map_or(0, |n| n + 1);
        let count = last.div_ceil(self.across) * self.across;
        Some(Built { new, count: count.max(self.squares.len()), entries })
    }
}

/// How different two squares are, as they are seen. Gives up when it is already as much as `most`.
fn apart(a: &Points, b: &Points, far: &[Vec<u32>], most: u32) -> u32 {
    let mut sum = 0;
    for (a, b) in a.chunks_exact(SIDE).zip(b.chunks_exact(SIDE)) {
        sum += a.iter().zip(b).map(|(&a, &b)| far[a as usize][b as usize]).sum::<u32>();
        if sum >= most {
            return most;
        }
    }
    sum
}

/// Takes `less` squares away: the ones that look the most like another one become that one. `mine`: the squares that
/// can go, with how many times each is seen; `others`: the ones that stay. The points are colours of `far`, that says
/// how different each two are. Returns what each one that goes becomes.
pub(super) fn simpler(
    mine: &BTreeMap<Points, u32>,
    others: &[Points],
    far: &[Vec<u32>],
    turns: bool,
    less: usize,
) -> HashMap<Points, Points> {
    let all: Vec<&Points> = mine.keys().chain(others).collect();
    let mut seen: Vec<u32> = mine.values().copied().chain(others.iter().map(|_| 0)).collect();
    let hows = if turns { 4 } else { 1 };
    let mut gone: Vec<Option<(usize, u16)>> = vec![None; all.len()];
    let nearest = |a: usize, gone: &[Option<(usize, u16)>]| {
        let mut best: Option<(u32, usize, u16)> = None;
        let ways: Vec<Points> = (0..hows).map(|how| turned(all[a], how)).collect();
        for b in (0..all.len()).filter(|&b| b != a && gone[b].is_none()) {
            for (how, way) in ways.iter().enumerate() {
                let most = best.map_or(u32::MAX, |b| b.0);
                let d = apart(way, all[b], far, most);
                if d < most {
                    best = Some((d, b, how as u16));
                }
            }
        }
        best
    };
    let mut next: BinaryHeap<Reverse<(u64, usize, usize, u16, u32)>> = BinaryHeap::new();
    let add = |next: &mut BinaryHeap<_>, a: usize, seen: &[u32], gone: &[Option<(usize, u16)>]| {
        if let Some((d, b, how)) = nearest(a, gone) {
            next.push(Reverse((d as u64 * seen[a] as u64, a, b, how, seen[a])));
        }
    };
    (0..mine.len()).for_each(|a| add(&mut next, a, &seen, &gone));
    let mut left = less;
    while left > 0 {
        let Some(Reverse((_, a, b, how, times))) = next.pop() else { break };
        if gone[a].is_some() {
            continue;
        }
        if gone[b].is_some() || times != seen[a] {
            add(&mut next, a, &seen, &gone);
            continue;
        }
        gone[a] = Some((b, how));
        seen[b] += seen[a];
        left -= 1;
    }
    let mut out = HashMap::new();
    for a in (0..mine.len()).filter(|&a| gone[a].is_some()) {
        // Turning is its own way back, and one after another in any order.
        let (mut at, mut how) = (a, 0);
        while let Some((b, more)) = gone[at] {
            (at, how) = (b, how ^ more);
        }
        out.insert(*all[a], turned(all[at], how));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(k: u8) -> Points {
        std::array::from_fn(|i| if i < k as usize { 1 + (k + i as u8) % 15 } else { 0 })
    }

    fn wall(count: usize, places: &[u16], most: usize) -> Wall {
        let squares: Vec<Points> = (0..count).map(|k| square(k as u8)).collect();
        let wanted = places.iter().map(|&e| seen(&squares, e, false)).collect();
        let (keep, held) = ([0].into(), Vec::new());
        Wall { squares, across: 2, most, deep: false, keep, held, entries: places.to_vec(), wanted }
    }

    fn shown(wall: &Wall, built: &Built) -> Vec<Look> {
        let mut squares = wall.squares.clone();
        squares.resize(built.count, [0; 64]);
        built.new.iter().for_each(|(&n, look)| squares[n] = look.points);
        built.entries.iter().map(|&e| seen(&squares, e, wall.deep)).collect()
    }

    #[test]
    fn what_does_not_change_stays_where_it_was() {
        // the square 5 is seen in two places, one of them in a mirror; nobody uses 6 and 7
        let first = [1, 2 | 1 << 12, 3, 4, 5, 5 | 1 << 10, 0];
        let mut w = wall(8, &first, 12);
        assert_eq!(w.build().unwrap(), Built { new: BTreeMap::new(), count: 8, entries: first.to_vec() });
        // one of the game that nobody used, and one that there is, turned
        w.wanted[0] = Look::new(turned(&square(6), 2), 3);
        w.wanted[1] = Look::new(square(3), 0);
        let built = w.build().unwrap();
        assert_eq!(built.entries[..3], [6 | 2 << 10 | 3 << 12, 3, 3]);
        assert!(built.new.is_empty() && shown(&w, &built) == w.wanted);
        // new ones take the place of the ones nobody uses, and then go after the last, a whole row at a time
        for (i, k) in [(0, 40), (1, 41), (2, 42), (3, 43), (4, 44), (6, 45)] {
            w.wanted[i] = Look::new(square(k), 1);
        }
        let built = w.build().unwrap();
        assert_eq!(built.entries[5], first[5]);
        assert_eq!(built.new.keys().copied().collect::<Vec<_>>(), [1, 2, 3, 4, 6, 7]);
        assert_eq!((built.count, shown(&w, &built)), (8, w.wanted.clone()));
        w.entries.extend([1, 2, 3]);
        w.wanted.extend([50, 51, 52].map(|k| Look::new(square(k), 0)));
        let built = w.build().unwrap();
        assert_eq!((built.count, shown(&w, &built)), (12, w.wanted.clone()));
        assert_eq!(w.needed(), (11, 12));
        // with something else of the game after the last one, they go on behind it
        (w.most, w.held) = (16, vec![[8, 11]]);
        let built = w.build().unwrap();
        assert_eq!(built.new.keys().copied().collect::<Vec<_>>(), [1, 2, 3, 4, 6, 7, 11, 12, 13]);
        assert_eq!((built.count, w.needed(), shown(&w, &built)), (14, (11, 13), w.wanted.clone()));
    }

    #[test]
    fn everything_is_put_again_when_it_does_not_fit() {
        // the game has the same square twice, and only that makes room for another one
        let mut w = wall(4, &[1, 2, 3], 4);
        w.squares[3] = turned(&w.squares[2], 1);
        w.entries.push(0);
        w.wanted = vec![
            Look::new(square(1), 0),
            Look::new(square(2), 0),
            Look::new(turned(&square(2), 1), 0),
            Look::new(square(9), 0),
        ];
        assert_eq!(w.needed(), (4, 4));
        let built = w.build().unwrap();
        assert_eq!((built.count, shown(&w, &built)), (4, w.wanted.clone()));
        w.entries.push(0);
        w.wanted.push(Look::new(square(10), 0));
        assert_eq!(w.needed(), (5, 4));
        assert_eq!(w.build(), None);
    }

    #[test]
    fn the_most_alike_become_one() {
        // colours that are farther the more their numbers are apart
        let far: Vec<Vec<u32>> = (0..16u32).map(|a| (0..16u32).map(|b| a.abs_diff(b).pow(2)).collect()).collect();
        let flat = |c: u8| -> Points { [c; 64] };
        let mut odd = flat(9);
        odd[0] = 10;
        let mine: BTreeMap<Points, u32> = [(flat(9), 5), (odd, 1), (flat(2), 1), (flat(14), 1)].into();
        let one = simpler(&mine, &[], &far, true, 1);
        assert_eq!(one, [(odd, flat(9))].into());
        // one that is somewhere else too stays, and the rest go to it if it is near
        let two = simpler(&mine, &[flat(3)], &far, true, 2);
        assert_eq!(two, [(odd, flat(9)), (flat(2), flat(3))].into());
        // seen in a mirror it is the same one
        let half: Points = std::array::from_fn(|i| if i % 8 < 4 { 1 } else { 15 });
        let mut other = turned(&half, 1);
        other[0] = 14;
        let mine: BTreeMap<Points, u32> = [(half, 3), (other, 1)].into();
        assert_eq!(simpler(&mine, &[], &far, true, 1), [(other, turned(&half, 1))].into());
        assert_eq!(simpler(&mine, &[], &far, true, 9).len(), 1);
    }
}
