//! A MIDI file of anybody's made into a song the engine can play.
//!
//! The engine plays ten tracks at most, five samples and four plain waves at a time, and only knows the instruments
//! of its list (see [`super::gm`]). What does not fit is left out from what is heard the least, and it is said.

use super::gm;
use super::midi::{Do, Midi, Step, What};
use crate::error::{ForgeError, Result};
use serde::{Deserialize, Serialize};

/// Tracks the player of the game's music has.
const TRACKS: usize = 10;
/// The engine's ticks in a beat, and the longest note it has a word for.
const BEAT: u32 = 24;
const LONG: u32 = 96;

/// Where a song goes back to when it ends, in seconds, and where it ends if it is not at its end.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Default)]
pub struct Again {
    #[serde(default)]
    pub from: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<f64>,
}

/// What comes of a MIDI file.
#[derive(Debug, Clone, PartialEq, Default)]
pub(super) struct Arranged {
    pub tracks: Vec<Vec<Step>>,
    pub seconds: f64,
    /// Where it goes back to, in seconds, once it is on a beat.
    pub from: Option<f64>,
    /// The parts of the file with notes, and the ones that did not fit.
    pub parts: usize,
    pub left_out: usize,
    /// The file's own marks of where it repeats.
    pub marks: Option<Again>,
}

/// How fast it goes from each tick on, and the second it is at by then.
struct Clock(Vec<(u32, f64, u32)>);

impl Clock {
    fn new(mut changes: Vec<(u32, u32)>) -> Clock {
        changes.sort_by_key(|c| c.0);
        let mut all = vec![(0, 0.0, 500_000)];
        for (at, tempo) in changes {
            let (from, time, before) = all[all.len() - 1];
            let now = time + Self::ticks(at - from, before);
            if at == from {
                all.pop();
            }
            // The engine only knows the even ones: what is said is what will sound.
            let beats = (60_000_000.0 / tempo.max(1) as f64).round().clamp(2.0, 510.0) as u32 / 2 * 2;
            all.push((at, now, 60_000_000 / beats));
        }
        Clock(all)
    }

    fn ticks(n: u32, tempo: u32) -> f64 {
        n as f64 / BEAT as f64 * tempo as f64 / 1e6
    }

    fn time(&self, at: u32) -> f64 {
        let (from, time, tempo) = self.0.iter().rev().find(|c| c.0 <= at).copied().unwrap_or(self.0[0]);
        time + Self::ticks(at - from, tempo)
    }

    /// The beat closest to a second.
    fn beat(&self, seconds: f64) -> u32 {
        let (from, time, tempo) = self.0.iter().rev().find(|c| c.1 <= seconds).copied().unwrap_or(self.0[0]);
        let at = from as f64 + (seconds - time).max(0.0) * 1e6 / tempo as f64 * BEAT as f64;
        (at / BEAT as f64).round() as u32 * BEAT
    }
}

#[derive(Debug, Clone, Copy)]
struct Note {
    at: u32,
    len: u32,
    key: u8,
    vel: u8,
}

/// What a track of the file plays in a channel.
struct Part {
    chan: u8,
    notes: Vec<Note>,
}

const DRUM_CHANNEL: u8 = 9;

/// The notes of each track and channel, with their ends where they are heard to end.
fn parts(midi: &Midi, ticks: &impl Fn(u32) -> u32) -> Vec<Part> {
    let mut out = Vec::new();
    for events in &midi.tracks {
        for chan in 0..16u8 {
            let mut notes: Vec<Note> = Vec::new();
            // The ones that sound, and the ones the pedal keeps sounding.
            let (mut open, mut kept, mut pedal) = (Vec::<usize>::new(), Vec::<usize>::new(), false);
            let end = |notes: &mut Vec<Note>, which: &mut Vec<usize>, at: u32, key: Option<u8>| {
                which.retain(|n| {
                    let note = &mut notes[*n];
                    let over = key.is_none_or(|k| k == note.key);
                    if over {
                        note.len = at.saturating_sub(note.at).max(1);
                    }
                    !over
                });
            };
            for e in events {
                let at = ticks(e.at);
                match e.what {
                    What::On { chan: c, key, vel } if c == chan => {
                        end(&mut notes, &mut open, at, Some(key));
                        end(&mut notes, &mut kept, at, Some(key));
                        open.push(notes.len());
                        notes.push(Note { at, len: 0, key, vel });
                    }
                    What::Off { chan: c, key } if c == chan => {
                        if pedal {
                            let (over, still) = open.iter().partition(|n| notes[**n].key == key);
                            open = still;
                            kept.extend::<Vec<usize>>(over);
                        } else {
                            end(&mut notes, &mut open, at, Some(key));
                        }
                    }
                    What::Control { chan: c, which: 64, value } if c == chan => {
                        pedal = value >= 64;
                        if !pedal {
                            end(&mut notes, &mut kept, at, None);
                        }
                    }
                    What::Control { chan: c, which: 120 | 123, .. } if c == chan => {
                        end(&mut notes, &mut open, at, None);
                        end(&mut notes, &mut kept, at, None);
                    }
                    What::End => {
                        end(&mut notes, &mut open, at, None);
                        end(&mut notes, &mut kept, at, None);
                    }
                    _ => {}
                }
            }
            if chan == DRUM_CHANNEL {
                notes.retain(|n| gm::KEYS.contains(&n.key));
                // A drum rings for as long as it does, however short its note is.
                notes.iter_mut().for_each(|n| n.len = 2 * BEAT);
            }
            if !notes.is_empty() {
                out.push(Part { chan, notes });
            }
        }
    }
    out
}

/// What the file says of a channel besides its notes, in the engine's words. Also what the instruments need.
fn manners(midi: &Midi, chan: u8, ticks: &impl Fn(u32) -> u32) -> Vec<Step> {
    let mut all: Vec<(u32, &What)> = Vec::new();
    for events in &midi.tracks {
        all.extend(events.iter().map(|e| (ticks(e.at), &e.what)));
    }
    all.sort_by_key(|(at, _)| *at);
    let (mut volume, mut expression) = (100u32, 127u32);
    let mut asked = (127, 127);
    let start = if chan == DRUM_CHANNEL { gm::DRUMS } else { 0 };
    let mut out = vec![(0, Do::Voice(start)), (0, Do::Control(7, volume as u8))];
    let mut now = volume;
    for (at, what) in all {
        match *what {
            What::Program { chan: c, which } if c == chan && chan != DRUM_CHANNEL => {
                out.push((at, Do::Voice(which.min(gm::DRUMS - 1))));
            }
            What::Bend { chan: c, value } if c == chan => out.push((at, Do::Bend((value >> 7) as i8))),
            What::Control { chan: c, which, value } if c == chan => {
                match which {
                    7 => volume = value as u32,
                    11 => expression = value as u32,
                    // Where it sounds and how much it trembles: the engine's goes much further than the usual.
                    10 => out.push((at, Do::Control(10, value))),
                    1 => out.push((at, Do::Control(1, value / 10))),
                    101 => asked.0 = value,
                    100 => asked.1 = value,
                    6 if asked == (0, 0) => out.push((at, Do::Control(0x14, value.clamp(1, 24)))),
                    _ => {}
                }
                let sounds = volume * expression / 127;
                if sounds != now {
                    now = sounds;
                    out.push((at, Do::Control(7, sounds as u8)));
                }
            }
            _ => {}
        }
    }
    // Only the last word of each kind at the same time counts.
    let same = |a: &Do, b: &Do| match (a, b) {
        (Do::Control(a, _), Do::Control(b, _)) => a == b,
        _ => std::mem::discriminant(a) == std::mem::discriminant(b),
    };
    let mut kept: Vec<Step> = Vec::new();
    for step in out {
        kept.retain(|(at, what)| *at != step.0 || !same(what, &step.1));
        kept.push(step);
    }
    // What is only said later on starts as the engine has it. If nobody said it, the second time round it would start
    // as the first one ended.
    let usual = [Do::Bend(0), Do::Control(10, 64), Do::Control(1, 0), Do::Control(0x14, 2)];
    let unsaid = |u: &Do| {
        let mut said = kept.iter().filter(|(_, what)| same(what, u)).peekable();
        said.peek().is_some() && said.all(|(at, _)| *at > 0)
    };
    let start: Vec<Step> = usual.into_iter().filter(unsaid).map(|what| (0, what)).collect();
    kept.splice(0..0, start);
    kept
}

/// Makes a song out of a MIDI file.
pub(super) fn arrange(midi: &Midi, again: Option<Again>) -> Result<Arranged> {
    let ticks = |at: u32| (BEAT as f64 * at as f64 / midi.beat as f64).round() as u32;
    let mut tempos = Vec::new();
    let (mut start, mut stop) = (None, None);
    for e in midi.tracks.iter().flatten() {
        match &e.what {
            What::Tempo(n) => tempos.push((ticks(e.at), *n)),
            What::Text(text) => match text.to_lowercase().as_str() {
                "[" | "loopstart" | "loop_start" => start = Some(ticks(e.at)),
                "]" | "loopend" | "loop_end" => stop = Some(ticks(e.at)),
                _ => {}
            },
            // What other game makers use to say it.
            What::Control { which: 111, .. } => start = start.or(Some(ticks(e.at))),
            _ => {}
        }
    }
    let clock = Clock::new(tempos);
    let marks = start.map(|from| Again { from: clock.time(from), to: stop.map(|to| clock.time(to)) });

    let mut all = parts(midi, &ticks);
    if all.is_empty() {
        return Err(ForgeError::new("sound_midi", "sin notas"));
    }
    let count = all.len();
    // Where the last note ends. What goes round starts again while the last drums ring, so there only their hit counts:
    // the ring would ask for another bar with nothing in it.
    let ends = |rings: bool| {
        let one = |p: &Part, n: &Note| n.at + if p.chan == DRUM_CHANNEL && !rings { 1 } else { n.len };
        all.iter().flat_map(|p| p.notes.iter().filter(|n| n.len > 0).map(move |n| one(p, n))).max().unwrap_or(0)
    };
    let bar = midi.bar(BEAT);
    // It goes round in whole bars, or it would limp each time.
    let round = again.map(|a| {
        let last = ends(false);
        let from = clock.beat(a.from).min(last.saturating_sub(BEAT) / BEAT * BEAT);
        let whole = from + (last - from).div_ceil(bar).max(1) * bar;
        let to = a.to.map_or(whole, |to| clock.beat(to)).max(from + BEAT);
        (from, to)
    });
    let end = round.map_or_else(|| ends(true), |r| r.1);
    for part in &mut all {
        part.notes.retain(|n| n.at < end);
        part.notes.iter_mut().for_each(|n| n.len = n.len.min(end - n.at));
    }
    all.retain(|p| !p.notes.is_empty());

    // The ones that are heard the most stay.
    let heard = |p: &Part| -> u64 {
        let sum: u64 = p.notes.iter().map(|n| n.len.min(LONG) as u64 * n.vel as u64).sum();
        if p.chan == DRUM_CHANNEL {
            sum * 4
        } else {
            sum
        }
    };
    all.sort_by_key(|p| std::cmp::Reverse(heard(p)));
    all.truncate(TRACKS);
    // When too much sounds at once, the engine takes the place of the tracks that go last. So the tune, that is the
    // highest one, goes first, and after it the bass and the drums.
    let height = |p: &Part| p.notes.iter().map(|n| n.key as u32).sum::<u32>() * 8 / p.notes.len() as u32;
    let tune = (0..all.len()).filter(|n| all[*n].chan != DRUM_CHANNEL).max_by_key(|n| height(&all[*n]));
    let bass = (0..all.len()).filter(|n| all[*n].chan != DRUM_CHANNEL).min_by_key(|n| height(&all[*n]));
    let mut order: Vec<usize> = tune.into_iter().chain(bass).collect();
    order.extend((0..all.len()).filter(|n| all[*n].chan == DRUM_CHANNEL));
    order.extend(0..all.len());
    let mut seen = [false; TRACKS];
    order.retain(|n| !std::mem::replace(&mut seen[*n], true));

    let mut tracks = Vec::new();
    for (place, n) in order.iter().enumerate() {
        let part = &all[*n];
        let mut told = manners(midi, part.chan, &ticks);
        if place == 0 {
            // The engine starts a little quicker than anybody else.
            told.extend(clock.0.iter().map(|c| (c.0, Do::Tempo(c.2))));
        }
        told.retain(|(at, _)| *at < end);
        told.sort_by_key(|(at, what)| (*at, what.turn()));
        let mut steps = told.clone();
        if let Some((from, to)) = round {
            steps.push((from, Do::Start));
            steps.push((to, Do::Again));
            // At its end things may not be as they were where it goes back to.
            let mut state: Vec<Do> = Vec::new();
            for (_, what) in told.iter().filter(|(at, _)| *at <= from) {
                state.retain(|o| match (o, what) {
                    (Do::Control(a, _), Do::Control(b, _)) => a != b,
                    _ => std::mem::discriminant(o) != std::mem::discriminant(what),
                });
                state.push(*what);
            }
            if from > 0 {
                steps.retain(|(at, what)| *at != from || *what == Do::Start);
                steps.extend(state.into_iter().map(|what| (from, what)));
            }
        }
        let mut program = 0;
        let mut programs = told.iter().filter_map(|(at, w)| match w {
            Do::Voice(n) => Some((*at, *n)),
            _ => None,
        });
        let mut next = programs.next();
        for n in &part.notes {
            while let Some((_, voice)) = next.filter(|(at, _)| *at <= n.at) {
                program = voice;
                next = programs.next();
            }
            let up = if program == gm::DRUMS { 0 } else { gm::shift(program) };
            let key = (n.key as i32 + up as i32).clamp(0, 127) as u8;
            let len = (n.len <= LONG).then_some(n.len as u8);
            steps.push((n.at, Do::Note { key, vel: n.vel, len }));
            if len.is_none() {
                steps.push((n.at + n.len, Do::Untie(key)));
            }
        }
        steps.push((end, Do::End));
        steps.sort_by_key(|(at, what)| (*at, what.turn()));
        tracks.push(steps);
    }
    Ok(Arranged {
        left_out: count - tracks.len(),
        parts: count,
        seconds: clock.time(end),
        from: round.map(|r| clock.time(r.0)),
        tracks,
        marks,
    })
}

#[cfg(test)]
mod tests {
    use super::super::midi::Event;
    use super::*;

    fn on(chan: u8, key: u8) -> What {
        What::On { chan, key, vel: 100 }
    }

    fn off(chan: u8, key: u8) -> What {
        What::Off { chan, key }
    }

    fn midi(tracks: Vec<Vec<(u32, What)>>) -> Midi {
        let track = |t: Vec<(u32, What)>| t.into_iter().map(|(at, what)| Event { at, what }).collect();
        Midi { beat: 480, tracks: tracks.into_iter().map(track).collect() }
    }

    fn notes(track: &[Step]) -> Vec<(u32, u8, Option<u8>)> {
        track
            .iter()
            .filter_map(|(at, w)| match w {
                Do::Note { key, len, .. } => Some((*at, *key, *len)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn notes_end_where_they_are_heard_to() {
        let file = midi(vec![vec![
            (0, on(0, 60)),
            // the same key again, without having let it go
            (480, on(0, 60)),
            (960, What::Control { chan: 0, which: 64, value: 127 }),
            (960, off(0, 60)),
            (1440, on(0, 64)),
            (1500, off(0, 64)),
            (1920, What::Control { chan: 0, which: 64, value: 0 }),
            // the drums ring, and the key nobody has a sound for is left out
            (0, on(9, 36)),
            (1, off(9, 36)),
            (10, on(9, 20)),
            (2400, What::End),
        ]]);
        let a = arrange(&file, None).unwrap();
        assert_eq!((a.parts, a.left_out, a.tracks.len()), (2, 0, 2));
        assert_eq!(notes(&a.tracks[0]), [(0, 60, Some(24)), (24, 60, Some(72)), (72, 64, Some(24))]);
        assert_eq!(notes(&a.tracks[1]), [(0, 36, Some(48))]);
        assert!(a.tracks[1].contains(&(0, Do::Voice(gm::DRUMS))));
        assert!((a.seconds - 2.0).abs() < 0.01, "{}", a.seconds);
        assert_eq!(a.from, None);
    }

    #[test]
    fn it_goes_round_in_whole_bars_and_as_it_was() {
        let file = midi(vec![vec![
            (0, What::Tempo(500_000)),
            (0, What::Program { chan: 0, which: 24 }),
            (0, What::Control { chan: 0, which: 7, value: 80 }),
            (0, on(0, 60)),
            (480, off(0, 60)),
            (1920, on(0, 62)),
            (2400, off(0, 62)),
            (2400, What::Control { chan: 0, which: 7, value: 20 }),
            (2400, What::Program { chan: 0, which: 73 }),
            // it is still sounding when it goes back
            (3600, on(0, 64)),
            (9000, off(0, 64)),
            (9000, What::End),
        ]]);
        let a = arrange(&file, Some(Again { from: 2.1, to: Some(4.0) })).unwrap();
        let t = &a.tracks[0];
        let at = |what: Do| t.iter().position(|(_, w)| *w == what).unwrap();
        assert_eq!((t[at(Do::Start)].0, t[at(Do::Again)].0), (96, 192));
        assert_eq!((a.from, a.seconds), (Some(2.0), 4.0));
        // what it was like there is said again after the mark
        let after: Vec<Do> = t[at(Do::Start)..].iter().take_while(|s| s.0 == 96).map(|s| s.1).collect();
        assert!(after.contains(&Do::Voice(24)) && after.contains(&Do::Control(7, 80)), "{after:?}");
        assert!(after.contains(&Do::Tempo(500_000)));
        assert_eq!(notes(t).last(), Some(&(180, 64, Some(12))));
        // without a mark of the end, up to the end of a bar
        let a = arrange(&file, Some(Again::default())).unwrap();
        assert_eq!(a.tracks[0].last(), Some(&(480, Do::End)));
        assert!(notes(&a.tracks[0]).contains(&(180, 64, None)));
        assert!(a.tracks[0].contains(&(450, Do::Untie(64))));
    }

    /// A drum is heard for a while after its hit, and that is not a reason to wait for another bar.
    #[test]
    fn the_ring_of_the_last_drums_does_not_ask_for_another_bar() {
        const HAT: u8 = 42;
        let tune =
            (0..16u32).flat_map(|n| [(n * 480, on(0, 60 + n as u8 % 5)), (n * 480 + 480, off(0, 60 + n as u8 % 5))]);
        let hats = |last: u32| (0..=last).flat_map(|n| [(n * 240, on(9, HAT)), (n * 240 + 60, off(9, HAT))]);
        let song = |last: u32| midi(vec![tune.clone().collect(), hats(last).collect()]);
        // four bars, with a drum on each half of a beat
        let a = arrange(&song(31), Some(Again::default())).unwrap();
        assert_eq!((a.seconds, a.from), (8.0, Some(0.0)));
        let drums = a.tracks.iter().find(|t| t.contains(&(0, Do::Voice(gm::DRUMS)))).unwrap();
        // the last one goes on until it starts again, and not over it
        assert_eq!(notes(drums).last(), Some(&(31 * 12, HAT, Some(12))));
        // one that is hit in the next bar does need it
        assert_eq!(arrange(&song(32), Some(Again::default())).unwrap().seconds, 10.0);
        // and heard only once, the last one rings until its end
        let once = arrange(&song(31), None).unwrap();
        assert!((once.seconds - (31.0 * 0.25 + 1.0)).abs() < 0.01, "{}", once.seconds);
    }

    /// Each time round starts as the first one, whatever is moved before the end.
    #[test]
    fn it_starts_again_as_it_was_the_first_time() {
        let moved = |at: u32| {
            [
                (at, What::Bend { chan: 0, value: -8192 }),
                (at, What::Control { chan: 0, which: 10, value: 0 }),
                (at, What::Control { chan: 0, which: 1, value: 127 }),
                (at, What::Control { chan: 0, which: 101, value: 0 }),
                (at, What::Control { chan: 0, which: 100, value: 0 }),
                (at, What::Control { chan: 0, which: 6, value: 12 }),
            ]
        };
        let song = |at: Option<u32>| {
            let mut all = vec![(0, on(0, 60)), (1920, off(0, 60)), (1920, on(0, 62)), (3840, off(0, 62))];
            all.extend(at.into_iter().flat_map(moved));
            all.sort_by_key(|e| e.0);
            midi(vec![all])
        };
        let usual = [Do::Bend(0), Do::Control(10, 64), Do::Control(1, 0), Do::Control(0x14, 2)];
        for (from, at) in [(0.0, 0), (2.0, 96)] {
            let a = arrange(&song(Some(3600)), Some(Again { from, to: None })).unwrap();
            let t = &a.tracks[0];
            let start = t.iter().position(|s| *s == (at, Do::Start)).unwrap();
            let after: Vec<Do> = t[start..].iter().take_while(|s| s.0 == at).map(|s| s.1).collect();
            assert!(usual.iter().all(|u| after.contains(u)), "{from}: {after:?}");
            assert!(t.contains(&(180, Do::Bend(-64))) && t.contains(&(180, Do::Control(10, 0))));
        }
        // What is said from the start is not said twice, and what is never said is not said either.
        for (at, times) in [(Some(0), 1), (None, 0)] {
            let a = arrange(&song(at), Some(Again::default())).unwrap();
            for one in [10, 1, 0x14] {
                let said = a.tracks[0].iter().filter(|(_, w)| matches!(w, Do::Control(n, _) if *n == one));
                assert_eq!(said.count(), times, "{one}");
            }
        }
    }

    #[test]
    fn what_does_not_fit_is_what_is_heard_the_least() {
        let part = |n: u8| {
            let chan = if n < 9 { n } else { n + 1 };
            let long = 120 * (n as u32 + 1);
            vec![(0, on(chan, 40 + n)), (long, off(chan, 40 + n)), (long, What::End)]
        };
        let mut tracks: Vec<_> = (0..12).map(part).collect();
        tracks.push(vec![(0, on(9, 38)), (1, off(9, 38)), (1, What::End)]);
        let a = arrange(&midi(tracks), None).unwrap();
        assert_eq!((a.parts, a.left_out, a.tracks.len()), (13, 3, 10));
        let keys: Vec<u8> = a.tracks.iter().map(|t| notes(t)[0].1).collect();
        // the highest first, then the lowest and the drums; the three shortest are gone
        assert_eq!(keys[..3], [51, 43, 38]);
        assert!(keys.iter().all(|k| *k == 38 || *k >= 43), "{keys:?}");
    }

    #[test]
    fn marks_and_manners_of_other_programs() {
        let file = midi(vec![
            vec![(0, What::Text("loopStart".into())), (1920, What::Text("loopEnd".into())), (1920, What::End)],
            vec![
                (0, What::Control { chan: 2, which: 101, value: 0 }),
                (0, What::Control { chan: 2, which: 100, value: 0 }),
                (0, What::Control { chan: 2, which: 6, value: 12 }),
                (0, What::Control { chan: 2, which: 11, value: 64 }),
                (0, What::Bend { chan: 2, value: 8191 }),
                (0, What::Program { chan: 2, which: 78 }),
                (0, on(2, 84)),
                (480, off(2, 84)),
                (480, What::End),
            ],
        ]);
        let a = arrange(&file, None).unwrap();
        assert_eq!(a.marks, Some(Again { from: 0.0, to: Some(2.0) }));
        let t = &a.tracks[0];
        for what in [Do::Control(0x14, 12), Do::Control(7, 50), Do::Bend(63)] {
            assert!(t.contains(&(0, what)), "{what:?} en {t:?}");
        }
        // the engine's whistle is two octaves higher than its key
        assert_eq!(notes(t), [(0, 60, Some(24))]);
        assert_eq!(arrange(&midi(vec![vec![(0, What::End)]]), None).unwrap_err().code, "sound_midi");
    }
}
