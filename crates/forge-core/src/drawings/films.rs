//! What is seen in the opening movie and in the credits: the drawings that move, and the big pictures behind them.
//! Also what is seen in the battles, on the maps and in the menus, that is kept in the same way.
//!
//! `films.json` and `world.json` say where each one is in the engine: its squares of 8×8 points in a picture, its lists of colours,
//! and the map that puts the squares in place, if it is a big one. Several of them share a picture or a list, so what
//! the game came with and what there is now are looked at together, and what ends up as the game had it is the game's
//! again.

use super::sheet::{
    self, count, digits, five, settle, sixteen, Colour, Fit, Frame as Painted, Paint, Place, Sheet, COLOURS,
};
use super::squares::{self, seen, simpler, turned, Look, Points, Wall, SIDE};
use super::{Brought, Colours, Move, Opened, Pose, Step, Subject};
use crate::cover::{closest, merge, read_colours, read_tiles, write_colours, write_indexed, Indexed};
use crate::error::{ForgeError, Result};
use crate::fsx as fs;
use crate::kept::Files;
use crate::pokeart::{wide, write_sprite};
use crate::project::Game;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::sync::OnceLock;

// ---------------------------------------------------------------- where they are

#[derive(Deserialize)]
struct Table {
    scenes: Vec<Scene>,
    pictures: Vec<Film>,
}

/// A part of a film, with what is seen in it.
#[derive(Deserialize)]
struct Scene {
    game: Game,
    film: String,
    scene: String,
    pictures: Vec<String>,
}

/// Something that is seen in a film.
#[derive(Deserialize)]
pub(super) struct Film {
    pub id: String,
    game: Game,
    png: String,
    /// Its points are numbers of a list of 256, and not of one of 16.
    #[serde(default)]
    deep: bool,
    /// The lists of sixteen colours it has.
    lists: Vec<Line>,
    /// How many squares the picture can have.
    most: usize,
    /// Of each pose.
    size: (usize, usize),
    poses: Vec<Frame>,
    #[serde(default)]
    moves: Vec<Motion>,
    map: Option<Map>,
    /// The map, when it is in the code of the game: what Forge draws goes in files of its own.
    cells: Option<Vec<u16>>,
    /// Another screen of the game has the same files: what Forge draws goes in files of its own too.
    #[serde(default)]
    own: bool,
    /// What Forge draws goes in a picture of its own, one pose under another, with fifteen colours that nobody else
    /// has, and the game is told to look there (see `world.rs`): the colours the engine has for it are the ones of
    /// its people, or there are poses that it does not have.
    #[serde(default)]
    strip: bool,
    /// Squares the code of the game uses for something else.
    #[serde(default)]
    keep: Vec<usize>,
    /// Numbers of squares that are not of its picture: there the game has something else, from one to before another.
    #[serde(default)]
    held: Vec<[usize; 2]>,
    /// The maps of other screens that are made with this picture.
    #[serde(default)]
    others: Vec<Map>,
    /// The colours it has other times it is seen.
    #[serde(default)]
    looks: Vec<Other>,
    /// What the first ones are called.
    base: Option<String>,
    /// Colours of other lists that go with one of these: the ones it lights up or comes in with.
    #[serde(default)]
    echo: Vec<Echo>,
    /// Colours the game sets as the film goes.
    #[serde(default)]
    fixed: Vec<usize>,
    /// Colours the game sets that go with another one of the drawing: it swaps the two all the time, or comes in with
    /// one and stays with the other.
    #[serde(default)]
    after: Vec<Follows>,
    /// How these are seen.
    #[serde(default)]
    shown: BTreeMap<usize, Colour>,
    /// The see-through number is seen here: it goes in the drawing as this one.
    zero: Option<u8>,
    /// It has the colours of this Pokémon in a battle.
    mon: Option<String>,
}

/// Sixteen colours of a file.
#[derive(Clone, Deserialize)]
struct Line {
    file: String,
    line: usize,
    /// How a map calls them.
    #[serde(default)]
    slot: u8,
}

#[derive(Deserialize)]
struct Frame {
    key: String,
    #[serde(default)]
    n: usize,
    /// First square, how many across and down, and where in the pose.
    #[serde(default)]
    parts: Vec<[usize; 5]>,
    /// The corner of a map. It goes on from the other side past the edge.
    at: Option<(usize, usize)>,
    /// The engine has this pose in another picture, that it paints with the colours of this drawing.
    png: Option<String>,
}

#[derive(Deserialize)]
struct Motion {
    key: String,
    /// Which pose, for how many frames of the game, and 1 if it is seen in a mirror.
    steps: Vec<Vec<usize>>,
}

/// The size is in squares.
#[derive(PartialEq, Eq, PartialOrd, Ord, Clone, Deserialize)]
struct Map {
    file: String,
    #[serde(default)]
    from: usize,
    w: usize,
    h: usize,
}

#[derive(Deserialize)]
struct Other {
    key: String,
    lists: Vec<Line>,
}

#[derive(Deserialize)]
struct Echo {
    file: String,
    at: usize,
    of: usize,
    by: (i32, i32),
}

/// A colour of a drawing that is always as far from another one as it came.
#[derive(Deserialize)]
struct Follows {
    of: usize,
    at: usize,
    /// Also the other times it is seen.
    #[serde(default)]
    always: bool,
}

fn table() -> &'static Table {
    static TABLE: OnceLock<Table> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut all: Table = serde_json::from_str(include_str!("films.json")).expect("films.json");
        let Table { scenes, pictures } = world(include_str!("world.json")).expect("world.json");
        all.scenes.extend(scenes);
        all.pictures.extend(pictures);
        all
    })
}

/// The table of what is not in the films. What does not say its game is the same in both.
fn world(text: &str) -> serde_json::Result<Table> {
    use serde_json::Value;
    let mut all: BTreeMap<String, Vec<Value>> = serde_json::from_str(text)?;
    for list in all.values_mut() {
        let each = |one: Value| {
            let games: &[&str] = if one.get("game").is_some() { &[] } else { &["emerald", "firered"] };
            let of = |game: &&str| {
                let mut of = one.clone();
                of["game"] = (*game).into();
                of
            };
            let both: Vec<Value> = games.iter().map(of).collect();
            if both.is_empty() {
                vec![one]
            } else {
                both
            }
        };
        *list = std::mem::take(list).into_iter().flat_map(each).collect();
    }
    serde_json::from_value(serde_json::to_value(all)?)
}

pub(super) fn find(game: Game, id: &str) -> Result<&'static Film> {
    let film = table().pictures.iter().find(|p| p.game == game && p.id == id);
    film.ok_or_else(|| ForgeError::new("drawing_file", id))
}

/// A part of a film and what there is to draw of it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Reel {
    /// `intro`, `credits`, or `world`: what is seen in the battles, in the menus and on the maps.
    pub film: &'static str,
    pub scene: &'static str,
    pub pictures: Vec<Subject>,
}

/// Everything that is seen in the films of a game, in order.
pub(super) fn reels(game: Game) -> Vec<Reel> {
    let one = |s: &'static Scene| Reel {
        film: &s.film,
        scene: &s.scene,
        pictures: s.pictures.iter().map(|id| Subject::Film { id: id.clone() }).collect(),
    };
    table().scenes.iter().filter(|s| s.game == game).map(one).collect()
}

/// What only the drawings of the films have.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct InFilm {
    /// What the colours of the drawing are called, and then its other ones. Empty if it always has the same.
    pub looks: Vec<String>,
    /// Colours the game sets by itself while the film goes.
    pub fixed: Vec<usize>,
    /// The ones of those that go with another one of the drawing.
    pub after: Vec<After>,
    /// The colours each of the ones that share its lists is painted with: with the rest it does not change.
    pub theirs: BTreeMap<String, Vec<usize>>,
    /// The ones that get their own colours back when it does.
    pub back: Vec<String>,
    /// Two squares of the drawing that are the same one in the game: which pose, and where.
    pub twins: Vec<[[usize; 3]; 2]>,
    /// How many different squares it takes with the others in its file, and how many fit. `None` if it does not matter.
    pub squares: Option<(usize, usize)>,
    /// The Pokémon that gives it its colours.
    pub mon: Option<String>,
    /// There is nothing behind it: an image covers it whole.
    pub whole: bool,
}

/// A colour that changes with another one: which, and how the two came each of the times they are seen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct After {
    pub of: usize,
    pub at: usize,
    pub came: Vec<[Colour; 2]>,
}

// ---------------------------------------------------------------- its files

/// One as the game came with it, and as it is now.
type Both<T> = [T; 2];
const FIRST: usize = 0;
const NOW: usize = 1;

/// The files some drawings of the films are in, to look at them and change them together.
struct Shelf<'a> {
    f: &'a Files<'a>,
    pictures: BTreeMap<&'static str, Both<Indexed>>,
    lists: BTreeMap<&'static str, Both<Vec<Colour>>>,
    maps: BTreeMap<&'static str, Both<Vec<u8>>>,
    /// The picture of Forge that goes in the place of one that is in the code: its squares, map and colours.
    own: Option<(Vec<Points>, Vec<u16>, Vec<Colour>)>,
}

fn is_picture(rel: &str) -> bool {
    rel.ends_with(".png")
}

/// The drawings that are in the same picture, this one too.
fn together(film: &'static Film) -> impl Iterator<Item = &'static Film> {
    table().pictures.iter().filter(move |p| p.game == film.game && p.png == film.png)
}

/// Every one of the table that goes in a picture of its own, with where it is.
pub(super) fn strips(game: Game) -> impl Iterator<Item = &'static str> {
    table().pictures.iter().filter(move |p| p.game == game && p.strip).map(|p| p.id.as_str())
}

/// The picture of Forge of one of those, with its colours inside: a pose under another.
pub(super) fn strip(id: &str) -> String {
    format!("graphics/forge/{id}.png")
}

/// Which poses of one of those are not as the game had them. If the person has only drawn some, the others are not
/// seen in the middle.
pub(super) fn drawn(f: &Files, game: Game, id: &str) -> Result<Vec<usize>> {
    let film = find(game, id)?;
    let shelf = Shelf::read(f, film)?;
    let [first, now] = [FIRST, NOW].map(|when| shelf.sheet(film, None, when));
    let (first, now) = (first?, now?);
    Ok((0..film.poses.len()).filter(|&n| first.poses[n] != now.poses[n]).collect())
}

/// How many squares there are now in the picture one of them is in.
pub(super) fn how_many(f: &Files, game: Game, id: &str) -> Result<usize> {
    let film = find(game, id)?;
    let img = read_tiles(&f.bytes(&film.png)?, &film.png).map_err(|e| f.bad(e.detail))?;
    Ok(img.w / SIDE * (img.h / SIDE))
}

/// The numbers no square of that picture can have, because the game has something else there.
pub(super) fn held(game: Game, id: &str) -> Result<&'static [[usize; 2]]> {
    Ok(&find(game, id)?.held)
}

/// The files of Forge for a drawing that the game puts together in its code: its picture, map and colours.
pub(super) fn own(id: &str) -> [String; 3] {
    ["png", "bin", "pal"].map(|ext| format!("graphics/credits/forge/{id}.{ext}"))
}

/// The size, in squares, of the map of one of those: the one of the screen, and the one of the file of Forge.
const SCREEN: (usize, usize) = (32, 20);
const OWN: Map = Map { file: String::new(), from: 0, w: 32, h: 32 };
/// Squares in a row of its picture.
const ACROSS: usize = 16;

impl Film {
    /// What Forge draws of it goes in files of its own.
    fn apart(&self) -> bool {
        self.own || self.strip || self.cells.is_some()
    }

    /// Every line of colours it has to do with.
    fn lines(&self) -> impl Iterator<Item = &Line> {
        self.lists.iter().chain(self.looks.iter().flat_map(|l| &l.lists))
    }

    /// The files of the engine it is in, with the ones it shares them with.
    fn rels(&'static self) -> (BTreeSet<&'static str>, BTreeSet<&'static str>, BTreeSet<&'static str>) {
        let (mut pictures, mut lists, mut maps) =
            (BTreeSet::from([self.png.as_str()]), BTreeSet::new(), BTreeSet::new());
        pictures.extend(self.poses.iter().filter_map(|p| p.png.as_deref()));
        let files = self.lines().map(|l| &l.file).chain(self.echo.iter().map(|e| &e.file));
        for rel in files.filter(|_| self.mon.is_none()) {
            if is_picture(rel) { &mut pictures } else { &mut lists }.insert(rel.as_str());
        }
        for film in together(self) {
            maps.extend(film.map.iter().chain(&film.others).map(|m| m.file.as_str()));
        }
        (pictures, lists, maps)
    }

    /// Where the square of each place of its poses is in its picture: pose, corner in it, and number.
    fn parts(&self) -> impl Iterator<Item = (usize, (usize, usize), usize)> + '_ {
        self.poses.iter().enumerate().flat_map(|(n, pose)| {
            pose.parts.iter().flat_map(move |&[tile, w, h, x, y]| {
                (0..w * h).map(move |i| (n, (x + i % w * SIDE, y + i / w * SIDE), tile + i))
            })
        })
    }

    fn twins(&self) -> Vec<[[usize; 3]; 2]> {
        // In a picture of its own each pose has its squares.
        if self.strip {
            return Vec::new();
        }
        let mut at: BTreeMap<usize, Vec<[usize; 3]>> = BTreeMap::new();
        self.parts().for_each(|(pose, (x, y), n)| at.entry(n).or_default().push([pose, x, y]));
        let two = |all: Vec<[usize; 3]>| all.windows(2).map(|w| [w[0], w[1]]).collect::<Vec<_>>();
        at.into_values().flat_map(two).collect()
    }

    /// The place of the map of each square of a pose, row by row.
    fn places(&self, corner: (usize, usize), (w, h): (usize, usize)) -> impl Iterator<Item = usize> {
        let (x, y) = (corner.0 / SIDE, corner.1 / SIDE);
        let (across, down) = (self.size.0 / SIDE, self.size.1 / SIDE);
        (0..across * down).map(move |i| (y + i / across) % h * w + (x + i % across) % w)
    }

    /// From a number of the picture to a point of the drawing, and back.
    fn shown_as(&self, raw: u8) -> u8 {
        if raw == 0 {
            return self.zero.unwrap_or(0);
        }
        if !self.deep {
            return raw % 16;
        }
        // One of a list that is not of this drawing is not there.
        let at = self.lists.iter().position(|l| l.slot == raw / 16);
        at.map_or(0, |k| k as u8 * 16 + raw % 16)
    }

    fn kept_as(&self, point: u8) -> u8 {
        if point.is_multiple_of(16) || Some(point) == self.zero {
            0
        } else if self.deep {
            self.lists[point as usize / 16].slot * 16 + point % 16
        } else {
            point % 16
        }
    }

    /// The place in its file of a colour of one of its lists.
    fn spot(&self, line: &Line, n: usize) -> usize {
        line.line * COLOURS + if self.zero == Some(n as u8) { 0 } else { n }
    }

    /// Where one of the colours of the drawing is, each of the times it is seen.
    fn spots(&'static self, n: usize) -> impl Iterator<Item = (&'static str, usize)> {
        std::iter::once(&self.lists).chain(self.looks.iter().map(|l| &l.lists)).map(move |lists| {
            let line = &lists[n / COLOURS];
            (line.file.as_str(), self.spot(line, n % COLOURS))
        })
    }

    /// Which of the colours of the drawing are in one of these places.
    fn among(&'static self, spots: &BTreeSet<(&str, usize)>) -> Vec<usize> {
        let all = (0..self.lists.len() * COLOURS).filter(|n| !n.is_multiple_of(COLOURS));
        all.filter(|&n| self.spots(n).any(|at| spots.contains(&at))).collect()
    }
}

/// The places of a map in the order they are in its file: the big ones go in blocks of 32×32.
fn order(map: &Map, deep: bool) -> impl Iterator<Item = usize> + '_ {
    const BLOCK: usize = 32;
    let whole = deep || (map.w <= BLOCK && map.h <= BLOCK);
    (0..map.w * map.h).map(move |i| {
        if whole {
            return i;
        }
        let (block, at) = (i / (BLOCK * BLOCK), i % (BLOCK * BLOCK));
        let across = map.w / BLOCK;
        (block / across * BLOCK + at / BLOCK) * map.w + block % across * BLOCK + at % BLOCK
    })
}

/// What a map has in each of its places, row by row.
fn entries(map: &Map, bytes: &[u8], deep: bool) -> Option<Vec<u16>> {
    let mut out = vec![0; map.w * map.h];
    for (n, at) in order(map, deep).enumerate() {
        out[at] = if deep {
            *bytes.get(map.from + n)? as u16
        } else {
            let b = bytes.get(map.from + n * 2..)?.first_chunk::<2>()?;
            u16::from_le_bytes(*b)
        };
    }
    Some(out)
}

fn put_entries(map: &Map, bytes: &mut [u8], deep: bool, entries: &[u16]) {
    for (n, at) in order(map, deep).enumerate() {
        if deep {
            bytes[map.from + n] = entries[at] as u8;
        } else {
            bytes[map.from + n * 2..][..2].copy_from_slice(&entries[at].to_le_bytes());
        }
    }
}

/// The squares of a picture, in the order the game's tools take them.
fn split(img: &Indexed, deep: bool) -> Vec<Points> {
    let across = img.w / SIDE;
    let one = |n: usize| -> Points {
        std::array::from_fn(|i| {
            let raw = img.px[(n / across * SIDE + i / SIDE) * img.w + n % across * SIDE + i % SIDE];
            if deep {
                raw
            } else {
                raw % 16
            }
        })
    };
    (0..across * (img.h / SIDE)).map(one).collect()
}

/// Where a point of a square is in its picture.
fn dot(img: &Indexed, n: usize, i: usize) -> usize {
    let across = img.w / SIDE;
    (n / across * SIDE + i / SIDE) * img.w + n % across * SIDE + i % SIDE
}

impl<'a> Shelf<'a> {
    fn read(f: &'a Files<'a>, film: &'static Film) -> Result<Shelf<'a>> {
        let (pictures, lists, maps) = film.rels();
        let all: Vec<&str> = pictures.iter().chain(&lists).chain(&maps).copied().collect();
        let kept: Vec<String> = all.iter().map(|rel| format!("{}/{rel}", crate::kept::KEPT)).collect();
        let _kept =
            fs::warm(f.host, f.root, &all.iter().copied().chain(kept.iter().map(String::as_str)).collect::<Vec<_>>());
        // The signs with the words of the world are not the person's: they go over whatever has been drawn.
        let bare = crate::words::without_signs(f, &all)?;
        let now = |rel: &str| bare.get(rel).map_or_else(|| f.bytes(rel), |bytes| Ok(bytes.clone()));
        let both = |rel: &str| -> Result<Both<Vec<u8>>> { Ok([f.original(rel)?, now(rel)?]) };
        let bad = |e: ForgeError| f.bad(e.detail);
        let mut out = Shelf { f, pictures: BTreeMap::new(), lists: BTreeMap::new(), maps: BTreeMap::new(), own: None };
        for rel in pictures {
            let [first, now] = both(rel)?;
            out.pictures.insert(rel, [read_tiles(&first, rel).map_err(bad)?, read_tiles(&now, rel).map_err(bad)?]);
        }
        for rel in lists {
            let [first, now] = both(rel)?;
            out.lists.insert(rel, [read_colours(&first, rel).map_err(bad)?, read_colours(&now, rel).map_err(bad)?]);
        }
        for rel in maps {
            out.maps.insert(rel, both(rel)?);
        }
        let [mut png, map, pal] = own(&film.id);
        if film.strip {
            png = strip(&film.id);
        }
        // The ones that were given back are empty until they are gone.
        let there = if film.apart() { f.maybe(&png)?.filter(|bytes| !bytes.is_empty()) } else { None };
        if let (Some(bytes), true) = (&there, film.strip) {
            let img = read_tiles(bytes, &png).map_err(bad)?;
            out.own = Some((split(&img, false), Vec::new(), img.colours));
        } else if let Some(bytes) = there {
            let squares = split(&read_tiles(&bytes, &png).map_err(bad)?, false);
            let entries = entries(&OWN, &f.bytes(&map)?, false).ok_or_else(|| f.bad(map))?;
            out.own = Some((squares, entries, read_colours(&f.bytes(&pal)?, &pal).map_err(bad)?));
        }
        Ok(out)
    }

    /// The colours of a file. The ones of a Pokémon are not here.
    fn colours(&self, rel: &str, when: usize) -> &[Colour] {
        match (self.pictures.get(rel), self.lists.get(rel)) {
            (Some(both), _) => &both[when].colours,
            (_, Some(both)) => &both[when],
            _ => &[],
        }
    }

    /// Another colour in a list. One that is the game's own is written as the game has it.
    fn dye(&mut self, rel: &str, at: usize, new: Colour) {
        let both = match self.pictures.get_mut(rel) {
            Some([first, now]) => [&mut first.colours, &mut now.colours],
            None => self.lists.get_mut(rel).unwrap().each_mut(),
        };
        let [first, now] = both;
        let there = first.get(at).copied();
        if now.len() <= at {
            if five(new) == [0; 3] {
                return;
            }
            now.resize(at / COLOURS * COLOURS + COLOURS, [0; 3]);
        }
        if there.is_some_and(|c| five(c) == five(new)) {
            now[at] = there.unwrap_or_default();
        } else if five(now[at]) != five(new) {
            now[at] = new;
        }
    }

    /// Sixteen colours for each of these lists.
    fn painted(&self, film: &Film, lines: &[Line], when: usize) -> Vec<Colour> {
        let mut out = Vec::with_capacity(lines.len() * COLOURS);
        for line in lines {
            let all = self.colours(&line.file, when);
            out.extend((0..COLOURS).map(|n| all.get(film.spot(line, n)).copied().unwrap_or_default()));
        }
        for (&at, &c) in &film.shown {
            out[at] = c;
        }
        out
    }

    /// The drawing as the game came with it, or as it is now. `mon`: the colours of the Pokémon that gives it its own.
    fn sheet(&self, film: &'static Film, mon: Option<&[Colour]>, when: usize) -> Result<Sheet> {
        let bad = || self.f.bad(film.png.as_str());
        let (w, h) = film.size;
        let img = &self.pictures[film.png.as_str()][when];
        let mut poses = vec![vec![0; w * h]; film.poses.len()];
        let mut put = |pose: usize, (x, y): (usize, usize), points: Points| {
            for (i, p) in points.into_iter().enumerate() {
                poses[pose][(y + i / SIDE) * w + x + i % SIDE] = p;
            }
        };
        let own = self.own.as_ref().filter(|_| when == NOW);
        let squares = own.map_or_else(|| split(img, film.deep), |(squares, ..)| squares.clone());
        let each = w / SIDE * (h / SIDE);
        for (pose, at, n) in film.parts() {
            let square = match &film.poses[pose].png {
                _ if film.strip && own.is_some() => {
                    squares.get(pose * each + at.1 / SIDE * (w / SIDE) + at.0 / SIDE).copied()
                }
                Some(other) => split(&self.pictures[other.as_str()][when], film.deep).get(n).copied(),
                None => squares.get(n).copied(),
            };
            put(pose, at, square.ok_or_else(bad)?.map(|p| film.shown_as(p)));
        }
        let map = match (&film.map, &film.cells, own.filter(|_| !film.strip)) {
            (.., Some((_, own, _))) => Some((own.clone(), (OWN.w, OWN.h))),
            (_, Some(cells), _) => Some((cells.clone(), SCREEN)),
            (Some(map), ..) => {
                let bytes = &self.maps[map.file.as_str()][when];
                Some((entries(map, bytes, film.deep).ok_or_else(bad)?, (map.w, map.h)))
            }
            _ => None,
        };
        if let Some((entries, size)) = map {
            for (pose, at) in film.poses.iter().enumerate().filter_map(|(n, p)| Some((n, p.at?))) {
                for (n, place) in film.places(at, size).enumerate() {
                    let look = seen(&squares, entries[place], film.deep);
                    let list = film.lists.iter().position(|l| film.deep || l.slot == look.list);
                    let blank = look.points == [0; SIDE * SIDE];
                    // The numbers of a deep one say which list they are of.
                    let k = if film.deep { 0 } else { list.or(blank.then_some(0)).ok_or_else(bad)? as u8 * 16 };
                    let points = look.points.map(|p| if p == 0 { film.shown_as(0) } else { k + film.shown_as(p) });
                    put(pose, (n % (w / SIDE) * SIDE, n / (w / SIDE) * SIDE), points);
                }
            }
        }
        let colours = match (mon, own) {
            (Some(colours), _) => sixteen(colours),
            (_, Some((.., colours))) => sixteen(colours),
            _ => self.painted(film, &film.lists, when),
        };
        Ok(Sheet {
            width: w,
            height: h,
            poses: poses.iter().map(|p| digits(p)).collect(),
            colours,
            shiny: None,
            looks: film.looks.iter().map(|l| self.painted(film, &l.lists, when)).collect(),
            list: film.mon.is_some().then_some(0),
        })
    }

    /// The colours that go with another one of the drawing.
    fn after(&self, film: &'static Film) -> Vec<After> {
        let one = |it: &Follows| {
            let lists = std::iter::once(&film.lists).chain(film.looks.iter().map(|l| &l.lists).filter(|_| it.always));
            let came = lists.map(|lists| self.painted(film, lists, FIRST)).map(|all| [all[it.of], all[it.at]]);
            After { of: it.of, at: it.at, came: came.collect() }
        };
        film.after.iter().map(one).collect()
    }

    /// The drawing with those as they are left.
    fn followed(&self, film: &'static Film, sheet: &Sheet) -> Sheet {
        let mut out = sheet.clone();
        for it in self.after(film) {
            for (list, [was, there]) in std::iter::once(&mut out.colours).chain(&mut out.looks).zip(it.came) {
                list[it.at] = along(there, was, list[it.of], (1, 1));
            }
        }
        out
    }

    /// Has the colours of a drawing changed. The ones the game sets by itself stay.
    fn dyed(&mut self, film: &'static Film, sheet: &Sheet) {
        let sheet = &self.followed(film, sheet);
        let free = |at: usize| !film.fixed.contains(&at) || film.after.iter().any(|a| a.at == at);
        for (lists, colours) in
            std::iter::once((&film.lists, &sheet.colours)).chain(film.looks.iter().map(|l| &l.lists).zip(&sheet.looks))
        {
            for (at, &c) in colours.iter().enumerate().filter(|(at, _)| at % COLOURS != 0 && free(*at)) {
                let line = &lists[at / COLOURS];
                self.dye(&line.file, film.spot(line, at % COLOURS), c);
            }
        }
        for echo in &film.echo {
            // As far from what the game had there as the colour it goes with is from what it was.
            let line = &film.lists[echo.of / COLOURS];
            let from = film.spot(line, echo.of % COLOURS);
            let [was, now] = [FIRST, NOW].map(|when| self.colours(&line.file, when)[from]);
            let there = self.colours(&echo.file, FIRST).get(echo.at).copied().unwrap_or_default();
            self.dye(&echo.file, echo.at, along(there, was, now, echo.by));
        }
    }

    /// The drawings that move are in their squares and nowhere else. A point that is the game's again has the number
    /// it had, even if others show the same.
    fn stamp(&mut self, film: &'static Film, before: &[Vec<u8>], points: &[Vec<u8>]) {
        let [first, now] = self.pictures.get_mut(film.png.as_str()).unwrap();
        for (pose, (x, y), n) in film.parts() {
            for i in 0..SIDE * SIDE {
                let at = (y + i / SIDE) * film.size.0 + x + i % SIDE;
                let new = points[pose][at];
                if new == before[pose][at] {
                    continue;
                }
                let px = dot(now, n, i);
                let old = if film.deep { 0 } else { now.px[px] / 16 * 16 };
                now.px[px] = if film.shown_as(first.px[px]) == new { first.px[px] } else { old + film.kept_as(new) };
            }
        }
    }

    /// Every map that is made with the same picture, once.
    fn maps(film: &'static Film) -> Vec<&'static Map> {
        let mut out: Vec<&Map> = Vec::new();
        for map in together(film).filter_map(|p| p.map.as_ref()) {
            if !out.contains(&map) {
                out.push(map);
            }
        }
        out
    }

    /// All that is made with the squares of a picture, with this drawing like that. Also, which of its places are the
    /// ones of the drawing: each square of each pose, in order.
    fn wall(&self, film: &'static Film, sheet: &Sheet) -> Result<(Wall, Vec<usize>)> {
        let points = sheet.points()?;
        let mut mine = Vec::new();
        if film.apart() {
            // All in files of its own: there is nothing of the game's to respect.
            let blank = Look::new([0; SIDE * SIDE], 0);
            let mut wanted = vec![blank; OWN.w * OWN.h];
            for (i, place) in film.places(film.poses[0].at.unwrap_or_default(), (OWN.w, OWN.h)).enumerate() {
                wanted[place] = film.look(&square(&points[0], film.size.0, i), &sheet.colours);
                mine.push(place);
            }
            let (squares, entries) = (vec![blank.points], vec![0; wanted.len()]);
            let (keep, held) = (HashSet::new(), Vec::new());
            let (across, most) = (ACROSS, film.most);
            return Ok((Wall { squares, across, most, deep: false, keep, held, entries, wanted }, mine));
        }
        let before = self.sheet(film, None, NOW)?.points()?;
        let bad = || self.f.bad(film.png.as_str());
        let [first, now] = &self.pictures[film.png.as_str()];
        let (squares, today) = (split(first, film.deep), split(now, film.deep));
        let mut keep: HashSet<usize> = together(film).flat_map(|p| p.keep.iter().copied()).collect();
        for map in together(film).flat_map(|p| &p.others) {
            let all = entries(map, &self.maps[map.file.as_str()][FIRST], film.deep).ok_or_else(bad)?;
            keep.extend(all.into_iter().map(|e| squares::number(e, film.deep)));
        }
        let (mut had, mut wanted) = (Vec::new(), Vec::new());
        for map in Shelf::maps(film) {
            let [first, now] = [FIRST, NOW].map(|when| entries(map, &self.maps[map.file.as_str()][when], film.deep));
            let now = now.ok_or_else(bad)?;
            let mut looks: Vec<Look> = now.iter().map(|&e| seen(&today, e, film.deep)).collect();
            if film.map.as_ref() == Some(map) {
                for (n, at) in film.poses.iter().enumerate().filter_map(|(n, p)| Some((n, p.at?))) {
                    for (i, place) in film.places(at, (map.w, map.h)).enumerate() {
                        mine.push(wanted.len() + place);
                        let new = square(&points[n], film.size.0, i);
                        if new != square(&before[n], film.size.0, i) {
                            looks[place] = film.look(&new, &sheet.colours);
                        }
                    }
                }
            }
            had.extend(first.ok_or_else(bad)?);
            wanted.extend(looks);
        }
        let most = together(film).map(|p| p.most).min().unwrap_or(film.most);
        let (across, held) = (first.w / SIDE, film.held.clone());
        Ok((Wall { squares, across, most, deep: film.deep, keep, held, entries: had, wanted }, mine))
    }

    /// Puts the squares of a big picture, and the maps of all that are made with them.
    fn lay(&mut self, film: &'static Film, wall: &Wall) -> Result<()> {
        let built = wall.build().ok_or_else(|| crowded(wall.needed()))?;
        let line = |list: u8| {
            let own = together(film).flat_map(|p| &p.lists).find(|l| l.slot == list && l.file == film.png);
            own.map_or(0, |l| l.line as u8 * 16)
        };
        let [first, now] = self.pictures.get_mut(film.png.as_str()).unwrap();
        let colours = std::mem::take(&mut now.colours);
        *now = Indexed { h: built.count / wall.across * SIDE, colours, ..first.clone() };
        now.px.resize(now.w * now.h, 0);
        for (&n, look) in &built.new {
            for (i, &p) in look.points.iter().enumerate() {
                let at = dot(now, n, i);
                now.px[at] = if film.deep { p } else { line(look.list) + p };
            }
        }
        let mut from = 0;
        for map in Shelf::maps(film) {
            let all = &built.entries[from..][..map.w * map.h];
            from += all.len();
            let [_, now] = self.maps.get_mut(map.file.as_str()).unwrap();
            put_entries(map, now, film.deep, all);
        }
        Ok(())
    }

    /// Leaves the files so. One that is as the game had it goes back to being the game's.
    fn write(&mut self, film: &'static Film) -> Result<()> {
        // A grey picture has no colours inside: with some, its numbers are what they say.
        let colours = sixteen(&self.painted(film, &film.lists, NOW));
        for (rel, [first, now]) in &mut self.pictures {
            let same = now.px == first.px && (first.colours.is_empty() || now.colours == first.colours);
            if same {
                self.f.put(rel, None)?;
                continue;
            }
            if now.colours.is_empty() {
                now.colours = colours.clone();
            }
            let big = now.colours.len() > COLOURS || now.px.iter().any(|&p| p as usize >= COLOURS);
            self.f.put(rel, Some(&if big { write_indexed(now)? } else { write_sprite(now)? }))?;
        }
        for (rel, [first, now]) in &self.lists {
            self.f.put(rel, (now != first).then(|| write_colours(now)).as_deref())?;
        }
        for (rel, [first, now]) in &self.maps {
            self.f.put(rel, (now != first).then_some(now))?;
        }
        Ok(())
    }
}

/// A colour of the game's as far from it as another one is from what it was.
fn along(there: Colour, was: Colour, now: Colour, (part, whole): (i32, i32)) -> Colour {
    let [there5, was, now] = [there, was, now].map(five);
    let moved = |i: usize| {
        let by = (now[i] as i32 - was[i] as i32) * part;
        (there5[i] as i32 + (by + by.signum() * whole / 2) / whole).clamp(0, 31) as u8
    };
    if was == now {
        there
    } else {
        wide([moved(0), moved(1), moved(2)])
    }
}

/// A square of a drawing, by its number, row by row.
pub(super) fn square(points: &[u8], width: usize, n: usize) -> Points {
    let across = width / SIDE;
    std::array::from_fn(|i| points[(n / across * SIDE + i / SIDE) * width + n % across * SIDE + i % SIDE])
}

impl Film {
    /// What a square of the drawing is in a map. It can only have one list: the one most of its points are of, and the
    /// others take the colour of it that is the most like theirs.
    fn look(&self, points: &Points, colours: &[Colour]) -> Look {
        if self.deep {
            return Look::new(points.map(|p| self.kept_as(p)), 0);
        }
        let k = main_list(points);
        Look::new(points.map(|p| of_list(p, k, colours) % 16), self.lists[k].slot)
    }
}

/// The list most of the points of a square are of.
pub(super) fn main_list(points: &Points) -> usize {
    let mut count = [0; 4];
    points.iter().filter(|p| !p.is_multiple_of(16)).for_each(|&p| count[p as usize / COLOURS % 4] += 1);
    (0..4).rev().max_by_key(|&k| count[k]).unwrap_or(0)
}

/// A point as one of that list.
pub(super) fn of_list(p: u8, k: usize, colours: &[Colour]) -> u8 {
    if p.is_multiple_of(16) {
        0
    } else if p as usize / COLOURS == k {
        p
    } else {
        (k * COLOURS + 1 + closest(&colours[k * COLOURS + 1..][..COLOURS - 1], colours[p as usize])) as u8
    }
}

fn crowded((used, most): (usize, usize)) -> ForgeError {
    ForgeError::new("drawing_squares", format!("{used}/{most}"))
}

// ---------------------------------------------------------------- one of them

impl Film {
    /// The Pokémon that gives it its colours.
    pub(super) fn mon(&self) -> Option<&str> {
        self.mon.as_deref()
    }

    /// It grows until it is as in its last pose, and stays like that.
    pub(super) fn comes_out(&self) -> bool {
        self.poses.last().is_some_and(|p| p.key == "balloon_out")
    }

    /// It is made of squares that a map puts in place.
    fn mapped(&self) -> bool {
        self.map.is_some() || self.cells.is_some()
    }

    /// The drawing is one of this, and its colours the ones there are.
    fn check(&self, sheet: &Sheet) -> Result<()> {
        let lists = |list: &[Colour]| list.len() == self.lists.len() * COLOURS;
        let sound = (sheet.width, sheet.height) == self.size
            && sheet.poses.len() == self.poses.len()
            && sheet.looks.len() == self.looks.len()
            && lists(&sheet.colours);
        let what = || format!("{}×{}×{}", sheet.width, sheet.height, sheet.poses.len());
        sound.then_some(()).ok_or_else(|| ForgeError::new("drawing_bad", what()))
    }

    fn poses(&self) -> Vec<Pose> {
        self.poses.iter().map(|p| Pose { key: p.key.clone(), side: None, n: p.n }).collect()
    }

    fn moves(&self) -> Vec<Move> {
        // The screen is drawn some sixty times a second.
        let step = |s: &Vec<usize>| Step { pose: s[0], ms: (s[1] * 1000 / 60) as u32, flip: s.get(2) == Some(&1) };
        self.moves
            .iter()
            .map(|m| Move { key: m.key.clone(), side: None, steps: m.steps.iter().map(step).collect() })
            .collect()
    }

    /// The others whose colours change with these.
    fn tinted(&self) -> Vec<String> {
        let mine: Vec<(&str, usize)> = self.lines().map(|l| (l.file.as_str(), l.line)).collect();
        let shares = |p: &&Film| {
            p.game == self.game && p.id != self.id && p.lines().any(|l| mine.contains(&(l.file.as_str(), l.line)))
        };
        // The ones that go in a picture of their own have the colours of the game until they are drawn.
        let with_own = |p: &&Film| p.mon.is_none() && (!p.apart() || p.strip);
        let all = table().pictures.iter().filter(shares).filter(with_own);
        all.filter(|_| self.mon.is_none() && !self.apart()).map(|p| p.id.clone()).collect()
    }
}

/// It is the same drawing, or one that may change with it.
pub(super) fn goes_with(film: &'static Film, id: &str) -> bool {
    film.tinted().iter().any(|other| other == id) || together(film).any(|p| p.id == id)
}

/// How it is now. `mon`: the colours of the Pokémon that gives it its own.
pub(super) fn sheet(f: &Files, film: &'static Film, mon: Option<&[Colour]>) -> Result<Sheet> {
    Shelf::read(f, film)?.sheet(film, mon, NOW)
}

/// It is as the game came with it.
pub(super) fn untouched(f: &Files, film: &'static Film) -> Result<bool> {
    let shelf = Shelf::read(f, film)?;
    Ok(shelf.sheet(film, None, NOW)?.same(&shelf.sheet(film, None, FIRST)?))
}

pub(super) fn open(f: &Files, film: &'static Film, mon: Option<&[Colour]>) -> Result<Opened> {
    let shelf = Shelf::read(f, film)?;
    let (sheet, first) = (shelf.sheet(film, mon, NOW)?, shelf.sheet(film, mon, FIRST)?);
    let squares = if film.mapped() { Some(shelf.wall(film, &sheet)?.0.needed()) } else { None };
    let looks = film.looks.iter().map(|l| l.key.clone());
    let base = film.base.clone().unwrap_or_else(|| "day".into());
    let theirs = shelf.theirs(film)?;
    let other = |n: &usize| {
        let differs = |(a, b): (&Vec<Colour>, &Vec<Colour>)| five(a[*n]) != five(b[*n]);
        std::iter::once((&sheet.colours, &first.colours)).chain(sheet.looks.iter().zip(&first.looks)).any(differs)
    };
    let back = theirs.iter().filter(|(_, colours)| colours.iter().any(other)).map(|(id, _)| id.clone()).collect();
    Ok(Opened {
        changed: !sheet.same(&first),
        recoloured: !sheet.dyed_like(&first),
        poses: film.poses(),
        moves: film.moves(),
        colours: if mon.is_some() { Colours::Lists } else { Colours::Free },
        lists: mon.map(sixteen).into_iter().collect(),
        same: Vec::new(),
        tinted: film.tinted(),
        reduced: false,
        floors: Vec::new(),
        film: Some(InFilm {
            looks: if film.looks.is_empty() { Vec::new() } else { std::iter::once(base).chain(looks).collect() },
            fixed: film.fixed.clone(),
            after: shelf.after(film),
            theirs,
            back,
            twins: film.twins(),
            squares,
            mon: film.mon.clone(),
            whole: !first.poses.iter().any(|p| p.contains('0')),
        }),
        sheet,
    })
}

/// Leaves it like that.
pub(super) fn save(f: &Files, film: &'static Film, sheet: &Sheet) -> Result<()> {
    film.check(sheet)?;
    let (pictures, _, maps) = film.rels();
    crate::words::lift_signs_of(f, &pictures.into_iter().chain(maps).collect::<Vec<_>>())?;
    let mut shelf = Shelf::read(f, film)?;
    let (points, before) = (sheet.points()?, shelf.sheet(film, None, NOW)?.points()?);
    if film.apart() {
        return shelf.write_own(film, sheet);
    }
    if film.mon.is_none() {
        shelf.dyed(film, sheet);
    }
    if points != before {
        if film.map.is_some() {
            let (wall, _) = shelf.wall(film, sheet)?;
            shelf.lay(film, &wall)?;
        } else {
            shelf.stamp(film, &before, &points);
        }
    }
    shelf.write(film)
}

pub(super) fn give_back(f: &Files, film: &'static Film) -> Result<()> {
    let first = Shelf::read(f, film)?.sheet(film, None, FIRST)?;
    save(f, film, &first)
}

impl Shelf<'_> {
    /// One that the game puts together in its code goes in files of Forge's, that are there only if it has changed.
    fn write_own(&self, film: &'static Film, sheet: &Sheet) -> Result<()> {
        let [png, map, pal] = own(&film.id);
        let same = sheet.same(&self.sheet(film, None, FIRST)?);
        if film.strip {
            let rel = strip(&film.id);
            if same {
                return self.f.retire(&rel);
            }
            let (w, h) = (film.size.0, film.size.1 * film.poses.len());
            let img = Indexed { w, h, px: sheet.points()?.concat(), colours: sheet.colours.clone() };
            return self.f.write(&rel, &write_sprite(&img)?);
        }
        if same {
            return [png, map, pal].iter().try_for_each(|rel| self.f.retire(rel));
        }
        let (wall, _) = self.wall(film, sheet)?;
        let built = wall.build().ok_or_else(|| crowded(wall.needed()))?;
        let count = built.count.next_multiple_of(ACROSS);
        let (w, h) = (ACROSS * SIDE, count / ACROSS * SIDE);
        let mut img = Indexed { w, h, px: vec![0; w * h], colours: sheet.colours.clone() };
        for (&n, look) in &built.new {
            look.points.iter().enumerate().for_each(|(i, &p)| {
                let at = dot(&img, n, i);
                img.px[at] = p;
            });
        }
        let mut bytes = vec![0; OWN.w * OWN.h * 2];
        put_entries(&OWN, &mut bytes, false, &built.entries);
        self.f.write(&png, &write_sprite(&img)?)?;
        self.f.write(&map, &bytes)?;
        self.f.write(&pal, &write_colours(&sheet.colours))
    }
}

/// How many different squares it takes like that, with the others in its file, and how many fit.
pub(super) fn measure(f: &Files, film: &'static Film, sheet: &Sheet) -> Result<(usize, usize)> {
    film.check(sheet)?;
    Ok(Shelf::read(f, film)?.wall(film, sheet)?.0.needed())
}

/// Makes squares that look alike the same one until they fit.
pub(super) fn simplify(f: &Files, film: &'static Film, sheet: &Sheet) -> Result<Sheet> {
    film.check(sheet)?;
    Shelf::read(f, film)?.simpler(film, sheet)
}

impl Shelf<'_> {
    fn simpler(&self, film: &'static Film, sheet: &Sheet) -> Result<Sheet> {
        let mut out = sheet.clone();
        // How far apart two colours are.
        let far: Vec<Vec<u32>> = {
            let see = |i: usize| (!i.is_multiple_of(COLOURS)).then(|| five(sheet.colours[i]));
            let apart = |a: Option<Colour>, b: Option<Colour>| match (a, b) {
                (Some(a), Some(b)) => (0..3).map(|i| (a[i] as i32 - b[i] as i32).pow(2) as u32).sum(),
                (None, None) => 0,
                _ => 6000,
            };
            let all: Vec<Option<Colour>> = (0..sheet.colours.len()).map(see).collect();
            all.iter().map(|&a| all.iter().map(|&b| apart(a, b)).collect()).collect()
        };
        let hows = if film.deep { 1 } else { 4 };
        // The same one, however it is turned.
        let one = |p: &Points| (0..hows).map(|how| (turned(p, how), how)).min().unwrap_or((*p, 0));
        let width = film.size.0;
        for _ in 0..20 {
            let (wall, mine) = self.wall(film, &out)?;
            let (used, most) = wall.needed();
            if used <= most {
                return Ok(out);
            }
            // The ones that are somewhere else too have to be there anyway.
            let places: HashSet<usize> = mine.iter().copied().collect();
            let mut stay: HashSet<Points> = wall
                .wanted
                .iter()
                .enumerate()
                .filter(|(i, _)| !places.contains(i))
                .map(|(_, l)| one(&l.points).0)
                .collect();
            stay.extend(wall.keep.iter().filter_map(|&n| wall.squares.get(n)).map(|p| one(p).0));
            let mut points = out.points()?;
            let across = width / SIDE * film.size.1 / SIDE;
            let (mut can, mut others) = (BTreeMap::new(), BTreeSet::new());
            for (i, &place) in mine.iter().enumerate() {
                let p = one(&square(&points[i / across], width, i % across)).0;
                if stay.contains(&one(&wall.wanted[place].points).0) {
                    others.insert(p);
                } else {
                    *can.entry(p).or_insert(0) += 1;
                }
            }
            let gone = simpler(&can, &others.into_iter().collect::<Vec<_>>(), &far, !film.deep, used - most);
            if gone.is_empty() {
                return Err(crowded((used, most)));
            }
            for i in 0..mine.len() {
                let (pose, n) = (&mut points[i / across], i % across);
                let (p, how) = one(&square(pose, width, n));
                if let Some(new) = gone.get(&p) {
                    let new = turned(new, how);
                    let cross = width / SIDE;
                    for (k, &p) in new.iter().enumerate() {
                        pose[(n / cross * SIDE + k / SIDE) * width + n % cross * SIDE + k % SIDE] = p;
                    }
                }
            }
            out.put(&points);
        }
        Err(crowded(self.wall(film, &out)?.0.needed()))
    }

    /// Where the colours a drawing is painted with are, any of the times it is seen.
    fn colours_of(&self, film: &'static Film) -> Result<BTreeSet<(&'static str, usize)>> {
        let shelf = Shelf::read(self.f, film)?;
        if film.strip && shelf.own.is_some() {
            return Ok(BTreeSet::new());
        }
        let used: BTreeSet<u8> = shelf.sheet(film, None, NOW)?.points()?.concat().into_iter().collect();
        let used = used.into_iter().map(usize::from).filter(|n| !n.is_multiple_of(COLOURS));
        Ok(used.flat_map(|n| film.spots(n)).collect())
    }

    /// Which colours of the drawing each of the ones that share its lists is painted with.
    fn theirs(&self, film: &'static Film) -> Result<BTreeMap<String, Vec<usize>>> {
        let one = |id: String| {
            let other = find(film.game, &id)?;
            Ok((id, film.among(&self.colours_of(other)?)))
        };
        film.tinted().into_iter().map(one).collect()
    }

    /// The colours of the drawing that others have too, also in the other screens that are made with its picture.
    fn busy(&self, film: &'static Film) -> Result<Vec<usize>> {
        let mut spots = BTreeSet::new();
        for id in film.tinted() {
            spots.extend(self.colours_of(find(film.game, &id)?)?);
        }
        for map in together(film).flat_map(|p| &p.others) {
            let squares = split(&self.pictures[film.png.as_str()][NOW], film.deep);
            let bytes = &self.maps[map.file.as_str()][NOW];
            for look in entries(map, bytes, film.deep).unwrap_or_default().iter().map(|&e| seen(&squares, e, film.deep))
            {
                for line in film.lists.iter().filter(|l| l.slot == look.list) {
                    spots.extend(look.points.iter().map(|&p| (line.file.as_str(), film.spot(line, p as usize))));
                }
            }
        }
        Ok(film.among(&spots))
    }
}

/// An image of the person's as a pose of the drawing, or as all of them.
pub(super) fn bring(
    f: &Files,
    film: &'static Film,
    mon: Option<&[Colour]>,
    (sheet, pose): (&Sheet, usize),
    image: &[u8],
) -> Result<Brought> {
    film.check(sheet)?;
    let shelf = Shelf::read(f, film)?;
    let first = shelf.sheet(film, mon, FIRST)?;
    let all = first.points()?;
    let was = all.get(pose).ok_or_else(|| ForgeError::new("drawing_bad", format!("{pose}/{}", all.len())))?;
    let fit = match was.iter().rposition(|&p| p != 0) {
        _ if !all.iter().flatten().any(|&p| p == 0) => Fit::Cover,
        Some(last) => Fit::Floor(film.size.1 - 1 - last / film.size.0),
        None => Fit::Middle,
    };
    let mut out = if let Some(mon) = mon {
        sheet::bring(sheet, pose, image, Paint::Lists(&[sixteen(mon)]), fit)?
    } else {
        let busy: Vec<usize> = if film.apart() { Vec::new() } else { shelf.busy(film)? };
        if film.lists.len() == 1 {
            sheet::bring(sheet, pose, image, Paint::Free { busy: &busy, shut: &film.fixed }, fit)?
        } else {
            walled(sheet, pose, image, (&busy, &film.fixed), fit)?
        }
    };
    // By night or at sunset the new colours turn as much as the ones the game had.
    for (n, look) in out.sheet.looks.iter_mut().enumerate() {
        for list in 0..film.lists.len() {
            let sum = |all: &[Colour], c: usize| {
                all[list * COLOURS + 1..][..COLOURS - 1].iter().map(|v| v[c] as u32).sum::<u32>().max(1)
            };
            let turn = |c: usize, v: u8| (v as u32 * sum(&first.looks[n], c) / sum(&first.colours, c)).min(248) as u8;
            for i in list * COLOURS + 1..(list + 1) * COLOURS {
                let new = out.sheet.colours[i];
                if five(new) != five(sheet.colours[i]) {
                    look[i] = wide(five([0, 1, 2].map(|c| turn(c, new[c]))));
                }
            }
        }
    }
    out.sheet = shelf.followed(film, &out.sheet);
    if film.mapped() {
        let simple = shelf.simpler(film, &out.sheet)?;
        out.notes.fewer_squares = simple.poses != out.sheet.poses;
        out.sheet = simple;
    }
    Ok(out)
}

/// An image for a drawing with several lists of colours: each square takes the one that suits it, and the lists are
/// made for the squares that have them.
pub(super) fn walled(
    sheet: &Sheet,
    pose: usize,
    image: &[u8],
    (busy, shut): (&[usize], &[usize]),
    fit: Fit,
) -> Result<Brought> {
    let mut points = sheet.points()?;
    let (made, mut notes) = sheet::frames(sheet, image, fit)?;
    let (w, lists) = (sheet.width, sheet.colours.len() / COLOURS);
    let all = made.len() > 1;
    let mut taken = vec![[Place::Free; COLOURS]; lists];
    let mut take = |n: usize, what: Place| taken[n / COLOURS][n % COLOURS] = what;
    busy.iter().for_each(|&n| take(n, Place::Held));
    for (_, p) in points.iter().enumerate().filter(|(i, _)| !all && *i != pose) {
        p.iter().for_each(|&p| take(p as usize, Place::Held));
    }
    shut.iter().for_each(|&n| take(n, Place::Shut));
    let across = w / SIDE;
    let of = |frame: &Painted, n: usize| -> Vec<Option<Colour>> {
        (0..SIDE * SIDE).map(|i| frame[(n / across * SIDE + i / SIDE) * w + n % across * SIDE + i % SIDE]).collect()
    };
    let each = across * (sheet.height / SIDE);
    let squares: Vec<BTreeMap<Colour, u32>> =
        made.iter().flat_map(|frame| (0..each).map(|n| count(&of(frame, n)))).collect();
    let group = grouped(&squares, sheet, &taken);
    let mut out = sheet.clone();
    let mut numbers = Vec::new();
    for (k, taken) in taken.iter().enumerate() {
        let mut sum: BTreeMap<Colour, u32> = BTreeMap::new();
        for (square, _) in squares.iter().zip(&group).filter(|(_, &g)| g == k) {
            square.iter().for_each(|(c, n)| *sum.entry(*c).or_default() += n);
        }
        let (number, fewer) = settle(&mut out, k * COLOURS, taken, &sum);
        notes.fewer_colours |= fewer;
        numbers.push(number);
    }
    for (i, frame) in made.iter().enumerate() {
        let to = &mut points[if all { i } else { pose }];
        for (at, c) in frame.iter().enumerate() {
            let n = i * each + at / w / SIDE * across + at % w / SIDE;
            to[at] = c.map_or(0, |c| numbers[group[n]][&c]);
        }
    }
    out.put(&points);
    Ok(Brought { sheet: out, notes, all })
}

/// Which list each square goes with: the ones with colours alike go together, and it is tried again until none is
/// better off with another list.
fn grouped(squares: &[BTreeMap<Colour, u32>], sheet: &Sheet, taken: &[[Place; COLOURS]]) -> Vec<usize> {
    let apart = |a: Colour, b: Colour| (0..3).map(|i| (a[i] as i64 - b[i] as i64).pow(2)).sum::<i64>();
    let mean = |square: &BTreeMap<Colour, u32>| {
        let n: u32 = square.values().sum::<u32>().max(1);
        [0, 1, 2].map(|i| (square.iter().map(|(c, k)| c[i] as u32 * k).sum::<u32>() / n) as u8)
    };
    let drawn: Vec<usize> = (0..squares.len()).filter(|&i| !squares[i].is_empty()).collect();
    let means: Vec<Colour> = squares.iter().map(mean).collect();
    let mut seeds: Vec<Colour> = drawn.first().map(|&i| means[i]).into_iter().collect();
    while seeds.len() < taken.len() {
        // The farthest from the ones there are.
        let far = |&&i: &&usize| seeds.iter().map(|&s| apart(s, means[i])).min();
        let Some(&next) = drawn.iter().max_by_key(far) else { break };
        seeds.push(means[next]);
    }
    let near = |c: Colour| (0..seeds.len()).min_by_key(|&k| apart(seeds[k], c)).unwrap_or(0);
    let mut group: Vec<usize> = means.iter().map(|&c| near(c)).collect();
    for _ in 0..12 {
        let lists: Vec<Vec<Colour>> = taken
            .iter()
            .enumerate()
            .map(|(k, taken)| {
                let mut sum: BTreeMap<Colour, u32> = BTreeMap::new();
                for i in drawn.iter().filter(|&&i| group[i] == k) {
                    squares[*i].iter().for_each(|(c, n)| *sum.entry(*c).or_default() += n);
                }
                let these = |what: Place| (1..COLOURS).filter(move |&i| taken[i] == what);
                let mut list: Vec<Colour> = these(Place::Held).map(|i| five(sheet.colours[k * COLOURS + i])).collect();
                sum.retain(|c, _| !list.contains(c));
                match these(Place::Free).count() {
                    0 => {}
                    room if sum.len() > room => list.extend(merge(&sum, room)),
                    _ => list.extend(sum.keys()),
                }
                list
            })
            .collect();
        let cost = |i: usize, k: usize| -> i64 {
            let list = &lists[k];
            let one = |(c, n): (&Colour, &u32)| match list.is_empty() {
                true => i64::MAX / 4096,
                false => apart(list[closest(list, *c)], *c) * *n as i64,
            };
            squares[i].iter().map(one).fold(0, i64::saturating_add)
        };
        let new: Vec<usize> = (0..squares.len())
            .map(|i| (0..lists.len()).min_by_key(|&k| (cost(i, k), k != group[i])).unwrap_or(0))
            .collect();
        if new == group {
            break;
        }
        group = new;
    }
    group
}

#[cfg(test)]
mod tests {
    use super::super::tests::{engine, everything, same_as};
    use super::*;
    use crate::drawings;
    use crate::host::Host;

    const GAMES: [Game; 2] = [Game::Emerald, Game::Firered];

    fn of(game: Game) -> impl Iterator<Item = &'static Film> {
        table().pictures.iter().filter(move |p| p.game == game)
    }

    #[test]
    fn the_table_makes_sense() {
        for game in GAMES {
            let seen: Vec<&String> =
                table().scenes.iter().filter(|s| s.game == game).flat_map(|s| &s.pictures).collect();
            for film in of(game) {
                let id = &film.id;
                assert!(seen.contains(&id), "{id}");
                assert!((1..=4).contains(&film.lists.len()) && !film.poses.is_empty(), "{id}");
                assert!(film.size.0 % SIDE == 0 && film.size.1 % SIDE == 0, "{id}");
                assert!(film.looks.iter().all(|l| l.lists.len() == film.lists.len()), "{id}");
                let (sets, room) = (&film.fixed, film.lists.len() * COLOURS);
                assert!(
                    film.after.iter().all(|a| sets.contains(&a.at) && !sets.contains(&a.of) && a.of < room),
                    "{id}"
                );
                let steps = film.moves.iter().flat_map(|m| &m.steps);
                assert!(steps.into_iter().all(|s| s[0] < film.poses.len() && s[1] > 0), "{id}");
                assert!(film
                    .poses
                    .iter()
                    .all(|p| p.at.is_some() == film.mapped() && p.parts.is_empty() == film.mapped()));
                assert!(film.strip || film.poses.iter().all(|p| p.png.is_none()), "{id}");
                assert!(!film.strip || !(film.mapped() || film.deep || film.own || film.lists.len() > 1), "{id}");
                assert_eq!(of(game).filter(|p| p.id == film.id).count(), 1, "{id}");
                // Each point of a drawing that moves is in one square, and only one.
                let mut points = vec![0; film.size.0 * film.size.1 * film.poses.len()];
                for (pose, (x, y), _) in film.parts() {
                    for i in 0..SIDE * SIDE {
                        points[(pose * film.size.1 + y + i / SIDE) * film.size.0 + x + i % SIDE] += 1;
                    }
                }
                assert!(film.mapped() || points.iter().all(|&n| n == 1), "{id}");
                // And the ones with a map do not have a place twice.
                let map = film.map.as_ref().map_or(SCREEN, |m| (m.w, m.h));
                let places: Vec<usize> =
                    film.poses.iter().filter_map(|p| p.at).flat_map(|at| film.places(at, map)).collect();
                assert_eq!(places.iter().collect::<HashSet<_>>().len(), places.len(), "{id}");
            }
            // A picture is only one of the two things.
            assert!(of(game).all(|p| together(p).all(|q| q.mapped() == p.mapped())));
        }
        // The ones that share a list agree on what else goes with it.
        for (a, b) in table().pictures.iter().flat_map(|a| table().pictures.iter().map(move |b| (a, b))) {
            let list = |p: &Film| p.lists.iter().map(|l| (l.file.clone(), l.line)).collect::<Vec<_>>();
            if a.tinted().contains(&b.id) && list(a) == list(b) {
                let goes = |p: &Film| (p.echo.iter().map(|e| (e.at, e.of, e.by)).collect::<Vec<_>>(), p.after.len());
                assert_eq!(goes(a), goes(b), "{} {}", a.id, b.id);
            }
        }
        let letters = find(Game::Emerald, "gamefreak_letters").unwrap().twins();
        assert_eq!(letters.len(), 8);
        assert!(find(Game::Firered, "gamefreak_letters").is_err());
    }

    /// With `FORGE_TEST_DECOMP`: all of them open, in both games. With `FORGE_FOTOS`, it leaves them in that folder.
    #[test]
    fn all_of_them_in_the_real_engine() {
        let Ok(root) = std::env::var("FORGE_TEST_DECOMP") else { return };
        let f = Files::new(&Host::Native, &root, "drawing_file");
        let grey = [[128; 3]; COLOURS];
        for film in &table().pictures {
            let mon = film.mon.is_some().then_some(&grey[..]);
            let o = open(&f, film, mon).unwrap_or_else(|e| panic!("{}: {e:?}", film.id));
            assert!(!o.changed && o.sheet.points().is_ok(), "{}", film.id);
            assert!(o.film.unwrap().squares.is_none_or(|(used, most)| used <= most), "{}", film.id);
            let Ok(dir) = std::env::var("FORGE_FOTOS") else { continue };
            for (n, points) in o.sheet.points().unwrap().into_iter().enumerate() {
                let img = Indexed { w: film.size.0, h: film.size.1, px: points, colours: Vec::new() };
                for (k, colours) in std::iter::once(&o.sheet.colours).chain(&o.sheet.looks).enumerate() {
                    let png = crate::pokeart::whole(&img, colours).unwrap();
                    std::fs::write(format!("{dir}/{}__{n}__{k}.png", film.id), png).unwrap();
                }
            }
        }
    }

    /// Every point of it another one, where it can be: the ones of each square in the same list.
    fn scribbled(film: &Film, sheet: &Sheet) -> Sheet {
        let mut out = sheet.clone();
        let mut points = sheet.points().unwrap();
        // A few squares, so that they fit.
        for (n, pose) in points.iter_mut().enumerate() {
            for (i, p) in pose.iter_mut().enumerate() {
                let (x, y) = (i % film.size.0, i / film.size.0);
                if (8..24).contains(&x) && y < 8 {
                    let list = (n % film.lists.len() * COLOURS) as u8;
                    *p = list + 1 + ((x * 3 + y * 5 + n) % 15) as u8;
                }
            }
        }
        out.put(&points);
        for (at, c) in out.colours.iter_mut().enumerate() {
            if film.mon.is_none() && at % COLOURS != 0 && at % 3 == 1 && !film.fixed.contains(&at) {
                *c = [c[1] ^ 0x40, c[2], c[0] ^ 0x80].map(|v| v & 0xF8);
            }
        }
        if let Some(look) = out.looks.first_mut() {
            look[3] = [248, 0, 248];
        }
        out
    }

    #[test]
    fn whatever_is_drawn_is_there_and_goes_back() {
        let host = Host::Native;
        let mut seen = HashSet::new();
        for game in GAMES {
            let Some((root, dir)) = engine("films", game) else { return };
            let f = Files::new(&host, &root, "drawing_file");
            let first = everything(&dir);
            // The ones with the colours of a Pokémon need all that is known of it. The ones that are the same in both
            // games, once.
            for film in of(game).filter(|p| p.mon.is_none() && seen.insert((&p.id, &p.png))) {
                let subject = Subject::Film { id: film.id.clone() };
                let was = drawings::open(&host, &root, &subject).unwrap();
                let same = drawings::save(&host, &root, &subject, &was.sheet, false).unwrap();
                assert!(!same.changed, "{}", film.id);
                same_as(&dir, &first);
                let mut wanted = scribbled(film, &was.sheet);
                let got = drawings::save(&host, &root, &subject, &wanted, false);
                let got = got.unwrap_or_else(|e| panic!("{}: {e:?}", film.id));
                // What is the same square twice has what was put in the last.
                if !film.twins().is_empty() {
                    wanted.poses = got.sheet.poses.clone();
                }
                let other: Vec<usize> =
                    (0..wanted.poses.len()).filter(|&n| wanted.poses[n] != got.sheet.poses[n]).collect();
                assert!(got.sheet.same(&wanted), "{}: {other:?}", film.id);
                assert!(got.changed && got.recoloured, "{}", film.id);
                assert!(drawings::view_changed(&host, &root).contains(&subject));
                // The others that are made with the same squares look the same as they did.
                for other in together(film).filter(|p| p.id != film.id) {
                    let (now, was) = (Shelf::read(&f, other).unwrap(), Shelf::read(&f, other).unwrap());
                    let (now, was) = (now.sheet(other, None, NOW).unwrap(), was.sheet(other, None, FIRST).unwrap());
                    assert!(now.poses == was.poses, "{} {}", film.id, other.id);
                }
                // The scribble again, over the first one.
                let twice = drawings::save(&host, &root, &subject, &got.sheet, false).unwrap();
                assert!(twice.sheet.same(&got.sheet));
                let back = drawings::give_back(&host, &root, &subject).unwrap();
                assert!(!back.changed && back.sheet.same(&was.sheet), "{}", film.id);
                assert!(drawings::view_changed(&host, &root).is_empty());
                same_as(&dir, &first);
            }
            std::fs::remove_dir_all(dir).unwrap();
        }
    }

    #[test]
    fn what_goes_with_something_else_is_told_and_kept() {
        let host = Host::Native;
        let film = |id: &str| Subject::Film { id: id.into() };
        let Some((root, dir)) = engine("films_with", Game::Emerald) else { return };
        let first = everything(&dir);
        let open = |id: &str| drawings::open(&host, &root, &film(id)).unwrap();
        let save = |id: &str, sheet: &Sheet| drawings::save(&host, &root, &film(id), sheet, false).unwrap();
        let give_back = |id: &str| drawings::give_back(&host, &root, &film(id)).unwrap();

        // The engine swaps these two colours of the trees all the time: they go on being nearly the same.
        let was = open("trees_near");
        let mut pink = was.sheet.clone();
        (pink.colours[9], pink.colours[10]) = ([248, 120, 184], [0, 0, 0]);
        let got = save("trees_near", &pink).sheet;
        let far = |s: &Sheet| -> Vec<i32> {
            let [a, b] = [9, 10].map(|n| five(s.colours[n]));
            (0..3).map(|i| b[i] as i32 - a[i] as i32).collect()
        };
        assert_eq!(five(got.colours[9]), five([248, 120, 184]));
        assert_eq!(far(&got), far(&was.sheet));
        assert_eq!(five(got.looks[0][10]), five(was.sheet.looks[0][10]));
        assert!(open("trees_far").sheet.colours == got.colours);
        give_back("trees_near");
        same_as(&dir, &first);

        // Whichever of the two is given back, the colours the letters come in with go back too.
        let mut letters = open("gamefreak_letters").sheet;
        (letters.colours[4], letters.colours[15]) = ([248, 0, 0], [0, 248, 0]);
        save("gamefreak_letters", &letters);
        assert!(open("gamefreak_symbol").changed);
        give_back("gamefreak_symbol");
        same_as(&dir, &first);

        // Each of the ones with the same list is painted with some of its colours, and only those are told.
        let plants = open("s1_plants").film.unwrap().theirs;
        assert_eq!(plants.keys().collect::<Vec<_>>(), ["s1_bushes", "s1_leaves"]);
        assert!(plants["s1_bushes"].iter().all(|n| n / COLOURS == 1) && !plants["s1_bushes"].is_empty());
        assert!(plants["s1_leaves"].iter().all(|n| n / COLOURS == 2) && !plants["s1_leaves"].is_empty());
        let leaves = open("s1_leaves");
        let its = &leaves.film.as_ref().unwrap().theirs["s1_plants"];
        for n in 1..COLOURS {
            let mut other = leaves.sheet.clone();
            other.colours[n] = [other.colours[n][0] ^ 0x80, 0, 248];
            let back = save("s1_leaves", &other).film.unwrap().back;
            assert_eq!(!back.is_empty(), its.contains(&n), "{n}");
        }
        give_back("s1_leaves");
        same_as(&dir, &first);

        // An image does not take the colours the others have at another time of the day.
        let sky = crate::pokeart::tests::image(32, 32, |x, y| [x as u8 * 8, 90 + y as u8 * 5, (x * y) as u8, 255]);
        let trees = ["trees_far", "trees_near", "trees_small_2"];
        let seen = |id: &str| -> Vec<Option<Colour>> {
            let sheet = open(id).sheet;
            let points = sheet.points().unwrap().concat();
            let sets = std::iter::once(&sheet.colours).chain(&sheet.looks);
            sets.flat_map(|c| points.iter().map(|&p| (p != 0).then(|| five(c[p as usize])))).collect()
        };
        let before = trees.map(seen);
        let one = drawings::bring_film(&host, &root, "trees_small_1", &open("trees_small_1").sheet, 0, &sky).unwrap();
        assert!(save("trees_small_1", &one.sheet).recoloured);
        assert!(before == trees.map(seen));
        give_back("trees_small_1");
        same_as(&dir, &first);

        // The meadow of the credits is also where the first Pokémon is chosen: that one stays as it was.
        let sun = |id: &str| {
            let mut sheet = open(id).sheet;
            let mut points = sheet.points().unwrap();
            (0..60 * sheet.width).filter(|i| i / 60 % 2 == 0).for_each(|i| points[0][i] = 3);
            sheet.put(&points);
            sheet.colours[3] = [248, 200, 0];
            assert!(save(id, &sheet).sheet.same(&sheet), "{id}");
            sheet
        };
        let code = || std::fs::read_to_string(dir.join("src/credits.c")).unwrap();
        let has = |what: &str| code().matches(what).count();
        let (meadow, end) = (sun("credits_meadow"), sun("the_end"));
        let theirs = |rel: &str| rel.contains("starter_choose") || rel.contains("copyright");
        for (rel, bytes) in first.iter().filter(|(rel, _)| theirs(&rel.to_string_lossy())) {
            assert!(std::fs::read(dir.join(rel)).unwrap() == *bytes, "{rel:?}");
        }
        // Each is written before it is used, and once.
        assert_eq!([has("Forge_DrawMeadow(void)"), has("        Forge_DrawMeadow();")], [1, 1]);
        assert_eq!([has("Forge_DrawTheEnd(void)"), has("        Forge_DrawTheEnd();")], [1, 1]);
        assert!(code().find("Forge_DrawMeadow(void)") < code().find("static void Task_LoadShowMons(u8 taskId)\n{"));
        assert!(open("the_end").sheet.same(&end) && open("credits_meadow").sheet.same(&meadow));
        give_back("the_end");
        assert_eq!([has("Forge_DrawMeadow"), has("Forge_DrawTheEnd")], [2, 0]);
        assert!(open("credits_meadow").sheet.same(&meadow));
        give_back("credits_meadow");
        same_as(&dir, &first);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_letters_of_game_freak_have_nothing_around() {
        let host = Host::Native;
        let Some((root, dir)) = engine("films_gf", Game::Firered) else { return };
        let subject = Subject::Film { id: "gf_background".into() };
        let mut sheet = drawings::open(&host, &root, &subject).unwrap().sheet;
        let mut points = sheet.points().unwrap();
        points[0][5] = 2;
        sheet.put(&points);
        assert!(drawings::save(&host, &root, &subject, &sheet, false).unwrap().sheet.same(&sheet));
        // The layer of the letters is full of the first square of the same picture.
        let rel = "graphics/intro_frlg/game_freak/bg.png";
        let img = read_tiles(&std::fs::read(dir.join(rel)).unwrap(), rel).unwrap();
        assert_eq!(split(&img, false)[0], [0; SIDE * SIDE]);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// A made-up landscape: a sky, hills with a lot in them, and nothing see-through.
    fn landscape(w: usize, h: usize) -> Vec<u8> {
        crate::pokeart::tests::image(w, h, |x, y| {
            let hill = h / 2 + ((x as f32 / 17.0).sin() * 12.0) as usize;
            let n = (x * 31 + y * 57 + x * y) % 23;
            if y < hill {
                [90 + (y * 100 / h) as u8, 150, 230 - (y * 60 / h) as u8, 255]
            } else {
                [40 + n as u8 * 3, 120 + (n * 5) as u8, 40 + (y * 90 / h) as u8, 255]
            }
        })
    }

    #[test]
    fn an_image_fits_in_whatever_there_is() {
        let host = Host::Native;
        let mut seen = HashSet::new();
        for game in GAMES {
            let Some((root, dir)) = engine("films-image", game) else { return };
            let first = everything(&dir);
            for film in of(game).filter(|p| p.mon.is_none() && seen.insert((&p.id, &p.png))) {
                let subject = Subject::Film { id: film.id.clone() };
                let was = drawings::open(&host, &root, &subject).unwrap();
                let image = landscape(film.size.0 * 2 + 6, film.size.1 * 3 + 2);
                let start = std::time::Instant::now();
                let got = drawings::bring_film(&host, &root, &film.id, &was.sheet, 0, &image);
                let got = got.unwrap_or_else(|e| panic!("{}: {e:?}", film.id));
                assert!(start.elapsed().as_secs() < 8, "{}: {:?}", film.id, start.elapsed());
                assert!(!got.all && got.sheet.poses[0] != was.sheet.poses[0], "{}", film.id);
                assert!(got.sheet.poses[1..] == was.sheet.poses[1..], "{}", film.id);
                if was.film.as_ref().unwrap().whole {
                    assert!(!got.sheet.poses[0].contains('0'), "{}", film.id);
                }
                let saved = drawings::save(&host, &root, &subject, &got.sheet, false).unwrap();
                // Two squares that are the same one keep only what was put last. The colours of the game go on their own.
                let mut wanted = got.sheet.clone();
                for &n in &film.fixed {
                    assert!(!wanted.points().unwrap()[0].contains(&(n as u8)), "{}", film.id);
                    wanted.colours[n] = saved.sheet.colours[n];
                }
                assert!(saved.sheet.same(&wanted) || !film.twins().is_empty(), "{}", film.id);
                for other in together(film).filter(|p| p.id != film.id) {
                    let f = Files::new(&host, &root, "drawing_file");
                    let shelf = Shelf::read(&f, other).unwrap();
                    let (now, was) = (shelf.sheet(other, None, NOW).unwrap(), shelf.sheet(other, None, FIRST).unwrap());
                    let seen = |s: &Sheet| -> Vec<Option<Colour>> {
                        let points = s.points().unwrap();
                        points.concat().iter().map(|&p| (p != 0).then(|| five(s.colours[p as usize]))).collect()
                    };
                    assert!(seen(&now) == seen(&was), "{} {}", film.id, other.id);
                }
                drawings::give_back(&host, &root, &subject).unwrap();
                same_as(&dir, &first);
            }
            std::fs::remove_dir_all(dir).unwrap();
        }
    }
}
