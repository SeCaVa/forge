//! The player: what the console does with a song, step by step.
//!
//! It follows the engine's own (`src/m4a.c`, `src/m4a_1.s`): the same tempo, the same volumes, five samples at a
//! time and the four voices of the old Game Boy, 60 times a second. That is what makes a song in Forge sound like it
//! will in the game, and not like the MIDI it comes from.

use super::midi::{Do, Step};
use super::voices::{Bank, Sample, Source, Voice};
use std::collections::HashMap;
use std::sync::Arc;

/// Samples of each drawing of the screen, as the engine mixes them.
pub(crate) const FRAME: usize = 224;
/// Drawings of the screen in a second.
pub(crate) const FRAMES: f64 = 59.7275;
/// The engine's own pace: samples in a second.
pub(crate) const ENGINE_RATE: u32 = 13379;
/// What comes out has two for each of the engine's: the squares have more to say than the samples.
const FINE: usize = 2;
pub(crate) const RATE: u32 = 26758;
/// How many samples can sound at a time, and how many drawings later the echo comes.
const ROOM: usize = 5;
const ECHO: usize = 7;
const MASTER: u32 = 12;

/// What a song needs besides its notes.
pub(crate) struct Sounds<'a> {
    pub bank: &'a Bank,
    pub samples: HashMap<String, Arc<Sample>>,
    pub waves: HashMap<String, [u8; 16]>,
}

/// How a song is played.
pub(crate) struct Play<'a> {
    pub tracks: &'a [Vec<Step>],
    pub voices: &'a str,
    pub volume: u32,
    pub reverb: u8,
    /// Seconds at most, and how many of them it takes to fade away if it has not ended by then.
    pub longest: f64,
    pub fade: f64,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Phase {
    Attack,
    Decay,
    Sustain,
    Release,
    Echo,
}

struct Track<'a> {
    steps: &'a [Step],
    at: usize,
    /// The ticks gone by, going back when the song does.
    clock: u32,
    over: bool,
    voice: Option<&'a Voice>,
    volume: u8,
    pan: i8,
    bend: i8,
    range: u8,
    tune: i8,
    module: u8,
    kind: u8,
    speed: u8,
    turn: u8,
    delay: u8,
    waiting: u8,
    wave: i8,
    order: u8,
    echo_volume: u8,
    echo_length: u8,
    command: u8,
    /// What all that comes to: how loud on each side and how much higher or lower.
    right: u32,
    left: u32,
    key: i32,
    fine: u8,
    changed: bool,
}

/// The note of a track that sounds in one of the voices.
#[derive(Clone)]
struct Held {
    track: usize,
    priority: u32,
    key: u8,
    /// What it was told to play: what tells it to stop.
    said: u8,
    /// Ticks left. `None`: until it is told.
    gate: Option<u32>,
    velocity: u32,
    drum_pan: i32,
    right: u32,
    left: u32,
    shape: [u8; 4],
    phase: Phase,
    level: u32,
    fresh: bool,
    stopped: bool,
    echo_volume: u8,
    echo_length: u8,
}

struct Direct {
    held: Held,
    sample: Arc<Sample>,
    fixed: bool,
    back: bool,
    at: usize,
    part: f64,
    step: f64,
}

/// One of the voices of the old Game Boy.
struct Old {
    held: Held,
    source: Source,
    fixed: bool,
    wave: [u8; 16],
    /// What the console's own counter says.
    pitch: u32,
    phase: f64,
    noise: u32,
    goal: u32,
    rest: u32,
    volume: u32,
    counter: u32,
    pan: (bool, bool),
    slide: f64,
}

fn wide(n: i32) -> i32 {
    n.clamp(-128, 127)
}

impl<'a> Track<'a> {
    fn new(steps: &'a [Step], volume: u32) -> Track<'a> {
        let first = steps.iter().take_while(|(_, what)| !matches!(what, Do::Note { .. }));
        let told = first.into_iter().any(|(_, what)| matches!(what, Do::Control(7, _)));
        Track {
            steps,
            at: 0,
            clock: 0,
            over: false,
            voice: None,
            volume: if told { 0 } else { volume.min(127) as u8 },
            pan: 0,
            bend: 0,
            range: 2,
            tune: 0,
            module: 0,
            kind: 0,
            speed: 22,
            turn: 0,
            delay: 0,
            waiting: 0,
            wave: 0,
            order: 0,
            echo_volume: 0,
            echo_length: 0,
            command: 0,
            right: 0,
            left: 0,
            key: 0,
            fine: 0,
            changed: true,
        }
    }

    fn work_out(&mut self) {
        let mut x = (self.volume as i32 * 64) >> 5;
        if self.kind == 1 {
            x = (x * (self.wave as i32 + 128)) >> 7;
        }
        let mut y = 2 * self.pan as i32;
        if self.kind == 2 {
            y += self.wave as i32;
        }
        let y = wide(y);
        self.right = (((y + 128) * x) >> 8) as u32 & 0xFF;
        self.left = (((127 - y) * x) >> 8) as u32 & 0xFF;
        let mut pitch = (self.tune as i32 + self.bend as i32 * self.range as i32) * 4;
        if self.kind == 0 {
            pitch += 16 * self.wave as i32;
        }
        self.key = pitch >> 8;
        self.fine = pitch as u8;
    }

    fn control(&mut self, which: u8, value: u8, volume: u32) {
        let turned = (value as i32 - 64) as i8;
        match which {
            0x01 => {
                self.module = value;
                if value == 0 {
                    self.still();
                }
            }
            0x07 => self.volume = (value as u32 * volume / 127).min(127) as u8,
            0x0A => self.pan = turned,
            0x14 => self.range = value,
            0x15 => {
                self.speed = value;
                if value == 0 {
                    self.still();
                }
            }
            0x16 => self.kind = value,
            0x18 => self.tune = turned,
            0x1A => self.delay = value,
            0x1E => self.command = value,
            0x1D | 0x1F => match self.command {
                8 => self.echo_volume = value,
                9 => self.echo_length = value,
                _ => {}
            },
            0x21 | 0x27 => self.order = value,
            _ => return,
        }
        self.changed = true;
    }

    /// Without vibrato until it starts again.
    fn still(&mut self) {
        self.turn = 0;
        self.wave = 0;
        self.changed = true;
    }

    fn vibrate(&mut self) {
        if self.speed == 0 || self.module == 0 {
            return;
        }
        if self.waiting > 0 {
            self.waiting -= 1;
            return;
        }
        self.turn = self.turn.wrapping_add(self.speed);
        let c = self.turn;
        let r = if c.wrapping_sub(0x40) & 0x80 == 0 { 0x80 - c as i32 } else { c as i8 as i32 };
        let wave = ((self.module as i32 * r) >> 6) as i8;
        if wave != self.wave {
            self.wave = wave;
            self.changed = true;
        }
    }
}

impl Held {
    fn loudness(&mut self, track: &Track) {
        self.right = (((128 + self.drum_pan) as u32 * self.velocity * track.right) >> 14).min(255);
        self.left = (((127 - self.drum_pan) as u32 * self.velocity * track.left) >> 14).min(255);
    }

    fn pitched(&self, track: &Track) -> f64 {
        (self.key as i32 + track.key).max(0) as f64 + track.fine as f64 / 256.0
    }

    /// The next step of a sample's volume. `false`: it is over.
    fn breathe(&mut self) -> bool {
        let [attack, decay, sustain, release] = self.shape.map(u32::from);
        if self.fresh {
            if self.stopped {
                return false;
            }
            self.fresh = false;
            self.phase = Phase::Attack;
            self.level = 0;
        } else if self.phase == Phase::Echo {
            self.echo_length = self.echo_length.wrapping_sub(1);
            return self.echo_length != 0 && self.echo_length < 128;
        } else if self.stopped {
            self.level = self.level * release >> 8;
            if self.level > self.echo_volume as u32 {
                return true;
            }
            self.level = self.echo_volume as u32;
            self.phase = Phase::Echo;
            return self.level != 0;
        } else if self.phase == Phase::Decay {
            self.level = self.level * decay >> 8;
            if self.level > sustain {
                return true;
            }
            self.level = sustain;
            if sustain == 0 {
                self.level = self.echo_volume as u32;
                self.phase = Phase::Echo;
                return self.level != 0;
            }
            self.phase = Phase::Sustain;
            return true;
        }
        if self.phase == Phase::Attack {
            self.level += attack;
            if self.level >= 255 {
                self.level = 255;
                self.phase = Phase::Decay;
            }
        }
        true
    }
}

impl Direct {
    /// The next sample of it. `None`: there are no more.
    fn next(&mut self) -> Option<i32> {
        let data = &self.sample.data;
        let len = data.len();
        let one = |at: usize| -> Option<i32> {
            let at = match self.sample.repeat {
                Some(from) if at >= len => from + (at - len) % (len - from).max(1),
                None if at >= len => return None,
                _ => at,
            };
            Some(data[if self.back { len - 1 - at } else { at }] as i32)
        };
        let now = one(self.at)?;
        if self.fixed {
            self.at += 1;
            return Some(now);
        }
        let then = one(self.at + 1).unwrap_or(0);
        let v = now + ((then - now) as f64 * self.part).floor() as i32;
        self.part += self.step;
        let whole = self.part.floor();
        self.part -= whole;
        self.at += whole as usize;
        if let Some(from) = self.sample.repeat {
            while self.at >= len && len > from {
                self.at -= len - from;
            }
        }
        Some(v)
    }
}

impl Old {
    fn channel(&self) -> usize {
        match self.source {
            Source::Square { first: true, .. } => 0,
            Source::Square { .. } => 1,
            Source::Wave(_) => 2,
            _ => 3,
        }
    }

    /// How loud it can get and on which sides: these voices only know left, right or both.
    fn aim(&mut self) {
        let (l, r) = (self.held.left & 0xFF, self.held.right & 0xFF);
        self.pan = match () {
            _ if r >= l && r / 2 >= l => (false, true),
            _ if l > r && l / 2 >= r => (true, false),
            _ => (true, true),
        };
        self.goal = (l + r) / 16;
        if self.pan != (true, true) {
            self.goal = self.goal.min(15);
        }
        self.goal = self.goal.min(15);
        self.rest = (self.goal * self.held.shape[2] as u32 + 15) >> 4;
    }

    fn tune(&mut self, key: f64) {
        if let Source::Noise(_) = self.source {
            let at = (key.floor() as i32 - 21).clamp(0, 59) as u32;
            // From the lowest to the highest: four steps for each halving of the clock.
            self.pitch = if at < 56 { (13 - at / 4) << 4 | (7 - at % 4) } else { 59 - at };
            return;
        }
        let hertz = 440.0 * 2f64.powf((key.max(36.0) - 69.0) / 12.0);
        let x = (2048.0 - 131_072.0 / hertz).round().clamp(0.0, 2047.0) as u32;
        self.pitch = if self.fixed { (x + 1) & 0x7FE } else { x };
    }

    fn fall(&mut self) -> bool {
        self.volume = (self.goal * self.held.echo_volume as u32 + 0xFF) >> 8;
        self.held.phase = Phase::Echo;
        self.volume != 0
    }

    fn settle(&mut self) -> bool {
        if self.held.shape[2] == 0 {
            return self.fall();
        }
        self.held.phase = Phase::Sustain;
        self.volume = self.rest;
        self.counter = 7;
        true
    }

    /// The next step of its volume. `twice`: now and then it goes two at a time, to keep up with the console's.
    fn breathe(&mut self, twice: bool) -> bool {
        let [attack, decay, _, release] = self.held.shape.map(u32::from);
        let mut step = true;
        if self.held.fresh {
            if self.held.stopped {
                return false;
            }
            self.held.fresh = false;
            self.held.phase = Phase::Attack;
            self.aim();
            self.volume = 0;
            self.counter = attack;
            if attack == 0 {
                self.volume = self.goal;
                self.held.phase = Phase::Decay;
                self.counter = decay;
                if decay == 0 && !self.settle() {
                    return false;
                }
            }
            step = false;
        } else if self.held.phase == Phase::Echo {
            self.held.echo_length = self.held.echo_length.wrapping_sub(1);
            return self.held.echo_length != 0 && self.held.echo_length < 128;
        } else if self.held.stopped && self.held.phase != Phase::Release {
            self.held.phase = Phase::Release;
            self.counter = release;
            if release == 0 {
                return self.fall();
            }
            step = false;
        }
        for pass in 0..=twice as u32 {
            if (step || pass > 0) && self.counter == 0 {
                self.aim();
                match self.held.phase {
                    Phase::Release => {
                        self.volume = self.volume.saturating_sub(1);
                        if self.volume == 0 {
                            return self.fall();
                        }
                        self.counter = release;
                    }
                    Phase::Sustain | Phase::Echo => {
                        self.volume = self.rest;
                        self.counter = 7;
                    }
                    Phase::Decay => {
                        self.volume = self.volume.saturating_sub(1);
                        if self.volume <= self.rest {
                            if !self.settle() {
                                return false;
                            }
                        } else {
                            self.counter = decay;
                        }
                    }
                    Phase::Attack => {
                        self.volume += 1;
                        self.counter = attack;
                        if self.volume >= self.goal {
                            self.volume = self.goal;
                            self.held.phase = Phase::Decay;
                            self.counter = decay;
                            if decay == 0 && !self.settle() {
                                return false;
                            }
                        }
                    }
                }
            }
            self.counter = self.counter.saturating_sub(1);
        }
        true
    }

    /// How high the wave is from here to `turns` of it further on, from 0 to 1 in the middle of what it goes through.
    fn shape(&self, x: f64) -> f64 {
        // How much there is of it below `x`, so that the difference tells what there is in between.
        match &self.source {
            Source::Square { duty, .. } => {
                let up = [0.125, 0.25, 0.5, 0.75][*duty as usize & 3];
                x.floor() * up + x.fract().min(up)
            }
            _ => {
                let step = |n: usize| (self.wave[n / 2] >> if n % 2 == 0 { 4 } else { 0 } & 0xF) as f64 / 15.0;
                let whole: f64 = (0..32).map(step).sum::<f64>() / 32.0;
                let place = x.fract() * 32.0;
                let n = (place as usize).min(31);
                let inside = (0..n).map(step).sum::<f64>() + step(n) * (place - n as f64);
                x.floor() * whole + inside / 32.0
            }
        }
    }

    /// Adds what it plays during one drawing of the screen.
    fn sound(&mut self, out: &mut [[f32; 2]]) {
        let level = match self.source {
            // The one with the drawn wave only knows five volumes.
            Source::Wave(_) => {
                [0.0, 0.0, 0.25, 0.25, 0.25, 0.25, 0.5, 0.5, 0.5, 0.5, 0.75, 0.75, 0.75, 0.75, 1.0, 1.0]
                    [self.volume.min(15) as usize]
                    * 15.0
            }
            _ => self.volume as f64,
        };
        if let Source::Noise(short) = self.source {
            let (shift, ratio) = (self.pitch >> 4, self.pitch & 7);
            let hertz = 524_288.0 / if ratio == 0 { 0.5 } else { ratio as f64 } / 2f64.powi(shift as i32 + 1);
            let step = hertz / RATE as f64;
            for o in out.iter_mut() {
                // Every turn of the noise that fits in here, each for as long as it lasts.
                let (mut left, mut sum) = (step, 0.0);
                while left > 0.0 {
                    let piece = left.min(1.0 - self.phase);
                    sum += piece * (self.noise & 1) as f64;
                    self.phase += piece;
                    left -= piece;
                    if self.phase >= 1.0 - 1e-9 {
                        self.phase = 0.0;
                        let bit = (self.noise ^ self.noise >> 1) & 1;
                        self.noise = self.noise >> 1 | bit << 14;
                        if short == 1 {
                            self.noise = self.noise & !0x40 | bit << 6;
                        }
                    }
                }
                self.add(o, (sum / step * 2.0 - 1.0) * level);
            }
            return;
        }
        let clock = if self.channel() == 2 { 65_536.0 } else { 131_072.0 };
        let sweep = match self.source {
            Source::Square { first: true, sweep, .. } if sweep & 0x80 == 0 && sweep & 0x70 != 0 => sweep,
            _ => 8,
        };
        for o in out.iter_mut() {
            let step = clock / (2048 - self.pitch.min(2047)) as f64 / RATE as f64;
            // Above what can be heard there is only its middle.
            let v = (self.shape(self.phase + step) - self.shape(self.phase)) / step;
            self.phase = (self.phase + step).fract();
            self.add(o, (v * 2.0 - 1.0) * level);
            let (every, shift) = ((sweep >> 4) as f64, sweep & 7);
            if every > 0.0 && shift > 0 {
                self.slide += 128.0 / RATE as f64;
                if self.slide >= every {
                    self.slide -= every;
                    let by = self.pitch >> shift;
                    let next = if sweep & 8 != 0 { self.pitch - by } else { self.pitch + by };
                    if next > 2047 {
                        self.volume = 0;
                        self.held.stopped = true;
                        self.held.phase = Phase::Release;
                        self.counter = 0;
                        return;
                    }
                    self.pitch = next;
                }
            }
        }
    }

    fn add(&self, out: &mut [f32; 2], v: f64) {
        // One step of these voices is worth two of a sample's.
        let v = (v * 2.0) as f32;
        if self.pan.0 {
            out[0] += v;
        }
        if self.pan.1 {
            out[1] += v;
        }
    }
}

/// What came out of a song.
pub(crate) struct Heard {
    /// Left and right, one after the other.
    pub samples: Vec<f32>,
    /// It goes round for ever in the game.
    #[cfg(test)]
    pub repeats: bool,
    /// The most the samples add up to, all together: over 127 the engine tears them.
    pub loudest: i32,
}

struct Player<'a> {
    sounds: &'a Sounds<'a>,
    tracks: Vec<Track<'a>>,
    direct: Vec<Option<Direct>>,
    old: [Option<Old>; 4],
    volume: u32,
    voices: &'a str,
    tempo: u32,
    beat: u32,
    rounds: u32,
}

impl<'a> Player<'a> {
    fn note(&mut self, t: usize, key: u8, vel: u8, len: Option<u8>) {
        let Some(voice) = self.tracks[t].voice else { return };
        let Some((inside, plays, drum)) = self.sounds.bank.sounding(voice, key) else { return };
        let track = &mut self.tracks[t];
        let priority = track.order as u32;
        let drum_pan = if drum && inside.pan > 0 { ((0x80 | inside.pan) as i32 - 0xC0) * 2 } else { 0 };
        let old = !matches!(inside.source, Source::Sample(_));
        let place = if old {
            let at = match inside.source {
                Source::Square { first: true, .. } => 0,
                Source::Square { .. } => 1,
                Source::Wave(_) => 2,
                _ => 3,
            };
            if let Some(o) = self.old[at].as_ref().filter(|o| !o.held.stopped) {
                if o.held.priority > priority || (o.held.priority == priority && o.held.track < t) {
                    return;
                }
            }
            at
        } else {
            // A free one, or the one that is missed the least: one that was already ending, or of a track that goes
            // after this one.
            let free = self.direct.iter().position(Option::is_none);
            let least = |stopped: bool| {
                let all = self.direct.iter().enumerate().filter_map(|(n, d)| Some((n, &d.as_ref()?.held)));
                let mut best: Option<(usize, u32, usize)> = (!stopped).then_some((usize::MAX, priority, t));
                for (n, h) in all.filter(|(_, h)| h.stopped == stopped) {
                    let worse = |(_, p, of): (usize, u32, usize)| h.priority < p || (h.priority == p && h.track >= of);
                    if best.is_none_or(worse) {
                        best = Some((n, h.priority, h.track));
                    }
                }
                best.map(|b| b.0).filter(|n| *n != usize::MAX)
            };
            let Some(at) = free.or_else(|| least(true)).or_else(|| least(false)) else { return };
            at
        };
        track.waiting = track.delay;
        if track.delay > 0 {
            track.still();
        }
        track.work_out();
        let mut held = Held {
            track: t,
            priority,
            key: plays,
            said: key,
            gate: len.map(u32::from),
            velocity: vel as u32,
            drum_pan,
            right: 0,
            left: 0,
            shape: inside.shape,
            phase: Phase::Attack,
            level: 0,
            fresh: true,
            stopped: false,
            echo_volume: track.echo_volume,
            echo_length: track.echo_length,
        };
        held.loudness(track);
        let pitch = held.pitched(track);
        if let Source::Sample(name) = &inside.source {
            let Some(sample) = self.sounds.samples.get(name).filter(|s| !s.data.is_empty()) else { return };
            self.direct[place] = Some(Direct {
                held,
                step: pace(sample, pitch),
                sample: sample.clone(),
                fixed: inside.fixed,
                back: inside.back,
                at: 0,
                part: 0.0,
            });
            return;
        }
        let wave = match &inside.source {
            Source::Wave(name) => self.sounds.waves.get(name).copied().unwrap_or_default(),
            _ => [0; 16],
        };
        let mut new = Old {
            held,
            source: inside.source.clone(),
            fixed: inside.fixed,
            wave,
            pitch: 0,
            phase: self.old[place].as_ref().map_or(0.0, |o| o.phase),
            noise: 0x7FFF,
            goal: 0,
            rest: 0,
            volume: 0,
            counter: 0,
            pan: (true, true),
            slide: 0.0,
        };
        new.tune(pitch);
        self.old[place] = Some(new);
    }

    fn held(&mut self, t: usize) -> impl Iterator<Item = &mut Held> {
        let direct = self.direct.iter_mut().flatten().map(|d| &mut d.held);
        direct.chain(self.old.iter_mut().flatten().map(|o| &mut o.held)).filter(move |h| h.track == t)
    }

    /// One tick of the song, 24 for each beat.
    fn tick(&mut self) {
        for t in 0..self.tracks.len() {
            if self.tracks[t].over {
                continue;
            }
            for h in self.held(t) {
                if let Some(left) = h.gate.as_mut().filter(|_| !h.stopped) {
                    *left = left.saturating_sub(1);
                    h.stopped = *left == 0;
                }
            }
            while let Some((at, what)) = self.tracks[t].steps.get(self.tracks[t].at).copied() {
                if at > self.tracks[t].clock {
                    break;
                }
                self.tracks[t].at += 1;
                match what {
                    Do::Untie(key) => {
                        if let Some(h) = self.held(t).find(|h| !h.stopped && h.said == key && h.gate.is_none()) {
                            h.stopped = true;
                        }
                    }
                    Do::Again => {
                        let track = &mut self.tracks[t];
                        if let Some(n) = track.steps.iter().position(|(_, w)| *w == Do::Start) {
                            // With nothing in between it would never get out of here.
                            if track.steps[n].0 < at {
                                track.at = n;
                                track.clock = track.steps[n].0;
                                self.rounds += (t == 0) as u32;
                            }
                        }
                    }
                    Do::Start => {}
                    Do::Tempo(n) => {
                        let beats = (60_000_000.0 / n.max(1) as f64).round() as u32;
                        self.tempo = (beats / 2).min(255) * 2;
                    }
                    Do::Voice(n) => self.tracks[t].voice = self.sounds.bank.voice(self.voices, n),
                    Do::Control(which, value) => self.tracks[t].control(which, value, self.volume),
                    Do::Bend(n) => {
                        self.tracks[t].bend = n;
                        self.tracks[t].changed = true;
                    }
                    Do::Note { key, vel, len } => self.note(t, key, vel, len),
                    Do::End => {
                        self.tracks[t].over = true;
                        self.held(t).for_each(|h| h.stopped = true);
                        break;
                    }
                }
            }
            let track = &mut self.tracks[t];
            track.clock += 1;
            track.vibrate();
        }
    }

    /// Passes on to the notes that are sounding what has changed in their track.
    fn follow(&mut self) {
        for t in 0..self.tracks.len() {
            if !std::mem::take(&mut self.tracks[t].changed) {
                continue;
            }
            self.tracks[t].work_out();
            let track = &self.tracks[t];
            for d in self.direct.iter_mut().flatten().filter(|d| d.held.track == t) {
                d.held.loudness(track);
                d.step = pace(&d.sample, d.held.pitched(track));
            }
            for o in self.old.iter_mut().flatten().filter(|o| o.held.track == t) {
                o.held.loudness(track);
                o.aim();
                if o.held.phase == Phase::Sustain {
                    o.volume = o.rest;
                }
                o.tune(o.held.pitched(track));
            }
        }
    }

    fn silent(&self) -> bool {
        self.tracks.iter().all(|t| t.over)
            && self.direct.iter().all(Option::is_none)
            && self.old.iter().all(Option::is_none)
    }
}

/// How many of a sample's go by for each one that comes out.
fn pace(sample: &Sample, key: f64) -> f64 {
    let hertz = sample.pitch as f64 / 1024.0 * 2f64.powf((key - 60.0) / 12.0);
    hertz / (FRAME as f64 * FRAMES)
}

/// Plays a song.
pub(crate) fn play(song: &Play, sounds: &Sounds) -> Heard {
    let mut p = Player {
        sounds,
        tracks: song.tracks.iter().map(|t| Track::new(t, song.volume)).collect(),
        direct: (0..ROOM).map(|_| None).collect(),
        old: [const { None }; 4],
        volume: song.volume,
        voices: song.voices,
        tempo: 150,
        beat: 0,
        rounds: 0,
    };
    let repeats = song.tracks.iter().any(|t| t.iter().any(|(_, w)| *w == Do::Again));
    let longest = (song.longest * FRAMES) as usize;
    let fade = (song.fade * FRAMES) as usize;
    let mut out: Vec<[f32; 2]> = Vec::new();
    let mut echo = vec![[0i32; 2]; FRAME * ECHO];
    let mut until = longest;
    let mut every = 0;
    let (mut frame, mut loudest) = (0, 0);
    // The console's own filter: the middle of the wave goes back to silence.
    let (mut rest, mut before) = ([0f32; 2], [0f32; 2]);
    while frame < until {
        p.beat += p.tempo;
        while p.beat >= 150 {
            p.beat -= 150;
            p.tick();
        }
        p.follow();
        if repeats && p.rounds >= 2 && frame + fade < until {
            // Twice round is enough to know how it goes, if there has been time to hear it.
            until = until.min((frame + fade).max((longest / 2).min(longest)));
        }
        let start = out.len();
        out.resize(start + FRAME * FINE, [0.0; 2]);

        every = if every == 0 { 14 } else { every - 1 };
        for slot in &mut p.old {
            let Some(old) = slot else { continue };
            if old.breathe(every == 0) {
                old.sound(&mut out[start..]);
            } else {
                *slot = None;
            }
        }
        let now = frame % ECHO * FRAME;
        let next = (frame + 1) % ECHO * FRAME;
        let mut mix = [[0i32; 2]; FRAME];
        if song.reverb > 0 {
            for (n, m) in mix.iter_mut().enumerate() {
                let sum = echo[now + n][0] + echo[now + n][1] + echo[next + n][0] + echo[next + n][1];
                let v = (sum * song.reverb as i32) >> 9;
                *m = [v + (v >> 7 & 1); 2];
            }
        }
        for slot in &mut p.direct {
            let Some(d) = slot else { continue };
            if !d.held.breathe() {
                *slot = None;
                continue;
            }
            let level = (MASTER + 1) * d.held.level >> 4;
            let (right, left) = ((d.held.right * level >> 8) as i32, (d.held.left * level >> 8) as i32);
            for m in mix.iter_mut() {
                let Some(v) = d.next() else {
                    *slot = None;
                    break;
                };
                m[0] += v * left >> 8;
                m[1] += v * right >> 8;
            }
        }
        for (n, m) in mix.iter().enumerate() {
            loudest = loudest.max(m[0].abs()).max(m[1].abs());
            let m = m.map(|v| v.clamp(-128, 127));
            echo[now + n] = m;
            for o in &mut out[start + n * FINE..start + (n + 1) * FINE] {
                o[0] += m[0] as f32;
                o[1] += m[1] as f32;
            }
        }
        for o in &mut out[start..] {
            for side in 0..2 {
                let v = o[side];
                rest[side] = v - before[side] + 0.9985 * rest[side];
                before[side] = v;
                o[side] = rest[side];
            }
        }
        frame += 1;
        if p.silent() && (song.reverb == 0 || echo.iter().all(|e| e[0].abs() < 2)) {
            break;
        }
    }
    let ended = p.silent();
    if !ended && fade > 0 {
        let len = (fade * FRAME * FINE).min(out.len());
        let start = out.len() - len;
        for (n, o) in out[start..].iter_mut().enumerate() {
            let left = 1.0 - n as f32 / len as f32;
            o.iter_mut().for_each(|v| *v *= left);
        }
    }
    Heard {
        samples: out.into_iter().flatten().collect(),
        #[cfg(test)]
        repeats,
        loudest,
    }
}
