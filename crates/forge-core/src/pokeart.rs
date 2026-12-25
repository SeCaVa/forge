//! The drawings of the person's own Pokémon.
//!
//! The game wants them in one way only: 64×64 pixels from the front and from behind, both with the same fifteen
//! colours, and a small one for the menus with one of six lists of colours every Pokémon shares. A person brings
//! whatever they have: Forge takes the background away, finds the real size of a drawing saved bigger, crops it,
//! makes it fit, and makes the shiny one and the small one out of it.

use crate::cover::{closest, merge, read_picture, shrink, write_rgba, Indexed, Picture};
use crate::error::{ForgeError, Result};
use serde::Serialize;
use std::collections::BTreeMap;

/// Side of the frame of a Pokémon in battle, in pixels.
pub(crate) const SIDE: usize = 64;
/// Side of the frame of the small one of the menus.
pub(crate) const SMALL: usize = 32;
/// Colours of a drawing, without the see-through one.
pub(crate) const COLOURS: usize = 15;
/// What the see-through part has as its colour. Nobody sees it.
const NOTHING: [u8; 3] = [14, 24, 20];

/// A colour of the game: 5 bits a channel.
pub(crate) type Colour = [u8; 3];
/// The points of a small one, pose after pose, before it has the colours of a list.
pub(crate) type Points = Vec<Option<Colour>>;

/// Where in its frame a drawing is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Place {
    pub w: usize,
    pub h: usize,
    /// Empty rows under it.
    pub below: usize,
}

/// What Forge had to do to a person's drawing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
pub struct Notes {
    /// It did not fit: it was made smaller.
    pub smaller: bool,
    /// It had more colours than the game shows at once: the closest ones were merged.
    pub fewer_colours: bool,
    /// Nothing in it is see-through: it will be seen as a box.
    pub solid: bool,
    /// It had more different squares of 8×8 points than fit: the closest ones were made the same.
    pub fewer_squares: bool,
}

/// A drawing the size of its frame, with one or two poses.
struct Drawing {
    poses: Vec<Vec<Option<Colour>>>,
    place: Place,
    notes: Notes,
}

/// Everything the game needs of a Pokémon drawn by the person.
pub(crate) struct Art {
    /// Two poses, one over the other.
    pub front: Indexed,
    pub back: Indexed,
    /// The see-through one and fifteen more.
    pub colours: Vec<[u8; 3]>,
    pub notes: Notes,
}

/// The small one of the menus.
pub(crate) struct Icon {
    /// Two poses, one over the other, with the colours of its list.
    pub picture: Indexed,
    /// Which of the lists it uses.
    pub list: usize,
}

/// A file with an image the person chose, with the errors told as those of a Pokémon.
fn open(bytes: &[u8]) -> Result<Picture> {
    read_picture(bytes).map_err(|e| {
        ForgeError::new(if e.code == "logo_big" { "pokemon_art_big" } else { "pokemon_art_bad" }, e.detail)
    })
}

/// Takes away the background of an image that has one: the colour of its corners, from the edges inwards, so that
/// what is of that colour inside of the drawing stays. `false` if there is nothing to take away.
pub(crate) fn see_through(pic: &mut Picture) -> bool {
    if pic.px.iter().any(|p| p[3] < 128) {
        return true;
    }
    let (w, h) = (pic.w, pic.h);
    let corners = [0, w - 1, (h - 1) * w, h * w - 1].map(|i| pic.px[i]);
    // One corner may be taken by the drawing.
    let Some(back) = corners.into_iter().find(|c| corners.iter().filter(|o| *o == c).count() >= 3) else {
        return false;
    };
    let mut next: Vec<usize> = (0..w).flat_map(|x| [x, (h - 1) * w + x]).collect();
    next.extend((0..h).flat_map(|y| [y * w, y * w + w - 1]));
    while let Some(i) = next.pop() {
        if pic.px[i] != back {
            continue;
        }
        pic.px[i] = [0; 4];
        let (x, y) = (i % w, i / w);
        next.extend([(x > 0).then(|| i - 1), (x + 1 < w).then_some(i + 1)].into_iter().flatten());
        next.extend([(y > 0).then(|| i - w), (y + 1 < h).then_some(i + w)].into_iter().flatten());
    }
    true
}

/// A small drawing is often saved with each of its pixels several times bigger: brings it back to its size.
pub(crate) fn natural(pic: Picture) -> Picture {
    let same = |k: usize| {
        pic.w.is_multiple_of(k)
            && pic.h.is_multiple_of(k)
            && (0..pic.h).all(|y| (0..pic.w).all(|x| pic.px[y * pic.w + x] == pic.px[(y - y % k) * pic.w + x - x % k]))
    };
    let Some(k) = (2..=16).rev().find(|&k| pic.w / k >= 8 && pic.h / k >= 8 && same(k)) else { return pic };
    let (w, h) = (pic.w / k, pic.h / k);
    let px = (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).map(|(x, y)| pic.px[y * k * pic.w + x * k]).collect();
    Picture { w, h, px }
}

/// The size something takes inside of a square, with the same shape. Nothing is made bigger.
fn fit(w: usize, h: usize, side: usize) -> (usize, usize) {
    if w <= side && h <= side {
        (w, h)
    } else if w >= h {
        (side, ((h * side + w / 2) / w).max(1))
    } else {
        (((w * side + h / 2) / h).max(1), side)
    }
}

/// The part of an image where there is something: left, top, wide, high.
pub(crate) fn used(pic: &Picture, rows: std::ops::Range<usize>) -> Option<(usize, usize, usize, usize)> {
    let seen: Vec<(usize, usize)> =
        rows.flat_map(|y| (0..pic.w).map(move |x| (x, y))).filter(|&(x, y)| pic.px[y * pic.w + x][3] >= 128).collect();
    let (left, right) = (seen.iter().map(|p| p.0).min()?, seen.iter().map(|p| p.0).max()?);
    let (top, bottom) = (seen.iter().map(|p| p.1).min()?, seen.iter().map(|p| p.1).max()?);
    Some((left, top, right - left + 1, bottom - top + 1))
}

/// A person's image in the frame of the game. From the front there may be two poses: two frames of 64×64, one over
/// the other, as the game's own drawings have them.
fn drawing(bytes: &[u8], poses: bool) -> Result<Drawing> {
    let mut pic = open(bytes)?;
    let solid = !see_through(&mut pic);
    let two = |pic: &Picture| poses && (pic.w, pic.h) == (SIDE, SIDE * 2);
    let pic = if two(&pic) || pic.w.max(pic.h) <= SIDE { pic } else { natural(pic) };
    let frames = if two(&pic) { 2 } else { 1 };
    let high = pic.h / frames;
    let boxes: Vec<_> = (0..frames)
        .filter_map(|n| used(&pic, n * high..(n + 1) * high).map(|(x, y, w, h)| (x, y - n * high, w, h)))
        .collect();
    let empty = || ForgeError::new("pokemon_art_empty", "");
    // The same crop for both poses, or it would jump from one to the other.
    let left = boxes.iter().map(|b| b.0).min().ok_or_else(empty)?;
    let top = boxes.iter().map(|b| b.1).min().ok_or_else(empty)?;
    let bw = boxes.iter().map(|b| b.0 + b.2).max().ok_or_else(empty)? - left;
    let bh = boxes.iter().map(|b| b.1 + b.3).max().ok_or_else(empty)? - top;
    let (w, h) = fit(bw, bh, SIDE);
    let place = Place { w, h, below: (SIDE - h) / 2 };
    let poses = (0..frames)
        .map(|n| framed(&shrink(&pic, (left, n * high + top, bw, bh), (w, h)), place, SIDE, (SIDE - w) / 2))
        .collect();
    Ok(Drawing { poses, place, notes: Notes { smaller: (w, h) != (bw, bh), solid, ..Notes::default() } })
}

/// Puts a drawing in its place of a square frame, with the colours of the game.
fn framed(px: &[Option<[u8; 3]>], place: Place, side: usize, left: usize) -> Vec<Option<Colour>> {
    let mut out = vec![None; side * side];
    let top = side - place.below - place.h;
    for (i, p) in px.iter().enumerate() {
        out[(top + i / place.w) * side + left + i % place.w] = p.map(|c| c.map(|v| v >> 3));
    }
    out
}

/// As the game's tools and the screens want it: 0 to 248.
pub(crate) fn wide(c: Colour) -> [u8; 3] {
    c.map(|v| v << 3)
}

/// A person's drawings, made into what the game loads. Without one from behind, it is the front one seen the other
/// way round.
pub(crate) fn art(front: &[u8], back: Option<&[u8]>) -> Result<Art> {
    let front = drawing(front, true)?;
    let back = match back {
        Some(bytes) => drawing(bytes, false)?,
        None => Drawing {
            poses: vec![front.poses[0].chunks(SIDE).flat_map(|row| row.iter().rev().copied()).collect()],
            place: front.place,
            notes: Notes::default(),
        },
    };
    let mut count: BTreeMap<Colour, u32> = BTreeMap::new();
    for c in front.poses.iter().chain(&back.poses).flatten().flatten() {
        *count.entry(*c).or_default() += 1;
    }
    let many = count.len() > COLOURS;
    let list: Vec<Colour> = if many { merge(&count, COLOURS) } else { count.keys().copied().collect() };
    let number: BTreeMap<Colour, u8> = count.keys().map(|c| (*c, closest(&list, *c) as u8 + 1)).collect();
    let mut colours = vec![wide(NOTHING)];
    colours.extend(list.iter().map(|c| wide(*c)));
    colours.resize(COLOURS + 1, [0; 3]);
    let sheet = |poses: &[&Vec<Option<Colour>>]| Indexed {
        w: SIDE,
        h: SIDE * poses.len(),
        px: poses.iter().flat_map(|p| p.iter()).map(|c| c.map_or(0, |c| number[&c])).collect(),
        colours: colours.clone(),
    };
    let notes = Notes {
        smaller: front.notes.smaller || back.notes.smaller,
        fewer_colours: many,
        solid: front.notes.solid || back.notes.solid,
        fewer_squares: false,
    };
    Ok(Art {
        front: sheet(&[&front.poses[0], front.poses.last().unwrap_or(&front.poses[0])]),
        back: sheet(&[&back.poses[0]]),
        colours,
        notes,
    })
}

/// A colour with its tint turned round the wheel, `turn` degrees. Black, white and greys stay as they are.
pub(crate) fn turned(c: [u8; 3], turn: u32) -> [u8; 3] {
    let turn = turn % 360;
    if turn == 0 {
        return c;
    }
    let [r, g, b] = c.map(|v| v as f64 / 255.0);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let (light, spread) = ((max + min) / 2.0, max - min);
    if spread == 0.0 {
        return c;
    }
    let strong = spread / (1.0 - (2.0 * light - 1.0).abs());
    let tint = if max == r {
        ((g - b) / spread).rem_euclid(6.0)
    } else if max == g {
        (b - r) / spread + 2.0
    } else {
        (r - g) / spread + 4.0
    };
    let tint = (tint + turn as f64 / 60.0).rem_euclid(6.0);
    let chroma = (1.0 - (2.0 * light - 1.0).abs()) * strong;
    let second = chroma * (1.0 - (tint % 2.0 - 1.0).abs());
    let (r, g, b) = match tint as u32 {
        0 => (chroma, second, 0.0),
        1 => (second, chroma, 0.0),
        2 => (0.0, chroma, second),
        3 => (0.0, second, chroma),
        4 => (second, 0.0, chroma),
        _ => (chroma, 0.0, second),
    };
    let base = light - chroma / 2.0;
    [r, g, b].map(|v| ((v + base).clamp(0.0, 1.0) * 255.0).round() as u8)
}

/// A list of colours with another tint, in colours of the game. The first one, that nobody sees, stays.
pub(crate) fn turned_list(colours: &[[u8; 3]], turn: u32) -> Vec<[u8; 3]> {
    colours.iter().enumerate().map(|(i, c)| if i == 0 { *c } else { turned(*c, turn).map(|v| v & 0xF8) }).collect()
}

/// The small one, out of a drawing from the front with its colours.
pub(crate) fn icon_of(front: &Indexed, colours: &[[u8; 3]]) -> Result<Points> {
    let empty = || ForgeError::new("pokemon_art_empty", "");
    let px = front.px.iter().take(SIDE * SIDE).map(|&i| match colours.get(i as usize) {
        Some(c) if i != 0 => [c[0], c[1], c[2], 255],
        _ => [0; 4],
    });
    let pic = Picture { w: SIDE, h: SIDE, px: px.collect() };
    let from = used(&pic, 0..SIDE).ok_or_else(empty)?;
    let (w, h) = fit(from.2, from.3, SMALL);
    let small = shrink(&pic, from, (w, h));
    // It rests on the floor of its frame, and hops in the second pose.
    let pose = |below: usize| framed(&small, Place { w, h, below }, SMALL, (SMALL - w) / 2);
    let hop = usize::from(h < SMALL);
    Ok([pose(0), pose(hop)].concat())
}

/// The small one of a Pokémon of the game with other colours.
pub(crate) fn icon_turned(icon: &Indexed, colours: &[[u8; 3]], turn: u32) -> Points {
    points_of(icon, &turned_list(colours, turn))
}

/// The points of a drawing with some colours.
pub(crate) fn points_of(img: &Indexed, colours: &[[u8; 3]]) -> Points {
    let colour = |i: u8| colours.get(i as usize).copied().unwrap_or_default().map(|v| v >> 3);
    img.px.iter().map(|&i| (i != 0).then(|| colour(i))).collect()
}

/// A small one with colours of its own, as many as a list holds.
pub(crate) fn painted(px: &Points) -> Indexed {
    let mut count: BTreeMap<Colour, u32> = BTreeMap::new();
    px.iter().flatten().for_each(|c| *count.entry(*c).or_default() += 1);
    let list = match count.len() {
        0..=COLOURS => count.keys().copied().collect(),
        _ => merge(&count, COLOURS),
    };
    let mut colours = vec![NOTHING.map(|v| v << 3)];
    colours.extend(list.iter().map(|c| c.map(|v| v << 3)));
    colours.resize(COLOURS + 1, [0; 3]);
    let px = px.iter().map(|c| c.map_or(0, |c| closest(&list, c) as u8 + 1)).collect::<Vec<u8>>();
    Indexed { w: SMALL, h: px.len() / SMALL, px, colours }
}

/// Which of the lists looks the most like some colours of the game (or `only` that one), and the place in it of each.
pub(crate) fn nearest<'a>(
    points: impl Iterator<Item = &'a Colour>,
    lists: &[Vec<[u8; 3]>],
    only: Option<usize>,
) -> Option<(usize, BTreeMap<Colour, u8>)> {
    let mut count: BTreeMap<Colour, u64> = BTreeMap::new();
    for c in points {
        *count.entry(*c).or_default() += 1;
    }
    let one = |(at, list): (usize, &Vec<[u8; 3]>)| {
        // The first one of each list is see-through.
        let own: Vec<Colour> = list.iter().skip(1).map(|c| c.map(|v| v >> 3)).collect();
        let mut off = 0;
        let mut number = BTreeMap::new();
        for (c, n) in &count {
            let i = closest(&own, *c);
            let far: u64 = own.get(i).map_or(0, |o| (0..3).map(|k| (o[k].abs_diff(c[k]) as u64).pow(2)).sum());
            off += far * n;
            number.insert(*c, i as u8 + 1);
        }
        (off, at, number)
    };
    let all = lists.iter().enumerate().filter(|(i, _)| only.is_none_or(|n| n == *i)).map(one);
    all.min_by_key(|(off, _, _)| *off).map(|(_, at, number)| (at, number))
}

/// Gives a small one the list of colours that looks the most like its own.
pub(crate) fn dressed(px: &[Option<Colour>], lists: &[Vec<[u8; 3]>]) -> Icon {
    let (list, number) = nearest(px.iter().flatten(), lists, None).unwrap_or_default();
    let picture = Indexed {
        w: SMALL,
        h: px.len() / SMALL,
        px: px.iter().map(|c| c.map_or(0, |c| number.get(&c).copied().unwrap_or(0))).collect(),
        colours: lists.get(list).cloned().unwrap_or_default(),
    };
    Icon { picture, list }
}

/// A picture of up to sixteen colours in the form the game's tools read: two pixels in each byte.
pub(crate) fn write_sprite(img: &Indexed) -> Result<Vec<u8>> {
    let bad = |e: png::EncodingError| ForgeError::new("pokemon_file", e.to_string());
    let mut bytes = Vec::new();
    let mut enc = png::Encoder::new(&mut bytes, img.w as u32, img.h as u32);
    enc.set_color(png::ColorType::Indexed);
    enc.set_depth(png::BitDepth::Four);
    enc.set_palette(img.colours.iter().take(COLOURS + 1).flatten().copied().collect::<Vec<u8>>());
    let rows: Vec<u8> = img
        .px
        .chunks(img.w)
        .flat_map(|row| row.chunks(2).map(|two| two[0] << 4 | two.get(1).copied().unwrap_or(0)))
        .collect();
    enc.write_header().map_err(bad)?.write_image_data(&rows).map_err(bad)?;
    Ok(bytes)
}

/// A picture of two colours: eight points in each byte.
pub(crate) fn write_print(img: &Indexed) -> Result<Vec<u8>> {
    let bad = |e: png::EncodingError| ForgeError::new("pokemon_file", e.to_string());
    let mut bytes = Vec::new();
    let mut enc = png::Encoder::new(&mut bytes, img.w as u32, img.h as u32);
    enc.set_color(png::ColorType::Indexed);
    enc.set_depth(png::BitDepth::One);
    enc.set_palette(img.colours.iter().take(2).flatten().copied().collect::<Vec<u8>>());
    let rows: Vec<u8> = img
        .px
        .chunks(img.w)
        .flat_map(|row| row.chunks(8).map(|b| b.iter().enumerate().fold(0, |n, (i, &p)| n | (p.min(1) << (7 - i)))))
        .collect();
    enc.write_header().map_err(bad)?.write_image_data(&rows).map_err(bad)?;
    Ok(bytes)
}

/// Where there is something in the first pose of a drawing: how far from the left, how big, and how far from the floor.
pub(crate) fn place(img: &Indexed) -> Option<(usize, Place)> {
    let high = img.h.min(img.w);
    let seen = || (0..img.w * high).filter(|&i| img.px[i] != 0).map(|i| (i % img.w, i / img.w));
    let (left, right) = (seen().map(|p| p.0).min()?, seen().map(|p| p.0).max()?);
    let (top, bottom) = (seen().map(|p| p.1).min()?, seen().map(|p| p.1).max()?);
    Some((left, Place { w: right - left + 1, h: bottom - top + 1, below: high - 1 - bottom }))
}

/// The first pose of a drawing with some colours, for the screen.
pub(crate) fn show(img: &Indexed, colours: &[[u8; 3]]) -> Result<Vec<u8>> {
    let h = img.h.min(img.w);
    whole(&Indexed { h, px: img.px[..img.w * h].to_vec(), ..img.clone() }, colours)
}

/// All of a drawing with some colours, for the screen.
pub(crate) fn whole(img: &Indexed, colours: &[[u8; 3]]) -> Result<Vec<u8>> {
    let px: Vec<u8> = img
        .px
        .iter()
        .flat_map(|&i| {
            let c = colours.get(i as usize).copied().unwrap_or_default();
            [c[0], c[1], c[2], if i == 0 { 0 } else { 255 }]
        })
        .collect();
    write_rgba(&px, img.w, img.h)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::cover::read_indexed;

    /// A made-up image, pixel by pixel.
    pub(crate) fn image(w: usize, h: usize, pixel: impl Fn(usize, usize) -> [u8; 4]) -> Vec<u8> {
        let px: Vec<u8> = (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).flat_map(|(x, y)| pixel(x, y)).collect();
        write_rgba(&px, w, h).unwrap()
    }

    /// A ball with an eye, `w` by `h`, on a green background, each pixel `k` times bigger.
    pub(crate) fn ball(w: usize, h: usize, k: usize) -> Vec<u8> {
        const GREEN: [u8; 4] = [80, 200, 80, 255];
        image((w + 8) * k, (h + 8) * k, move |x, y| {
            let (x, y) = ((x / k) as i32 - 4, (y / k) as i32 - 4);
            let (w, h) = (w as i32, h as i32);
            if x < 0 || y < 0 || x >= w || y >= h {
                GREEN
            } else if x == w / 2 && y == h / 2 {
                // an eye of the colour of the background is not a hole
                GREEN
            } else if x == 0 || y == 0 || x == w - 1 || y == h - 1 {
                [16, 16, 16, 255]
            } else {
                [200, 40, 40, 255]
            }
        })
    }

    #[test]
    fn a_drawing_loses_its_background_and_its_big_pixels() {
        for k in [1, 4] {
            let a = art(&ball(40, 30, k), None).unwrap();
            assert_eq!(place(&a.front).unwrap().1, Place { w: 40, h: 30, below: 17 }, "{k}");
            assert_eq!(a.notes, Notes::default(), "{k}");
            assert_eq!((a.front.w, a.front.h, a.back.h), (64, 128, 64));
            // outline, body and eye, each its own number, and nothing around
            let at = |x: usize, y: usize| a.front.px[y * 64 + x];
            assert_eq!(at(0, 0), 0);
            assert_eq!(at(11, 30), 0);
            assert_ne!(at(12, 17), 0);
            assert_ne!(at(12 + 20, 17 + 15), 0);
            assert_eq!(a.front.px.iter().collect::<std::collections::BTreeSet<_>>().len(), 4);
            // the second pose is the same one
            assert_eq!(a.front.px[..4096], a.front.px[4096..]);
            assert_eq!(a.colours.len(), 16);
        }
    }

    #[test]
    fn a_big_drawing_is_made_smaller_and_seen_from_behind() {
        let side = image(200, 100, |x, y| match x {
            _ if (x, y) == (77, 33) => [0, 0, 0, 255],
            0..50 => [255, 0, 0, 255],
            _ => [0, 0, 255, 255],
        });
        let a = art(&side, None).unwrap();
        assert_eq!(place(&a.front).unwrap().1, Place { w: 64, h: 32, below: 16 });
        assert!(a.notes.smaller && a.notes.solid);
        let row = |i: &Indexed| i.px[20 * 64..21 * 64].to_vec();
        let mut other = row(&a.back);
        other.reverse();
        assert_eq!(row(&a.front), other);
        // one of its own from behind, with colours that both share
        let a = art(&ball(20, 20, 1), Some(&ball(64, 64, 2))).unwrap();
        assert_eq!(place(&a.back).unwrap().1, Place { w: 64, h: 64, below: 0 });
        assert!(!a.notes.smaller);
    }

    #[test]
    fn two_poses_share_their_place() {
        let two = image(64, 128, |x, y| {
            let on = if y < 64 { (20..40).contains(&x) && y >= 30 } else { (24..44).contains(&x) && y >= 64 + 40 };
            [90, 60, 200, if on { 255 } else { 0 }]
        });
        let a = art(&two, None).unwrap();
        // The game goes by the first one, as in the drawings it comes with.
        assert_eq!(place(&a.front).unwrap().1, Place { w: 20, h: 34, below: 15 });
        assert_ne!(a.front.px[..4096], a.front.px[4096..]);
        let first = |px: &[u8]| px.iter().position(|&i| i != 0).unwrap();
        assert_eq!(first(&a.front.px[..4096]), 15 * 64 + 20);
        assert_eq!(first(&a.front.px[4096..]), 25 * 64 + 24);
    }

    #[test]
    fn never_more_than_fifteen_colours() {
        let many = image(64, 64, |x, y| [(x * 4) as u8, (y * 4) as u8, 128, if x + y == 0 { 0 } else { 255 }]);
        let a = art(&many, None).unwrap();
        assert!(a.notes.fewer_colours && !a.notes.solid);
        assert!(a.front.px.iter().all(|&i| i < 16));
        let png = write_sprite(&a.front).unwrap();
        let back = read_indexed(&png, "x").unwrap();
        assert_eq!((back.w, back.h, &back.px, &back.colours), (64, 128, &a.front.px, &a.colours));
    }

    #[test]
    fn nothing_in_it_or_not_an_image() {
        assert_eq!(art(&image(10, 10, |_, _| [0; 4]), None).err().unwrap().code, "pokemon_art_empty");
        assert_eq!(art(b"nada", None).err().unwrap().code, "pokemon_art_bad");
    }

    #[test]
    fn the_tint_goes_round_and_the_greys_stay() {
        assert_eq!(turned([255, 0, 0], 120), [0, 255, 0]);
        assert_eq!(turned([255, 0, 0], 240), [0, 0, 255]);
        assert_eq!(turned([200, 80, 40], 360), [200, 80, 40]);
        for grey in [[0; 3], [128; 3], [255; 3]] {
            assert_eq!(turned(grey, 77), grey);
        }
        assert_eq!(turned_list(&[[255, 0, 0], [255, 0, 0]], 120), [[255, 0, 0], [0, 248, 0]]);
    }

    #[test]
    fn the_small_one_takes_the_list_that_looks_like_it() {
        let list = |c: [u8; 3]| vec![[0, 255, 0], [0, 0, 0], c, [255, 255, 255]];
        let lists = [list([0, 0, 248]), list([208, 40, 40])];
        let a = art(&ball(40, 30, 1), None).unwrap();
        let icon = dressed(&icon_of(&a.front, &a.colours).unwrap(), &lists);
        assert_eq!((icon.list, icon.picture.w, icon.picture.h), (1, 32, 64));
        // it stands on the floor, and one pixel over it in the second pose
        let floor = |pose: usize, up: usize| icon.picture.px[((pose + 1) * 32 - 1 - up) * 32 + 16];
        assert_ne!(floor(0, 0), 0);
        assert_eq!(floor(1, 0), 0);
        assert_ne!(floor(1, 1), 0);
        // with the tint turned it asks for the other one
        assert_eq!(dressed(&icon_turned(&icon.picture, &lists[1], 240), &lists).list, 0);
        // with colours of its own, it is the same points
        let points = points_of(&icon.picture, &lists[1]);
        let own = painted(&points);
        assert!(own.colours.len() == 16 && points_of(&own, &own.colours) == points);
    }
}
