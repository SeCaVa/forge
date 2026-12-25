//! MIDI files, and what the engine makes of one.
//!
//! The engine's own tool (`tools/mid2agb`) turns every `.mid` of `sound/songs/midi` into a song when the game is
//! made. `score` gives the same notes at the same times, so that what is heard in Forge is what will be in the game.

use crate::error::{ForgeError, Result};

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum What {
    On {
        chan: u8,
        key: u8,
        vel: u8,
    },
    Off {
        chan: u8,
        key: u8,
    },
    Control {
        chan: u8,
        which: u8,
        value: u8,
    },
    Program {
        chan: u8,
        which: u8,
    },
    /// From -8192 to 8191.
    Bend {
        chan: u8,
        value: i16,
    },
    /// Millionths of a second for each beat.
    Tempo(u32),
    Text(String),
    /// Quarters of a beat in a bar.
    Bar(u32),
    End,
}

/// Something that happens in a track, `at` so many ticks from the start.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Event {
    pub at: u32,
    pub what: What,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Midi {
    /// Ticks for each beat.
    pub beat: u32,
    pub tracks: Vec<Vec<Event>>,
}

impl Midi {
    /// How long its bars are at the end, with that many ticks for each beat.
    pub(super) fn bar(&self, beat: u32) -> u32 {
        let said = self.tracks.iter().flatten().filter_map(|e| match e.what {
            What::Bar(n) if n > 0 => Some((e.at, n)),
            _ => None,
        });
        said.max_by_key(|(at, _)| *at).map_or(beat * 4, |(_, n)| (n * beat / 4).max(1))
    }
}

struct Bytes<'a> {
    all: &'a [u8],
    at: usize,
}

impl Bytes<'_> {
    fn byte(&mut self) -> Option<u8> {
        let b = *self.all.get(self.at)?;
        self.at += 1;
        Some(b)
    }

    fn take(&mut self, n: usize) -> Option<&[u8]> {
        let piece = self.all.get(self.at..self.at.checked_add(n)?)?;
        self.at += n;
        Some(piece)
    }

    /// A number written in as few bytes as it needs.
    fn number(&mut self) -> Option<u32> {
        let mut n = 0u32;
        for _ in 0..4 {
            let b = self.byte()?;
            n = n << 7 | (b & 0x7F) as u32;
            if b & 0x80 == 0 {
                return Some(n);
            }
        }
        None
    }
}

/// One track. What is cut short or makes no sense ends it there: a player would sound up to that point too.
fn track(bytes: &[u8]) -> Vec<Event> {
    let mut b = Bytes { all: bytes, at: 0 };
    let mut out = Vec::new();
    let (mut at, mut running) = (0u32, 0u8);
    let mut next = || -> Option<Option<Event>> {
        at = at.checked_add(b.number()?)?;
        let first = b.byte()?;
        let status = match first {
            0x80.. => first,
            // The same kind as the one before, and this is already its first piece.
            _ => {
                b.at -= 1;
                running
            }
        };
        let chan = status & 0xF;
        let what = match status {
            0x80..=0xEF => {
                running = status;
                let one = b.byte()? & 0x7F;
                let two = if matches!(status & 0xF0, 0xC0 | 0xD0) { 0 } else { b.byte()? & 0x7F };
                match status & 0xF0 {
                    0x90 if two > 0 => Some(What::On { chan, key: one, vel: two }),
                    0x80 | 0x90 => Some(What::Off { chan, key: one }),
                    0xB0 => Some(What::Control { chan, which: one, value: two }),
                    0xC0 => Some(What::Program { chan, which: one }),
                    0xE0 => Some(What::Bend { chan, value: ((two as i16) << 7 | one as i16) - 8192 }),
                    _ => None,
                }
            }
            0xF0 | 0xF7 => {
                let n = b.number()? as usize;
                b.take(n)?;
                None
            }
            0xFF => {
                let kind = b.byte()?;
                let n = b.number()? as usize;
                let body = b.take(n)?;
                match kind {
                    1..=7 => Some(What::Text(String::from_utf8_lossy(body).trim().to_string())),
                    0x2F => Some(What::End),
                    0x58 if n >= 2 => Some(What::Bar((body[0] as u32 * 16) >> body[1].min(4))),
                    0x51 if n == 3 => {
                        Some(What::Tempo((body[0] as u32) << 16 | (body[1] as u32) << 8 | body[2] as u32))
                    }
                    _ => None,
                }
            }
            _ => return None,
        };
        Some(what.map(|what| Event { at, what }))
    };
    while let Some(event) = next() {
        let Some(event) = event else { continue };
        let end = event.what == What::End;
        out.push(event);
        if end {
            return out;
        }
    }
    let at = out.last().map_or(0, |e| e.at);
    out.push(Event { at, what: What::End });
    out
}

/// Reads a MIDI file, also one wrapped in a RIFF.
pub(crate) fn read(bytes: &[u8]) -> Result<Midi> {
    let bad = |what: &str| ForgeError::new("sound_midi", what);
    let start = bytes.windows(4).take(64).position(|w| w == b"MThd").ok_or_else(|| bad("MThd"))?;
    let mut b = Bytes { all: bytes, at: start + 4 };
    let word = |b: &mut Bytes| b.take(4).map(|w| u32::from_be_bytes([w[0], w[1], w[2], w[3]]) as usize);
    let size = word(&mut b).ok_or_else(|| bad("MThd"))?;
    let head = b.take(size).filter(|h| h.len() >= 6).ok_or_else(|| bad("MThd"))?;
    let (format, beat) = (head[1], u16::from_be_bytes([head[4], head[5]]));
    if format > 1 {
        return Err(bad("formato 2"));
    }
    let mut out = Midi::default();
    // Written in film frames: with no beats, 120 a minute is as good as any other.
    let film = beat & 0x8000 != 0;
    out.beat = if film { (256 - (beat >> 8) as u32) * (beat & 0xFF) as u32 / 2 } else { beat as u32 };
    if out.beat == 0 {
        return Err(bad("MThd"));
    }
    while let Some(name) = b.take(4).map(<[u8]>::to_vec) {
        let Some(size) = word(&mut b) else { break };
        let end = b.at.saturating_add(size).min(bytes.len());
        if name == b"MTrk" {
            let mut events = track(&bytes[b.at..end]);
            if film {
                events.retain(|e| !matches!(e.what, What::Tempo(_)));
            }
            out.tracks.push(events);
        }
        b.at = end;
    }
    if !out.tracks.iter().flatten().any(|e| matches!(e.what, What::On { .. })) {
        return Err(bad("sin notas"));
    }
    Ok(out)
}

#[cfg(test)]
fn number(out: &mut Vec<u8>, n: u32) {
    for shift in [21, 14, 7] {
        if n >> shift > 0 {
            out.push((n >> shift & 0x7F) as u8 | 0x80);
        }
    }
    out.push((n & 0x7F) as u8);
}

/// Writes one, each track in a piece of its own and the first one with what is of them all.
#[cfg(test)]
pub(crate) fn write(midi: &Midi) -> Vec<u8> {
    let mut out = b"MThd\0\0\0\x06\0\x01".to_vec();
    out.extend((midi.tracks.len() as u16).to_be_bytes());
    out.extend((midi.beat as u16).to_be_bytes());
    for events in &midi.tracks {
        let mut body = Vec::new();
        let mut at = 0;
        for e in events {
            number(&mut body, e.at - at);
            at = e.at;
            match &e.what {
                What::On { chan, key, vel } => body.extend([0x90 | chan, *key, *vel]),
                What::Off { chan, key } => body.extend([0x80 | chan, *key, 0]),
                What::Control { chan, which, value } => body.extend([0xB0 | chan, *which, *value]),
                What::Program { chan, which } => body.extend([0xC0 | chan, *which]),
                What::Bend { chan, value } => {
                    let n = (value + 8192) as u16;
                    body.extend([0xE0 | chan, (n & 0x7F) as u8, (n >> 7) as u8]);
                }
                What::Tempo(n) => body.extend([0xFF, 0x51, 3, (n >> 16) as u8, (n >> 8) as u8, *n as u8]),
                What::Text(text) => {
                    body.extend([0xFF, 6]);
                    number(&mut body, text.len() as u32);
                    body.extend(text.as_bytes());
                }
                What::Bar(n) => body.extend([0xFF, 0x58, 4, *n as u8, 4, 24, 8]),
                What::End => body.extend([0xFF, 0x2F, 0]),
            }
        }
        out.extend(b"MTrk");
        out.extend((body.len() as u32).to_be_bytes());
        out.extend(body);
    }
    out
}

// ---------------------------------------------------------------- what the engine makes of it

/// What a track of a song tells the player, from the one that goes first at the same moment to the one that goes last.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Do {
    Untie(u8),
    /// From here back to `Start`.
    Again,
    Start,
    Tempo(u32),
    Voice(u8),
    Control(u8, u8),
    Bend(i8),
    /// `None` is a note that lasts until it is told to stop.
    Note {
        key: u8,
        vel: u8,
        len: Option<u8>,
    },
    End,
}

impl Do {
    pub(super) fn turn(&self) -> u32 {
        match self {
            Do::Untie(_) => 0x01,
            Do::Again => 0x12,
            Do::Start => 0x14,
            Do::Tempo(_) => 0x19,
            Do::Voice(_) => 0x21,
            Do::Control(..) => 0x22,
            Do::Bend(_) => 0x23,
            Do::Note { key, .. } => 0x40 + *key as u32,
            Do::End => 0xFF,
        }
    }
}

/// Something a track does, `at` so many of the engine's ticks from the start: 24 for each beat.
pub(crate) type Step = (u32, Do);

/// How the engine's list (`midi.cfg`) says to make a song.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Options {
    pub voices: String,
    pub volume: u32,
    pub reverb: u8,
    pub exact: bool,
}

impl Options {
    /// `-E -R50 -G_route101 -V080 -P5`
    pub(crate) fn read(text: &str) -> Options {
        let mut out = Options { voices: String::new(), volume: 127, reverb: 0, exact: false };
        for word in text.split_whitespace() {
            let Some(letter) = word.strip_prefix('-').and_then(|w| w.chars().next()) else { continue };
            let rest = &word[2..];
            match letter.to_ascii_uppercase() {
                'G' => out.voices = format!("voicegroup{rest}"),
                'V' => out.volume = rest.parse().unwrap_or(127),
                'R' => out.reverb = rest.parse().unwrap_or(0),
                'E' => out.exact = true,
                _ => {}
            }
        }
        out
    }
}

/// How long the engine can say a note lasts: every tick up to 24, and fewer and fewer from there on.
fn shorter(ticks: u32) -> u32 {
    const SAID: [u32; 24] =
        [28, 30, 32, 36, 40, 42, 44, 48, 52, 54, 56, 60, 64, 66, 68, 72, 76, 78, 80, 84, 88, 90, 92, 96];
    if ticks <= 24 {
        return ticks;
    }
    SAID.iter().rev().find(|n| **n <= ticks).copied().unwrap_or(24)
}

/// The tracks of the engine's song: one for each channel with notes of each track of the file.
pub(crate) fn score(midi: &Midi, exact: bool) -> Vec<Vec<Step>> {
    let ticks = |at: u32| (24 * at as u64 / midi.beat as u64) as u32;
    // What is of all of them is in the first one: how fast it goes and where it repeats.
    let mut common: Vec<Step> = Vec::new();
    for e in midi.tracks.first().into_iter().flatten() {
        let at = ticks(e.at);
        match &e.what {
            What::Tempo(n) => common.push((at, Do::Tempo(*n))),
            What::Text(text) => match text.as_str() {
                "[" => common.push((at, Do::Start)),
                "]" => common.push((at, Do::Again)),
                "][" => common.extend([(at, Do::Again), (at, Do::Start)]),
                _ => {}
            },
            _ => {}
        }
    }
    let over = |events: &[Event]| events.last().map_or(0, |e| ticks(e.at));
    let first = midi.tracks.first().map_or(0, |t| over(t));
    let mut out: Vec<Vec<Step>> = Vec::new();
    for events in &midi.tracks {
        for channel in 0..16u8 {
            let mut steps = common.clone();
            if !out.is_empty() {
                steps.retain(|(_, what)| !matches!(what, Do::Tempo(_)));
            }
            let mut notes = false;
            for (n, e) in events.iter().enumerate() {
                let at = ticks(e.at);
                match e.what {
                    What::On { chan, key, vel } if chan == channel => {
                        notes = true;
                        let end = events[n + 1..].iter().find(|o| o.what == What::Off { chan, key });
                        let last = events.last().map_or(e.at, |l| l.at);
                        let mut len = ticks(end.map_or(last, |o| o.at) - e.at).max(1);
                        if !exact && len < 96 {
                            len = shorter(len);
                        }
                        let vel = (vel as u32).div_ceil(4).saturating_mul(4).min(127) as u8;
                        steps.push((at, Do::Note { key, vel, len: (len <= 96).then_some(len as u8) }));
                        if len > 96 {
                            steps.push((at + len, Do::Untie(key)));
                        }
                    }
                    What::Control { chan, which, value } if chan == channel => {
                        steps.push((at, Do::Control(which, value)))
                    }
                    What::Program { chan, which } if chan == channel => steps.push((at, Do::Voice(which))),
                    What::Bend { chan, value } if chan == channel => {
                        steps.push((at, Do::Bend((value >> 7) as i8)));
                    }
                    _ => {}
                }
            }
            if notes {
                steps.push((first.max(over(events)), Do::End));
                steps.sort_by_key(|(at, what)| (*at, what.turn()));
                out.push(steps);
            }
        }
    }
    out
}
