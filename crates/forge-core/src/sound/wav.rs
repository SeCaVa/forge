//! WAV files: the engine's samples, what the person brings, and what the player gives back to be heard.

use crate::error::{ForgeError, Result};

/// A sound: one list of samples from -1 to 1 for each channel.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Wav {
    pub rate: u32,
    pub channels: Vec<Vec<f32>>,
    /// Where it starts again and where it ends, if it repeats.
    pub repeat: Option<(usize, usize)>,
    /// The engine's own notes: its exact pitch, 1024 for each sample in a second, and where its repeat ends.
    pub pitch: Option<u32>,
}

fn word(b: &[u8], at: usize) -> Option<u32> {
    b.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

fn half(b: &[u8], at: usize) -> Option<u16> {
    b.get(at..at + 2).map(|b| u16::from_le_bytes([b[0], b[1]]))
}

/// Reads one, however it keeps its samples.
pub(crate) fn read(bytes: &[u8]) -> Result<Wav> {
    let bad = || ForgeError::new("sound_wav", "");
    if bytes.get(..4) != Some(b"RIFF") || bytes.get(8..12) != Some(b"WAVE") {
        return Err(bad());
    }
    let mut out = Wav::default();
    let (mut kind, mut width, mut many, mut ends) = (0, 0, 0, None);
    let mut data = None;
    let mut at = 12;
    while let (Some(name), Some(size)) = (bytes.get(at..at + 4), word(bytes, at + 4)) {
        let end = (at + 8).saturating_add(size as usize).min(bytes.len());
        let body = &bytes[at + 8..end];
        match name {
            b"fmt " => {
                kind = half(body, 0).ok_or_else(bad)?;
                many = half(body, 2).ok_or_else(bad)? as usize;
                out.rate = word(body, 4).ok_or_else(bad)?;
                width = half(body, 14).ok_or_else(bad)? as usize;
                // «Extensible»: what it really is comes further on.
                if kind == 0xFFFE {
                    kind = half(body, 24).ok_or_else(bad)?;
                }
            }
            b"data" => data = Some(body),
            b"smpl" if word(body, 28).unwrap_or(0) > 0 => {
                if let (Some(from), Some(to)) = (word(body, 44), word(body, 48)) {
                    out.repeat = Some((from as usize, to as usize + 1));
                }
            }
            b"agbp" => out.pitch = word(body, 0).filter(|p| *p > 0),
            b"agbl" => ends = word(body, 0),
            _ => {}
        }
        // Each piece starts at an even place.
        at = at + 8 + size as usize + (size as usize & 1);
    }
    let data = data.ok_or_else(bad)?;
    let sample: fn(&[u8]) -> f32 = match (kind, width) {
        (1, 8) => |b| (b[0] as f32 - 128.0) / 128.0,
        (1, 16) => |b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0,
        (1, 24) => |b| (i32::from_le_bytes([0, b[0], b[1], b[2]]) >> 8) as f32 / 8_388_608.0,
        (1, 32) => |b| i32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f32 / 2_147_483_648.0,
        (3, 32) => |b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]),
        (3, 64) => |b| f64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]) as f32,
        _ => return Err(bad()),
    };
    if many == 0 || out.rate == 0 {
        return Err(bad());
    }
    let step = width / 8;
    out.channels = vec![Vec::with_capacity(data.len() / step / many); many];
    for frame in data.chunks_exact(step * many) {
        for (channel, b) in out.channels.iter_mut().zip(frame.chunks_exact(step)) {
            let v = sample(b);
            channel.push(if v.is_finite() { v } else { 0.0 });
        }
    }
    let len = out.channels[0].len();
    out.repeat = out.repeat.map(|(from, to)| (from, ends.map_or(to, |e| e as usize).min(len)));
    out.repeat = out.repeat.filter(|(from, to)| from < to);
    Ok(out)
}

impl Wav {
    pub(crate) fn len(&self) -> usize {
        self.channels.first().map_or(0, Vec::len)
    }

    /// Everything in one channel.
    pub(crate) fn mono(&self) -> Vec<f32> {
        match &self.channels[..] {
            [one] => one.clone(),
            many => (0..self.len()).map(|n| many.iter().map(|c| c[n]).sum::<f32>() / many.len() as f32).collect(),
        }
    }
}

fn riff(rate: u32, many: u16, width: u16, data: &[u8]) -> Vec<u8> {
    let frame = many * width / 8;
    let mut out = Vec::with_capacity(data.len() + 45);
    out.extend(b"RIFF");
    let odd = data.len() & 1;
    out.extend((36 + data.len() as u32 + odd as u32).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(many.to_le_bytes());
    out.extend(rate.to_le_bytes());
    out.extend((rate * frame as u32).to_le_bytes());
    out.extend(frame.to_le_bytes());
    out.extend(width.to_le_bytes());
    out.extend(b"data");
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(data);
    out.extend(vec![0; odd]);
    out
}

/// To be heard: two channels of 16 bits, one after the other in `samples`.
pub(crate) fn stereo(rate: u32, samples: &[i16]) -> Vec<u8> {
    let data: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
    riff(rate, 2, 16, &data)
}

/// To be kept: one channel of 16 bits.
pub(crate) fn mono(rate: u32, samples: &[i16]) -> Vec<u8> {
    let data: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
    riff(rate, 1, 16, &data)
}

/// Copies of `from` seen at another pace: `step` of its samples for each new one, `len` in all. What the new pace
/// cannot tell is taken away first, or it would come out as another note.
pub(crate) fn stretch(from: &[f32], step: f64, len: usize) -> Vec<f32> {
    const REACH: f64 = 12.0;
    let wide = step.max(1.0);
    let half = REACH * wide;
    (0..len)
        .map(|n| {
            let centre = n as f64 * step;
            let first = (centre - half).ceil().max(0.0) as usize;
            let last = ((centre + half).floor() as usize).min(from.len().saturating_sub(1));
            let (mut sum, mut whole) = (0.0, 0.0);
            for (i, v) in from.iter().enumerate().take(last + 1).skip(first) {
                let x = (i as f64 - centre) / wide;
                let turn = std::f64::consts::PI * x;
                let wave = if x.abs() < 1e-9 { 1.0 } else { turn.sin() / turn };
                let weight = wave * (0.5 + 0.5 * (turn / REACH).cos());
                sum += weight * *v as f64;
                whole += weight;
            }
            // At the edges part of the window is missing.
            if whole.abs() > 0.5 * wide {
                (sum / whole) as f32
            } else {
                (sum / wide) as f32
            }
        })
        .collect()
}

/// In the engine's 8 bits, as loud as told.
pub(crate) fn eight(samples: &[f32], gain: f32) -> Vec<i8> {
    samples.iter().map(|s| (s * gain * 127.0).round().clamp(-128.0, 127.0) as i8).collect()
}

/// The 8 bits of a file that already has them.
pub(crate) fn same_eight(samples: &[f32]) -> Vec<i8> {
    samples.iter().map(|s| (s * 128.0).floor().clamp(-128.0, 127.0) as i8).collect()
}

/// How far from silence it goes.
pub(crate) fn peak(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0, |m, s| m.max(s.abs()))
}
