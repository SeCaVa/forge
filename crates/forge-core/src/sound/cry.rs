//! Cries: how the engine packs them, and new ones made out of another or out of what the person brings.

use super::mixer::ENGINE_RATE;
use super::voices::Sample;
use super::wav::{self, Wav};
use crate::error::{ForgeError, Result};
use serde::{Deserialize, Serialize};

/// What each half of a byte adds to the sample before.
const STEPS: [i32; 16] = [0, 1, 4, 9, 16, 25, 36, 49, -64, -49, -36, -25, -16, -9, -4, -1];
/// Samples that go together, the first one whole.
const BLOCK: usize = 64;

/// The engine's cries take half the room, and lose a little on the way: this is how they come out.
pub(crate) fn packed(data: &[i8]) -> Vec<i8> {
    data.chunks(BLOCK)
        .flat_map(|block| {
            let mut now = block[0] as i32;
            block.iter().enumerate().map(move |(n, want)| {
                if n > 0 {
                    let near = |step: &&i32| (*want as i32 - now - **step).abs();
                    let fits = |step: &&i32| (-128..=127).contains(&(now + **step));
                    now += STEPS.iter().filter(fits).min_by_key(near).copied().unwrap_or(0);
                }
                now as i8
            })
        })
        .collect()
}

/// The bytes of it: for each block the first sample and then half a byte for each of the others.
pub(super) fn pack(data: &[i8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(room(data.len()));
    let after = packed(data);
    for block in after.chunks(BLOCK) {
        out.push(block[0] as u8);
        let step = |n: usize| -> u8 {
            let by = block[n] as i32 - block[n - 1] as i32;
            STEPS.iter().position(|s| *s == by).unwrap_or(0) as u8
        };
        // The second byte only has one half in use.
        if block.len() > 1 {
            out.push(step(1));
        }
        for n in (2..block.len()).step_by(2) {
            out.push(step(n) << 4 | if n + 1 < block.len() { step(n + 1) } else { 0 });
        }
    }
    out
}

/// Bytes that so many samples take.
pub(super) fn room(samples: usize) -> usize {
    let block = |n: usize| if n < 2 { n } else { 2 + (n - 1) / 2 };
    samples / BLOCK * block(BLOCK) + block(samples % BLOCK)
}

/// Seconds a cry lasts at most: the game does not wait for more.
pub(crate) const LONGEST: f64 = 2.0;

/// How a cry is changed: in hundredths, 100 is as it was.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct Change {
    /// Higher (more) or lower (less).
    pub pitch: u32,
    /// Quicker (more) or slower (less).
    pub speed: u32,
}

impl Default for Change {
    fn default() -> Change {
        Change { pitch: 100, speed: 100 }
    }
}

impl Change {
    pub(crate) fn sane(self) -> Change {
        Change { pitch: self.pitch.clamp(50, 200), speed: self.speed.clamp(50, 200) }
    }
}

/// The same sound in another time, without going higher or lower: pieces of it, put where they follow each other best.
fn paced(from: &[f32], rate: u32, speed: f64) -> Vec<f32> {
    let piece = rate as usize / 25;
    let (hop, look) = (piece / 2, piece / 4);
    let len = (from.len() as f64 / speed) as usize;
    if (speed - 1.0).abs() < 0.005 || from.len() < piece * 2 {
        return from.to_vec();
    }
    let at = |n: isize| usize::try_from(n).ok().and_then(|n| from.get(n)).copied().unwrap_or(0.0);
    let mut out = vec![0.0; len + piece];
    let mut before: Option<isize> = None;
    for n in 0..=len / hop {
        let wanted = (n as f64 * hop as f64 * speed) as isize;
        // It goes on from the last piece as the sound itself did.
        let start = before.map_or(0, |b| {
            let follows = b + hop as isize;
            let like = |shift: isize| -> f32 {
                (0..hop as isize).step_by(2).map(|i| at(wanted + shift + i) * at(follows + i)).sum()
            };
            let look = look as isize;
            wanted + (-look..=look).max_by(|a, b| like(*a).total_cmp(&like(*b))).unwrap_or(0)
        });
        for i in 0..piece {
            let turn = std::f32::consts::PI * 2.0 * i as f32 / piece as f32;
            let weight = if n == 0 && i < hop { 1.0 } else { 0.5 - 0.5 * turn.cos() };
            if let Some(o) = out.get_mut(n * hop + i) {
                *o += weight * at(start + i as isize);
            }
        }
        before = Some(start);
    }
    out.truncate(len);
    out
}

/// Ends without a click.
pub(super) fn soft_end(samples: &mut [f32], rate: u32) {
    let last = (rate as usize / 100).min(samples.len());
    let start = samples.len() - last;
    for (n, s) in samples[start..].iter_mut().enumerate() {
        *s *= 1.0 - n as f32 / last as f32;
    }
}

/// The cry of another one, higher or lower and quicker or slower.
pub(crate) fn changed(from: &Sample, change: Change) -> Sample {
    let change = change.sane();
    let (pitch, speed) = (change.pitch as f64 / 100.0, change.speed as f64 / 100.0);
    let whole: Vec<f32> = from.data.iter().map(|s| *s as f32 / 128.0).collect();
    // As many a second as the engine plays: it takes no more room for being better kept.
    let rate = from.pitch as f64 / 1024.0;
    let step = rate / ENGINE_RATE as f64 * pitch;
    let len = (whole.len() as f64 / step) as usize;
    let mut out = paced(&wav::stretch(&whole, step, len), ENGINE_RATE, speed / pitch);
    out.truncate((ENGINE_RATE as f64 * 3.4) as usize);
    let loudest = wav::peak(&out);
    let was = wav::peak(&whole);
    soft_end(&mut out, ENGINE_RATE);
    let gain = if loudest > 0.0 { was.min(1.0) / loudest } else { 0.0 };
    Sample { data: wav::eight(&out, gain), pitch: ENGINE_RATE * 1024, repeat: None }
}

/// A cry out of what the person has recorded: what sounds of it, two seconds at most, as loud as the others.
pub(crate) fn brought(sound: &Wav) -> Result<Sample> {
    let all = sound.mono();
    let loudest = wav::peak(&all);
    if loudest < 0.01 {
        return Err(ForgeError::new("sound_silent", ""));
    }
    // From where it starts to be heard to where it stops.
    let heard = |s: &f32| s.abs() > loudest * 0.03;
    let first = all.iter().position(heard).unwrap_or(0);
    let last = all.iter().rposition(heard).unwrap_or(0) + 1;
    let last = last.min(first + (sound.rate as f64 * LONGEST) as usize);
    let step = sound.rate as f64 / ENGINE_RATE as f64;
    let len = ((last - first) as f64 / step) as usize;
    let mut out = wav::stretch(&all[first..last], step, len.max(1));
    soft_end(&mut out, ENGINE_RATE);
    let gain = 0.95 / wav::peak(&out).max(0.001);
    Ok(Sample { data: wav::eight(&out, gain), pitch: ENGINE_RATE * 1024, repeat: None })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(rate: u32, hertz: f64, seconds: f64) -> Vec<f32> {
        let turn = |n: usize| (n as f64 / rate as f64 * hertz * std::f64::consts::TAU).sin();
        (0..(rate as f64 * seconds) as usize).map(|n| turn(n) as f32 * 0.6).collect()
    }

    fn sample(rate: u32, hertz: f64, seconds: f64) -> Sample {
        Sample { data: wav::eight(&tone(rate, hertz, seconds), 1.0), pitch: rate * 1024, repeat: None }
    }

    fn hertz(s: &Sample) -> f64 {
        super::super::tests::pitch_of(&s.data.iter().map(|v| *v as f32).collect::<Vec<_>>(), s.pitch as f64 / 1024.0)
    }

    #[test]
    fn packing_loses_little_and_starts_each_block_right() {
        let plain = sample(13379, 440.0, 0.3).data;
        let out = packed(&plain);
        assert_eq!(out.len(), plain.len());
        assert!(plain.iter().zip(&out).step_by(BLOCK).all(|(a, b)| a == b));
        let far: i64 = plain.iter().zip(&out).map(|(a, b)| (*a as i64 - *b as i64).pow(2)).sum();
        assert!(far / (plain.len() as i64) < 30, "{far}");
        // and the bytes are the ones the game reads: the first sample of the block whole, and half a byte for each step
        let bytes = pack(&plain);
        assert_eq!(bytes.len(), room(plain.len()));
        let mut back = Vec::new();
        for block in bytes.chunks(33) {
            let mut now = block[0] as i8 as i32;
            back.push(now as i8);
            let halves = block[1..].iter().enumerate();
            for half in halves.flat_map(|(n, b)| if n == 0 { vec![b & 15] } else { vec![b >> 4, b & 15] }) {
                now += STEPS[half as usize];
                back.push(now as i8);
            }
        }
        back.truncate(plain.len());
        assert_eq!(back, out);
        // a jump the steps cannot make in one go is not made at all, but it is gone after
        assert_eq!(packed(&[0, 100, 100, 100]), [0, 49, 98, 99]);
    }

    #[test]
    fn higher_and_quicker_are_two_things() {
        let from = sample(10512, 500.0, 0.8);
        let seconds = |s: &Sample| s.data.len() as f64 / (s.pitch as f64 / 1024.0);
        for (pitch, speed) in [(100, 100), (150, 100), (70, 100), (100, 150), (100, 60), (130, 80)] {
            let out = changed(&from, Change { pitch, speed });
            let (wanted, got) = (500.0 * pitch as f64 / 100.0, hertz(&out));
            assert!((got / wanted - 1.0).abs() < 0.03, "{pitch} {speed}: {got} Hz");
            let (wanted, got) = (80.0 / speed as f64, seconds(&out));
            assert!((got / wanted - 1.0).abs() < 0.05, "{pitch} {speed}: {got} s");
        }
    }

    #[test]
    fn what_is_brought_loses_its_silence() {
        let mut long = vec![0.0; 44100];
        long.extend(tone(44100, 700.0, 0.5));
        long.extend(vec![0.0; 44100]);
        let out = brought(&Wav { rate: 44100, channels: vec![long.clone(), long], ..Default::default() }).unwrap();
        assert!((out.data.len() as i64 - 6690).abs() < 60, "{}", out.data.len());
        assert!((hertz(&out) - 700.0).abs() < 10.0);
        assert!(out.data.iter().any(|s| *s > 115));
        let far = tone(8000, 300.0, 9.0);
        let out = brought(&Wav { rate: 8000, channels: vec![far], ..Default::default() }).unwrap();
        assert_eq!(out.data.len(), 26758);
        let none = Wav { rate: 8000, channels: vec![vec![0.0; 800]], ..Default::default() };
        assert_eq!(brought(&none).unwrap_err().code, "sound_silent");
    }
}
