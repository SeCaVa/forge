//! The engine's instruments: its lists of them (`sound/voice_groups.inc`), the samples they sound with and the cries.

use super::wav;
use crate::error::Result;
use crate::fsx as fs;
use crate::host::Host;
use crate::kept::Files;
use crate::page::without;
use std::collections::HashMap;

/// One file with every list, in the order the game keeps them.
const GROUPS: &str = "sound/voice_groups.inc";
const SPLITS: &str = "sound/keysplit_tables.inc";
pub(super) const SAMPLES: &str = "sound/direct_sound_data.inc";
const WAVES: &str = "sound/programmable_wave_data.inc";
const CRIES: &str = "sound/cry_tables.inc";

/// What makes the sound of an instrument.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Source {
    Sample(String),
    /// How much of each wave is up: an eighth, a quarter, half, three quarters. And how its pitch slides.
    Square {
        first: bool,
        duty: u8,
        sweep: u8,
    },
    /// 32 steps drawn by hand.
    Wave(String),
    Noise(u8),
    /// Another instrument for each part of the keyboard.
    Split(String, String),
    /// Another instrument for each key.
    Drums(String),
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Voice {
    pub source: Source,
    /// At the same pace whatever the note, and the squares a little out of tune.
    pub fixed: bool,
    /// The sample is played from the end to the start.
    pub back: bool,
    /// The sample is in half the room (see [`super::cry`]).
    pub packed: bool,
    pub key: u8,
    /// Where it sounds inside of a list of drums.
    pub pan: u8,
    /// Attack, decay, sustain and release.
    pub shape: [u8; 4],
}

/// A sample ready to be played.
#[derive(Debug, Clone, Default)]
pub(crate) struct Sample {
    pub data: Vec<i8>,
    /// Samples a second for the middle C, 1024 for each.
    pub pitch: u32,
    pub repeat: Option<usize>,
}

/// Every instrument of the engine by its place: a list that is short goes on in the one that comes after it, as it
/// does in the game.
#[derive(Default, Clone)]
pub(crate) struct Bank {
    voices: Vec<Voice>,
    /// Where each list starts. It can be before its first one.
    groups: HashMap<String, i64>,
    splits: Vec<u8>,
    tables: HashMap<String, i64>,
    /// The file of each sample and of each wave.
    files: HashMap<String, String>,
    waves: HashMap<String, String>,
    /// The lists Forge has put, in order: their name, where they start and how long they are.
    own: Vec<(String, usize, usize)>,
    own_tables: Vec<(String, usize, usize)>,
}

/// Name and arguments of each line of an assembler file.
fn lines(text: &str) -> impl Iterator<Item = (&str, Vec<&str>)> {
    text.lines().filter_map(|l| {
        let l = l.split('@').next().unwrap_or_default().split("//").next().unwrap_or_default().trim();
        let (name, rest) = l.split_once([' ', '\t']).unwrap_or((l, ""));
        (!name.is_empty()).then(|| (name, rest.split(',').map(str::trim).filter(|a| !a.is_empty()).collect()))
    })
}

fn number(text: &str) -> Option<i64> {
    match text.strip_prefix("0x") {
        Some(hex) => i64::from_str_radix(hex, 16).ok(),
        None => text.parse().ok(),
    }
}

/// One instrument, as the engine writes it (`asm/macros/music_voice.inc`).
fn voice(name: &str, args: &[&str]) -> Option<Voice> {
    let n = |at: usize| args.get(at).and_then(|a| number(a)).unwrap_or(0) as u8;
    let last = |mask: [u8; 4]| {
        let first = args.len().saturating_sub(4);
        [0, 1, 2, 3].map(|i| n(first + i) & mask[i])
    };
    let word = |at: usize| args.get(at).map(|a| a.to_string()).unwrap_or_default();
    const SMALL: [u8; 4] = [7, 7, 15, 7];
    const WHOLE: [u8; 4] = [255; 4];
    let (kind, alt) = match name.strip_suffix("_alt") {
        Some(kind) => (kind, true),
        None => (name, false),
    };
    let (source, shape) = match kind {
        "voice_directsound" | "voice_directsound_no_resample" => (Source::Sample(word(2)), last(WHOLE)),
        "voice_square_1" => (Source::Square { first: true, sweep: n(2), duty: n(3) & 3 }, last(SMALL)),
        "voice_square_2" => (Source::Square { first: false, sweep: 0, duty: n(2) & 3 }, last(SMALL)),
        "voice_programmable_wave" => (Source::Wave(word(2)), last(SMALL)),
        "voice_noise" => (Source::Noise(n(2) & 1), last(SMALL)),
        "voice_keysplit" => (Source::Split(word(0), word(1)), [0; 4]),
        "voice_keysplit_all" => (Source::Drums(word(0)), [0; 4]),
        "cry" | "cry_uncomp" | "cry_reverse" | "cry_reverse_uncomp" => (Source::Sample(word(0)), [255, 0, 255, 0]),
        _ => return None,
    };
    let sample = kind == "voice_directsound";
    let list = matches!(source, Source::Split(..) | Source::Drums(_));
    let cry = kind.starts_with("cry");
    Some(Voice {
        source,
        fixed: kind == "voice_directsound_no_resample" || (alt && !sample),
        back: (alt && sample) || kind.starts_with("cry_reverse"),
        packed: cry && !kind.ends_with("uncomp"),
        key: if list || cry { 60 } else { n(0) },
        pan: if list || cry { 0 } else { n(1) },
        shape,
    })
}

impl Voice {
    /// An instrument that only says where the others are.
    pub(super) fn list(source: Source) -> Voice {
        Voice { source, fixed: false, back: false, packed: false, key: 0, pan: 0, shape: [0; 4] }
    }
}

impl Bank {
    /// Reads the lists of the project.
    pub(crate) fn load(host: &Host, root: &str) -> Result<Bank> {
        let f = Files::new(host, root, "sound_engine");
        let mut out = Bank::default();
        let all = f.text(GROUPS)?;
        let parts: Vec<&str> = included(&all).collect();
        let wanted: Vec<&str> = [SPLITS, SAMPLES, WAVES].into_iter().chain(parts.iter().copied()).collect();
        let _kept = fs::warm(host, root, &wanted);
        for rel in parts {
            out.groups(&f.text(rel)?);
        }
        out.tables(&f.text(SPLITS)?);
        out.files = samples(&f.text(SAMPLES)?);
        out.waves = samples(&f.text(WAVES)?);
        Ok(out)
    }

    /// Only one instrument, that plays the sample of the same name: a cry.
    pub(crate) fn alone(name: &str) -> Bank {
        let mut out = Bank::default();
        out.voices.extend(voice("cry", &[name]));
        out.groups.insert(name.to_string(), 0);
        out
    }

    /// Adds the lists of a file after the ones there are.
    pub(crate) fn groups(&mut self, text: &str) {
        for (name, args) in lines(text) {
            if name == "voice_group" {
                let words: Vec<&str> = args.iter().flat_map(|a| a.split_whitespace()).collect();
                let Some(label) = words.first() else { continue };
                let first = words.get(1).and_then(|n| number(n)).unwrap_or(0);
                self.groups.insert(format!("voicegroup_{label}"), self.voices.len() as i64 - first);
            } else if let Some(voice) = voice(name, &args) {
                self.voices.push(voice);
            }
        }
    }

    fn tables(&mut self, text: &str) {
        let mut last = 0;
        for (name, args) in lines(text) {
            let args: Vec<&str> = args.iter().flat_map(|a| a.split_whitespace()).collect();
            match (name, &args[..]) {
                ("keysplit", [label, first @ ..]) => {
                    last = first.first().and_then(|n| number(n)).unwrap_or(0);
                    self.tables.insert(format!("keysplit_{label}"), self.splits.len() as i64 - last);
                }
                ("split", [which, end]) => {
                    if let (Some(which), Some(end)) = (number(which), number(end)) {
                        self.splits.extend(vec![which as u8; (end - last).max(0) as usize]);
                        last = end;
                    }
                }
                _ => {}
            }
        }
    }

    /// Puts a list of Forge's after the engine's.
    pub(super) fn put(&mut self, name: &str, voices: Vec<Voice>) {
        self.own.push((name.to_string(), self.voices.len(), voices.len()));
        self.groups.insert(name.to_string(), self.voices.len() as i64);
        self.voices.extend(voices);
    }

    pub(super) fn put_table(&mut self, name: &str, table: Vec<u8>) {
        self.own_tables.push((name.to_string(), self.splits.len(), table.len()));
        self.tables.insert(name.to_string(), self.splits.len() as i64);
        self.splits.extend(table);
    }

    pub(super) fn own(&self) -> impl Iterator<Item = (&str, &[Voice])> {
        self.own.iter().map(|(name, at, len)| (name.as_str(), &self.voices[*at..at + len]))
    }

    pub(super) fn own_tables(&self) -> impl Iterator<Item = (&str, &[u8])> {
        self.own_tables.iter().map(|(name, at, len)| (name.as_str(), &self.splits[*at..at + len]))
    }

    pub(crate) fn has(&self, group: &str) -> bool {
        self.groups.contains_key(group)
    }

    pub(crate) fn voice(&self, group: &str, n: u8) -> Option<&Voice> {
        self.voices.get(usize::try_from(self.groups.get(group)? + n as i64).ok()?)
    }

    /// The instrument that sounds for a key, and which key it plays. `None` where the game stays silent.
    pub(crate) fn sounding<'a>(&'a self, voice: &'a Voice, key: u8) -> Option<(&'a Voice, u8, bool)> {
        let (inside, key, drum) = match &voice.source {
            Source::Split(group, table) => {
                let at = usize::try_from(self.tables.get(table)? + key as i64).ok()?;
                (self.voice(group, *self.splits.get(at)?)?, key, false)
            }
            Source::Drums(group) => {
                let inside = self.voice(group, key)?;
                (inside, inside.key, true)
            }
            _ => return Some((voice, key, false)),
        };
        (!matches!(inside.source, Source::Split(..) | Source::Drums(_))).then_some((inside, key, drum))
    }

    /// The file with a sample, before the engine turns it into its own kind.
    pub(crate) fn file(&self, name: &str) -> Option<String> {
        Some(format!("{}.wav", self.files.get(name)?.strip_suffix(".bin")?))
    }

    pub(crate) fn wave_file(&self, name: &str) -> Option<&str> {
        self.waves.get(name).map(String::as_str)
    }
}

/// The files a file brings in, in order.
fn included(text: &str) -> impl Iterator<Item = &str> {
    lines(text).filter(|(name, _)| *name == ".include").filter_map(|(_, args)| Some(args.first()?.trim_matches('"')))
}

/// The file after each name of a list of the engine's data.
pub(super) fn samples(text: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let mut names: Vec<&str> = Vec::new();
    for (name, args) in lines(text) {
        if let Some(label) = name.strip_suffix("::").or_else(|| name.strip_suffix(':')) {
            names.push(label);
        } else if name == ".incbin" {
            let file = args.first().copied().unwrap_or_default().trim_matches('"');
            out.extend(names.drain(..).map(|n| (n.to_string(), file.to_string())));
        }
    }
    out
}

/// Turns the engine's file of a sample into the sample.
pub(crate) fn sample(bytes: &[u8]) -> Result<Sample> {
    let wav = wav::read(bytes)?;
    let mut data = wav::same_eight(wav.channels.first().map_or(&[][..], |c| c));
    if let Some((_, end)) = wav.repeat {
        data.truncate(end);
    }
    Ok(Sample { data, pitch: wav.pitch.unwrap_or(wav.rate * 1024), repeat: wav.repeat.map(|r| r.0) })
}

/// CRY_VENUSAUR_MEGA and Cry_VenusaurMega: the same one.
fn plain(name: &str) -> String {
    name.split_once('_').map_or(name, |(_, n)| n).chars().filter(|c| *c != '_').collect::<String>().to_uppercase()
}

/// The sample of each `CRY_…`: the list of names and the one of cries have them in the same order.
pub(crate) fn cries(host: &Host, root: &str) -> Result<HashMap<String, String>> {
    const NAMES: &str = "include/constants/cries.h";
    let f = Files::new(host, root, "sound_engine");
    let _kept = fs::warm(host, root, &[CRIES, NAMES]);
    let start = super::own::START;
    let (table, names) = (without(&f.text(CRIES)?, start), without(&f.text(NAMES)?, start));
    let table = table.split("gCryTable_Reverse::").next().unwrap_or_default();
    let sounds: Vec<&str> = lines(table)
        .filter(|(name, _)| *name == "cry" || *name == "cry_uncomp")
        .filter_map(|(_, args)| args.first().copied())
        .collect();
    let names = names.lines().map(|l| l.trim().trim_end_matches(','));
    let names: Vec<&str> = names
        .filter(|l| l.starts_with("CRY_") && l.chars().all(crate::cpre::is_word))
        .filter(|l| *l != "CRY_NONE" && *l != "CRY_COUNT")
        .collect();
    if names.len() == sounds.len() {
        return Ok(names.iter().zip(sounds).map(|(n, s)| (n.to_string(), s.to_string())).collect());
    }
    // Somebody has added to one of them only: by their names, then.
    let known: HashMap<String, &str> = sounds.into_iter().map(|s| (plain(s), s)).collect();
    Ok(names.iter().filter_map(|n| Some((n.to_string(), known.get(&plain(n))?.to_string()))).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_list_goes_on_in_the_next_one() {
        let mut bank = Bank::default();
        bank.groups(
            "voice_group uno
	voice_square_1 60, 0, 0, 2, 0, 0, 15, 0
	voice_keysplit_all voicegroup_tambor
",
        );
        bank.groups(
            "voice_group tambor, 36 @ nota
	voice_directsound 64, 20, Bombo, 255, 0, 255, 0
	voice_noise_alt 60, 0, 1, 0, 1, 0, 0
",
        );
        let source = |v: Option<&Voice>| v.map(|v| v.source.clone());
        assert_eq!(source(bank.voice("voicegroup_uno", 0)), Some(Source::Square { first: true, duty: 2, sweep: 0 }));
        assert_eq!(source(bank.voice("voicegroup_uno", 2)), Some(Source::Sample("Bombo".into())));
        assert_eq!(source(bank.voice("voicegroup_uno", 9)), None);
        let drums = bank.voice("voicegroup_uno", 1).unwrap();
        let (kick, key, drum) = bank.sounding(drums, 36).unwrap();
        assert_eq!((kick.pan, kick.shape, key, drum), (20, [255, 0, 255, 0], 64, true));
        assert!(bank.sounding(drums, 37).unwrap().0.fixed);
        assert!(bank.sounding(drums, 35).is_none_or(|(v, ..)| v.source != Source::Sample("Bombo".into())));
    }

    #[test]
    fn each_part_of_the_keyboard_has_its_own() {
        let mut bank = Bank::default();
        bank.groups(
            "voice_group piano
 voice_directsound 60, 0, Grave, 255, 0, 255, 0
 voice_directsound 60, 0, Agudo, 255, 0, 255, 0
",
        );
        bank.tables(
            "keysplit piano, 36
 split 0, 55
 split 1, 70
",
        );
        let split = Voice {
            source: Source::Split("voicegroup_piano".into(), "keysplit_piano".into()),
            fixed: false,
            back: false,
            packed: false,
            key: 60,
            pan: 0,
            shape: [0; 4],
        };
        let name = |key| bank.sounding(&split, key).map(|(v, k, _)| (v.source.clone(), k));
        assert_eq!(name(54), Some((Source::Sample("Grave".into()), 54)));
        assert_eq!(name(55), Some((Source::Sample("Agudo".into()), 55)));
        assert_eq!(name(71), None);
    }
}
