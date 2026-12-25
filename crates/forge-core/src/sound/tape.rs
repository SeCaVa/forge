//! A recording made into a song: the engine plays it as one very long note.
//!
//! The engine has no player for recordings, but a sample can be as long as wanted. It goes in pieces, each with a
//! note of its own: a note that has been cut short, by the little tune that sounds on getting an item, does not come
//! back, and the next one does.

use super::arrange::Again;
use super::cry;
use super::midi::{Do, Step};
use super::mixer::{ENGINE_RATE, FRAME, FRAMES};
use super::voices::{Bank, Sample, Source, Voice};
use super::wav::{self, Wav};
use crate::error::{ForgeError, Result};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Drawings of the screen each piece lasts: less than a second.
const PIECE: usize = 48;
/// Keys in a list of drums: each plays a piece.
const KEYS: usize = 128;
/// Seconds at most.
pub(super) const LONGEST: f64 = 600.0;

/// How a recording is cut, in drawings of the screen: 60 a second, more or less.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub(super) struct Cut {
    pub frames: usize,
    /// Where it goes back to.
    pub again: Option<usize>,
    /// In half the room.
    pub small: bool,
}

impl Cut {
    /// Where each piece starts, and how long it is. One starts where it goes back to.
    fn pieces(&self) -> Vec<(usize, usize)> {
        let mut out = Vec::new();
        let parts = match self.again {
            Some(again) if again > 0 => vec![(0, again), (again, self.frames)],
            _ => vec![(0, self.frames)],
        };
        for (from, to) in parts {
            out.extend((from..to).step_by(PIECE).map(|at| (at, PIECE.min(to - at))));
        }
        out
    }

    pub(super) fn seconds(&self) -> f64 {
        self.frames as f64 / FRAMES
    }

    /// What it takes in the game, all told.
    pub(super) fn bytes(&self) -> usize {
        let samples = self.frames * FRAME;
        let pieces = self.pieces();
        let data = if self.small { pieces.iter().map(|(_, len)| cry::room(len * FRAME)).sum() } else { samples };
        data + pieces.len() * 36 + 1600
    }
}

/// The song that plays the pieces one after another. A tick for each drawing of the screen.
pub(super) fn track(cut: &Cut) -> Vec<Step> {
    let mut out = vec![(0, Do::Tempo(400_000)), (0, Do::Control(7, 127)), (0, Do::Control(0x27, 50))];
    let mut list = usize::MAX;
    for (n, (at, len)) in cut.pieces().into_iter().enumerate() {
        let back = cut.again == Some(at);
        if back {
            out.push((at as u32, Do::Start));
        }
        if list != n / KEYS || back {
            list = n / KEYS;
            out.push((at as u32, Do::Voice(list as u8)));
        }
        out.push((at as u32, Do::Note { key: (n % KEYS) as u8, vel: 127, len: Some(len as u8) }));
    }
    let end = cut.frames as u32;
    if cut.again.is_some() {
        out.push((end, Do::Again));
    }
    out.push((end, Do::End));
    out
}

/// The lists of instruments that play the pieces of the song `n`.
pub(super) fn add(bank: &mut Bank, n: usize, cut: &Cut) {
    let pieces = cut.pieces();
    let mut all = Vec::new();
    for (list, some) in pieces.chunks(KEYS).enumerate() {
        let name = format!("forge_cinta_{n}_{list}");
        let voice = |piece: usize| Voice {
            source: Source::Sample(sample(n, list * KEYS + piece)),
            fixed: true,
            back: false,
            packed: cut.small,
            key: 60,
            pan: 0,
            shape: [255, 0, 255, 0],
        };
        bank.put(&name, (0..some.len()).map(voice).collect());
        all.push(Voice::list(Source::Drums(name)));
    }
    bank.put(&voices(n), all);
}

pub(super) fn voices(n: usize) -> String {
    format!("forge_cinta_{n}")
}

fn sample(n: usize, piece: usize) -> String {
    format!("ForgeCinta_{n}_{piece}")
}

/// Each piece by its name, from the whole recording.
pub(super) fn samples(n: usize, cut: &Cut, data: &[i8]) -> Vec<(String, Arc<Sample>)> {
    let all = cut.pieces().into_iter().enumerate();
    all.map(|(piece, (at, len))| {
        let data = data[at * FRAME..((at + len) * FRAME).min(data.len())].to_vec();
        let data = if cut.small { cry::packed(&data) } else { data };
        (sample(n, piece), Arc::new(Sample { data, pitch: ENGINE_RATE * 1024, repeat: None }))
    })
    .collect()
}

/// The recording as it goes in the engine: its file, and where in it each piece is and how many samples it has.
pub(super) struct Kept {
    pub file: Vec<u8>,
    pub pieces: Vec<(String, usize, usize, usize)>,
}

pub(super) fn keep(n: usize, cut: &Cut, data: &[i8]) -> Kept {
    let mut out = Kept { file: Vec::new(), pieces: Vec::new() };
    for (piece, (at, len)) in cut.pieces().into_iter().enumerate() {
        let part = &data[at * FRAME..(at + len) * FRAME];
        let start = out.file.len();
        if cut.small {
            out.file.extend(cry::pack(part));
        } else {
            out.file.extend(part.iter().map(|s| *s as u8));
        }
        out.pieces.push((sample(n, piece), start, out.file.len() - start, part.len()));
    }
    out
}

/// The same places, without the recording: they only depend on how it is cut.
pub(super) fn places(n: usize, cut: &Cut) -> Vec<(String, usize, usize, usize)> {
    let mut at = 0;
    let all = cut.pieces().into_iter().enumerate();
    all.map(|(piece, (_, len))| {
        let samples = len * FRAME;
        let room = if cut.small { cry::room(samples) } else { samples };
        at += room;
        (sample(n, piece), at - room, room, samples)
    })
    .collect()
}

pub(super) fn too_long(seconds: f64) -> ForgeError {
    ForgeError::new("sound_long", format!("{}/{}", (seconds / 60.0).ceil(), LONGEST / 60.0))
}

/// How loud a recording is when it is heard as loud as the game's songs (1 is all there is), and how much more than it
/// gives of itself can be asked of it.
const USUAL: f32 = 0.221;
const PUSHED: f32 = 2.2;

/// Makes a recording into what the engine plays, all at the same volume, and how loud it has to play it to be heard
/// as much as the person wants: `volume`, where 100 is as much as the game's.
pub(super) fn tape(sound: &Wav, again: Option<Again>, small: bool, volume: u32) -> Result<(Cut, Vec<i8>, u32)> {
    let from = sound.mono();
    let rate = sound.rate as f64;
    let seconds = from.len() as f64 / rate;
    if wav::peak(&from) < 0.005 {
        return Err(ForgeError::new("sound_silent", ""));
    }
    if seconds > LONGEST {
        return Err(too_long(seconds));
    }
    let frame = FRAME as f64 / ENGINE_RATE as f64;
    let frames = |seconds: f64| (seconds / frame).round() as usize;
    let mut step = rate / ENGINE_RATE as f64;
    let mut cut = Cut { frames: frames(seconds).max(PIECE / 2), again: None, small };
    if let Some(a) = again {
        let to = a.to.map_or(seconds, |to| to.min(seconds));
        let from = a.from.clamp(0.0, (to - 0.5).max(0.0));
        let start = frames(from);
        let round = frames(to - from).max(1);
        // What goes round has to be a whole number of drawings of the screen: a hair quicker or slower, that nobody
        // hears, and its end meets its start.
        step *= (to - from).max(frame) / (round as f64 * frame);
        cut.frames = start + round;
        cut.again = Some(start);
    }
    let mut out = wav::stretch(&from, step, cut.frames * FRAME);
    // The loudest instants decide nothing: a clap would leave the rest of the song in a whisper.
    let mut sorted: Vec<f32> = out.iter().map(|s| s.abs()).collect();
    let most = (sorted.len() * 999 / 1000).min(sorted.len() - 1);
    let top = *sorted.select_nth_unstable_by(most, f32::total_cmp).1;
    let gain = 0.9 / top.max(0.01);
    let middle = (out.iter().map(|s| s * s).sum::<f32>() / out.len() as f32).sqrt() * gain;
    let want = USUAL * volume as f32 / 100.0 / middle.max(0.001);
    // What is missing is asked of the recording, and what is left over, of the engine: it hisses less.
    let gain = gain * want.clamp(1.0, PUSHED);
    let level = (127.0 * want.min(1.0)).round().max(10.0) as u32;
    for s in &mut out {
        // Up to there as it is, and the rest squeezed in.
        let v = *s * gain;
        let over = (v.abs() - 0.8).max(0.0);
        *s = v.signum() * (v.abs().min(0.8) + 0.2 * (over / 0.2).tanh());
    }
    if again.is_none() {
        cry::soft_end(&mut out, ENGINE_RATE);
    }
    Ok((cut, wav::eight(&out, 1.0), level))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(rate: u32, seconds: f64) -> Wav {
        let turn = |n: usize| (n as f64 / rate as f64 * 440.0 * std::f64::consts::TAU).sin() as f32 * 0.4;
        Wav { rate, channels: vec![(0..(rate as f64 * seconds) as usize).map(turn).collect()], ..Default::default() }
    }

    #[test]
    fn the_pieces_are_the_whole_recording() {
        for (again, small) in
            [(None, false), (Some(Again { from: 1.0, to: None }), false), (Some(Again::default()), true)]
        {
            let (cut, data, _) = tape(&tone(22050, 3.3), again, small, 100).unwrap();
            assert_eq!(data.len(), cut.frames * FRAME);
            assert!((cut.seconds() - 3.3).abs() < 0.02, "{}", cut.seconds());
            assert_eq!(cut.again.map(|a| (a as f64 / FRAMES * 10.0).round()), again.map(|a| a.from * 10.0));
            let kept = keep(4, &cut, &data);
            let places = places(4, &cut);
            assert!(kept.pieces == places && !places.is_empty());
            assert!(kept.file.len() <= cut.bytes() && cut.bytes() < kept.file.len() + 4000);
            // one after another, without a hole
            let mut end = 0;
            for (_, at, room, _) in &places {
                assert_eq!(*at, end);
                end += room;
            }
            assert_eq!(end, kept.file.len());
            let whole: Vec<i8> = samples(4, &cut, &data).iter().flat_map(|s| s.1.data.clone()).collect();
            let far = whole.iter().zip(&data).map(|(a, b)| (*a as i32 - *b as i32).abs()).max().unwrap();
            assert!(whole.len() == data.len() && far <= if small { 40 } else { 0 }, "{far}");
        }
    }

    #[test]
    fn one_that_is_too_long_or_silent_is_told() {
        let code = |w: &Wav| tape(w, None, false, 100).unwrap_err().code;
        assert_eq!(code(&Wav { rate: 100, channels: vec![vec![0.5; 100_000]], ..Default::default() }), "sound_long");
        assert_eq!(code(&Wav { rate: 8000, channels: vec![vec![0.0; 9000]], ..Default::default() }), "sound_silent");
    }

    #[test]
    fn a_long_one_needs_more_than_one_list() {
        let cut = Cut { frames: 48 * 300, again: Some(48 * 200), small: false };
        let mut bank = Bank::default();
        add(&mut bank, 7, &cut);
        let track = track(&cut);
        let mut voice = None;
        let mut heard = Vec::new();
        for (at, what) in &track {
            match what {
                Do::Voice(n) => voice = bank.voice(&voices(7), *n),
                Do::Note { key, .. } => {
                    heard.push((*at, bank.sounding(voice.unwrap(), *key).unwrap().0.source.clone()))
                }
                _ => {}
            }
        }
        assert_eq!(heard.len(), 300);
        assert!((0..300).all(|n| heard[n] == (48 * n as u32, Source::Sample(sample(7, n)))));
        // it goes back to a list that is not the one it ends with
        let back = track.iter().position(|s| s.1 == Do::Start).unwrap();
        assert_eq!(track[back + 1], (48 * 200, Do::Voice(1)));
    }
}
