//! Things of the person's own that move by themselves on the maps: a flag, a windmill, a fountain.
//!
//! The engine only moves the drawing of somebody while they walk, and it stops everybody when somebody speaks. One of
//! these goes through its poses over and over, whatever happens around it: it has a way of moving of its own, that is
//! the same whichever way it looks, and the engine asks Forge whether it is one of them before it leaves it still.

use super::{Own, Pose};
use crate::error::{ForgeError, Result};
use crate::pokemon::motion::Beat;
use serde::{Deserialize, Serialize};
use std::fmt::Write as _;

/// The sizes one can have.
pub const SIZES: [(usize, usize); 5] = [(16, 16), (16, 32), (32, 32), (64, 32), (64, 64)];
/// Poses it can have.
pub const POSES: usize = 8;
/// How long a pose can be seen, in sixtieths of a second. The engine keeps less: it is said several times.
pub const LONGEST: u32 = 600;
const AT_ONCE: u32 = 60;
/// Poses one after another. The engine counts them with a single byte.
const MOST: usize = 40;
const ROWS: u32 = 240;
/// What it is doing in all of its poses.
pub(super) const KEY: &str = "loop";

/// How one goes through its poses, over and over.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Moving {
    pub poses: usize,
    pub beats: Vec<Beat>,
}

impl Moving {
    /// The engine can do it, and every pose is seen: one that is not would be lost.
    pub(super) fn check(&self) -> Result<()> {
        let beats = &self.beats;
        let rows: u32 = beats.iter().map(|b| b.ticks.div_ceil(AT_ONCE)).sum();
        let good = (1..=POSES).contains(&self.poses)
            && (1..=MOST).contains(&beats.len())
            && beats.iter().all(|b| (b.pose as usize) < self.poses && (1..=LONGEST).contains(&b.ticks))
            && (0..self.poses).all(|n| beats.iter().any(|b| b.pose as usize == n))
            && rows <= ROWS;
        good.then_some(()).ok_or_else(|| ForgeError::new("drawing_pace", format!("{self:?}")))
    }

    /// It is the same drawing all the time.
    pub(super) fn still(&self) -> bool {
        self.poses < 2
    }
}

pub(super) fn poses(many: usize) -> Vec<Pose> {
    let one = |n: usize| Pose { key: KEY.into(), side: None, n: if many > 1 { n + 1 } else { 0 } };
    (0..many).map(one).collect()
}

/// Its way of moving, the same for all the ones the engine may ask of it.
pub(super) fn table(id: &str, moving: &Moving) -> String {
    let mut s = format!("\nstatic const union AnimCmd sAnim_Forge_{id}[] = {{\n");
    for b in &moving.beats {
        let mut left = b.ticks;
        while left > 0 {
            let now = left.min(AT_ONCE);
            let _ = writeln!(s, "    ANIMCMD_FRAME({}, {now}),", b.pose);
            left -= now;
        }
    }
    let _ = write!(
        s,
        "    ANIMCMD_JUMP(0),\n}};\n\n\
         static const union AnimCmd *const sAnimTable_Forge_{id}[] = {{\n    \
             [0 ... ANIM_STD_COUNT - 1] = sAnim_Forge_{id},\n\
         }};\n"
    );
    s
}

/// The ones that do not stay still.
pub(super) fn some(people: &[Own]) -> impl Iterator<Item = &Own> {
    people.iter().filter(|p| p.moving.as_ref().is_some_and(|m| !m.still()))
}

/// What the engine asks before it leaves somebody still. Empty if there is nobody to ask for.
pub(super) fn asked(people: &[Own]) -> String {
    let rows: String = some(people).map(|p| format!("    sAnimTable_Forge_{},\n", p.id)).collect();
    if rows.is_empty() {
        return rows;
    }
    format!(
        "\nstatic const union AnimCmd *const *const sForgeThings[] = {{\n{rows}}};\n\n\
         static bool32 Forge_GoesOn(const struct Sprite *sprite)\n\
         {{\n    \
             for (u32 i = 0; i < ARRAY_COUNT(sForgeThings); i++)\n    \
             {{\n        \
                 if (sprite->anims == sForgeThings[i])\n            \
                     return TRUE;\n    \
             }}\n    \
             return FALSE;\n\
         }}\n"
    )
}
