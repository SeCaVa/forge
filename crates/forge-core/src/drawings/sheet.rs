//! A drawing on its way between the game's files and the screen it is drawn on: its poses, all of one size, as
//! numbers of one list of sixteen colours. The backgrounds of the films can have up to four of them.

use crate::cover::{closest, merge, read_picture, shrink, write_indexed, Indexed, Picture};
use crate::error::{ForgeError, Result};
use crate::pokeart::{natural, nearest, see_through, used, wide, write_sprite, Notes};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Colours of a list: the see-through one and fifteen more.
pub(crate) const COLOURS: usize = 16;
/// What a point is written with: one of these for each colour there can be.
const DIGITS: &[u8; 64] = b"0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ-_";

pub(crate) type Colour = [u8; 3];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sheet {
    pub width: usize,
    pub height: usize,
    /// Each pose, row by row: a digit (`0`-`9`, `a`-`f`) for each point, that says which colour it has. With more than
    /// one list, the ones of the others go on with the alphabet.
    pub poses: Vec<String>,
    /// Sixteen, or sixteen for each of its lists. The first one of each is not seen.
    pub colours: Vec<Colour>,
    /// The ones of the shiny one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shiny: Option<Vec<Colour>>,
    /// The ones it has at other times, when it comes out more than once in a film: by night, at sunset.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub looks: Vec<Vec<Colour>>,
    /// Which of the lists every one of its kind shares it is painted with.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub list: Option<usize>,
}

/// A colour as the game keeps it: 5 bits a channel.
pub(crate) fn five(c: Colour) -> Colour {
    c.map(|v| v >> 3)
}

/// The same colours for the game. The ones a list does not have are black.
pub(crate) fn alike(a: &[Colour], b: &[Colour]) -> bool {
    let at = |list: &[Colour], i: usize| list.get(i).copied().map_or([0; 3], five);
    let most = a.len().max(b.len()).max(COLOURS);
    (1..most).all(|i| i % COLOURS == 0 || at(a, i) == at(b, i))
}

/// Sixteen colours, whatever there were.
pub(crate) fn sixteen(colours: &[Colour]) -> Vec<Colour> {
    let mut out: Vec<Colour> = colours.iter().take(COLOURS).copied().collect();
    out.resize(COLOURS, [0; 3]);
    out
}

pub(crate) fn digits(points: &[u8]) -> String {
    points.iter().map(|&p| DIGITS[p as usize % DIGITS.len()] as char).collect()
}

fn bad(what: impl Into<String>) -> ForgeError {
    ForgeError::new("drawing_bad", what)
}

impl Sheet {
    pub(crate) fn of(width: usize, height: usize, poses: &[Vec<u8>], colours: &[Colour]) -> Sheet {
        let poses = poses.iter().map(|p| digits(p)).collect();
        Sheet { width, height, poses, colours: sixteen(colours), shiny: None, looks: Vec::new(), list: None }
    }

    /// It has one list of colours, as everything has but the backgrounds of the films.
    pub(crate) fn plain(&self) -> Result<()> {
        let sound = self.colours.len() == COLOURS && self.looks.is_empty();
        sound.then_some(()).ok_or_else(|| bad(format!("{} colours", self.colours.len())))
    }

    /// The points of every pose, once it is what it says it is: the number of a colour for each one.
    pub fn points(&self) -> Result<Vec<Vec<u8>>> {
        let most = self.colours.len();
        let sound = |list: &Vec<Colour>| list.len() == most;
        if self.width == 0 || self.height == 0 || self.poses.is_empty() {
            return Err(bad(format!("{}×{}×{}", self.width, self.height, self.poses.len())));
        }
        let lists = most.is_multiple_of(COLOURS) && (COLOURS..=DIGITS.len()).contains(&most);
        if !lists || !self.shiny.iter().chain(&self.looks).all(sound) {
            return Err(bad(format!("{most} colours")));
        }
        let mut number = [None; 256];
        DIGITS[..most].iter().zip(0u8..).for_each(|(&c, n)| number[c as usize] = Some(n));
        let one = |(n, pose): (usize, &String)| {
            let points: Vec<u8> = pose.bytes().filter_map(|c| number[c as usize]).collect();
            let whole = pose.len() == points.len() && points.len() == self.width * self.height;
            whole.then_some(points).ok_or_else(|| bad(format!("{n}: {}", pose.len())))
        };
        self.poses.iter().enumerate().map(one).collect()
    }

    /// These points in place of the ones there are.
    pub fn put(&mut self, poses: &[Vec<u8>]) {
        self.poses = poses.iter().map(|p| digits(p)).collect();
    }

    /// Nothing changes between the two in the game.
    pub(crate) fn same(&self, other: &Sheet) -> bool {
        self.poses == other.poses && self.list == other.list && self.dyed_like(other)
    }

    /// The two have the same colours for the game.
    pub(crate) fn dyed_like(&self, other: &Sheet) -> bool {
        let shiny = match (&self.shiny, &other.shiny) {
            (Some(a), Some(b)) => alike(a, b),
            _ => true,
        };
        let looks =
            self.looks.len() == other.looks.len() && self.looks.iter().zip(&other.looks).all(|(a, b)| alike(a, b));
        alike(&self.colours, &other.colours) && shiny && looks
    }
}

/// A part of a picture.
pub(crate) fn cut(img: &Indexed, (x, y): (usize, usize), (w, h): (usize, usize)) -> Vec<u8> {
    (y..y + h).flat_map(|row| img.px[row * img.w + x..][..w].iter().copied()).collect()
}

/// Puts a pose in its place of a picture.
pub(crate) fn paste(img: &mut Indexed, (x, y): (usize, usize), w: usize, pose: &[u8]) {
    for (n, row) in pose.chunks(w).enumerate() {
        img.px[(y + n) * img.w + x..][..w].copy_from_slice(row);
    }
}

/// Every pose side by side, to open with any other program.
pub fn export(sheet: &Sheet) -> Result<Vec<u8>> {
    let points = sheet.points()?;
    let (w, h) = (sheet.width, sheet.height);
    let mut img = Indexed { w: w * points.len(), h, px: vec![0; w * h * points.len()], colours: sheet.colours.clone() };
    for (n, pose) in points.iter().enumerate() {
        paste(&mut img, (n * w, 0), w, pose);
    }
    seen_through(&if img.colours.len() > COLOURS { write_indexed(&img)? } else { write_sprite(&img)? })
}

/// A picture with a list of colours whose first one is said to be see-through, as other programs want it.
fn seen_through(png: &[u8]) -> Result<Vec<u8>> {
    // Right before the drawing itself: `tRNS`, how solid the first colour is.
    let at = png.windows(4).position(|w| w == b"IDAT").and_then(|n| n.checked_sub(4)).ok_or_else(|| bad("png"))?;
    let mut chunk = b"tRNS\0".to_vec();
    let mut crc = 0xFFFF_FFFFu32;
    for &b in &chunk {
        crc ^= b as u32;
        for _ in 0..8 {
            crc = if crc & 1 != 0 { crc >> 1 ^ 0xEDB8_8320 } else { crc >> 1 };
        }
    }
    chunk.extend((!crc).to_be_bytes());
    Ok([&png[..at], &1u32.to_be_bytes(), &chunk, &png[at..]].concat())
}

/// What an image of the person's became.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Brought {
    pub sheet: Sheet,
    pub notes: Notes,
    /// It had every pose, and not only the one it was brought for.
    pub all: bool,
}

/// How the colours of what is brought go.
pub(crate) enum Paint<'a> {
    /// The drawing has colours of its own: the ones its other poses do not use are free, but for `busy`, that others
    /// have, and `shut`, that are not even to be painted with.
    Free { busy: &'a [usize], shut: &'a [usize] },
    /// It takes them from one of these lists.
    Lists(&'a [Vec<Colour>]),
    /// Of one colour.
    Print,
}

/// How an image goes in a frame of another size.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Fit {
    /// On the floor, with this many rows below it.
    Floor(usize),
    Middle,
    /// All over it, with what is behind it too: what is left over of its sides, or of its top and bottom, goes.
    Cover,
}

/// The points of a pose, with the colours of the game. `None` is see-through.
pub(super) type Frame = Vec<Option<Colour>>;

/// An image of the person's, without what is behind it unless it goes all over.
fn open(image: &[u8], fit: Fit) -> Result<(Picture, Notes)> {
    let mut pic = read_picture(image).map_err(|e| {
        ForgeError::new(if e.code == "logo_big" { "drawing_image_big" } else { "drawing_image_bad" }, e.detail)
    })?;
    let mut notes = Notes::default();
    if fit != Fit::Cover {
        let given = pic.px.clone();
        notes.solid = !see_through(&mut pic);
        if pic.px.iter().all(|p| p[3] < 128) && given.iter().any(|p| p[3] >= 128) {
            // All of one colour: it is the drawing, and not what is behind it.
            (pic.px, notes.solid) = (given, true);
        }
    }
    Ok((pic, notes))
}

/// A part of an image as big as a pose, just as it is.
fn piece(pic: &Picture, (x, y): (usize, usize), (w, h): (usize, usize)) -> Frame {
    let rows = (y..y + h).flat_map(|y| &pic.px[y * pic.w + x..][..w]);
    rows.map(|p| (p[3] >= 128).then(|| five([p[0], p[1], p[2]]))).collect()
}

/// A part of an image made to fit in a pose.
fn fitted(pic: &Picture, from: (usize, usize, usize, usize), (w, h): (usize, usize), fit: Fit) -> Frame {
    let (sw, sh) = within(from.2, from.3, w, h);
    let top = if let Fit::Floor(below) = fit { (h - sh).saturating_sub(below) } else { (h - sh) / 2 };
    let left = (w - sw) / 2;
    let mut out = vec![None; w * h];
    for (i, c) in shrink(pic, from, (sw, sh)).into_iter().enumerate() {
        out[(top + i / sw) * w + left + i % sw] = c.map(five);
    }
    out
}

/// As many images of the person's as poses the drawing has, one under another in a single one. All of them are cut and
/// made smaller alike, or what moves would jump from one to the next.
fn moving(sheet: &Sheet, image: &[u8], fit: Fit) -> Result<(Vec<Frame>, Notes)> {
    let (size, n) = ((sheet.width, sheet.height), sheet.poses.len());
    let (mut pic, mut notes) = open(image, fit)?;
    if !pic.h.is_multiple_of(n) {
        return Err(ForgeError::new("drawing_image_bad", format!("{}/{n}", pic.h)));
    }
    if (pic.w, pic.h) != (size.0, size.1 * n) && (pic.w > size.0 || pic.h > size.1 * n) {
        let small = natural(Picture { px: pic.px.clone(), ..pic });
        if small.h.is_multiple_of(n) {
            pic = small;
        }
    }
    let high = pic.h / n;
    if (pic.w, high) == size {
        return Ok(((0..n).map(|i| piece(&pic, (0, i * high), size)).collect(), notes));
    }
    let boxes: Vec<_> = (0..n)
        .filter_map(|i| {
            used(&pic, i * high..(i + 1) * high).map(|(x, y, w, h)| (x, y - i * high, x + w, y - i * high + h))
        })
        .collect();
    let side = |of: fn(&(usize, usize, usize, usize)) -> usize| boxes.iter().map(of);
    let (Some(left), Some(top), Some(right), Some(bottom)) =
        (side(|b| b.0).min(), side(|b| b.1).min(), side(|b| b.2).max(), side(|b| b.3).max())
    else {
        return Err(ForgeError::new("drawing_image_empty", ""));
    };
    let (w, h) = (right - left, bottom - top);
    notes.smaller = within(w, h, size.0, size.1) != (w, h);
    Ok(((0..n).map(|i| fitted(&pic, (left, i * high + top, w, h), size, fit)).collect(), notes))
}

/// The poses in an image of the person's: one, or as many as the drawing has. One of the size of the drawing goes as it
/// is; from any other the background is taken away, its margins too, and it is made to fit.
pub(super) fn frames(sheet: &Sheet, image: &[u8], fit: Fit) -> Result<(Vec<Frame>, Notes)> {
    let (w, h, n) = (sheet.width, sheet.height, sheet.poses.len());
    let (mut pic, mut notes) = open(image, fit)?;
    // As many poses as the drawing has, in as many rows as they may be.
    let whole = |p: &Picture| p.w.is_multiple_of(w) && p.h.is_multiple_of(h) && (p.w / w) * (p.h / h) == n;
    if !whole(&pic) && (pic.w > w || pic.h > h) {
        pic = natural(pic);
    }
    let empty = || ForgeError::new("drawing_image_empty", "");
    let made: Vec<Frame> = if whole(&pic) {
        let row = pic.w / w;
        let at = |i: usize| (i % row * w, i / row * h);
        (0..n).map(|i| piece(&pic, at(i), (w, h))).collect()
    } else if fit == Fit::Cover {
        // The biggest part of the middle that has the shape of the frame.
        let (across, down) = ((pic.h * w / h).clamp(1, pic.w), (pic.w * h / w).clamp(1, pic.h));
        notes.smaller = across > w;
        let from = ((pic.w - across) / 2, (pic.h - down) / 2, across, down);
        vec![shrink(&pic, from, (w, h)).into_iter().map(|c| c.map(five)).collect()]
    } else {
        let from = used(&pic, 0..pic.h).ok_or_else(empty)?;
        notes.smaller = within(from.2, from.3, w, h) != (from.2, from.3);
        vec![fitted(&pic, from, (w, h), fit)]
    };
    if made.iter().flatten().all(Option::is_none) {
        return Err(empty());
    }
    Ok((made, notes))
}

/// What can be done with a colour of a list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Place {
    /// Be another one.
    Free,
    /// Only paint with it: something else has it.
    Held,
    /// Nothing: the game changes it.
    Shut,
}

/// Finds a place in a list for these colours, with how many points have each. `from`: where the list begins in the
/// ones of the drawing. Returns the number of each, and whether some had to become others.
pub(super) fn settle(
    out: &mut Sheet,
    from: usize,
    places: &[Place; COLOURS],
    count: &BTreeMap<Colour, u32>,
) -> (BTreeMap<Colour, u8>, bool) {
    let these = |what: Place| (1..COLOURS).filter(move |&i| places[i] == what).map(move |i| from + i);
    // The ones that are there already stay where they are.
    let mut known: Vec<(Colour, u8)> = these(Place::Held).map(|i| (five(out.colours[i]), i as u8)).collect();
    let new: BTreeMap<Colour, u32> =
        count.iter().filter(|(c, _)| !known.iter().any(|(o, _)| o == *c)).map(|(c, n)| (*c, *n)).collect();
    let mut room: Vec<usize> = these(Place::Free).collect();
    let fewer = new.len() > room.len();
    let list = match (fewer, room.len()) {
        (true, 0) => Vec::new(),
        (true, room) => merge(&new, room),
        (false, _) => new.keys().copied().collect(),
    };
    // A colour that was there stays in its place: others can have the same list, with other points.
    let mut new = Vec::new();
    for c in list {
        match room.iter().position(|&at| five(out.colours[at]) == c) {
            Some(n) => known.push((c, room.remove(n) as u8)),
            None => new.push(c),
        }
    }
    for (c, &at) in new.iter().zip(&room) {
        out.colours[at] = wide(*c);
        for other in out.shiny.iter_mut().chain(&mut out.looks) {
            other[at] = wide(*c);
        }
        known.push((*c, at as u8));
    }
    let plain: Vec<Colour> = known.iter().map(|(c, _)| *c).collect();
    let near = |c: &Colour| if plain.is_empty() { 0 } else { known[closest(&plain, *c)].1 };
    (count.keys().map(|c| (*c, near(c))).collect(), fewer)
}

/// How many points have each colour.
pub(super) fn count<'a>(points: impl IntoIterator<Item = &'a Option<Colour>>) -> BTreeMap<Colour, u32> {
    let mut out = BTreeMap::new();
    for c in points.into_iter().flatten() {
        *out.entry(*c).or_default() += 1;
    }
    out
}

/// A pose, or all of them, out of an image of the person's (see [`frames`]).
pub(crate) fn bring(sheet: &Sheet, pose: usize, image: &[u8], paint: Paint, fit: Fit) -> Result<Brought> {
    painted(sheet, pose, paint, || frames(sheet, image, fit))
}

/// All of them, out of what has one under another (see [`moving`]).
pub(crate) fn bring_moving(sheet: &Sheet, image: &[u8], paint: Paint, fit: Fit) -> Result<Brought> {
    painted(sheet, 0, paint, || moving(sheet, image, fit))
}

/// The drawing with these poses, painted with the colours there can be.
fn painted(
    sheet: &Sheet,
    pose: usize,
    paint: Paint,
    made: impl FnOnce() -> Result<(Vec<Frame>, Notes)>,
) -> Result<Brought> {
    let mut points = sheet.points()?;
    if pose >= points.len() || sheet.colours.len() != COLOURS {
        return Err(bad(format!("{pose}/{}, {} colours", points.len(), sheet.colours.len())));
    }
    let (made, mut notes) = made()?;
    let all = made.len() > 1;
    let first = if all { 0 } else { pose };
    let mut out = sheet.clone();
    let number: BTreeMap<Colour, u8> = match paint {
        Paint::Print => made.iter().flatten().flatten().map(|c| (*c, 1)).collect(),
        Paint::Lists(lists) => {
            // With nothing else drawn, the list that looks the most like it.
            let others = points.iter().enumerate().filter(|(i, _)| !all && *i != pose);
            let free = others.flat_map(|(_, p)| p).all(|&p| p == 0);
            let now = sheet.list.unwrap_or(0);
            let (list, number) =
                nearest(made.iter().flatten().flatten(), lists, (!free).then_some(now)).ok_or_else(|| bad("lists"))?;
            out.list = Some(list);
            out.colours = sixteen(&lists[list]);
            number
        }
        Paint::Free { busy, shut } => {
            let mut taken = [Place::Free; COLOURS];
            busy.iter().for_each(|&n| taken[n] = Place::Held);
            for (_, p) in points.iter().enumerate().filter(|(i, _)| !all && *i != pose) {
                p.iter().for_each(|&p| taken[p as usize] = Place::Held);
            }
            shut.iter().for_each(|&n| taken[n] = Place::Shut);
            let number;
            (number, notes.fewer_colours) = settle(&mut out, 0, &taken, &count(made.iter().flatten()));
            number
        }
    };
    for (i, pose) in made.iter().enumerate() {
        points[first + i] = pose.iter().map(|c| c.map_or(0, |c| number[&c])).collect();
    }
    out.poses = points.iter().map(|p| digits(p)).collect();
    Ok(Brought { sheet: out, notes, all })
}

/// The size something takes in a frame, with the same shape. Nothing is made bigger.
fn within(w: usize, h: usize, wide: usize, high: usize) -> (usize, usize) {
    if w <= wide && h <= high {
        (w, h)
    } else if w * high >= h * wide {
        (wide, ((h * wide + w / 2) / w).clamp(1, high))
    } else {
        (((w * high + h / 2) / h).clamp(1, wide), high)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cover::read_indexed;
    use crate::pokeart::tests::image;

    const RED: Colour = [200, 40, 40];
    const BLUE: Colour = [40, 40, 200];

    fn blank(w: usize, h: usize, n: usize) -> Sheet {
        Sheet::of(w, h, &vec![vec![0; w * h]; n], &[])
    }

    #[test]
    fn a_sheet_is_what_it_says() {
        let mut s = blank(2, 2, 1);
        assert_eq!(s.points().unwrap(), [[0; 4]]);
        s.poses[0] = "01af".into();
        assert_eq!(s.points().unwrap(), [[0, 1, 10, 15]]);
        for wrong in ["01a", "01ag", "01afe", "01añ"] {
            s.poses[0] = wrong.into();
            assert_eq!(s.points().unwrap_err().code, "drawing_bad", "{wrong}");
        }
        s.poses[0] = "0000".into();
        s.shiny = Some(vec![RED; 3]);
        assert_eq!(s.points().unwrap_err().code, "drawing_bad");
        // with three lists, the alphabet goes on
        let mut long = blank(2, 2, 1);
        long.colours = vec![RED; 48];
        long.poses[0] = "fgL0".into();
        assert_eq!(long.points().unwrap(), [[15, 16, 47, 0]]);
        assert_eq!(digits(&[15, 16, 47, 0]), "fgL0");
        long.poses[0] = "fgM0".into();
        assert_eq!(long.points().unwrap_err().code, "drawing_bad");
        assert!(long.plain().is_err() && blank(2, 2, 1).plain().is_ok());
        // what the game does not tell apart is the same
        let (a, mut b) = (blank(2, 2, 1), blank(2, 2, 1));
        b.colours[3] = [7, 7, 7];
        b.colours[0] = RED;
        assert!(a.same(&b));
        b.colours[3] = [8, 0, 0];
        assert!(!a.same(&b));
    }

    #[test]
    fn goes_out_and_comes_back_the_same() {
        let mut s = blank(16, 32, 3);
        s.colours[4] = [200, 40, 40];
        s.colours[9] = [40, 40, 200];
        s.poses[1] = digits(&(0..512).map(|i| if i % 7 == 0 { 4 } else { (i % 5 == 0) as u8 * 9 }).collect::<Vec<_>>());
        let png = export(&s).unwrap();
        let img = read_indexed(&png, "x").unwrap();
        assert_eq!((img.w, img.h, img.colours.len()), (48, 32, 16));
        let back = bring(&blank(16, 32, 3), 2, &png, Paint::Free { busy: &[], shut: &[] }, Fit::Floor(0)).unwrap();
        assert!(back.all && back.notes == Notes::default());
        let look = |s: &Sheet| -> Vec<Vec<Option<Colour>>> {
            let of = |p: u8| (p != 0).then(|| five(s.colours[p as usize]));
            s.points().unwrap().iter().map(|p| p.iter().map(|&p| of(p)).collect()).collect()
        };
        assert_eq!(look(&back.sheet), look(&s));
        // twice as big, and in a column
        let big = image(32, 192, |x, y| {
            let p = s.points().unwrap()[y / 64][(y % 64 / 2) * 16 + x / 2];
            let c = s.colours[p as usize];
            [c[0], c[1], c[2], if p == 0 { 0 } else { 255 }]
        });
        let back = bring(&blank(16, 32, 3), 0, &big, Paint::Free { busy: &[], shut: &[] }, Fit::Floor(0)).unwrap();
        assert!(back.all);
        assert_eq!(look(&back.sheet), look(&s));
    }

    #[test]
    fn colours_that_were_there_stay_in_their_place() {
        let mut s = blank(16, 16, 2);
        (s.colours[9], s.colours[2]) = (RED, BLUE);
        let edge = |c: &str| format!("{}{}", "0".repeat(16), c.repeat(240));
        s.poses = vec![edge("9"), format!("{}{}", edge("2")[..128].to_owned(), "9".repeat(128))];
        s.shiny = Some(s.colours.iter().map(|c| [c[1], c[0], c[2]]).collect());
        assert!(bring(&s, 0, &export(&s).unwrap(), Paint::Free { busy: &[], shut: &[] }, Fit::Floor(0))
            .unwrap()
            .sheet
            .same(&s));
        let green = image(32, 16, |x, y| match (x, y) {
            (_, 0) => [0; 4],
            (..16, _) => [0, 248, 0, 255],
            _ => [RED[0], RED[1], RED[2], 255],
        });
        let got = bring(&s, 0, &green, Paint::Free { busy: &[], shut: &[] }, Fit::Floor(0)).unwrap().sheet;
        assert_eq!((got.poses, got.colours[1]), (vec![edge("1"), edge("9")], [0, 248, 0]));
    }

    #[test]
    fn one_pose_keeps_the_colours_of_the_others() {
        let mut s = blank(16, 32, 2);
        s.colours[1] = [16, 16, 16];
        s.colours[2] = [0, 248, 0];
        s.colours[3] = BLUE;
        s.shiny = Some(s.colours.clone());
        s.poses[0] = "2".repeat(16 * 32);
        s.poses[1] = "1".repeat(16 * 32);
        // a blue and red thing on white, bigger than its frame
        let thing = image(60, 60, |x, y| match (x, y) {
            (11..51, 20..30) => [RED[0], RED[1], RED[2], 255],
            (11..51, 30..40) => [BLUE[0], BLUE[1], BLUE[2], 255],
            _ => [255, 255, 255, 255],
        });
        let got = bring(&s, 1, &thing, Paint::Free { busy: &[], shut: &[] }, Fit::Floor(0)).unwrap();
        assert!(!got.all && got.notes.smaller && !got.notes.fewer_colours && !got.notes.solid);
        assert_eq!(got.sheet.poses[0], s.poses[0]);
        assert_eq!(got.sheet.colours[2], [0, 248, 0]);
        let points = got.sheet.points().unwrap();
        // it rests on the floor, as wide as the frame and with the same shape
        let rows: Vec<bool> = points[1].chunks(16).map(|r| r.iter().any(|&p| p != 0)).collect();
        assert_eq!(rows.iter().filter(|r| **r).count(), 8);
        assert!(rows[31] && !rows[23]);
        let last = got.sheet.colours[points[1][31 * 16 + 8] as usize];
        assert_eq!(five(last), five(BLUE));
        assert_eq!(got.sheet.shiny.as_ref().unwrap()[points[1][24 * 16 + 8] as usize], [200, 40, 40]);
        let middle =
            bring(&s, 1, &thing, Paint::Free { busy: &[], shut: &[] }, Fit::Middle).unwrap().sheet.points().unwrap();
        assert!(middle[1][12 * 16] != 0 && middle[1][20 * 16] == 0);
    }

    #[test]
    fn what_moves_goes_in_all_its_poses_without_jumping() {
        // a red thing with a blue foot that goes up two points, on white and three times as big
        let thing = |k: usize, back: [u8; 4]| {
            image(40 * k, 3 * 40 * k, move |x, y| {
                let (x, y, n) = (x / k, y / k % 40, y / k / 40);
                match (x, y + 2 * n) {
                    (10..21, 10..24) => [RED[0], RED[1], RED[2], 255],
                    (10..21, 24..30) => [BLUE[0], BLUE[1], BLUE[2], 255],
                    _ => back,
                }
            })
        };
        let top = |p: &Vec<u8>| p.iter().position(|&p| p != 0).unwrap() / 32;
        let busy = [1, 2];
        let mut s = blank(32, 32, 3);
        (s.colours[1], s.colours[2]) = ([16, 16, 16], [200, 40, 40]);
        s.shiny = Some(vec![[96; 3]; 16]);
        for (k, back) in [(1, [0; 4]), (3, [255; 4])] {
            let got = bring_moving(&s, &thing(k, back), Paint::Free { busy: &busy, shut: &[] }, Fit::Floor(1)).unwrap();
            assert!(got.all && got.notes == Notes::default());
            let points = got.sheet.points().unwrap();
            // the lowest of them is where it has to be, and the others over it as much as they were
            assert_eq!(points.iter().map(top).collect::<Vec<_>>(), [11, 9, 7]);
            assert_eq!(points[0][30 * 32 + 10..][..11], [3; 11]);
            // the colours of what is not here stay, and the one that was there already is used
            assert_eq!(points[0][12 * 32 + 10], 2);
            assert_eq!((&got.sheet.colours[..3], got.sheet.colours[3]), (&s.colours[..3], wide(five(BLUE))));
            assert_eq!(got.sheet.shiny.as_ref().unwrap()[2], [96; 3]);
        }
        // the ones that are of its size already do not move
        let line = |x: usize, y: usize| (4..8).contains(&x) && y % 32 == 3 + y / 32;
        let exact = image(32, 96, |x, y| if line(x, y) { [0, 0, 0, 255] } else { [0; 4] });
        let got = bring_moving(&s, &exact, Paint::Free { busy: &busy, shut: &[] }, Fit::Floor(0)).unwrap().sheet;
        assert_eq!(got.points().unwrap().iter().map(top).collect::<Vec<_>>(), [3, 4, 5]);
        // too big: all of them are made smaller as much
        let big = image(200, 600, |x, y| [x as u8, 0, if (x / 100 + y / 100) % 2 == 0 { 200 } else { 0 }, 255]);
        let got = bring_moving(&s, &big, Paint::Free { busy: &busy, shut: &[] }, Fit::Middle).unwrap();
        assert!(got.notes.smaller && got.notes.fewer_colours && got.notes.solid);
        assert_eq!(got.sheet.colours[..3], s.colours[..3]);
        let code = |image: &[u8]| bring_moving(&s, image, Paint::Print, Fit::Middle).unwrap_err().code;
        assert_eq!(code(&image(32, 95, |_, _| [9; 4])), "drawing_image_bad");
        assert_eq!(code(&image(40, 120, |_, _| [0; 4])), "drawing_image_empty");
    }

    #[test]
    fn too_many_colours_are_merged_and_none_is_lost_if_there_is_no_room() {
        let many = image(16, 16, |x, y| [(x * 16) as u8, (y * 16) as u8, 0, 255]);
        let got = bring(&blank(16, 16, 1), 0, &many, Paint::Free { busy: &[], shut: &[] }, Fit::Middle).unwrap();
        assert!(got.notes.fewer_colours);
        let mut full = blank(16, 16, 2);
        full.poses[0] = "123456789abcdef0".repeat(16);
        full.colours = (0..16).map(|n| [n * 16, n * 16, n * 16]).collect();
        let got = bring(&full, 1, &many, Paint::Free { busy: &[], shut: &[] }, Fit::Middle).unwrap();
        assert!(got.notes.fewer_colours && got.sheet.colours == full.colours);
        assert!(!got.sheet.poses[1].contains('0'));
    }

    #[test]
    fn a_small_one_takes_the_list_that_is_most_like_it() {
        let list = |c: Colour| {
            let mut l = vec![[8; 3]; 16];
            l[5] = c;
            l
        };
        let lists = [list(BLUE), list(RED)];
        let square = image(8, 8, |_, _| [RED[0], RED[1], RED[2], 255]);
        let mut s = blank(8, 8, 2);
        s.list = Some(0);
        let got = bring(&s, 0, &square, Paint::Lists(&lists), Fit::Floor(0)).unwrap().sheet;
        assert_eq!((got.list, got.colours[5]), (Some(1), RED));
        assert!(got.poses[0].chars().all(|c| c == '5'));
        // with another pose drawn, the list stays
        s.poses[1] = "5".repeat(64);
        assert_eq!(bring(&s, 0, &square, Paint::Lists(&lists), Fit::Floor(0)).unwrap().sheet.list, Some(0));
        let print = bring(&blank(16, 16, 1), 0, &square, Paint::Print, Fit::Middle).unwrap().sheet;
        assert_eq!(print.poses[0].matches('1').count(), 64);
    }

    #[test]
    fn an_image_that_is_no_use_says_so() {
        let s = blank(16, 16, 1);
        let nothing = image(20, 20, |_, _| [0; 4]);
        let code =
            |bytes: &[u8]| bring(&s, 0, bytes, Paint::Free { busy: &[], shut: &[] }, Fit::Floor(0)).unwrap_err().code;
        assert_eq!(code(&nothing), "drawing_image_empty");
        assert_eq!(code(b"nope"), "drawing_image_bad");
        assert_eq!(
            bring(&s, 1, &nothing, Paint::Free { busy: &[], shut: &[] }, Fit::Floor(0)).unwrap_err().code,
            "drawing_bad"
        );
    }
}
