//! The person's songs in the engine's own words: the bytes its player reads (`asm/macros/m4a.inc`,
//! `sound/MPlayDef.s`).
//!
//! The engine has a tool that turns a `.mid` into this when the game is made, but its list of songs goes with every
//! one of the more than five hundred there are: adding one would make them all again. This is what it would write,
//! in a file of Forge's that only goes with itself, and what is heard before saving is exactly it.

use super::midi::{Do, Step};
use super::voices::{Bank, Source, Voice};
use std::fmt::Write as _;

/// How long the engine's words can say: every tick up to 24, and these.
const SAID: [u32; 24] =
    [28, 30, 32, 36, 40, 42, 44, 48, 52, 54, 56, 60, 64, 66, 68, 72, 76, 78, 80, 84, 88, 90, 92, 96];

/// The longest that fits in so many ticks, and its place among the words.
fn word(ticks: u32) -> (u32, u8) {
    match SAID.iter().rposition(|n| *n <= ticks) {
        Some(n) => (SAID[n], 25 + n as u8),
        None => (ticks.min(24), ticks.min(24) as u8),
    }
}

/// Bytes of a track, with the places other bytes point to.
enum Piece {
    Bytes(Vec<u8>),
    /// The place it goes back to, and the jump there.
    Mark,
    Jump,
}

fn track(steps: &[Step], volume: u32) -> Vec<Piece> {
    // How much higher the whole song goes: nothing.
    let mut all: Vec<u8> = vec![0xBC, 0];
    let mut clock = 0;
    let mut marks: Vec<(usize, bool)> = Vec::new();
    for (at, what) in steps {
        while clock < *at {
            let (ticks, n) = word(*at - clock);
            all.push(0x80 + n);
            clock += ticks;
        }
        match *what {
            Do::Untie(key) => all.extend([0xCE, key]),
            Do::Start => marks.push((all.len(), true)),
            Do::Again => marks.push((all.len(), false)),
            Do::Tempo(n) => all.extend([0xBB, ((60_000_000.0 / n.max(1) as f64).round() as u32 / 2).min(255) as u8]),
            Do::Voice(n) => all.extend([0xBD, n]),
            Do::Bend(n) => all.extend([0xC0, (n as i32 + 64) as u8]),
            Do::Control(which, value) => all.extend(match which {
                0x01 => [0xC4, value],
                0x07 => [0xBE, (value as u32 * volume / 127).min(127) as u8],
                0x0A => [0xBF, value],
                0x14 => [0xC1, value],
                0x15 => [0xC2, value],
                0x16 => [0xC5, value],
                0x18 => [0xC8, value],
                0x1A => [0xC3, value],
                0x27 => [0xBA, value],
                _ => continue,
            }),
            Do::Note { key, vel, len: None } => all.extend([0xCF, key, vel]),
            Do::Note { key, vel, len: Some(len) } => {
                let (ticks, n) = word(len.max(1) as u32);
                all.extend([0xCF + n, key, vel]);
                if len as u32 > ticks {
                    all.push(len - ticks as u8);
                }
            }
            Do::End => all.push(0xB1),
        }
    }
    let (mut out, mut from) = (Vec::new(), 0);
    for (at, start) in marks {
        out.push(Piece::Bytes(all[from..at].to_vec()));
        out.push(if start { Piece::Mark } else { Piece::Jump });
        from = at;
    }
    out.push(Piece::Bytes(all[from..].to_vec()));
    out
}

/// What a song takes in the game.
pub(super) fn size(tracks: &[Vec<Step>]) -> usize {
    let piece = |p: &Piece| match p {
        Piece::Bytes(b) => b.len(),
        Piece::Mark => 0,
        Piece::Jump => 5,
    };
    tracks.iter().map(|t| 4 + track(t, 127).iter().map(piece).sum::<usize>()).sum::<usize>() + 12
}

fn bytes(out: &mut String, bytes: &[u8]) {
    for line in bytes.chunks(24) {
        let line: Vec<String> = line.iter().map(u8::to_string).collect();
        let _ = writeln!(out, "\t.byte {}", line.join(","));
    }
}

/// Writes a song that other files can ask for by its name.
pub(super) fn song(out: &mut String, name: &str, tracks: &[Vec<Step>], volume: u32, reverb: u8, voices: &str) {
    for (n, steps) in tracks.iter().enumerate() {
        let _ = writeln!(out, "{name}_{n}:");
        for piece in track(steps, volume) {
            match piece {
                Piece::Bytes(b) => bytes(out, &b),
                Piece::Mark => _ = writeln!(out, "{name}_{n}_otra:"),
                Piece::Jump => _ = writeln!(out, "\t.byte 178\n\t.4byte {name}_{n}_otra"),
            }
        }
    }
    let _ = writeln!(out, "\t.align 2\n\t.global {name}\n{name}:");
    let _ = writeln!(out, "\t.byte {},0,0,{}\n\t.4byte {voices}", tracks.len(), 0x80 | reverb);
    for n in 0..tracks.len() {
        let _ = writeln!(out, "\t.4byte {name}_{n}");
    }
}

fn voice(v: &Voice) -> String {
    let [a, d, s, r] = v.shape;
    let alt = v.fixed as u8 * 8;
    let (kind, last, what, end) = match &v.source {
        Source::Sample(name) => {
            let kind = alt | (v.back as u8 * 16) | (v.packed as u8 * 32);
            (kind, if v.pan > 0 { 0x80 | v.pan } else { 0 }, name.clone(), None)
        }
        Source::Square { first: true, duty, sweep } => (1 | alt, *sweep, duty.to_string(), None),
        Source::Square { duty, .. } => (2 | alt, 0, duty.to_string(), None),
        Source::Wave(name) => (3 | alt, 0, name.clone(), None),
        Source::Noise(short) => (4 | alt, 0, short.to_string(), None),
        Source::Split(voices, table) => (0x40, 0, voices.clone(), Some(format!("{table}_teclas"))),
        Source::Drums(voices) => (0x80, 0, voices.clone(), Some("0".into())),
    };
    let end = end.map_or(format!("\t.byte {a},{d},{s},{r}"), |e| format!("\t.4byte {e}"));
    format!("\t.byte {kind},{},0,{last}\n\t.4byte {what}\n{end}\n", v.key)
}

/// Writes the lists of instruments Forge has put in the bank.
pub(super) fn lists(out: &mut String, bank: &Bank) {
    for (name, table) in bank.own_tables() {
        let _ = writeln!(out, "{name}_teclas:");
        bytes(out, table);
    }
    for (name, voices) in bank.own() {
        let _ = writeln!(out, "\t.align 2\n{name}:");
        out.extend(voices.iter().map(voice));
    }
}

/// A sample of nothing.
pub(super) fn silence(out: &mut String, name: &str) {
    let pitch = super::mixer::ENGINE_RATE * 1024;
    let _ = writeln!(out, "\t.align 2\n{name}:\n\t.byte 1,0,0,0\n\t.4byte {pitch},0,1\n\t.4byte 0");
}

/// A sample that is a part of a file: where it starts, the bytes it takes and the samples it has.
pub(super) fn sample(
    out: &mut String,
    name: &str,
    file: &str,
    (at, room, samples): (usize, usize, usize),
    small: bool,
) {
    let pitch = super::mixer::ENGINE_RATE * 1024;
    let _ = writeln!(out, "\t.align 2\n{name}:\n\t.byte {},0,0,0\n\t.4byte {pitch},0,{samples}", small as u8);
    let _ = writeln!(out, "\t.incbin \"{file}\",{at},{room}");
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// Reads the bytes of a track as the engine's player does (`src/m4a_1.s`).
    fn read(pieces: &[Piece]) -> Vec<Step> {
        let mut out = Vec::new();
        let mut clock = 0;
        for piece in pieces {
            let b = match piece {
                Piece::Mark => {
                    out.push((clock, Do::Start));
                    continue;
                }
                Piece::Jump => {
                    out.push((clock, Do::Again));
                    continue;
                }
                Piece::Bytes(b) => b,
            };
            let mut n = 0;
            while n < b.len() {
                let ticks = |w: u8| if w <= 24 { w as u32 } else { SAID[w as usize - 25] };
                let args = b[n + 1..].iter().take_while(|a| **a < 0x80).count();
                let arg = |i: usize| b[n + i];
                match b[n] {
                    w @ 0x80..=0xB0 => clock += ticks(w - 0x80),
                    0xB1 => out.push((clock, Do::End)),
                    0xBC => {}
                    0xBB => {
                        // Its argument can be anything.
                        out.push((clock, Do::Tempo(60_000_000 / (arg(1) as u32 * 2))));
                        n += 2;
                        continue;
                    }
                    0xBD => out.push((clock, Do::Voice(arg(1)))),
                    0xBE => out.push((clock, Do::Control(7, arg(1)))),
                    0xBF => out.push((clock, Do::Control(10, arg(1)))),
                    0xC0 => out.push((clock, Do::Bend(arg(1) as i8 - 64))),
                    0xC4 => out.push((clock, Do::Control(1, arg(1)))),
                    0xBA => out.push((clock, Do::Control(0x27, arg(1)))),
                    0xCE => out.push((clock, Do::Untie(arg(1)))),
                    0xCF => out.push((clock, Do::Note { key: arg(1), vel: arg(2), len: None })),
                    w @ 0xD0.. => {
                        let more = if args == 3 { arg(3) } else { 0 };
                        let len = Some(ticks(w - 0xCF) as u8 + more);
                        out.push((clock, Do::Note { key: arg(1), vel: arg(2), len }));
                    }
                    other => panic!("{other:#x}"),
                }
                n += 1 + args;
            }
        }
        out
    }

    #[test]
    fn the_game_reads_what_is_heard_here() {
        let mut steps = vec![(0, Do::Tempo(500_000)), (0, Do::Voice(48)), (0, Do::Control(7, 127)), (0, Do::Bend(-64))];
        steps.push((0, Do::Start));
        let mut at = 0;
        for len in 1..=96u32 {
            steps.push((at, Do::Note { key: (len % 128) as u8, vel: 127, len: Some(len as u8) }));
            at += len;
        }
        steps.push((at, Do::Note { key: 0, vel: 1, len: None }));
        steps.push((at + 1000, Do::Untie(0)));
        steps.push((at + 1000, Do::Control(0x27, 50)));
        steps.push((at + 1025, Do::Again));
        steps.push((at + 1025, Do::End));
        assert_eq!(read(&track(&steps, 127)), steps);
        // the volume of the song goes in the one of each track
        let half = track(&steps[..4], 64);
        assert!(read(&half).contains(&(0, Do::Control(7, 64))));
    }

    #[test]
    fn each_voice_takes_twelve_bytes() {
        let list = |source| Voice::list(source);
        let drums = list(Source::Drums("otra".into()));
        assert_eq!(voice(&drums), "\t.byte 128,0,0,0\n\t.4byte otra\n\t.4byte 0\n");
        let split = list(Source::Split("piano".into(), "piano".into()));
        assert_eq!(voice(&split), "\t.byte 64,0,0,0\n\t.4byte piano\n\t.4byte piano_teclas\n");
        let v = Voice {
            fixed: true,
            packed: true,
            key: 60,
            pan: 20,
            shape: [255, 0, 255, 0],
            ..list(Source::Sample("X".into()))
        };
        assert_eq!(voice(&v), "\t.byte 40,60,0,148\n\t.4byte X\n\t.byte 255,0,255,0\n");
        let v = Voice {
            fixed: true,
            key: 60,
            shape: [0, 1, 9, 1],
            ..list(Source::Square { first: true, duty: 2, sweep: 0 })
        };
        assert_eq!(voice(&v), "\t.byte 9,60,0,0\n\t.4byte 2\n\t.byte 0,1,9,1\n");
    }
}
