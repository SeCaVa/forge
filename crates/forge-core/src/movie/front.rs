//! Somebody in front of the picture: a Pokémon, a person, a trainer or a thing of the project, the way they are drawn
//! now, who is there, appears, or walks across the screen.

use super::{Front, How, Side, Times};
use crate::cover::{shown, SCREEN};
use crate::drawings::{self, Opened, Step, Subject};
use crate::error::{ForgeError, Result};
use crate::host::Host;
use serde::Serialize;

type Colour = [u8; 3];

/// Squares there are for the one of a scene: the next one's are brought in meanwhile.
pub(super) const MOST_TILES: usize = 480;
/// Largest side the console draws in one piece.
const BIGGEST: usize = 64;
/// The sizes it has, with the numbers it knows each one by: shape and size.
const SIZES: [(usize, usize, u8, u8); 12] = [
    (8, 8, 0, 0),
    (16, 16, 0, 1),
    (32, 32, 0, 2),
    (64, 64, 0, 3),
    (16, 8, 1, 0),
    (32, 8, 1, 1),
    (32, 16, 1, 2),
    (64, 32, 1, 3),
    (8, 16, 2, 0),
    (8, 32, 2, 1),
    (16, 32, 2, 2),
    (32, 64, 2, 3),
];
/// Frames until somebody who appears begins to, and how many it takes.
const BEFORE: u32 = 16;
const APPEARS: u32 = 32;

/// A pose for some frames.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Beat {
    pub pose: usize,
    /// Seen in a mirror.
    pub flip: bool,
    pub frames: u32,
}

/// The one in front, ready for the console.
#[derive(Debug)]
pub(super) struct Figure {
    pub width: usize,
    pub height: usize,
    pub shape: u8,
    pub size: u8,
    /// Numbers of colours, a pose after another.
    pub poses: Vec<Vec<u8>>,
    pub colours: Vec<Colour>,
    /// What they do while they move, and while they do not.
    pub walk: Vec<Beat>,
    pub still: Vec<Beat>,
    /// Left edge, before and after moving, and top edge.
    pub x: [i32; 2],
    pub top: i32,
    /// Between which frames of the scene they move, or appear.
    pub when: [u32; 2],
    pub appears: bool,
}

/// Frames of the console that so many milliseconds are.
fn frames(ms: u32) -> u32 {
    ((ms * 60 + 500) / 1000).clamp(1, 255)
}

fn gone(who: &Subject) -> ForgeError {
    ForgeError::new("movie_front_gone", serde_json::to_string(who).unwrap_or_default())
}

/// What they do in a move of the drawing, or in the pose of standing that way.
fn beats(opened: &Opened, key: &str, side: &str, mirror: bool) -> Option<Vec<Beat>> {
    let of = |s: &Step| Beat { pose: s.pose, flip: s.flip != mirror, frames: frames(s.ms) };
    let moves = |m: &&drawings::Move| m.key == key && m.side.as_deref().unwrap_or("") == side;
    if let Some(m) = opened.moves.iter().find(moves) {
        return Some(m.steps.iter().map(of).collect());
    }
    let there = |p: &drawings::Pose| p.key == key && p.side.as_deref().unwrap_or("") == side;
    let pose = opened.poses.iter().position(there)?;
    Some(vec![Beat { pose, flip: mirror, frames: 60 }])
}

/// The one of a scene that lasts that much.
pub(super) fn figure(host: &Host, root: &str, front: &Front, times: &Times) -> Result<Figure> {
    let opened = drawings::open(host, root, &front.who).map_err(|_| gone(&front.who))?;
    let sheet = &opened.sheet;
    let (w, h) = (sheet.width, sheet.height);
    let size = SIZES.iter().filter(|s| s.0 >= w && s.1 >= h).min_by_key(|s| s.0 * s.1);
    let Some(&(width, height, shape, size)) = size.filter(|_| sheet.colours.len() == 16) else {
        return Err(ForgeError::new("movie_front_big", format!("{w}×{h}, {BIGGEST}×{BIGGEST}")));
    };
    let points = sheet.points().map_err(|_| gone(&front.who))?;

    // They walk to the left as they are drawn, and to the right in a mirror.
    let to_left = (front.from == Side::Right) != (front.how == How::Leave);
    let facing = |key: &str| beats(&opened, key, "west", !to_left);
    let moves = matches!(front.how, How::Cross | How::Arrive | How::Leave);
    // The big ones, of a battle, only have one side, and look to the left: whoever goes to the right is in a mirror.
    let mirror = moves && !to_left;
    let first = || vec![Beat { pose: 0, flip: mirror, frames: 60 }];
    let alone = || beats(&opened, "front", "", mirror).unwrap_or_else(first);
    let still = beats(&opened, "face", "south", false).unwrap_or_else(alone);
    let walk = facing("go").or_else(|| facing("face")).unwrap_or_else(|| still.clone());

    // Only the poses that are seen go in the game.
    let mut used: Vec<usize> = Vec::new();
    for beat in still.iter().chain(walk.iter().filter(|_| moves)) {
        if beat.pose >= points.len() {
            return Err(gone(&front.who));
        }
        if !used.contains(&beat.pose) {
            used.push(beat.pose);
        }
    }
    if used.len() * (width * height / 64) > MOST_TILES {
        return Err(ForgeError::new("movie_front_big", format!("{} poses, {width}×{height}", used.len())));
    }
    let again = |list: Vec<Beat>| -> Vec<Beat> {
        let at = |pose| used.iter().position(|p| *p == pose).unwrap_or(0);
        list.into_iter().map(|b| Beat { pose: at(b.pose), ..b }).collect()
    };
    let poses: Vec<Vec<u8>> = used
        .iter()
        .map(|&pose| {
            let mut px = vec![0u8; width * height];
            // In the middle and on the floor of what the console draws.
            let (left, top) = ((width - w) / 2, height - h);
            for (y, row) in points[pose].chunks_exact(w).enumerate() {
                px[(top + y) * width + left..][..w].copy_from_slice(row);
            }
            px
        })
        .collect();
    // What is asked for is where their feet are, whatever there is under them in the drawing.
    let feet = poses.iter().filter_map(|px| px.iter().rposition(|n| *n != 0)).max().ok_or_else(|| gone(&front.who))?;
    let top = i32::from(front.y) - (feet / width) as i32 - 1;

    let place = i32::from(front.x) - width as i32 / 2;
    let (left, right) = (-(width as i32), SCREEN.0 as i32);
    let [begin, end] = if front.from == Side::Left { [left, right] } else { [right, left] };
    let x = match front.how {
        How::Stay | How::Appear => [place, place],
        How::Cross => [begin, end],
        How::Arrive => [begin, place],
        How::Leave => [place, begin],
    };
    // A point each frame, as everybody walks, or as fast as it takes to have the time.
    let (enter, total) = (times.enter, times.total());
    let out = total - times.leave;
    let way = x[0].abs_diff(x[1]);
    let when = match front.how {
        How::Stay => [0, 0],
        How::Appear => {
            let from = (enter + BEFORE).min(out);
            [from, (from + APPEARS).min(out)]
        }
        How::Cross => {
            let spare = (out - enter).saturating_sub(way) / 2;
            [enter + spare, (enter + spare + way).min(out)]
        }
        How::Arrive => [enter / 2, (enter / 2 + way).min(out)],
        How::Leave => [total.saturating_sub(way).max(enter), total],
    };
    Ok(Figure {
        width,
        height,
        shape,
        size,
        poses,
        colours: sheet.colours.iter().map(|c| c.map(|v| v >> 3)).collect(),
        walk: if moves { again(walk) } else { Vec::new() },
        still: again(still),
        x,
        top,
        when,
        appears: front.how == How::Appear,
    })
}

impl Figure {
    /// The poses as the console keeps them: one square after another.
    pub fn tiles(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.poses.len() * self.width * self.height / 2);
        for px in &self.poses {
            for tile in 0..self.width * self.height / 64 {
                let (left, top) = (tile % (self.width / 8) * 8, tile / (self.width / 8) * 8);
                let at = |i: usize| px[(top + i / 8) * self.width + left + i % 8];
                out.extend((0..64).step_by(2).map(|i| at(i) | at(i + 1) << 4));
            }
        }
        out
    }

    /// A pose as red, green, blue and how solid each point is.
    pub fn seen(&self, pose: usize) -> Vec<u8> {
        let one = |n: &u8| match n {
            0 => [0; 4],
            n => {
                let [r, g, b] = shown(self.colours[*n as usize]);
                [r, g, b, 255]
            }
        };
        self.poses[pose].iter().flat_map(one).collect()
    }
}
