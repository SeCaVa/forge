//! Changing a piece made from an image of the person's, or taking it away.
//!
//! A piece is in two places: written down with the others of its set, and in the maps it has been painted on, which
//! only have the number of each square. So it is first looked for in every drawing made with the set, copy by copy,
//! and then the two change together. What is under each copy stays: a tree that goes from a beach leaves sand.

use super::family::Drawing;
use super::*;
use std::borrow::Borrow;
use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::rc::Rc;

/// A copy of a piece on a drawing. Part of it can be out of the map, or have something else painted over.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Spot {
    /// The square of its first corner, which can be out of the map.
    x: i32,
    y: i32,
    /// The squares of the piece that are there, by their place in it.
    seen: Vec<usize>,
}

fn number(block: i32) -> Option<u16> {
    (block >= 0).then_some((block & 0x3FF) as u16)
}

/// Where a square of a drawing is, if it is one.
fn at(width: usize, len: usize, x: i32, y: i32) -> Option<usize> {
    let (x, y) = (usize::try_from(x).ok()?, usize::try_from(y).ok()?);
    (x < width && y * width + x < len).then_some(y * width + x)
}

/// The copies of `pieces[which]` on a drawing. Two pieces can have a square that is the same, so all of them are
/// looked for: what is of another piece stays its own.
fn spots<K: Borrow<Kept>>(blocks: &[u16], width: usize, pieces: &[K], which: usize) -> Vec<Spot> {
    /// A square that a piece has more times than this says nothing of where the piece begins.
    const REPEATED: usize = 8;
    let mut left: Vec<Option<u16>> = blocks.iter().map(|b| Some(b & 0x3FF)).collect();
    let wanted: BTreeSet<u16> = pieces[which].borrow().blocks.iter().filter_map(|&b| number(b)).collect();
    if width == 0 || !blocks.iter().any(|b| wanted.contains(&(b & 0x3FF))) {
        return Vec::new();
    }
    let len = blocks.len();
    let mut found = Vec::new();
    // The squares of a copy of `piece` with its corner there that no other copy has taken.
    let there = |left: &[Option<u16>], piece: &Kept, x: i32, y: i32| -> Vec<usize> {
        let w = piece.width.max(1);
        let cells = piece.blocks.iter().enumerate().filter_map(|(i, &b)| Some((i, number(b)?)));
        cells
            .filter(|&(i, n)| {
                at(width, len, x + (i % w) as i32, y + (i / w) as i32).is_some_and(|k| left[k] == Some(n))
            })
            .map(|(i, _)| i)
            .collect()
    };
    let mut take = |left: &mut [Option<u16>], p: usize, x: i32, y: i32, seen: Vec<usize>| {
        let w = pieces[p].borrow().width.max(1);
        for k in seen.iter().filter_map(|&i| at(width, len, x + (i % w) as i32, y + (i / w) as i32)) {
            left[k] = None;
        }
        if p == which {
            found.push(Spot { x, y, seen });
        }
    };

    // First the whole ones, the biggest pieces before: a wood has in it the tree that is also a piece.
    let size = |p: &Kept| p.blocks.iter().filter(|&&b| b >= 0).count();
    let mut order: Vec<usize> = (0..pieces.len()).filter(|&p| size(pieces[p].borrow()) > 0).collect();
    order.sort_by_key(|&p| (Reverse(size(pieces[p].borrow())), p));
    let mut starts: HashMap<u16, Vec<(usize, i32, i32)>> = HashMap::new();
    for &p in &order {
        let piece = pieces[p].borrow();
        let w = piece.width.max(1);
        let mut times: BTreeMap<u16, Vec<usize>> = BTreeMap::new();
        for (i, n) in piece.blocks.iter().enumerate().filter_map(|(i, &b)| Some((i, number(b)?))) {
            times.entry(n).or_default().push(i);
        }
        let Some((&mark, places)) = times.iter().min_by_key(|(_, places)| places.len()) else { continue };
        let (mx, my) = ((places[0] % w) as i32, (places[0] / w) as i32);
        for k in 0..len {
            if left[k] != Some(mark) {
                continue;
            }
            let (x, y) = ((k % width) as i32 - mx, (k / width) as i32 - my);
            let seen = there(&left, piece, x, y);
            if seen.len() == size(piece) {
                take(&mut left, p, x, y, seen);
            }
        }
        for (n, places) in times.into_iter().filter(|(_, places)| places.len() <= REPEATED) {
            starts.entry(n).or_default().extend(places.iter().map(|&i| (p, (i % w) as i32, (i / w) as i32)));
        }
    }

    // Then what is left of the others: each square says where its piece would begin, and the place that most
    // squares agree on is the first to be taken.
    let mut votes: HashMap<(usize, i32, i32), usize> = HashMap::new();
    for (k, n) in left.iter().enumerate().filter_map(|(k, n)| Some((k, (*n)?))) {
        for &(p, i, j) in starts.get(&n).into_iter().flatten() {
            *votes.entry((p, (k % width) as i32 - i, (k / width) as i32 - j)).or_default() += 1;
        }
    }
    // On a tie, the piece that lacks less of itself, and then another one: what can be of either stays as it is.
    let key =
        |p: usize, x: i32, y: i32, n: usize| (n, Reverse(size(pieces[p].borrow())), p != which, Reverse((y, x, p)));
    let mut heap: BinaryHeap<_> = votes.into_iter().map(|((p, x, y), n)| key(p, x, y, n)).collect();
    while let Some((n, _, _, Reverse((y, x, p)))) = heap.pop() {
        let seen = there(&left, pieces[p].borrow(), x, y);
        if seen.len() == n {
            take(&mut left, p, x, y, seen);
        } else if !seen.is_empty() {
            heap.push(key(p, x, y, seen.len()));
        }
    }
    // Loose squares of one that repeats itself.
    let of_others: BTreeSet<u16> = pieces
        .iter()
        .enumerate()
        .filter(|(p, _)| *p != which)
        .flat_map(|(_, k)| &k.borrow().blocks)
        .filter_map(|&b| number(b))
        .collect();
    let w = pieces[which].borrow().width.max(1);
    for k in 0..len {
        let Some(n) = left[k].filter(|n| wanted.contains(n) && !of_others.contains(n)) else { continue };
        let Some(i) = pieces[which].borrow().blocks.iter().position(|&b| number(b) == Some(n)) else { continue };
        let (x, y) = ((k % width) as i32 - (i % w) as i32, (k / width) as i32 - (i / w) as i32);
        take(&mut left, which, x, y, vec![i]);
    }
    found.sort_by_key(|s| (s.y, s.x));
    found
}

/// What goes in the place of a piece, and how far its corner is from the one the old piece had.
struct Instead {
    kept: Kept,
    dx: i32,
    dy: i32,
}

/// A piece out of its set, and all there is to know to put another in its place.
pub(super) struct Out {
    /// The set it was in, and its place there.
    pub s: usize,
    pub p: usize,
    old: Kept,
    art: Rc<Art>,
    /// Its copies on each drawing of the family, and the floor each drawing has without it.
    spots: Vec<Vec<Spot>>,
    floors: Vec<u16>,
    /// The floor of the map it was asked for.
    floor: u16,
}

/// Takes a piece out of its set, in memory. The maps still have its numbers: [`Out::swap`] changes them.
pub(super) fn take_out(b: &mut Bench, id: &str) -> Result<Out> {
    let gone = || ForgeError::new("tiles_piece_gone", id.to_string());
    let (s, p) = b.family.find_piece(b.s, id).ok_or_else(gone)?;
    let family = &mut b.family;
    let basic = family.basic();

    let mut spots = Vec::with_capacity(family.drawings.len());
    for d in &family.drawings {
        if d.set != s && basic != Some(s) {
            spots.push(Vec::new());
            continue;
        }
        let here: BTreeSet<usize> = basic.into_iter().chain([d.set]).collect();
        let pieces: Vec<(usize, &Kept)> =
            here.iter().flat_map(|&s| family.sets[s].book.pieces.iter().map(move |k| (s, k))).collect();
        let before = if basic.is_some() && basic != Some(s) { family.sets[0].book.pieces.len() } else { 0 };
        let known: Vec<&Kept> = pieces.iter().map(|(_, k)| *k).collect();
        let things: Vec<u16> = d.blocks.iter().map(|&b| family.thing(d.set, b)).collect();
        spots.push(self::spots(&things, d.width, &known, before + p));
    }

    // The floor each drawing has without it. What goes around a map takes the map's.
    let old = family.sets[s].book.pieces[p].clone();
    let numbers: BTreeSet<u16> = old.blocks.iter().filter_map(|&b| number(b)).collect();
    let mut floors = Vec::with_capacity(family.drawings.len());
    let mut floor = None;
    for (d, spots) in family.drawings.iter().zip(&spots) {
        if !d.layouts.is_empty() {
            let taken: BTreeSet<usize> =
                spots.iter().flat_map(|s| copy_squares(d.width, d.blocks.len(), &old, s)).collect();
            let rest = d.blocks.iter().enumerate().filter(|(k, _)| !taken.contains(k)).map(|(_, &b)| b);
            let ground = rest.filter(|&b| !numbers.contains(&(b & 0x3FF)) && family.is_ground(d.set, b));
            floor = map::most_used(ground).map(|(b, _)| b);
        }
        floors.push(floor);
    }
    let art = family.sets[s].art.remove(p);
    family.sets[s].book.pieces.remove(p);
    family.touch(s);

    let here = b.place.as_ref().and_then(|p| p.layout["blockdata_filepath"].as_str());
    let here = here.and_then(|rel| b.family.drawings.iter().position(|d| d.rel == rel)).and_then(|d| floors[d]);
    let mut other = Some(b.floor).filter(|f| !numbers.contains(&(f & 0x3FF)) && *f != BLANK);
    if here.is_none() || floors.iter().any(Option::is_none) {
        other = other.or_else(|| b.basic_floor.filter(|f| !numbers.contains(&(f & 0x3FF))));
        other = other.or_else(|| b.family.default_floor(b.s));
    }
    let other = other.unwrap_or(BLANK);
    let floor = here.unwrap_or(other);
    b.floor = floor;
    let floors = floors.into_iter().map(|f| f.unwrap_or(other)).collect();
    // What had it as its floor stands on the map's from now on, until something takes its place.
    let out = Out { s, p, old, art, spots, floors, floor };
    Ok(out)
}

/// The squares of a drawing that a copy has.
fn copy_squares(width: usize, len: usize, piece: &Kept, s: &Spot) -> Vec<usize> {
    let w = piece.width.max(1);
    s.seen.iter().filter_map(|&i| at(width, len, s.x + (i % w) as i32, s.y + (i / w) as i32)).collect()
}

impl Out {
    /// The floor of what comes in its place: the one it had, if it is still there.
    pub(super) fn floor(&self, b: &Bench) -> u16 {
        let stays = match b.family.is(b.s, self.old.floor) {
            Some((_, Is::Floor)) => self.old.floor == BLANK && self.floor == BLANK,
            _ => self.art.has_gaps() && !self.old.blocks.iter().any(|&b| number(b) == Some(self.old.floor & 0x3FF)),
        };
        if stays {
            self.old.floor
        } else {
            self.floor
        }
    }

    /// How far the corner of the piece that takes its place is from its own: none if they are of the same size.
    /// The door stays where it was, or else the bottom, centred. `cuts`: how each one was cut from the same image.
    fn shift(&self, new: &Kept, cuts: Option<[(usize, usize); 2]>) -> (i32, i32) {
        let old = &self.old;
        let size = |v: usize| v as i32;
        if (old.width, old.height) == (new.width, new.height) {
            return (0, 0);
        }
        if let Some([was, now]) = cuts {
            return (size(now.0) - size(was.0), size(now.1) - size(was.1));
        }
        if let (Some(a), Some(b)) = (old.door_at, new.door_at) {
            return (size(a % old.width) - size(b % new.width), size(a / old.width) - size(b / new.width));
        }
        ((size(old.width) - size(new.width)).div_euclid(2), size(old.height) - size(new.height))
    }

    /// The square the old piece had where the new one has `cell`.
    fn was_at(&self, new: &Kept, (dx, dy): (i32, i32), cell: usize) -> Option<usize> {
        let (x, y) = ((cell % new.width) as i32 + dx, (cell / new.width) as i32 + dy);
        at(self.old.width, self.old.blocks.len(), x, y).filter(|&o| self.old.blocks[o] >= 0)
    }

    /// Changes the copies on every drawing. A copy that is whole is whole again, even if it is bigger now; of one that
    /// has something over it, or is cut, only what was seen changes. `None` if there is no room for it on all the
    /// grounds it stands on.
    fn swap(&self, family: &mut Family, new: Option<&Instead>) -> Option<()> {
        let old = &self.old;
        let (w, whole) = (old.width.max(1), old.blocks.iter().filter(|&&b| b >= 0).count());
        self.reground(family, new);
        for (n, spots) in self.spots.iter().enumerate().filter(|(_, spots)| !spots.is_empty()) {
            let (width, len, set) = (family.drawings[n].width, family.drawings[n].blocks.len(), family.drawings[n].set);
            for spot in spots {
                for &i in &spot.seen {
                    let Some(k) = at(width, len, spot.x + (i % w) as i32, spot.y + (i / w) as i32) else { continue };
                    // What was seen through it is what is left, or the floor of the map.
                    let under = match family.is(set, family.drawings[n].blocks[k]) {
                        Some((of, Is::Mix(m))) => Some(family.sets[of].book.mixes[m].under),
                        _ => Some(old.floor).filter(|_| self.art.gap_at(i) && old.floor != BLANK),
                    };
                    let numbers = |b: u16| old.blocks.iter().any(|&o| number(o) == Some(b & 0x3FF));
                    let left = under.filter(|&u| !numbers(u) && family.stays_under(set, u) == Some(u));
                    family.drawings[n].blocks[k] = left.unwrap_or(self.floors[n]);
                }
            }
            family.drawings[n].changed = true;
            let Some(new) = new else { continue };
            for spot in spots {
                for (i, &b) in new.kept.blocks.iter().enumerate().filter(|(_, &b)| b >= 0) {
                    let was = self.was_at(&new.kept, (new.dx, new.dy), i);
                    if !was.map_or(spot.seen.len() == whole, |o| spot.seen.contains(&o)) {
                        continue;
                    }
                    let nw = new.kept.width;
                    let (x, y) = ((i % nw) as i32 + new.dx, (i / nw) as i32 + new.dy);
                    if let Some(k) = at(width, len, spot.x + x, spot.y + y) {
                        let under = family.drawings[n].blocks[k];
                        family.drawings[n].blocks[k] = family.put(set, b as u16, Some(under))?;
                    }
                }
            }
        }
        Some(())
    }

    /// What has the piece under it, because it is a ground, takes the one there is now in its place.
    fn reground(&self, family: &mut Family, new: Option<&Instead>) {
        let mut to: HashMap<u16, u16> = HashMap::new();
        for (o, n) in self.old.blocks.iter().enumerate().filter_map(|(o, &b)| Some((o, number(b)?))) {
            let now = new.and_then(|new| {
                let cell =
                    (0..new.kept.blocks.len()).find(|&i| self.was_at(&new.kept, (new.dx, new.dy), i) == Some(o))?;
                Some(new.kept.blocks[cell] as u16).filter(|_| new.kept.blocks[cell] >= 0)
            });
            to.entry(n).or_insert(now.unwrap_or(self.floor));
        }
        for s in 0..family.sets.len() {
            let mut any = false;
            let basic = family.sets[s].names.basic;
            let mut now = |b: &mut u16| {
                let Some(&new) = to.get(&(*b & 0x3FF)).filter(|new| **new != *b) else { return };
                // The basic set is for others too: it cannot stand on what only one of them has.
                *b = if basic && (new & 0x3FF) as usize >= family.limits.metatiles { BLANK } else { new };
                any = true;
            };
            let book = &mut family.sets[s].book;
            now(&mut book.floor);
            book.pieces
                .iter_mut()
                .filter(|k| !k.blocks.iter().any(|&b| number(b) == Some(k.floor & 0x3FF)))
                .for_each(|k| now(&mut k.floor));
            book.mixes.iter_mut().for_each(|m| now(&mut m.under));
            if any {
                family.touch(s);
            }
        }
    }

    /// The ways to other maps on the door of a copy of the piece, and where each one is, or would be if the door was
    /// `to` squares from the corner of the copy.
    fn linked(&self, c: &Ctx, drawings: &[Drawing], to: Option<(i32, i32)>) -> Result<Vec<Linked>> {
        let old = &self.old;
        let Some(door) = old.door_at else { return Ok(Vec::new()) };
        let was = ((door % old.width) as i32, (door / old.width) as i32);
        let to = to.unwrap_or(was);
        let mut out = Vec::new();
        for m in map::list(c.host, c.root)? {
            let here = |(d, spots): &(&Drawing, &Vec<Spot>)| d.layouts.contains(&m.layout) && !spots.is_empty();
            let Some((d, spots)) = drawings.iter().zip(&self.spots).find(here) else { continue };
            let json = c.json(&format!("data/maps/{}/map.json", m.name))?;
            let ways: Vec<Way> = json["warp_events"]
                .as_array()
                .into_iter()
                .flatten()
                .enumerate()
                .filter_map(|(n, e)| {
                    let here = (e["x"].as_i64()? as i32, e["y"].as_i64()? as i32);
                    let s = spots.iter().find(|s| s.seen.contains(&door) && (s.x + was.0, s.y + was.1) == here)?;
                    let (x, y) = (s.x + to.0, s.y + to.1);
                    Some(Way { at: n, x, y, block: d.blocks[at(d.width, d.blocks.len(), x, y)?], set: d.set })
                })
                .collect();
            if !ways.is_empty() {
                out.push(Linked { map: m.name, json, ways });
            }
        }
        Ok(out)
    }
}

/// A map with ways to other maps on the doors of a piece.
struct Linked {
    map: String,
    json: Value,
    ways: Vec<Way>,
}

struct Way {
    /// Its place in the map's list.
    at: usize,
    x: i32,
    y: i32,
    /// What the map has there, and the set it is drawn with.
    block: u16,
    set: usize,
}

/// A map where a piece is painted.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Used {
    pub map: String,
    /// How many copies of it there are, whole or not.
    pub times: usize,
}

/// A piece of the person's as it is now.
#[derive(Debug, Clone, Serialize)]
pub struct Mine {
    pub name: String,
    pub width: usize,
    pub height: usize,
    /// The image it was made from, as it was given. None if its file is not there any more.
    #[serde(rename = "imagen", serialize_with = "maybe_url")]
    pub image: Option<Vec<u8>>,
    /// The answers it was made with.
    pub no_background: bool,
    pub walk: Vec<u8>,
    pub door: Option<usize>,
    #[serde(rename = "hace")]
    pub does: Vec<String>,
    #[serde(rename = "posturas")]
    pub poses: usize,
    #[serde(rename = "fotogramas")]
    pub every: usize,
    #[serde(rename = "entera")]
    pub whole: bool,
    #[serde(rename = "comun")]
    pub common: bool,
    #[serde(rename = "terreno")]
    pub terrain: Option<Terrain>,
    #[serde(rename = "clave")]
    pub key: Option<String>,
    /// The maps where it is painted.
    pub maps: Vec<Used>,
    /// Ways to another map that are on its door.
    pub doors: usize,
}

pub(super) fn maybe_url<S: serde::Serializer>(image: &Option<Vec<u8>>, s: S) -> std::result::Result<S::Ok, S::Error> {
    match image {
        Some(png) => crate::picture::as_url(png, s),
        None => s.serialize_none(),
    }
}

/// Whether a piece was made without the background of its image. What was made before this was written down is known
/// by its shape.
pub(super) fn without_background(k: &Kept, image: &[u8]) -> bool {
    k.no_background.unwrap_or_else(|| {
        let shape = |no_background: bool| {
            let cut = image::cut(&picture(image).ok()?, 1, no_background, false).ok()?;
            let some = |x: usize, y: usize| {
                (0..256).any(|i| cut.poses[0][(y * 16 + i / 16) * cut.width * 16 + x * 16 + i % 16].is_some())
            };
            let cells: Vec<bool> = (0..cut.width * cut.height).map(|i| some(i % cut.width, i / cut.width)).collect();
            Some(cut.width == k.width && cells.iter().copied().eq(k.blocks.iter().map(|&b| b >= 0)))
        };
        picture(image).is_ok_and(|pic| image::plain_background(&pic))
            && shape(true) == Some(true)
            && shape(false) != Some(true)
    })
}

/// A piece as it is, to change it or take it away: `id` is [`Piece::id`].
pub fn piece(host: &Host, root: &str, map: &str, id: &str) -> Result<Mine> {
    let c = Ctx { host, root };
    let mut b = bench(&c, map)?;
    let out = take_out(&mut b, id)?;
    let old = &out.old;
    let mut maps = Vec::new();
    for m in map::list(host, root)? {
        let copies = |(d, spots): (&Drawing, &Vec<Spot>)| if d.layouts.contains(&m.layout) { spots.len() } else { 0 };
        let times = b.family.drawings.iter().zip(&out.spots).map(copies).sum();
        if times > 0 {
            maps.push(Used { map: m.name, times });
        }
    }
    let doors = out.linked(&c, &b.family.drawings, None)?.iter().map(|l| l.ways.len()).sum();
    Ok(Mine {
        name: old.name.clone(),
        width: old.width,
        height: old.height,
        no_background: old.no_background.unwrap_or(false),
        image: c.read(&old.image).ok(),
        walk: old.walk.clone(),
        door: old.door_at,
        does: old.does.clone(),
        poses: old.poses(),
        every: old.every,
        whole: old.whole,
        common: b.family.sets[out.s].names.basic,
        terrain: old.terrain.clone(),
        key: old.key.clone(),
        maps,
        doors,
    })
}

/// Gives a piece another name.
pub fn rename(host: &Host, root: &str, map: &str, id: &str, name: &str) -> Result<()> {
    fs::together(host, root, || {
        let c = Ctx { host, root };
        let mut b = bench(&c, map)?;
        let gone = || ForgeError::new("tiles_piece_gone", id.to_string());
        let (s, p) = b.family.find_piece(b.s, id).ok_or_else(gone)?;
        b.family.sets[s].book.pieces[p].name = said(name)?;
        b.family.changed.insert(s);
        b.family.write(&c)
    })
}

/// Takes a piece away: from the list, from its set and from the maps where it was painted, which are left with what
/// was under it. The image the person gave stays in the project.
pub fn remove(host: &Host, root: &str, map: &str, id: &str) -> Result<()> {
    fs::together(host, root, || {
        let c = Ctx { host, root };
        let mut b = bench(&c, map)?;
        let out = take_out(&mut b, id)?;
        // With nothing to put, there is always room.
        let _ = out.swap(&mut b.family, None);
        b.family.write(&c)
    })
}

/// Makes a piece again from another image, or from the same one with other answers. It changes also where it is
/// already painted, with the ways to other maps on its door.
#[allow(clippy::too_many_arguments)]
pub fn change(
    host: &Host,
    root: &str,
    map: &str,
    id: &str,
    image: &[u8],
    name: &str,
    no_background: bool,
    look: &Look,
) -> Result<Piece> {
    fs::together(host, root, || {
        let c = Ctx { host, root };
        let mut b = bench(&c, map)?;
        let out = take_out(&mut b, id)?;
        let floor = match &look.floor {
            Some(id) => b.family.ground_named(b.s, id).ok_or_else(|| ForgeError::new("tiles_piece_gone", id))?,
            None => out.floor(&b),
        };
        let (cut, mut kept) = drafted(image, name, no_background, look, floor)?;
        kept.key = kept.key.or_else(|| out.old.key.clone());
        let same = c.read(&out.old.image).ok().as_deref() == Some(image);
        let before = || {
            let pic = picture(image).ok()?;
            image::cut(&pic, out.old.poses(), out.old.no_background?, out.old.whole).ok()?.from
        };
        let cuts = if same { before().zip(cut.from).map(|(a, b)| [a, b]) } else { None };
        let (dx, dy) = out.shift(&kept, cuts);
        // Its squares keep their number: the maps have them, and so do the things that stand on it.
        let of_others: BTreeSet<u16> =
            b.family.sets[out.s].book.pieces.iter().flat_map(|k| &k.blocks).filter_map(|&b| number(b)).collect();
        let mut given = BTreeSet::new();
        let keep: Vec<Option<u16>> = (0..kept.width * kept.height)
            .map(|cell| number(out.old.blocks[out.was_at(&kept, (dx, dy), cell)?]))
            .map(|n| n.filter(|n| !of_others.contains(n) && given.insert(*n)))
            .collect();
        let Tried { mut family, at, seen, fits } = tried(&b.family, out.s, out.p, &cut, &kept, &keep);
        let full = || ForgeError::new("tiles_full", kept.name.clone());
        if !fits {
            return Err(full());
        }
        let rel = if same { out.old.image.clone() } else { free_name(&c, &family, out.s) };
        keep_image(&mut family, at, rel.clone(), image, &seen)?;
        let kept = family.sets[at.0].book.pieces[at.1].clone();
        let instead = Instead { kept, dx, dy };
        out.swap(&mut family, Some(&instead)).ok_or_else(full)?;
        if !family.all_fit() {
            return Err(full());
        }
        let kept = &instead.kept;
        if let Some(door) = kept.door_at {
            let to = ((door % kept.width) as i32 + dx, (door / kept.width) as i32 + dy);
            for Linked { map, mut json, ways } in out.linked(&c, &family.drawings, Some(to))? {
                // A copy with something over the place of its new door has no door there.
                let new = (kept.blocks[door] & 0x3FF) as u16;
                for way in ways.iter().filter(|w| family.thing(w.set, w.block) == new) {
                    json["warp_events"][way.at]["x"] = json!(way.x);
                    json["warp_events"][way.at]["y"] = json!(way.y);
                }
                let text = serde_json::to_string_pretty(&json)? + "\n";
                write(&c, &format!("data/maps/{map}/map.json"), text.as_bytes())?;
            }
        }
        family.write(&c)?;
        let at = family.find_piece(b.s, &rel).ok_or_else(|| ForgeError::new("tiles_piece_gone", rel))?;
        Ok(offered(&family, at))
    })
}

#[cfg(test)]
mod tests {
    use super::super::sheet::Sheet;
    use super::super::tests::{fixture, house, png_of, real_copy, squares};
    use super::*;
    use crate::mapedit::{self, Cell};

    fn kept(name: &str, width: usize, blocks: &[i32]) -> Kept {
        Kept {
            name: name.into(),
            width,
            height: blocks.len() / width,
            blocks: blocks.to_vec(),
            image: name.into(),
            ..Kept::default()
        }
    }

    /// A tree of four squares, a wood that has two of them and a wall that is one square many times.
    fn known() -> [Kept; 3] {
        let wall = [30; 9];
        [
            kept("arbol", 2, &[11, 12, 13, 14]),
            kept("bosque", 4, &[11, 12, 11, 12, 13, 14, 13, 14]),
            kept("muro", 3, &wall),
        ]
    }

    fn where_of(blocks: &[u16], width: usize, which: usize) -> Vec<(i32, i32, usize)> {
        spots(blocks, width, &known(), which).into_iter().map(|s| (s.x, s.y, s.seen.len())).collect()
    }

    #[test]
    fn finds_every_copy_of_a_piece() {
        #[rustfmt::skip]
        let map = [
            11, 12, 1, 14,  1,
            13, 14, 1, 11, 12,
            11, 12, 1, 13,  9,
            13,  9, 1,  1,  1,
        ];
        // Two whole; one cut by the edge of the map, one with something over its corner, and another that is also cut.
        assert_eq!(where_of(&map, 5, 0), [(2, -1, 1), (0, 0, 4), (3, 1, 3), (0, 2, 3)]);
        // Whatever the way of walking on it is: only the number of the square counts.
        let walked: Vec<u16> = map.iter().map(|b| b | 3 << 10).collect();
        assert_eq!(where_of(&walked, 5, 0).len(), 4);
        assert_eq!(where_of(&map, 5, 2), []);
    }

    #[test]
    fn what_is_of_another_piece_stays_its_own() {
        let wood = [1, 11, 12, 11, 12, 1, 13, 14, 13, 14, 11, 12, 1, 1, 1, 13, 14, 1, 1, 1];
        assert_eq!(where_of(&wood, 5, 0), [(0, 2, 4)]);
        assert_eq!(where_of(&wood, 5, 1), [(1, 0, 8)]);
        // Half of the wood, with something over the rest: of the squares that are left, the tree is what is whole.
        let half = [11, 12, 11, 1, 1, 13, 14, 1, 14, 1];
        assert_eq!(where_of(&half, 5, 0), [(0, 0, 4), (2, 0, 2)]);
        // Of two pieces of the same size that have a square, a lone one is not taken from the other.
        let two = [kept("a", 2, &[11, 12]), kept("b", 2, &[12, 13])];
        assert_eq!(spots(&[1, 12, 1, 1], 2, &two, 0), []);
        assert_eq!(spots(&[1, 12, 1, 1], 2, &two, 1), []);
    }

    #[test]
    fn a_piece_that_repeats_itself_is_found_square_by_square() {
        let map = [30, 30, 30, 1, 30, 30, 30, 30, 30, 30, 30, 1];
        assert_eq!(where_of(&map, 4, 2), [(0, 0, 9), (3, 1, 1)]);
        let map = [30, 30, 30, 30, 1, 30, 30, 30, 30];
        assert_eq!(where_of(&map, 3, 2).len(), 8);
    }

    const FLOOR: u16 = 0x3001;

    /// Two maps drawn with the person's set, of 8 × 6 and 6 × 4 squares of floor. The first has two ways to the
    /// other one, at (2, 3) and (0, 5).
    fn village(tag: &str) -> (Host, String) {
        let (h, r) = fixture(tag);
        let w = |rel: &str, text: &[u8]| {
            let p = std::path::Path::new(&r).join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        };
        let layout = |name: &str, width: usize, height: usize| {
            json!({"id": format!("LAYOUT_{}", name.to_uppercase()), "name": format!("{name}_Layout"), "width": width,
                "height": height, "primary_tileset": "gTileset_Basico", "secondary_tileset": "gTileset_Pueblo",
                "border_filepath": format!("data/layouts/{name}/border.bin"),
                "blockdata_filepath": format!("data/layouts/{name}/map.bin"), "layout_version": "emerald"})
        };
        let all =
            json!({"layouts_table_label": "gMapLayouts", "layouts": [layout("Aldea", 8, 6), layout("Valle", 6, 4)]});
        w(LAYOUTS, all.to_string().as_bytes());
        let way =
            |x: i32, y: i32, to: &str| json!({"x": x, "y": y, "elevation": 0, "dest_map": to, "dest_warp_id": "0"});
        for (name, size, ways) in [
            ("Aldea", 48, vec![way(2, 3, "MAP_VALLE"), way(0, 5, "MAP_VALLE")]),
            ("Valle", 24, vec![way(1, 3, "MAP_ALDEA")]),
        ] {
            let up = name.to_uppercase();
            let m =
                json!({"id": format!("MAP_{up}"), "name": name, "layout": format!("LAYOUT_{up}"), "warp_events": ways});
            w(&format!("data/maps/{name}/map.json"), m.to_string().as_bytes());
            w(&format!("data/layouts/{name}/map.bin"), &FLOOR.to_le_bytes().repeat(size));
            w(&format!("data/layouts/{name}/border.bin"), &FLOOR.to_le_bytes().repeat(4));
        }
        w("data/maps/map_groups.json", br#"{"group_order":["gMapGroup_Uno"],"gMapGroup_Uno":["Aldea","Valle"]}"#);
        adopt(&h, &r, "Aldea", None).unwrap();
        adopt(&h, &r, "Valle", None).unwrap();
        (h, r)
    }

    fn paint(h: &Host, r: &str, map: &str, piece: &Piece, x: i32, y: i32) {
        let v = map::render(h, r, map).unwrap();
        let cells: Vec<Cell> = piece
            .blocks
            .iter()
            .enumerate()
            .filter(|(_, &b)| b >= 0)
            .map(|(i, &b)| (x + (i % piece.width) as i32, y + (i / piece.width) as i32, b as u16))
            .filter(|&(x, y, _)| x >= 0 && y >= 0 && x < v.width as i32 && y < v.height as i32)
            .map(|(x, y, block)| Cell { x: x as _, y: y as _, block })
            .collect();
        mapedit::paint(h, r, map, &cells).unwrap();
    }

    /// The map as letters: the colour of the middle of each square.
    fn seen(h: &Host, r: &str, map: &str) -> Vec<String> {
        let v = map::render(h, r, map).unwrap();
        let pic = cover::read_picture(&v.png).unwrap();
        let letter = |x: usize, y: usize| match pic.px[(y * 16 + 8) * pic.w + x * 16 + 8] {
            [0, _, 0, _] => '.',
            [255, 0, 0, _] => 'r',
            [0, 0, 255, _] => 'b',
            [255, 255, 255, _] => 'w',
            other => panic!("{other:?}"),
        };
        (0..pic.h / 16).map(|y| (0..pic.w / 16).map(|x| letter(x, y)).collect()).collect()
    }

    fn ways(h: &Host, r: &str, map: &str) -> Vec<(i64, i64)> {
        let m = Ctx { host: h, root: r }.json(&format!("data/maps/{map}/map.json")).unwrap();
        m["warp_events"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| (e["x"].as_i64().unwrap(), e["y"].as_i64().unwrap()))
            .collect()
    }

    fn sheet_of(h: &Host, r: &str) -> Sheet {
        Sheet::read(&Ctx { host: h, root: r }, "data/tilesets/secondary/forge_basico", map::EMERALD).unwrap()
    }

    /// A house with its door at (2, 3) of the first map, and a tree next to it; both also in the second one.
    fn built(h: &Host, r: &str) -> (Piece, Piece) {
        let look = Look { walk: vec![2, 2, 0, 0], door: Some(3), ..Look::default() };
        let house = add(h, r, "Aldea", &png_of(&squares(&["rr", "rw"])), "Casa", false, &look).unwrap();
        let tree = add(h, r, "Aldea", &png_of(&squares(&["b", "w"])), "Árbol", false, &Look::default()).unwrap();
        paint(h, r, "Aldea", &house, 1, 2);
        paint(h, r, "Aldea", &tree, 4, 2);
        paint(h, r, "Valle", &house, 5, 0);
        paint(h, r, "Valle", &tree, 5, 1);
        (house, tree)
    }

    #[test]
    fn a_piece_that_goes_leaves_floor_and_room() {
        let (h, r) = village("quitar");
        let c = Ctx { host: &h, root: &r };
        let clean = sheet_of(&h, &r);
        let (house, tree) = built(&h, &r);
        assert_eq!(seen(&h, &r, "Aldea"), ["........", "........", ".rr.b...", ".rw.w...", "........", "........"]);
        assert_eq!(seen(&h, &r, "Valle"), [".....r", ".....b", ".....w", "......"]);

        let id = house.id.clone().unwrap();
        let mine = piece(&h, &r, "Valle", &id).unwrap();
        assert_eq!((mine.name.as_str(), mine.width, mine.height, mine.no_background), ("Casa", 2, 2, false));
        assert_eq!((mine.walk.as_slice(), mine.door, mine.doors), (&[2, 2, 0, 0][..], Some(3), 1));
        assert_eq!(mine.image.unwrap(), png_of(&squares(&["rr", "rw"])));
        let used = |map: &str, times| Used { map: map.into(), times };
        assert_eq!(mine.maps, [used("Aldea", 1), used("Valle", 1)]);
        assert_eq!(piece(&h, &r, "Aldea", "otra").unwrap_err().code, "tiles_piece_gone");

        remove(&h, &r, "Aldea", &id).unwrap();
        // Only it is gone, from the two maps, and the tree is what it was.
        assert_eq!(seen(&h, &r, "Aldea"), ["........", "........", "....b...", "....w...", "........", "........"]);
        assert_eq!(seen(&h, &r, "Valle"), ["......", ".....b", ".....w", "......"]);
        let v = map::render(&h, &r, "Aldea").unwrap();
        assert_eq!(v.blocks[2 * 8 + 1..2 * 8 + 5], [FLOOR, FLOOR, FLOOR, tree.blocks[0] as u16]);
        assert_eq!(map::palette(&h, &r, "Aldea").unwrap().pieces, [tree.clone()]);
        assert_eq!(remove(&h, &r, "Aldea", &id).unwrap_err().code, "tiles_piece_gone");
        // The image stays, and what is made next does not write over it.
        assert!(fs::exists(c.path(&id)));
        let after = sheet_of(&h, &r);
        assert_eq!((after.tiles.len(), after.colours.clone()), (3, vec![vec![[31, 31, 31], [0, 0, 31]]]));
        // Its squares are for the next one.
        let next = add(&h, &r, "Aldea", &png_of(&squares(&["r"])), "Roca", false, &Look::default()).unwrap();
        assert_eq!(next.id.as_deref(), Some("forge/graficos/ForgeBasico/03.png"));
        assert_eq!(sheet_of(&h, &r).squares.len(), after.squares.len());
        assert!(house.blocks.iter().any(|b| b & 0x3FF == next.blocks[0] & 0x3FF));

        // With nothing left, the set has only its floor again.
        for p in [&next, &tree] {
            remove(&h, &r, "Aldea", p.id.as_ref().unwrap()).unwrap();
        }
        let left = sheet_of(&h, &r);
        assert_eq!((left.tiles, left.colours), (clean.tiles, clean.colours));
        assert!(left.squares.iter().all(|s| *s == clean.squares[0]) && left.ways.iter().all(|w| *w == clean.ways[0]));
        assert_eq!(state(&h, &r, "Aldea").unwrap().pieces, 0);
        fs::remove_dir_all(r).unwrap();
    }

    #[test]
    fn a_square_somebody_uses_is_not_given_to_another_piece() {
        let (h, r) = village("ocupada");
        let (house, _) = built(&h, &r);
        remove(&h, &r, "Aldea", house.id.as_ref().unwrap()).unwrap();
        // Somebody paints with one of the squares that were left, which are floor now.
        let left = Piece { width: 1, height: 1, blocks: vec![house.blocks[0]], ..house.clone() };
        paint(&h, &r, "Aldea", &left, 7, 5);
        let next = add(&h, &r, "Aldea", &png_of(&squares(&["rrr"])), "Valla", false, &Look::default()).unwrap();
        assert!(!next.blocks.iter().any(|b| b & 0x3FF == house.blocks[0] & 0x3FF));
        assert_eq!(seen(&h, &r, "Aldea")[5], "........");
        fs::remove_dir_all(r).unwrap();
    }

    #[test]
    fn a_piece_that_changes_does_it_where_it_is_painted() {
        let (h, r) = village("cambiar");
        let (house, tree) = built(&h, &r);
        let id = house.id.clone().unwrap();
        let bigger = png_of(&squares(&["bbb", "rrr", "wrr"]));
        let look = Look { walk: vec![0; 9], door: Some(6), ..Look::default() };
        let looked = preview(&h, &r, "Aldea", &bigger, false, Some(&id), &Look::default()).unwrap();
        assert_eq!((looked.width, looked.height, looked.fits), (3, 3, true));
        let new = change(&h, &r, "Aldea", &id, &bigger, "Casona", false, &look).unwrap();
        // The door stays where it was, at (2, 3), and the house grows around it. The tree has part of it over now.
        assert_eq!(seen(&h, &r, "Aldea"), ["........", "..bbb...", "..rrr...", "..wrr...", "........", "........"]);
        // The other one is cut by the edge: only what was seen of it changes.
        assert_eq!(seen(&h, &r, "Valle"), [".....r", ".....b", ".....w", "......"]);
        assert_eq!(ways(&h, &r, "Aldea"), [(2, 3), (0, 5)]);
        assert_eq!(
            (new.mine.as_deref(), new.door, new.id.clone()),
            (Some("Casona"), true, Some("forge/graficos/ForgeBasico/03.png".into()))
        );
        // It keeps its place in the list.
        let names: Vec<_> =
            map::palette(&h, &r, "Aldea").unwrap().pieces.into_iter().map(|p| p.mine.unwrap()).collect();
        assert_eq!(names, ["Árbol", "Casona"]);
        assert_eq!(tree.blocks, map::palette(&h, &r, "Aldea").unwrap().pieces[0].blocks);

        // The same image with the door in another square: the way to the other map goes with it.
        let id = new.id.unwrap();
        let look = Look { walk: vec![1, 1, 1, 0, 0, 0, 0, 0, 0], door: Some(7), ..Look::default() };
        let new = change(&h, &r, "Aldea", &id, &bigger, "Casona", false, &look).unwrap();
        assert_eq!(new.id.as_ref(), Some(&id));
        assert_eq!(seen(&h, &r, "Aldea"), ["........", "..bbb...", "..rrr...", "..wrr...", "........", "........"]);
        assert_eq!(ways(&h, &r, "Aldea"), [(3, 3), (0, 5)]);
        let mine = piece(&h, &r, "Aldea", &id).unwrap();
        assert_eq!((mine.walk.as_slice(), mine.door, mine.doors), (&[1, 1, 1, 0, 0, 0, 0, 0, 0][..], Some(7), 1));

        rename(&h, &r, "Aldea", &id, "  Mansión ").unwrap();
        assert_eq!(rename(&h, &r, "Aldea", &id, " ").unwrap_err().code, "tiles_name");
        assert_eq!(piece(&h, &r, "Aldea", &id).unwrap().name, "Mansión");
        fs::remove_dir_all(r).unwrap();
    }

    /// A house with see-through corners on a floor that is also of the person's.
    #[test]
    fn a_floor_that_changes_does_it_under_the_rest() {
        let (h, r) = village("debajo");
        let step = Look { walk: vec![1], door: None, ..Look::default() };
        let floor = add(&h, &r, "Aldea", &png_of(&squares(&["r"])), "Suelo", false, &step).unwrap();
        for i in 0..48 {
            paint(&h, &r, "Aldea", &floor, i % 8, i / 8);
        }
        let mut tree = squares(&["b"]);
        (0..16 * 9).for_each(|i| tree.px[i] = [0; 4]);
        let tree = add(&h, &r, "Aldea", &png_of(&tree), "Árbol", false, &Look::default()).unwrap();
        paint(&h, &r, "Aldea", &tree, 1, 0);
        assert_eq!(seen(&h, &r, "Aldea")[0], "rrrrrrrr");
        let id = floor.id.unwrap();
        let new = change(&h, &r, "Aldea", &id, &png_of(&squares(&["w"])), "Suelo", false, &step).unwrap();
        assert_eq!(seen(&h, &r, "Aldea")[0], "wwwwwwww");
        assert_eq!(sheet_of(&h, &r).colours, vec![vec![[0, 0, 31], [31, 31, 31]]]);
        remove(&h, &r, "Aldea", new.id.as_ref().unwrap()).unwrap();
        assert_eq!(seen(&h, &r, "Aldea")[0], "........");
        assert_eq!(sheet_of(&h, &r).colours, vec![vec![[0, 0, 31]]]);
        fs::remove_dir_all(r).unwrap();
    }

    /// What was made before Forge wrote down the answer about the background.
    #[test]
    fn knows_if_the_background_was_taken_away() {
        let image = png_of(&squares(&["wwww", "wrrw", "wrww", "wwww"]));
        let piece = |width, blocks: &[i32]| kept("", width, blocks);
        assert!(without_background(&piece(2, &[1, 2, 3, -1]), &image));
        assert!(!without_background(&piece(4, &[1; 16]), &image));
        assert!(!without_background(&piece(2, &[1, 2, 3, -1]), b"nada"));
        let told = Kept { no_background: Some(false), ..piece(2, &[1, 2, 3, -1]) };
        assert!(!without_background(&told, &image));
    }

    /// The same image without its background is smaller: what is left stays where it was.
    #[test]
    fn taking_the_background_away_does_not_move_the_rest() {
        let (h, r) = village("fondo");
        let image = png_of(&squares(&["www", "wwr", "wwr"]));
        let p = add(&h, &r, "Aldea", &image, "Poste", false, &Look::default()).unwrap();
        paint(&h, &r, "Aldea", &p, 1, 1);
        assert_eq!(seen(&h, &r, "Aldea")[1..4], [".www....", ".wwr....", ".wwr...."]);
        change(&h, &r, "Aldea", p.id.as_ref().unwrap(), &image, "Poste", true, &Look::default()).unwrap();
        assert_eq!(seen(&h, &r, "Aldea")[1..4], ["........", "...r....", "...r...."]);
        fs::remove_dir_all(r).unwrap();
    }

    /// With `FORGE_TEST_DECOMP`: on the real sets of both games, a piece that comes and goes leaves the maps and the
    /// other pieces point by point as they were, and one that changes and changes back is the one it was.
    #[test]
    fn real_pieces_change_and_go() {
        let Some((h, r, _)) = real_copy("cambios") else { return };
        let c = Ctx { host: &h, root: &r };
        std::fs::create_dir_all(format!("{r}/forge")).unwrap();
        // The house in other colours, taller and upside down, with see-through corners.
        let recoloured = |turn: [usize; 3], grow: usize| {
            let from = house();
            let rows = (0..from.h + grow).rev().map(|y| y.min(from.h - 1));
            let px: Vec<[u8; 4]> = rows
                .flat_map(|y| from.px[y * from.w..(y + 1) * from.w].to_vec())
                .map(|p| [p[turn[0]], p[turn[1]], p[turn[2]], p[3]])
                .collect();
            Picture { w: from.w, h: from.h + grow, px }
        };
        let (image, tree, big) =
            (png_of(&house()), png_of(&recoloured([2, 0, 1], 0)), png_of(&recoloured([1, 2, 0], 24)));
        for (game, template, dir) in [
            ("emerald", "PetalburgCity", "data/tilesets/secondary/forge_general"),
            ("firered", "PalletTown_Frlg", "data/tilesets/secondary/forge_general_frlg"),
        ] {
            let manifest = format!(r#"{{"format":1,"name":"Prueba","game":"{game}","engine":{{"repo":"","tag":""}}}}"#);
            std::fs::write(format!("{r}/{}", crate::project::MANIFEST), manifest).unwrap();
            let maps = [format!("Uno{game}"), format!("Dos{game}")];
            for name in &maps {
                let new = mapedit::NewMap {
                    own_group: None,
                    name: name.clone(),
                    title: None,
                    width: 16,
                    height: 14,
                    template: template.into(),
                    group: None,
                    copy: false,
                    own: true,
                };
                mapedit::create(&h, &r, &new).unwrap();
            }
            let look = |cells: usize| Look {
                walk: (0..cells).map(|i| if i < 3 { 2 } else { 0 }).collect(),
                door: Some(7),
                ..Look::default()
            };
            let other = add(&h, &r, &maps[0], &tree, "Árbol", false, &look(9)).unwrap();
            paint(&h, &r, &maps[0], &other, 9, 8);
            paint(&h, &r, &maps[1], &other, 14, 1);
            let shown = || maps.each_ref().map(|m| map::render(&h, &r, m).map(|v| (v.blocks, v.png)).unwrap());
            let limits = Place::of(&c, &maps[0]).unwrap().limits;
            let size = || {
                let s = Sheet::read(&c, dir, limits).unwrap();
                (s.tiles.len(), s.colours.iter().map(Vec::len).sum::<usize>())
            };
            let (before, room) = (shown(), size());

            let mut squares = 0;
            for time in 0..3 {
                let piece = add(&h, &r, &maps[0], &image, "Casa", false, &look(9)).unwrap();
                for (map, x, y) in [(0, 1, 2), (0, 6, 3), (0, -1, 9), (1, 4, 4), (1, 9, 12)] {
                    paint(&h, &r, &maps[map], &piece, x, y);
                }
                let (with, id) = (shown(), piece.id.clone().unwrap());
                let mine = super::piece(&h, &r, &maps[0], &id).unwrap();
                let used = maps.iter().zip([3, 2]).map(|(m, times)| Used { map: m.clone(), times });
                assert_eq!(mine.maps, used.collect::<Vec<_>>());
                assert_eq!((mine.walk, mine.door, mine.no_background), (look(9).walk, Some(7), false));

                // Bigger and of other colours, and then again what it was.
                let looked = preview(&h, &r, &maps[1], &big, false, Some(&id), &Look::default()).unwrap();
                assert!(looked.fits && !looked.off, "{game}: {}", looked.full);
                let new =
                    change(&h, &r, &maps[1], &id, &big, "Torre", false, &look(looked.width * looked.height)).unwrap();
                assert_ne!(shown(), with);
                let id = new.id.unwrap();
                let back = change(&h, &r, &maps[1], &id, &image, "Casa", false, &look(9)).unwrap();
                if time == 0 {
                    // The whole ones are as they were, point by point, and so are the squares under the bigger one.
                    let (now, had) = (shown(), &with);
                    for (m, row) in [(0, 2..6), (1, 4..7)] {
                        let cut = |png: &[u8]| {
                            let pic = cover::read_picture(png).unwrap();
                            pic.px[row.start * 16 * pic.w..row.end * 16 * pic.w].to_vec()
                        };
                        assert!(cut(&now[m].1) == cut(&had[m].1), "{game} {m}");
                    }
                }
                remove(&h, &r, &maps[0], back.id.as_ref().unwrap()).unwrap();
                assert_eq!(shown().map(|s| s.0), before.each_ref().map(|s| s.0.clone()), "{game}");
                assert!(shown().iter().zip(&before).all(|(a, b)| a.1 == b.1), "{game}");
                assert_eq!(size(), room, "{game}");
                // The room it leaves is used again: the set does not grow time after time.
                let now = Sheet::read(&c, dir, limits).unwrap().squares.len();
                assert!(time == 0 || now == squares, "{game}: {squares} → {now}");
                squares = now;
            }
            let left = map::palette(&h, &r, &maps[1]).unwrap().pieces.into_iter().find(|p| p.mine.is_some());
            assert_eq!(left.map(|p| p.blocks), Some(other.blocks));
        }
        let _ = fs::remove_dir_all(&r);
    }
}
