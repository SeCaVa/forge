//! What moves in a set of the person's graphics.
//!
//! The game moves water and flowers by writing other tiles over the ones on screen, while the screen is not being
//! drawn (`src/tileset_anims.c`). There is time for little each time, so the tiles that move together are shared out:
//! some change in one frame, others in the next.

use super::sheet::{self, Known};
use super::Result;
use serde::{Deserialize, Serialize};

/// Frames a pose can be seen. Numbers that go well together: the counter of a set starts again when all of them have.
const PACES: [usize; 13] = [4, 8, 10, 12, 16, 20, 24, 30, 32, 40, 48, 60, 64];
/// Most poses of an image.
pub const POSES: usize = 4;
/// Tiles that change at once, as many as the water of the game's own set, and the most in the same frame.
const AT_ONCE: usize = 32;
const A_FRAME: usize = 64;
/// Things that can be waiting to be written, of the twenty the game has room for: its own water, flowers and doors
/// need some.
const WRITES: usize = 6;

/// The pace the game will have for one the person asks for.
pub(super) fn pace(every: usize) -> usize {
    PACES.into_iter().min_by_key(|p| p.abs_diff(every)).unwrap_or(16)
}

/// Tiles of a set that move at the same time, one after the other in the set.
#[derive(Debug, Clone)]
pub(super) struct Clip {
    pub every: usize,
    /// Its first tile, among the ones a map has.
    first: usize,
    /// Pose by pose, its tiles.
    frames: Vec<Vec<[u8; 64]>>,
    pub known: Known,
}

/// What is written down of it, for the code of the game.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Told {
    pub poses: usize,
    pub every: usize,
    pub first: usize,
    pub tiles: usize,
}

impl Clip {
    /// `tiles`: each with its poses.
    pub(super) fn new(every: usize, first: usize, tiles: &[Vec<[u8; 64]>]) -> Clip {
        let mut known = Known::default();
        for (n, poses) in tiles.iter().enumerate() {
            known.learn((first + n) as u16, poses);
        }
        let poses = tiles.first().map_or(0, Vec::len);
        let frames = (0..poses).map(|p| tiles.iter().map(|t| t[p]).collect()).collect();
        Clip { every, first, frames, known }
    }

    pub(super) fn poses(&self) -> usize {
        self.frames.len()
    }

    pub(super) fn told(&self) -> Told {
        let tiles = self.frames.first().map_or(0, Vec::len);
        Told { poses: self.poses(), every: self.every, first: self.first, tiles }
    }

    /// Its poses, as pictures of the engine's kind.
    pub(super) fn files(&self, n: usize) -> Result<Vec<(String, Vec<u8>)>> {
        self.frames.iter().enumerate().map(|(p, tiles)| Ok((frame(n, p), sheet::picture(tiles)?))).collect()
    }
}

/// The picture of a pose, in the folder of its set.
fn frame(clip: usize, pose: usize) -> String {
    format!("anim/{clip}_{pose}.png")
}

/// Tiles that are written in one go: of which clip, the first and how many, and the frame of its turn.
struct Turn {
    clip: usize,
    from: usize,
    tiles: usize,
    frame: usize,
}

/// When each part is written, so that no frame has too much. The frames of the whole round go with it.
fn turns(clips: &[Told]) -> (Vec<Turn>, Vec<(usize, usize)>) {
    let gcd = |mut a: usize, mut b: usize| {
        while b > 0 {
            (a, b) = (b, a % b);
        }
        a
    };
    let round = clips.iter().map(|c| (c.every * c.poses).max(1)).fold(1, |a, b| a / gcd(a, b) * b);
    // The game's own water, flowers and coast go in the first five of every sixteen.
    let busy = |frame: usize| frame % 16 < 5;
    let mut load = vec![(0usize, 0usize); round];
    let mut out = Vec::new();
    for (clip, c) in clips.iter().enumerate() {
        for from in (0..c.tiles).step_by(AT_ONCE) {
            let tiles = AT_ONCE.min(c.tiles - from);
            let heavy = |start: &usize| {
                let of = (*start..round).step_by(c.every);
                let most = of.clone().map(|f| load[f].0 + tiles).max().unwrap_or(0);
                (most > A_FRAME, of.filter(|&f| busy(f)).count() * tiles + most, *start)
            };
            let frame = (0..c.every).min_by_key(heavy).unwrap_or(0);
            for f in (frame..round).step_by(c.every) {
                load[f] = (load[f].0 + tiles, load[f].1 + 1);
            }
            out.push(Turn { clip, from, tiles, frame });
        }
    }
    (out, load)
}

/// Whether the game has time for all that moves in a map: `sets`, the clips of each of the two sets.
pub(super) fn fits(sets: &[Vec<Told>]) -> bool {
    // Each set has its own count of the frames: the worst of one can come with the worst of the other.
    let most = |clips: &Vec<Told>| {
        let (_, load) = turns(clips);
        (load.iter().map(|l| l.0).max().unwrap_or(0), load.iter().map(|l| l.1).max().unwrap_or(0))
    };
    let (tiles, writes) = sets.iter().map(most).fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
    tiles <= A_FRAME && writes <= WRITES
}

/// The code that moves a set, for `src/tileset_anims.c`.
pub(super) fn code(tag: &str, dir: &str, basic: bool, clips: &[Told]) -> String {
    let mut out = String::new();
    for (n, clip) in clips.iter().enumerate() {
        for p in 0..clip.poses {
            out += &format!("static const u16 s{tag}_{n}_{p}[] = INCGFX_U16(\"{dir}/{}\", \".4bpp\");\n", frame(n, p));
        }
        let poses: Vec<String> = (0..clip.poses).map(|p| format!("s{tag}_{n}_{p}")).collect();
        out += &format!("static const u16 *const s{tag}_{n}[] = {{ {} }};\n", poses.join(", "));
    }
    let (turns, load) = turns(clips);
    out += &format!("\nstatic void TilesetAnim_{tag}(u16 timer)\n{{\n");
    for t in turns {
        let c = &clips[t.clip];
        out += &format!(
            "    if (timer % {every} == {frame})\n        AppendTilesetAnimToBuffer(s{tag}_{n}[timer / {every} % {poses}] + \
             {from}, (u16 *)(BG_VRAM + TILE_OFFSET_4BPP({first})), {tiles} * TILE_SIZE_4BPP);\n",
            every = c.every,
            frame = t.frame,
            n = t.clip,
            poses = c.poses,
            from = t.from * 16,
            first = c.first + t.from,
            tiles = t.tiles,
        );
    }
    let set = if basic { "Primary" } else { "Secondary" };
    out += &format!(
        "}}\n\nvoid InitTilesetAnim_{tag}(void);\nvoid InitTilesetAnim_{tag}(void)\n{{\n    \
         s{set}TilesetAnimCounter = 0;\n    s{set}TilesetAnimCounterMax = {};\n    \
         s{set}TilesetAnimCallback = TilesetAnim_{tag};\n}}\n",
        load.len()
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn told(poses: usize, every: usize, tiles: usize) -> Told {
        Told { poses, every, first: 600, tiles }
    }

    /// A sea of 100 tiles, flowers and a slow flag: no frame has more than there is time for, and every tile gets its
    /// turn.
    #[test]
    fn no_frame_has_too_much() {
        let clips = [told(4, 16, 100), told(2, 20, 12), told(3, 24, 40)];
        let (turns, load) = turns(&clips);
        assert_eq!(load.len(), 2880);
        assert!(load.iter().all(|&(tiles, writes)| tiles <= A_FRAME && writes <= 2));
        for (n, c) in clips.iter().enumerate() {
            let of: Vec<_> = turns.iter().filter(|t| t.clip == n).collect();
            assert_eq!(of.iter().map(|t| t.tiles).sum::<usize>(), c.tiles);
            assert!(of.iter().all(|t| t.frame < c.every && t.tiles <= AT_ONCE));
        }
        // Nor in the frames the game uses for its own.
        assert!(turns.iter().filter(|t| clips[t.clip].every == 16).all(|t| t.frame >= 5));
        assert!(fits(&[clips.to_vec()]));
        // Half the screen changing all the time is too much.
        assert!(!fits(&[vec![told(2, 4, 300)]]));
    }

    #[test]
    fn says_it_to_the_game() {
        let code = code("ForgeMio1", "data/tilesets/secondary/forge_mio_1", false, &[told(2, 16, 40)]);
        for line in [
            "static const u16 sForgeMio1_0_1[] = INCGFX_U16(\"data/tilesets/secondary/forge_mio_1/anim/0_1.png\", \".4bpp\");",
            "static const u16 *const sForgeMio1_0[] = { sForgeMio1_0_0, sForgeMio1_0_1 };",
            "    if (timer % 16 == 5)",
            "        AppendTilesetAnimToBuffer(sForgeMio1_0[timer / 16 % 2] + 0, (u16 *)(BG_VRAM + TILE_OFFSET_4BPP(600)), 32 * TILE_SIZE_4BPP);",
            "        AppendTilesetAnimToBuffer(sForgeMio1_0[timer / 16 % 2] + 512, (u16 *)(BG_VRAM + TILE_OFFSET_4BPP(632)), 8 * TILE_SIZE_4BPP);",
            "    sSecondaryTilesetAnimCounterMax = 32;",
        ] {
            assert!(code.lines().any(|l| l == line), "{line}\n{code}");
        }
        assert_eq!((pace(15), pace(1), pace(500)), (16, 4, 64));
    }
}
