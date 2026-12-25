//! What the game sounds like: hearing its songs, sounds and cries, and putting the person's own in it.

mod app;
mod arrange;
mod battle;
mod calls;
mod code;
mod cry;
mod gm;
mod midi;
mod mixer;
pub(crate) mod own;
mod tape;
mod uses;
mod voices;
mod wav;

pub use app::*;
pub use arrange::Again;
pub use battle::Battle;
pub use calls::{Cry, From as CryFrom};
pub use cry::Change;
pub use own::{Kind, Made, Tune};
pub use uses::Use;

use crate::error::{ForgeError, Result};
use crate::fsx as fs;
use crate::host::Host;
use crate::kept::Files;
use midi::{Options, Step};
use mixer::{Heard, Play, Sounds};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use voices::{Bank, Sample, Source};

const SONGS: &str = "include/constants/songs.h";
const TABLE: &str = "sound/song_table.inc";
const MIDIS: &str = "sound/songs/midi";
/// How each `.mid` becomes a song, one a line.
const LIST: &str = "sound/songs/midi/midi.cfg";

/// What is heard of a song at most, in seconds, and how long it takes to fade away.
const LONGEST: f64 = 64.0;
const FADE: f64 = 4.0;
/// How loud what comes out is: the loudest song of the engine fits, and so do all the others.
const GAIN: f32 = 215.0;

fn files<'a>(host: &'a Host, root: &'a str) -> Files<'a> {
    Files::new(host, root, "sound_engine")
}

/// The engine's instruments. They are in many files, and Forge never changes them.
fn bank(host: &Host, root: &str) -> Result<Arc<Bank>> {
    static KNOWN: Mutex<Vec<(String, Arc<Bank>)>> = Mutex::new(Vec::new());
    let lock = || KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, bank)) = lock().iter().find(|k| k.0 == root) {
        return Ok(bank.clone());
    }
    let bank = Arc::new(Bank::load(host, root)?);
    let mut known = lock();
    known.retain(|k| k.0 != root);
    known.push((root.to_string(), bank.clone()));
    Ok(bank)
}

/// The number of each song and sound, by its constant.
fn numbers(text: &str) -> HashMap<&str, usize> {
    text.lines()
        .filter_map(|l| {
            let mut words = l.split_whitespace();
            (words.next()? == "#define").then_some(())?;
            let id = words.next()?;
            let n = words.next()?;
            let n = match n.strip_prefix("0x") {
                Some(hex) => usize::from_str_radix(hex, 16).ok()?,
                None => n.parse().ok()?,
            };
            Some((id, n))
        })
        .collect()
}

/// The names of the songs in the engine's table, in order.
fn table(text: &str) -> Vec<&str> {
    text.lines().filter_map(|l| l.trim().strip_prefix("song ")?.split(',').next().map(str::trim)).collect()
}

/// A song ready to be played: its notes and how the engine's list says to play them.
#[derive(Debug)]
struct Score {
    tracks: Vec<Vec<Step>>,
    options: Options,
}

/// What the engine says of a song in its list.
fn options(list: &str, file: &str) -> Option<Options> {
    // The engine forgets the ending of one of them, and it is all the same to it.
    let plain = |name: &str| name.trim().trim_end_matches(".mid").to_string();
    let line = list.lines().find(|l| l.split(':').next().is_some_and(|name| plain(name) == plain(file)))?;
    Some(Options::read(line.split_once(':')?.1))
}

/// The file of one of the engine's songs or sounds.
fn file_of(songs: &str, all: &str, id: &str) -> Option<String> {
    let id = crate::gamedata::played(id);
    let label = *table(all).get(*numbers(songs).get(id)?)?;
    (label != "dummy_song_header").then(|| format!("{label}.mid"))
}

/// Reads one of the engine's songs or sounds.
fn engine_song(host: &Host, root: &str, id: &str) -> Result<Score> {
    let f = files(host, root);
    let none = || ForgeError::new("sound_none", id);
    let _kept = fs::warm(host, root, &[SONGS, TABLE, LIST]);
    let file = file_of(&f.text(SONGS)?, &f.text(TABLE)?, id).ok_or_else(none)?;
    let options = options(&f.text(LIST)?, &file).ok_or_else(none)?;
    let tracks = midi::score(&midi::read(&f.maybe(&format!("{MIDIS}/{file}"))?.ok_or_else(none)?)?, options.exact);
    Ok(Score { tracks, options })
}

/// The samples and waves a song plays with, read from the project.
fn sounds<'a>(host: &Host, root: &str, bank: &'a Bank, song: &Score) -> Result<Sounds<'a>> {
    let f = files(host, root);
    let (mut samples, mut waves) = (HashSet::new(), HashSet::new());
    for track in &song.tracks {
        let mut voice = None;
        for (_, what) in track {
            match what {
                midi::Do::Voice(n) => voice = bank.voice(&song.options.voices, *n),
                midi::Do::Note { key, .. } => match voice.and_then(|v| bank.sounding(v, *key)).map(|(v, ..)| &v.source)
                {
                    Some(Source::Sample(name)) => _ = samples.insert(name.clone()),
                    Some(Source::Wave(name)) => _ = waves.insert(name.clone()),
                    _ => {}
                },
                _ => {}
            }
        }
    }
    let samples: Vec<(String, String)> =
        samples.into_iter().filter_map(|n| Some((n.clone(), bank.file(&n)?))).collect();
    let waves: Vec<(String, &str)> = waves.into_iter().filter_map(|n| Some((n.clone(), bank.wave_file(&n)?))).collect();
    let wanted: Vec<&str> = samples.iter().map(|s| s.1.as_str()).chain(waves.iter().map(|w| w.1)).collect();
    let _kept = fs::warm(host, root, &wanted);
    let mut out = Sounds { bank, samples: HashMap::new(), waves: HashMap::new() };
    for (name, file) in &samples {
        // A sample that is missing is silence in Forge, as the rest of the song can still be heard.
        if let Some(bytes) = f.maybe(file)? {
            out.samples.insert(name.clone(), Arc::new(voices::sample(&bytes)?));
        }
    }
    for (name, file) in &waves {
        if let Some(Ok(wave)) = f.maybe(file)?.map(|b| <[u8; 16]>::try_from(&b[..16.min(b.len())])) {
            out.waves.insert(name.clone(), wave);
        }
    }
    Ok(out)
}

fn play(song: &Score, sounds: &Sounds) -> Heard {
    play_for(LONGEST, FADE, song, sounds)
}

fn play_for(longest: f64, fade: f64, song: &Score, sounds: &Sounds) -> Heard {
    mixer::play(
        &Play {
            tracks: &song.tracks,
            voices: &song.options.voices,
            volume: song.options.volume,
            reverb: song.options.reverb,
            longest,
            fade,
        },
        sounds,
    )
}

/// What came out, in a file that can be played.
fn file(heard: &Heard) -> Vec<u8> {
    let loud = |s: &f32| (s * GAIN).round().clamp(-32768.0, 32767.0) as i16;
    wav::stereo(mixer::RATE, &heard.samples.iter().map(loud).collect::<Vec<_>>())
}

/// A cry as the game plays it when somebody presses the A button in front of one.
fn bark(sample: Sample) -> Heard {
    use midi::Do;
    const ALL: &str = "grito";
    /// Ticks it can last, one for each drawing of the screen.
    const LAST: u32 = 210;
    let ticks = sample.data.len() as f64 / (sample.pitch.max(1) as f64 / 1024.0) * mixer::FRAMES;
    let last = if sample.repeat.is_some() { LAST } else { LAST.min(ticks.ceil() as u32) };
    let bank = Bank::alone(ALL);
    let sample = Sample { data: cry::packed(&sample.data), ..sample };
    let sounds = Sounds { bank: &bank, samples: [(ALL.to_string(), Arc::new(sample))].into(), waves: HashMap::new() };
    let note = Do::Note { key: 60, vel: 127, len: None };
    let tracks = vec![vec![(0, Do::Voice(0)), (0, Do::Control(7, 120)), (0, note), (last, Do::End)]];
    let options = Options { voices: ALL.into(), volume: 127, reverb: 0, exact: true };
    play(&Score { tracks, options }, &sounds)
}

#[cfg(test)]
mod tests;
