//! The words of the world in the signs that the engine has drawn: «POKéDEX» over its list, «INFO PKMN» in the PC, the
//! card of the player… The texts change on their way into the game, and these are pictures, so Forge draws them again.
//!
//! What there is of each sign is in [`table`], and what they are written with in [`letters`]. A sign is drawn over the
//! picture as it was without any: each time, the pictures go back to how they were ([`lift`]) and are drawn again
//! ([`put`]). In between, whoever else changes the same pictures (the drawings of the person's, the colours of the
//! menus) finds them without signs of Forge's.

mod letters;
mod table;

use super::list;
use super::text::Table;
use super::Words;
use crate::cover;
use crate::error::{ForgeError, Result};
use crate::fsx as fs;
use crate::kept::{Files, KEPT};
use crate::project::{Base, Game};
use letters::{Dot, Kit, Written};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Write as _;
use table::{At, Goes, Hues, Sign, Style, SCREENS, SIGNS};

/// What Forge has drawn, to know it again.
const FILE: &str = "forge/letreros.json";
/// Where a picture is kept as it was before the signs, when the game's own is already kept for something else.
const APART: &str = "forge/letreros";
const FORMAT: u32 = 1;
/// Points of a square.
const SIDE: usize = 8;

// ---------------------------------------------------------------- what has been drawn

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Drawn {
    #[serde(default)]
    format: u32,
    /// By picture.
    #[serde(default)]
    pictures: BTreeMap<String, Record>,
}

/// A picture with signs of Forge's, and the screens that say where its squares go.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Record {
    /// The sum of each file as Forge left it.
    files: BTreeMap<String, u32>,
    /// The ones that are kept in [`APART`].
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    apart: BTreeSet<String>,
    /// The sum of the points of each sign.
    signs: BTreeMap<String, u32>,
}

type Bytes = BTreeMap<&'static str, Vec<u8>>;

// ---------------------------------------------------------------- pictures

/// A picture as it is inside its file, to change points of it and leave the rest of the file as it was.
#[derive(Clone)]
struct Picture {
    img: cover::Indexed,
    /// The points of a grey one are the other way round in the file.
    grey: bool,
    depth: usize,
}

impl Picture {
    fn read(png: &[u8], rel: &str) -> Result<Picture> {
        let img = cover::read_tiles(png, rel)?;
        Ok(Picture { grey: png.get(25) == Some(&0), depth: png.get(24).copied().unwrap_or(8).into(), img })
    }

    /// The file with its points as they are now: the same parts, and the same way of saying each point.
    fn written(&self, png: &[u8]) -> Result<Vec<u8>> {
        let most = (0xFF >> (8 - self.depth)) as u8;
        let mut raw = Vec::with_capacity(self.img.px.len() + self.img.h);
        for row in self.img.px.chunks(self.img.w) {
            raw.push(0);
            for some in row.chunks(8 / self.depth) {
                let shift = |i: usize| 8 - self.depth * (i + 1);
                let value = |v: u8| if self.grey { most - v } else { v };
                raw.push(some.iter().enumerate().fold(0, |byte, (i, v)| byte | value(*v) << shift(i)));
            }
        }
        let mut packed = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::best());
        packed.write_all(&raw)?;
        let points = [b"IDAT".as_slice(), &packed.finish()?].concat();
        let (mut out, mut at, mut done) = (png[..8].to_vec(), 8, false);
        // Each part says how long it is, and ends with a sum of its name and its contents.
        while let Some(head) = png.get(at..at + 8) {
            let end = at + 12 + u32::from_be_bytes([head[0], head[1], head[2], head[3]]) as usize;
            let part = png.get(at..end).ok_or_else(|| ForgeError::new("words_file", "png"))?;
            if &head[4..8] != b"IDAT" {
                out.extend_from_slice(part);
            } else if !done {
                out.extend_from_slice(&(points.len() as u32 - 4).to_be_bytes());
                out.extend_from_slice(&points);
                out.extend_from_slice(&crc32fast::hash(&points).to_be_bytes());
                done = true;
            }
            at = end;
        }
        Ok(out)
    }

    fn squares(&self) -> usize {
        self.img.w / SIDE * (self.img.h / SIDE)
    }

    fn first(&self, square: usize) -> usize {
        let across = self.img.w / SIDE;
        square / across * SIDE * self.img.w + square % across * SIDE
    }

    fn square(&self, n: usize) -> Vec<u8> {
        let from = self.first(n);
        (0..SIDE).flat_map(|y| self.img.px[from + y * self.img.w..][..SIDE].to_vec()).collect()
    }

    fn set(&mut self, n: usize, points: &[u8]) {
        let from = self.first(n);
        for (y, row) in points.chunks(SIDE).enumerate() {
            self.img.px[from + y * self.img.w..][..SIDE].copy_from_slice(row);
        }
    }
}

/// The points of a square as a screen shows them: it can turn it round, across or down.
fn turned(points: &[u8], place: u16) -> Vec<u8> {
    let at = |x: usize, y: usize| {
        let x = if place & 0x400 != 0 { SIDE - 1 - x } else { x };
        let y = if place & 0x800 != 0 { SIDE - 1 - y } else { y };
        points[y * SIDE + x]
    };
    (0..SIDE * SIDE).map(|i| at(i % SIDE, i / SIDE)).collect()
}

/// The numbers of the squares of [`At::Squares`], by rows.
fn numbers(said: &str) -> Vec<Vec<usize>> {
    let number = |s: &str| usize::from_str_radix(s, 16).expect("a number of the table");
    let run = |s: &str| {
        let (from, to) = s.split_once('-').unwrap_or((s, s));
        number(from)..=number(to)
    };
    said.split(';').map(|row| row.split(',').flat_map(run).collect()).collect()
}

/// A picture with the screens that use it.
#[derive(Clone)]
struct Board {
    picture: Picture,
    screens: BTreeMap<&'static str, Vec<u16>>,
}

/// A sign put together: its points, and which square each piece of it is.
struct Panel {
    w: usize,
    h: usize,
    px: Vec<u8>,
    /// Which square, and how it is turned.
    places: Vec<u16>,
}

fn screens_of(png: &str) -> Option<&'static table::Screens> {
    SCREENS.iter().find(|s| s.png == png)
}

impl Board {
    fn read(files: &Bytes, png: &'static str) -> Result<Board> {
        let mut screens = BTreeMap::new();
        for (rel, bytes) in files.iter().filter(|(rel, _)| **rel != png) {
            screens.insert(*rel, bytes.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect());
        }
        Ok(Board { picture: Picture::read(&files[png], png)?, screens })
    }

    /// The files again. One whose contents say the same stays as it was.
    fn written(&self, files: &Bytes, png: &'static str) -> Result<Bytes> {
        let was = Board::read(files, png)?;
        let mut out = files.clone();
        if was.picture.img.px != self.picture.img.px {
            out.insert(png, self.picture.written(&files[png])?);
        }
        for (rel, places) in self.screens.iter().filter(|(rel, places)| was.screens[*rel] != **places) {
            let mut bytes: Vec<u8> = places.iter().flat_map(|p| p.to_le_bytes()).collect();
            bytes.extend_from_slice(&files[rel][bytes.len()..]);
            out.insert(rel, bytes);
        }
        Ok(out)
    }

    /// The same place seen from each of the screens that have it: one of them can have something else there.
    fn each(at: &At) -> Vec<At> {
        match *at {
            At::Squares(_) => vec![*at],
            At::Screens { files, across, size } => {
                (0..files.len()).map(|n| At::Screens { files: &files[n..], across, size }).collect()
            }
        }
    }

    /// Where the pieces of a sign are in a screen.
    fn within(at: &At, file: usize) -> Option<(&'static str, Vec<usize>)> {
        let At::Screens { files, across, size } = at else { return None };
        let (rel, x, y) = files.get(file)?;
        let across = *across;
        Some((rel, (0..size.1).flat_map(|b| (0..size.0).map(move |a| (y + b) * across + x + a)).collect()))
    }

    fn places(&self, at: &At, file: usize) -> Option<Vec<u16>> {
        let (rel, within) = Board::within(at, file)?;
        let screen = self.screens.get(rel)?;
        within.into_iter().map(|i| screen.get(i).copied()).collect()
    }

    fn panel(&self, at: &At) -> Option<Panel> {
        let (places, w) = match at {
            At::Squares(said) => {
                let rows = numbers(said);
                (rows.concat().iter().map(|n| *n as u16).collect(), rows[0].len())
            }
            At::Screens { size, .. } => (self.places(at, 0)?, size.0),
        };
        let (w, h) = (w * SIDE, places.len() / w * SIDE);
        let mut px = vec![0; w * h];
        for (i, place) in places.iter().enumerate() {
            let n = usize::from(place & 0x3FF);
            if n >= self.picture.squares() {
                return None;
            }
            let (x, y) = (i * SIDE % w, i * SIDE / w * SIDE);
            for (row, points) in turned(&self.picture.square(n), *place).chunks(SIDE).enumerate() {
                px[(y + row) * w + x..][..SIDE].copy_from_slice(points);
            }
        }
        Some(Panel { w, h, px, places })
    }

    /// Leaves a sign with other points. Where a square is also in another place, the sign has another one there.
    /// Returns whether there was room for all of it: without it nothing changes.
    fn set(&mut self, at: &At, new: &Panel) -> bool {
        let Some(old) = self.panel(at) else { return false };
        let piece = |p: &Panel, i: usize| -> Vec<u8> {
            let (x, y) = (i * SIDE % p.w, i * SIDE / p.w * SIDE);
            (0..SIDE).flat_map(|row| p.px[(y + row) * p.w + x..][..SIDE].to_vec()).collect()
        };
        let changed: Vec<usize> = (0..old.places.len()).filter(|i| piece(&old, *i) != piece(new, *i)).collect();
        let At::Screens { files, .. } = at else {
            for i in changed {
                self.picture.set(old.places[i].into(), &piece(new, i));
            }
            return true;
        };
        let Some(screens) = screens_of_any(files[0].0) else { return false };
        // The screens where it is just the same go together.
        let same: Vec<_> = (0..files.len()).filter(|n| self.places(at, *n).as_ref() == Some(&old.places)).collect();
        let same: Vec<_> = same.into_iter().filter_map(|n| Board::within(at, n)).collect();
        let mine: BTreeSet<(&str, usize)> =
            same.iter().flat_map(|(rel, within)| changed.iter().map(|i| (*rel, within[*i]))).collect();
        let mut used: BTreeSet<usize> = screens.taken.iter().copied().collect();
        for (rel, places) in &self.screens {
            let others = places.iter().enumerate().filter(|(i, _)| !mine.contains(&(*rel, *i)));
            used.extend(others.map(|(_, place)| usize::from(place & 0x3FF)));
        }
        let most = self.picture.squares().min(screens.most);
        let mut free: Vec<usize> = (0..most).filter(|n| !used.contains(n)).collect();
        let mut there: BTreeMap<Vec<u8>, usize> =
            used.iter().filter(|n| **n < most).map(|n| (self.picture.square(*n), *n)).collect();
        let mut after = self.clone();
        for i in changed {
            let points = piece(new, i);
            let was = old.places[i];
            let n = match there.get(&points) {
                Some(n) => *n,
                None => {
                    // Its own square, if nobody has it.
                    let own = free.iter().position(|n| *n == usize::from(was & 0x3FF));
                    if free.is_empty() {
                        return false;
                    }
                    let n = free.remove(own.unwrap_or(0));
                    after.picture.set(n, &points);
                    there.insert(points, n);
                    n
                }
            };
            for (rel, within) in &same {
                let screen = after.screens.get_mut(rel).expect("it was read");
                screen[within[i]] = was & 0xF000 | n as u16;
            }
        }
        *self = after;
        true
    }

    /// Whether all its screens are seen the same as the ones of another, whichever squares are in each place.
    fn looks_like(&self, other: &Board) -> bool {
        let point = |board: &Board, place: u16| {
            let n = usize::from(place & 0x3FF);
            (place & 0xF000, (n < board.picture.squares()).then(|| turned(&board.picture.square(n), place)))
        };
        let same = |(a, b): (&u16, &u16)| point(self, *a) == point(other, *b);
        self.screens.iter().all(|(rel, places)| {
            let there = &other.screens[rel];
            there.len() == places.len() && places.iter().zip(there).all(same)
        })
    }

    /// The squares that only the signs of a picture have.
    fn of_signs(&self, screens: &table::Screens) -> BTreeSet<usize> {
        let ats = SIGNS.iter().filter(|s| s.png == screens.png).flat_map(|s| Board::each(&s.at));
        let mut mine: BTreeSet<(&str, usize)> = BTreeSet::new();
        for (rel, within) in ats.filter_map(|at| Board::within(&at, 0)) {
            mine.extend(within.into_iter().map(|i| (rel, i)));
        }
        let (mut out, mut others) = (BTreeSet::new(), screens.taken.iter().copied().collect::<BTreeSet<usize>>());
        for (rel, places) in &self.screens {
            for (i, place) in places.iter().enumerate() {
                let one = if mine.contains(&(*rel, i)) { &mut out } else { &mut others };
                one.insert(usize::from(place & 0x3FF));
            }
        }
        out.into_iter().filter(|n| !others.contains(n) && *n < self.picture.squares()).collect()
    }
}

fn screens_of_any(file: &str) -> Option<&'static table::Screens> {
    SCREENS.iter().find(|s| s.files.contains(&file))
}

// ---------------------------------------------------------------- a sign

/// What there is written in a sign: a sum of the shape of its letters, wherever they are, and from where to where.
struct Seen {
    sum: u32,
    left: usize,
    right: usize,
}

/// A colour without the row of the list it is in.
fn low(point: u8) -> u8 {
    point & 15
}

fn seen(panel: &Panel, sign: &Sign) -> Option<Seen> {
    let [left, top, right, bottom] = sign.room;
    let ink = |x: usize, y: usize| sign.style.inks.contains(&low(panel.px[y * panel.w + x]));
    let columns: Vec<usize> = (left..right).filter(|x| (top..bottom).any(|y| ink(*x, y))).collect();
    let rows: Vec<usize> = (top..bottom).filter(|y| (left..right).any(|x| ink(x, *y))).collect();
    let (left, right) = (*columns.first()?, columns.last()? + 1);
    let (top, bottom) = (*rows.first()?, rows.last()? + 1);
    let mut shape = vec![(right - left) as u8, (bottom - top) as u8];
    shape.extend((top..bottom).flat_map(|y| (left..right).map(move |x| (x, y))).map(|(x, y)| ink(x, y) as u8));
    Some(Seen { sum: crc32fast::hash(&shape), left, right })
}

/// The sign without its letters: each row takes the colour that there is most of in it.
fn wiped(panel: &Panel, sign: &Sign) -> Panel {
    let Style { inks, shadow, edge, .. } = sign.style;
    let [left, top, right, bottom] = sign.room;
    let letter = |p: u8| inks.contains(&low(p)) || shadow == Some(low(p)) || edge == Some(low(p));
    let most = |points: &mut dyn Iterator<Item = u8>| {
        let mut count: BTreeMap<u8, usize> = BTreeMap::new();
        points.filter(|p| !letter(*p)).for_each(|p| *count.entry(p).or_default() += 1);
        count.into_iter().max_by_key(|(p, n)| (*n, std::cmp::Reverse(*p))).map(|(p, _)| p)
    };
    let row = |y: usize| panel.px[y * panel.w..][left..right].iter().copied();
    let every = most(&mut (top..bottom).flat_map(row));
    let mut px = panel.px.clone();
    for y in top..bottom {
        let Some(paper) = most(&mut row(y)).or(every) else { continue };
        for point in &mut px[y * panel.w..][left..right] {
            if letter(*point) {
                *point = paper;
            }
        }
    }
    Panel { px, places: panel.places.clone(), ..*panel }
}

/// The words that say nothing at the end of a name that has been cut.
const JOINTS: [&str; 14] = ["A", "AL", "AND", "DE", "DEL", "EL", "EN", "LA", "LAS", "LOS", "OF", "THE", "Y", "WITH"];

/// What can be said when there is no room for a text: fewer of its words, and then fewer letters of the first one.
fn shorter(text: &str) -> Vec<String> {
    let words: Vec<&str> = text.split(' ').collect();
    let mut out = Vec::new();
    for n in (1..words.len()).rev() {
        let joints = words[..n].iter().rev().take_while(|w| JOINTS.contains(w)).count();
        if joints < n {
            out.push(words[..n - joints].join(" "));
        }
    }
    let first: Vec<char> = out.last().map_or(text, String::as_str).chars().collect();
    for n in (2..first.len()).rev() {
        let some: String = first[..n].iter().collect();
        out.push(format!("{some}."));
        // In the smallest signs there is not even room for the full stop.
        if n < 4 {
            out.push(some);
        }
    }
    out.dedup();
    out
}

impl Sign {
    /// What it says with the words of the world, from the whole text to the least of it, or `None` if it says none of
    /// the words that have changed.
    fn says(&self, table: &Table, base: Base) -> Option<Vec<String>> {
        let texts = if base == Base::Castellano { self.es } else { self.en };
        let changed = texts.iter().position(|t| table.say(t) != *t)?;
        let mut out: Vec<String> = texts[changed..].iter().map(|t| table.say(t).to_uppercase()).collect();
        let cut = shorter(out.last()?);
        out.extend(cut);
        Some(out)
    }

    /// How many rows lower a text has to go for its accents to be inside too, or `None` if there is no room for that.
    fn lower(&self, written: &Written) -> Option<isize> {
        let ink = || written.dots.iter().filter(|d| d.2 == Dot::Ink).map(|d| self.top as isize + d.1);
        let down = (self.room[1] as isize - ink().min()?).max(0);
        (ink().max()? + down < self.room[3] as isize).then_some(down)
    }

    /// Writes the first of the texts that fits, with the widest letters it fits with. The ones that have room for its
    /// accents go before the ones that would leave them out.
    fn write(&self, kit: &mut Kit, panel: &Panel, was: &Seen, texts: &[String]) -> Result<Option<Panel>> {
        let mut new = wiped(panel, self);
        if self.style.letters.is_empty() {
            return Ok(Some(new));
        }
        let [left, _, right, _] = self.room;
        let border = self.style.edge.map_or(0, |_| 1);
        // Where the letters can go.
        let (first, last) = match self.goes {
            Goes::Until(last) => (was.left, last),
            Goes::Between(first, last) => (first, last),
            Goes::Left | Goes::Middle => (left + border, right - border),
        };
        let room = last - first;
        let mut found: Option<(Written, isize)> = None;
        for text in texts {
            let mut fits = Vec::new();
            for letters in self.style.letters {
                fits.extend(kit.write(letters, text)?.filter(|w| w.wide <= room));
            }
            let lower: Vec<_> = fits.iter().map(|w| self.lower(w)).collect();
            let whole = lower.iter().position(Option::is_some).unwrap_or(0);
            if whole < fits.len() {
                found = Some((fits.swap_remove(whole), lower[whole].unwrap_or(0)));
                break;
            }
        }
        let Some((written, down)) = found else { return Ok(None) };
        let wanted = match self.goes {
            Goes::Left | Goes::Until(_) => was.left as isize,
            Goes::Between(first, _) => first as isize,
            Goes::Middle => (was.left + was.right) as isize / 2 - written.wide as isize / 2,
        };
        let x = wanted.clamp(first as isize, (last - written.wide) as isize) as usize;
        self.ink(&mut new, &written, x, down);
        Ok(Some(new))
    }

    fn ink(&self, panel: &mut Panel, written: &Written, from: usize, down: isize) {
        let [left, top, right, bottom] = self.room;
        let w = panel.w;
        let paper = panel.px.clone();
        let inside = |x: isize, y: isize| {
            (left as isize..right as isize).contains(&x) && (top as isize..bottom as isize).contains(&y)
        };
        let place = |x: isize, y: isize| y as usize * w + x as usize;
        let put = |px: &mut Vec<u8>, x: isize, y: isize, colour: u8| {
            // The colours of the row of the list that is there.
            if inside(x, y) {
                px[place(x, y)] = paper[place(x, y)] & 0xF0 | colour;
            }
        };
        let first = self.top as isize + down;
        let dots = || written.dots.iter().map(|(x, y, dot)| ((from + x) as isize, first + y, *y, *dot));
        for (x, y, _, dot) in dots() {
            if let (Dot::Ink, Some(edge)) = (dot, self.style.edge) {
                (-1..=1).for_each(|dy| (-1..=1).for_each(|dx| put(&mut panel.px, x + dx, y + dy, edge)));
            }
            if let (Dot::Shadow, Some(shadow)) = (dot, self.style.shadow) {
                put(&mut panel.px, x, y, shadow);
            }
        }
        for (x, y, row, _) in dots().filter(|d| d.3 == Dot::Ink) {
            let row = (row.max(0) as usize).min(self.style.rows.len() - 1);
            put(&mut panel.px, x, y, self.style.rows[row]);
        }
    }
}

// ---------------------------------------------------------------- the pictures of the project

fn sum(bytes: &[u8]) -> u32 {
    crc32fast::hash(bytes)
}

/// A picture and the screens that say where its squares go, as they are now. `None` if the engine does not have one of
/// them.
fn now(f: &Files, png: &'static str) -> Result<Option<Bytes>> {
    let mut out = Bytes::new();
    for rel in std::iter::once(png).chain(screens_of(png).map_or(&[][..], |s| s.files).iter().copied()) {
        let Some(bytes) = f.maybe(rel)? else { return Ok(None) };
        out.insert(rel, bytes);
    }
    Ok(Some(out))
}

/// How a picture was before Forge drew on it.
struct Before {
    files: Bytes,
    /// It is just as it was: nobody has changed it since.
    whole: bool,
}

fn signs(game: Game) -> impl Iterator<Item = &'static Sign> {
    SIGNS.iter().filter(move |s| s.game.is_none_or(|g| g == game))
}

/// The pictures without what Forge has drawn. One that has changed since (the person has drawn on it, or it has other
/// colours) stays as it is now, and only the signs that are still the ones of Forge's go back to what they were.
fn before(f: &Files, png: &'static str, record: Option<&Record>) -> Result<Option<Before>> {
    let Some(now) = now(f, png)? else { return Ok(None) };
    let Some(record) = record else { return Ok(Some(Before { files: now, whole: true })) };
    let same = |rel: &str| record.files.get(rel).is_some_and(|was| now.get(rel).is_some_and(|b| sum(b) == *was));
    let (mut first, mut back) = (now.clone(), false);
    for (rel, bytes) in &mut first {
        if record.files.contains_key(*rel) {
            match if record.apart.contains(*rel) { f.own_bytes(&format!("{APART}/{rel}"))? } else { f.kept(rel)? } {
                Some(kept) => *bytes = kept,
                None => back = true,
            }
        }
    }
    if record.files.keys().all(|rel| same(rel)) && !back {
        return Ok(Some(Before { files: first, whole: true }));
    }
    if back {
        // Somebody has given the game's own back: whatever is still of Forge's goes back with it.
        let files =
            now.iter().map(|(rel, bytes)| (*rel, if same(rel) { &first[rel] } else { bytes }.clone())).collect();
        return Ok(Some(Before { files, whole: false }));
    }
    let (Ok(mut board), Ok(old)) = (Board::read(&now, png), Board::read(&first, png)) else {
        return Ok(Some(Before { files: now, whole: false }));
    };
    let drawn = board.clone();
    for sign in SIGNS.iter().filter(|s| s.png == png) {
        let Some(mine) = record.signs.get(sign.id) else { continue };
        for at in Board::each(&sign.at) {
            let (Some(panel), Some(was)) = (board.panel(&at), old.panel(&at)) else { continue };
            if seen(&panel, sign).map(|s| s.sum) == Some(*mine) {
                let mut back = wiped(&panel, sign);
                let [left, top, right, bottom] = sign.room;
                for y in top..bottom {
                    back.px[y * panel.w..][left..right].copy_from_slice(&was.px[y * was.w..][left..right]);
                }
                board.set(&at, &back);
            }
        }
    }
    // If only the picture has changed, its screens go back to being the ones of the game, with the squares of the signs
    // where they were, as long as it is all seen the same.
    let untouched = |rel: &&str| !record.files.contains_key(*rel) || same(rel);
    if let Some(screens) = screens_of(png).filter(|s| s.files.iter().all(untouched)) {
        let mut home = Board { picture: drawn.picture.clone(), screens: old.screens.clone() };
        for n in drawn.of_signs(screens).into_iter().filter(|n| *n < old.picture.squares()) {
            home.picture.set(n, &old.picture.square(n));
        }
        if home.looks_like(&board) {
            first.insert(png, home.written(&now, png)?[png].clone());
            return Ok(Some(Before { files: first, whole: false }));
        }
    }
    Ok(Some(Before { files: board.written(&now, png)?, whole: false }))
}

/// The signs of a picture with the words of the world over how it was, and the sum of each one that has been drawn.
fn drawn(
    kit: &mut Kit,
    png: &'static str,
    files: &Bytes,
    wanted: &[(&'static Sign, Vec<String>)],
) -> Result<(Bytes, BTreeMap<String, u32>)> {
    let mut sums = BTreeMap::new();
    // One that is not a picture of the game any more is the person's.
    let Ok(mut board) = Board::read(files, png) else { return Ok((files.clone(), sums)) };
    for (sign, texts) in wanted {
        for at in Board::each(&sign.at) {
            let Some(panel) = board.panel(&at) else { continue };
            let Some(was) = seen(&panel, sign).filter(|s| sign.known.contains(&s.sum)) else { continue };
            let Some(new) = sign.write(kit, &panel, &was, texts)? else { continue };
            let there = seen(&new, sign).map_or(0, |s| s.sum);
            if board.set(&at, &new) {
                sums.insert(sign.id.to_string(), there);
            }
        }
    }
    Ok((board.written(files, png)?, sums))
}

fn load(f: &Files) -> Result<Drawn> {
    let drawn: Drawn = f.own(FILE)?.unwrap_or_default();
    if drawn.format > FORMAT {
        return Err(ForgeError::new("project_too_new", FILE));
    }
    Ok(drawn)
}

/// The files of these pictures, all asked for at once.
fn warm(f: &Files, pictures: &BTreeSet<&'static str>) -> fs::Warm {
    let mut rels: Vec<String> = Vec::new();
    for png in pictures {
        for rel in std::iter::once(png).chain(screens_of(png).map_or(&[][..], |s| s.files)) {
            rels.extend([rel.to_string(), format!("{KEPT}/{rel}"), format!("{APART}/{rel}")]);
        }
    }
    fs::warm(f.host, f.root, &rels)
}

/// Every picture that has or could have a sign, by the name it has in the table.
fn known(png: &str) -> Option<&'static str> {
    SIGNS.iter().map(|s| s.png).find(|p| *p == png)
}

/// The picture that a file goes with: the picture itself or one of its screens.
fn of(rel: &str) -> Option<&'static str> {
    known(rel).or_else(|| SCREENS.iter().find(|s| s.files.contains(&rel)).map(|s| s.png))
}

/// Leaves the pictures as they were before the signs: all of them, or the ones that have any of these files.
pub(super) fn lift(f: &Files, only: Option<&[&str]>) -> Result<()> {
    let mut drawn = load(f)?;
    let asked = |png: &str| only.is_none_or(|rels| rels.iter().any(|rel| of(rel) == Some(png)));
    let pictures: BTreeSet<&'static str> =
        drawn.pictures.keys().filter_map(|png| known(png)).filter(|png| asked(png)).collect();
    if only.is_some() && pictures.is_empty() {
        return Ok(());
    }
    let _kept = warm(f, &pictures);
    for png in pictures {
        let record = &drawn.pictures[png];
        let Some(before) = before(f, png, Some(record))? else { continue };
        for (rel, bytes) in before.files.iter().filter(|(rel, _)| record.files.contains_key(**rel)) {
            if !record.apart.contains(*rel) && (before.whole || f.kept(rel)?.as_ref() == Some(bytes)) {
                f.put(rel, None)?;
            }
            f.write(rel, bytes)?;
            f.retire(&format!("{APART}/{rel}"))?;
        }
    }
    drawn.pictures.retain(|png, _| !asked(png));
    if drawn.pictures.is_empty() {
        return f.retire(FILE);
    }
    f.write_json(FILE, &drawn)
}

/// How these files of the project would be without signs of Forge's: the ones that are not as they are.
pub(super) fn bare(f: &Files, rels: &[&str]) -> Result<BTreeMap<String, Vec<u8>>> {
    let pictures: BTreeSet<&'static str> = rels.iter().filter_map(|rel| of(rel)).collect();
    let mut out = BTreeMap::new();
    if pictures.is_empty() {
        return Ok(out);
    }
    let drawn = load(f)?;
    for (png, record) in pictures.into_iter().filter_map(|png| Some((png, drawn.pictures.get(png)?))) {
        let Some(before) = before(f, png, Some(record))? else { continue };
        out.extend(before.files.into_iter().map(|(rel, bytes)| (rel.to_string(), bytes)));
    }
    Ok(out)
}

/// Which signs change with these words, by picture.
fn wanted(words: &Words, base: Base, game: Game) -> BTreeMap<&'static str, Vec<(&'static Sign, Vec<String>)>> {
    let entries = list::entries(words, base, game);
    let table = Table::new(&entries);
    let mut out: BTreeMap<&'static str, Vec<_>> = BTreeMap::new();
    for sign in signs(game) {
        if let Some(texts) = sign.says(&table, base) {
            out.entry(sign.png).or_default().push((sign, texts));
        }
    }
    out
}

/// Draws the signs with these words. The pictures have none: it goes after [`lift`].
pub(super) fn put(f: &Files, words: &Words, base: Base, game: Game) -> Result<()> {
    let wanted = wanted(words, base, game);
    let _kept = warm(f, &wanted.keys().copied().collect());
    let (mut kit, mut all) = (Kit::new(*f), Drawn { format: FORMAT, ..Drawn::default() });
    for (png, signs) in wanted {
        let Some(files) = now(f, png)? else { continue };
        let (new, sums) = drawn(&mut kit, png, &files, &signs)?;
        let mut record = Record { signs: sums, ..Record::default() };
        for (rel, bytes) in new.iter().filter(|(rel, bytes)| files[*rel] != **bytes) {
            // The game's own is kept already: what goes apart is how it was with what the person has done to it.
            if f.kept(rel)?.is_some() {
                f.write(&format!("{APART}/{rel}"), &files[rel])?;
                record.apart.insert(rel.to_string());
                f.write(rel, bytes)?;
            } else {
                f.put(rel, Some(bytes))?;
            }
            record.files.insert(rel.to_string(), sum(bytes));
        }
        if !record.files.is_empty() {
            all.pictures.insert(png.to_string(), record);
        }
    }
    if all.pictures.is_empty() {
        return Ok(());
    }
    f.write_json(FILE, &all)
}

// ---------------------------------------------------------------- to show them

/// A sign of the game, before and after.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Shown {
    #[serde(serialize_with = "crate::picture::as_url")]
    pub before: Vec<u8>,
    #[serde(serialize_with = "crate::picture::as_url")]
    pub after: Vec<u8>,
}

/// One that is wider than this is not shown whole, but only what is written and a bit around it.
const WIDEST: usize = 128;

impl Sign {
    /// From where to where a sign is shown, with one text and with the other.
    fn part(&self, panels: [&Panel; 2]) -> (usize, usize) {
        let w = panels[0].w;
        let ink: Vec<Seen> = panels.iter().filter_map(|p| seen(p, self)).collect();
        match (ink.iter().map(|s| s.left).min(), ink.iter().map(|s| s.right).max()) {
            (Some(left), Some(right)) if w > WIDEST => (left.saturating_sub(SIDE), (right + SIDE).min(w)),
            _ => (0, w),
        }
    }

    /// The sign as it is seen in the game, between two of its columns.
    fn shown(&self, f: &Files, board: &Board, panel: &Panel, (from, to): (usize, usize)) -> Result<Vec<u8>> {
        let own = &board.picture.img.colours;
        let colours = match self.hues {
            Hues::Own(row) => own.get(row * 16..).unwrap_or_default().to_vec(),
            Hues::List(rel) => cover::read_colours(&f.bytes(rel)?, rel)?,
        };
        let mut px = Vec::with_capacity(panel.px.len() * 4);
        for point in panel.px.chunks(panel.w).flat_map(|row| &row[from..to]) {
            let [r, g, b] = colours.get(usize::from(low(*point))).copied().unwrap_or_default();
            px.extend([r, g, b, 255]);
        }
        cover::write_rgba(&px, to - from, panel.h)
    }
}

/// The signs that change with these words, before and after, in the order of the table: the ones that are seen most go
/// first. Two that look the same are said once.
pub(super) fn look(f: &Files, words: &Words, base: Base, game: Game) -> Result<Vec<Shown>> {
    let mut all: BTreeMap<usize, Shown> = BTreeMap::new();
    let was = load(f)?;
    let mut kit = Kit::new(*f);
    let wanted = wanted(words, base, game);
    let _kept = warm(f, &wanted.keys().copied().collect());
    for (png, signs) in wanted {
        let Some(before) = before(f, png, was.pictures.get(png))? else { continue };
        let (new, sums) = drawn(&mut kit, png, &before.files, &signs)?;
        if sums.is_empty() {
            continue;
        }
        let (old, new) = (Board::read(&before.files, png)?, Board::read(&new, png)?);
        for (sign, _) in signs.iter().filter(|(s, _)| sums.contains_key(s.id) && !s.style.letters.is_empty()) {
            let (Some(was), Some(is)) = (old.panel(&sign.at), new.panel(&sign.at)) else { continue };
            let part = sign.part([&was, &is]);
            let (before, after) = (sign.shown(f, &old, &was, part)?, sign.shown(f, &new, &is, part)?);
            // One that has only changed in another screen is not seen here.
            if before != after {
                let at = SIGNS.iter().position(|s| s.id == sign.id).unwrap_or_default();
                all.insert(at, Shown { before, after });
            }
        }
    }
    let mut out: Vec<Shown> = Vec::new();
    for shown in all.into_values() {
        if !out.contains(&shown) {
            out.push(shown);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests;
