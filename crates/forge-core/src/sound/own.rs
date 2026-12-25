//! The songs the person brings, from a MIDI file or a recording, and where they go in the game.
//!
//! What the person chose is in `forge/sonido.json` and the files they brought in `forge/sonido/`. The game gets a file
//! with all the songs (see [`super::code`]), a line for each in its table, and a constant to ask for it by: all of
//! those that there can be are put at once, so that bringing one more does not make the whole game again.

use super::arrange::{self, Again, Arranged};
use super::midi::{self, Do, Options, Step};
use super::mixer::{Sounds, ENGINE_RATE};
use super::tape::{self, Cut};
use super::voices::Bank;
use super::wav::{self, Wav};
use super::{calls, code, files, gm, play_for, Score, SONGS, TABLE};
use crate::error::{ForgeError, Result};
use crate::fsx as fs;
use crate::host::Host;
use crate::page::{without, Page};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

pub(super) const DATA: &str = "forge/sonido.json";
pub(super) const BROUGHT: &str = "forge/sonido";
const FORMAT: u32 = 1;
/// The songs in the game's own words, and where what is played of a recording goes.
const CODE: &str = "data/forge_sonido.s";
pub(super) const PLAYED: &str = "sound/forge";
pub(super) const START: &str = "// SeCaVa Forge >>> sonido";

/// Songs of the person's there can be in a project.
pub(super) const SLOTS: usize = 64;
pub(crate) const PREFIX: &str = "MUS_FORGE_";
const NAME: usize = 40;
/// How loud the middle one of the game's songs is, and what is left free for the sounds that come over it.
const USUAL: f32 = 11.0;
const ROOM: f32 = 118.0;
const REVERB: u8 = 50;
const LOUDEST: u32 = 127;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Midi,
    Audio,
}

/// A song of the person's.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Tune {
    /// Its place among them, from 1. Without one it is new.
    #[serde(default)]
    pub slot: usize,
    pub name: String,
    pub kind: Kind,
    /// Where it goes back to when it ends. Without it, it is heard once.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub again: Option<Again>,
    /// 100 is as loud as the game's.
    #[serde(default = "usual")]
    pub volume: u32,
    /// A recording in half the room, that is heard a little worse.
    #[serde(default)]
    pub small: bool,
    /// What Forge worked out of it.
    #[serde(default)]
    pub made: Made,
}

fn usual() -> u32 {
    100
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct Made {
    pub seconds: f64,
    /// Where it really goes back to: on a beat.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<f64>,
    /// The parts a MIDI file has, and how many of them do not fit.
    pub parts: usize,
    pub left_out: usize,
    /// What it takes in the game.
    pub bytes: usize,
    /// How loud the engine has to play it, of 127. What is over it goes in each note.
    pub(super) level: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) cut: Option<Cut>,
}

/// All the person has done with the sound of the game.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct Own {
    format: u32,
    pub songs: Vec<Tune>,
    /// By Pokémon.
    pub cries: BTreeMap<String, super::calls::Cry>,
    pub battle: super::battle::Battle,
}

impl Own {
    /// Nothing at all has ever been done, so there is nothing to put back either.
    pub(super) fn load(host: &Host, root: &str) -> Result<Option<Own>> {
        let own: Option<Own> = files(host, root).own(DATA)?;
        match own {
            Some(own) if own.format > FORMAT => Err(ForgeError::new("project_too_new", DATA)),
            own => Ok(own),
        }
    }

    pub(super) fn save(&mut self, host: &Host, root: &str) -> Result<()> {
        self.format = FORMAT;
        self.songs.sort_by_key(|s| s.slot);
        files(host, root).write_json(DATA, self)
    }

    /// What all of it takes in the game.
    pub(super) fn bytes(&self) -> usize {
        /// The list of instruments for the MIDI files: all of them use the same one.
        const LISTS: usize = 6000;
        let songs: usize = self.songs.iter().map(|s| s.made.bytes).sum();
        let cries: usize = self.cries.values().map(|c| c.bytes).sum();
        songs + cries + if self.songs.iter().any(|s| s.kind == Kind::Midi) { LISTS } else { 0 }
    }

    pub(super) fn tune(&self, id: &str) -> Result<&Tune> {
        let slot = id.strip_prefix(PREFIX).and_then(|n| n.parse::<usize>().ok());
        self.songs.iter().find(|s| Some(s.slot) == slot).ok_or_else(|| ForgeError::new("sound_none", id))
    }
}

/// Where Forge adds something, and the line it looks for in each.
pub(super) const PLACES: [(&str, &str); 4] = [
    (SONGS, "#define END_MUS"),
    (TABLE, "dummy_song_header:"),
    (calls::NAMES, "CRY_COUNT"),
    (calls::ROWS, "gCryTable_Reverse:"),
];

pub(super) fn id(slot: usize) -> String {
    format!("{PREFIX}{slot}")
}

impl Tune {
    /// The file the person brought.
    fn brought(&self) -> String {
        let end = if self.kind == Kind::Midi { "mid" } else { "wav" };
        format!("{BROUGHT}/{}.{end}", self.slot)
    }

    fn played(&self) -> String {
        format!("{PLAYED}/cancion_{}.pcm", self.slot)
    }

    fn label(&self) -> String {
        format!("forge_mus_{}", self.slot)
    }
}

/// A song of the person's with all it needs to be played.
pub(super) struct Ready {
    pub song: Score,
    pub bank: Bank,
    /// What is heard of a recording.
    tape: Option<(Cut, Vec<i8>)>,
    slot: usize,
}

impl Ready {
    pub(super) fn sounds(&self, host: &Host, root: &str) -> Result<Sounds<'_>> {
        match &self.tape {
            Some((cut, data)) => Ok(Sounds {
                bank: &self.bank,
                samples: tape::samples(self.slot, cut, data).into_iter().collect(),
                waves: HashMap::new(),
            }),
            None => super::sounds(host, root, &self.bank, &self.song),
        }
    }
}

fn given(bank: Bank, tracks: Vec<Vec<Step>>, voices: String, tune: &Tune, tape: Option<(Cut, Vec<i8>)>) -> Ready {
    let reverb = if tape.is_some() { 0 } else { REVERB };
    let options = Options { voices, volume: tune.made.level.min(LOUDEST), reverb, exact: true };
    Ready { song: Score { tracks, options }, bank, tape, slot: tune.slot }
}

/// The same notes, louder: a file made for another player can be a whisper in this one.
fn louder(mut tracks: Vec<Vec<Step>>, level: u32) -> Vec<Vec<Step>> {
    for (_, what) in tracks.iter_mut().flatten() {
        if let Do::Note { vel, .. } = what {
            *vel = (*vel as u32 * level.max(LOUDEST) / LOUDEST).min(LOUDEST) as u8;
        }
    }
    tracks
}

/// What the person has brought, as it is kept: a recording, as many times a second as it will be heard.
pub(super) fn keep(kind: Kind, file: &[u8]) -> Result<Vec<u8>> {
    match kind {
        Kind::Midi => midi::read(file).map(|_| file.to_vec()),
        Kind::Audio => {
            let sound = wav::read(file)?;
            let seconds = sound.len() as f64 / sound.rate.max(1) as f64;
            if seconds > tape::LONGEST {
                return Err(tape::too_long(seconds));
            }
            if sound.rate == ENGINE_RATE && sound.channels.len() == 1 {
                return Ok(file.to_vec());
            }
            let step = sound.rate as f64 / ENGINE_RATE as f64;
            let len = (sound.len() as f64 / step) as usize;
            let whole = |s: &f32| (s * 32767.0).round().clamp(-32768.0, 32767.0) as i16;
            let all: Vec<i16> = wav::stretch(&sound.mono(), step, len).iter().map(whole).collect();
            Ok(wav::mono(ENGINE_RATE, &all))
        }
    }
}

/// Works out all there is to know of a song from the file it comes from, and gets it ready.
pub(super) fn work_out(host: &Host, root: &str, tune: &mut Tune, file: &[u8]) -> Result<(Ready, Option<Again>)> {
    tune.volume = tune.volume.clamp(30, 200);
    if tune.kind == Kind::Audio {
        let sound: Wav = wav::read(file)?;
        let (cut, data, level) = tape::tape(&sound, tune.again, tune.small, tune.volume)?;
        let from = cut.again.map(|a| a as f64 / super::mixer::FRAMES);
        tune.made = Made { seconds: cut.seconds(), from, bytes: cut.bytes(), level, cut: Some(cut), ..Made::default() };
        let mut bank = Bank::default();
        tape::add(&mut bank, tune.slot, &cut);
        return Ok((given(bank, vec![tape::track(&cut)], tape::voices(tune.slot), tune, Some((cut, data))), None));
    }
    tune.small = false;
    let Arranged { tracks, seconds, from, parts, left_out, marks } = arrange::arrange(&midi::read(file)?, tune.again)?;
    let bytes = code::size(&tracks);
    tune.made = Made { seconds, from, parts, left_out, bytes, level: LOUDEST, cut: None };
    let mut ready = given(instruments(host, root)?, tracks, gm::ALL.into(), tune, None);
    // Played at its loudest once, to know how loud that is.
    let heard = play_for(seconds.min(150.0), 0.0, &ready.song, &ready.sounds(host, root)?);
    let sum: f32 = heard.samples.iter().map(|s| s * s).sum();
    let middle = (sum / heard.samples.len().max(1) as f32).sqrt().max(0.1);
    let want = (USUAL * tune.volume as f32 / 100.0 / middle).min(ROOM / heard.loudest.max(1) as f32);
    tune.made.level = (LOUDEST as f32 * want.clamp(0.08, 2.5)).round() as u32;
    ready.song.tracks = louder(ready.song.tracks, tune.made.level);
    ready.song.options.volume = tune.made.level.min(LOUDEST);
    Ok((ready, marks))
}

fn instruments(host: &Host, root: &str) -> Result<Bank> {
    let mut bank = Bank::clone(&*super::bank(host, root)?);
    gm::add(&mut bank);
    Ok(bank)
}

/// The file a song was made from.
pub(super) fn source(host: &Host, root: &str, tune: &Tune) -> Result<Vec<u8>> {
    files(host, root).bytes(&tune.brought())
}

/// Puts a song with the others, in the place it had or in a new one. Says which.
pub(super) fn put(host: &Host, root: &str, own: &mut Own, mut tune: Tune, file: Option<&[u8]>) -> Result<usize> {
    let f = files(host, root);
    tune.name = named(&tune, own)?;
    let had = own.songs.iter().position(|s| s.slot == tune.slot);
    if had.is_none() {
        tune.slot = free(own).ok_or_else(|| ForgeError::new("sound_full", SLOTS.to_string()))?;
    }
    let file = match (file, had) {
        (Some(file), _) => keep(tune.kind, file)?,
        // It is still the one of before, so it is of the same kind too.
        (None, Some(n)) => {
            tune.kind = own.songs[n].kind;
            source(host, root, &tune)?
        }
        (None, None) => return Err(ForgeError::new("sound_none", tune.name)),
    };
    let (ready, _) = work_out(host, root, &mut tune, &file)?;
    if let Some(n) = had {
        let before = own.songs.remove(n);
        if before.kind != tune.kind {
            f.retire(&before.brought())?;
            f.retire(&before.played())?;
        }
    }
    f.write(&tune.brought(), &file)?;
    if let Some((cut, data)) = &ready.tape {
        f.write(&tune.played(), &tape::keep(tune.slot, cut, data).file)?;
    }
    let slot = tune.slot;
    own.songs.push(tune);
    Ok(slot)
}

/// A name that tells it from the others.
pub(super) fn named(tune: &Tune, own: &Own) -> Result<String> {
    let name = tune.name.split_whitespace().collect::<Vec<_>>().join(" ");
    if name.is_empty() || name.chars().count() > NAME {
        return Err(ForgeError::new("sound_name", format!("{}/{NAME}", name.chars().count())));
    }
    let same = |s: &&Tune| s.slot != tune.slot && s.name.to_lowercase() == name.to_lowercase();
    match own.songs.iter().find(same) {
        Some(other) => Err(ForgeError::new("sound_name_taken", other.name.clone())),
        None => Ok(name),
    }
}

/// A new place: the one of a song that has been taken away is the last to be used, as something may still ask for it.
fn free(own: &Own) -> Option<usize> {
    let last = own.songs.iter().map(|s| s.slot).max().unwrap_or(0);
    let taken = |n: &usize| own.songs.iter().any(|s| s.slot == *n);
    (last + 1..=SLOTS).chain(1..=last).find(|n| !taken(n))
}

pub(super) fn take_away(host: &Host, root: &str, own: &mut Own, id: &str) -> Result<()> {
    let gone = own.tune(id)?.clone();
    let f = files(host, root);
    f.retire(&gone.brought())?;
    f.retire(&gone.played())?;
    own.songs.retain(|s| s.slot != gone.slot);
    Ok(())
}

/// The songs in the engine's words.
fn written(host: &Host, root: &str, songs: &[Tune]) -> Result<String> {
    let midis = songs.iter().any(|s| s.kind == Kind::Midi);
    let mut bank = if midis { instruments(host, root)? } else { Bank::default() };
    let mut out = String::from("\t.section .rodata\n\t.align 2\n");
    let mut all = String::new();
    for tune in songs {
        let Some(cut) = &tune.made.cut else {
            let tracks = arrange::arrange(&midi::read(&source(host, root, tune)?)?, tune.again)?.tracks;
            let (tracks, volume) = (louder(tracks, tune.made.level), tune.made.level.min(LOUDEST));
            code::song(&mut all, &tune.label(), &tracks, volume, REVERB, gm::ALL);
            continue;
        };
        tape::add(&mut bank, tune.slot, cut);
        let voices = tape::voices(tune.slot);
        code::song(&mut all, &tune.label(), &[tape::track(cut)], tune.made.level, 0, &voices);
        for (name, at, room, samples) in tape::places(tune.slot, cut) {
            code::sample(&mut all, &name, &tune.played(), (at, room, samples), cut.small);
        }
    }
    code::lists(&mut out, &bank);
    out.push_str(&all);
    Ok(out)
}

/// Puts the songs in the game, or leaves it as it came. `asked` is whether something still asks for one that is no
/// longer there: that is a silence, and not a game that cannot be made.
pub(super) fn sync(host: &Host, root: &str, own: &Own, asked: bool) -> Result<()> {
    let f = files(host, root);
    let mut wanted = vec![SONGS.to_string(), TABLE.to_string(), CODE.to_string()];
    wanted.extend(calls::wanted(own));
    wanted.extend(own.songs.iter().flat_map(|s| [s.brought(), s.played()]));
    let _kept = fs::warm(host, root, &wanted);
    let names = without(&f.text(SONGS)?, START);
    let table = without(&f.text(TABLE)?, START);
    calls::sync(host, root, own)?;
    if own.songs.is_empty() && !asked {
        f.write(SONGS, names.as_bytes())?;
        f.write(TABLE, table.as_bytes())?;
        return write_code(host, root, own);
    }
    let first = super::table(&table).len();
    let mut page = Page::new(SONGS, &names, START, "sound_engine");
    let at = page.find(0, |l| l.starts_with("#define END_MUS"))?;
    let mut block: Vec<String> = (1..=SLOTS).map(|n| format!("#define {} {}", id(n), first + n - 1)).collect();
    // The engine keeps a table with room up to the last one, and looks in it at night.
    block.push(format!("#define END_MUS {}", first + SLOTS));
    page.swap(at, &block);
    f.write(SONGS, page.text().as_bytes())?;

    let mut page = Page::new(TABLE, &table, START, "sound_engine");
    let end = page.find(0, |l| l.starts_with("dummy_song_header:"))?;
    let last = page.lines[..end].iter().rposition(|l| l.trim_start().starts_with("song "));
    let row = |n: usize| match own.songs.iter().find(|s| s.slot == n) {
        Some(tune) => format!("\tsong {}, MUSIC_PLAYER_BGM, 0", tune.label()),
        None => "\tsong mus_dummy, MUSIC_PLAYER_BGM, 0".to_string(),
    };
    let rows: Vec<String> = (1..=SLOTS).map(row).collect();
    page.put(last.ok_or_else(|| f.bad(TABLE))? + 1, &rows);
    f.write(TABLE, page.text().as_bytes())?;

    for tune in own.songs.iter().filter(|s| s.kind == Kind::Audio) {
        let cut = tune.made.cut.ok_or_else(|| f.bad(DATA))?;
        let long = tape::places(tune.slot, &cut).iter().map(|p| p.2).sum::<usize>();
        // What is heard of it is only a copy: it can be missing.
        if f.maybe(&tune.played())?.is_none_or(|now| now.len() != long) {
            let file = source(host, root, tune)?;
            let (ready, _) = work_out(host, root, &mut tune.clone(), &file)?;
            let (cut, data) = ready.tape.ok_or_else(|| f.bad(DATA))?;
            f.write(&tune.played(), &tape::keep(tune.slot, &cut, &data).file)?;
        }
    }
    write_code(host, root, own)
}

/// The file with all that the lists of the engine ask for, if they ask for something.
fn write_code(host: &Host, root: &str, own: &Own) -> Result<()> {
    let f = files(host, root);
    if own.songs.is_empty() && !calls::any(own) {
        return f.retire(CODE);
    }
    let mut text = written(host, root, &own.songs)?;
    if calls::any(own) {
        calls::written(&mut text, own);
    }
    f.write(CODE, text.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::super::midi::{Event, Midi, What};
    use super::super::mixer::Heard;
    use super::super::tests::{tune as notes, Bench};
    use super::*;

    fn tune(name: &str, kind: Kind) -> Tune {
        Tune { slot: 0, name: name.into(), kind, again: None, volume: 100, small: false, made: Made::default() }
    }

    /// A scale, as a file of anybody's.
    fn scale() -> Vec<u8> {
        notes(&[60, 62, 64, 65, 67, 69, 71, 72].map(|key| (key, 480)), 480)
    }

    fn on(chan: u8, key: u8, vel: u8) -> What {
        if vel > 0 {
            What::On { chan, key, vel }
        } else {
            What::Off { chan, key }
        }
    }

    fn recording(rate: u32, seconds: f64) -> Vec<u8> {
        let turn = |n: usize| ((n as f64 / rate as f64 * 330.0 * std::f64::consts::TAU).sin() * 9000.0) as i16;
        wav::mono(rate, &(0..(rate as f64 * seconds) as usize).map(turn).collect::<Vec<_>>())
    }

    fn middle(heard: &Heard) -> f32 {
        (heard.samples.iter().map(|s| s * s).sum::<f32>() / heard.samples.len() as f32).sqrt()
    }

    #[test]
    fn a_song_goes_in_the_game_and_comes_out_without_a_trace() {
        let Some(t) = Bench::new("own", &[]) else { return };
        let (host, root) = (&t.host, t.root.as_str());
        let mut own = Own::default();
        let sync = |own: &Own, asked| fs::together(host, root, || sync(host, root, own, asked)).unwrap();
        let gone = |own: &mut Own, id: &str| fs::together(host, root, || take_away(host, root, own, id)).unwrap();
        sync(&own, false);
        assert!(t.changed().is_empty());

        assert_eq!(put(host, root, &mut own, tune(" La  costa ", Kind::Midi), Some(&scale())).unwrap(), 1);
        let again = Some(Again { from: 1.0, to: None });
        let sea = Tune { again, small: true, ..tune("El mar", Kind::Audio) };
        assert_eq!(put(host, root, &mut own, sea, Some(&recording(44100, 5.0))).unwrap(), 2);
        assert_eq!(own.songs[0].name, "La costa");
        own.save(host, root).unwrap();
        assert_eq!(Own::load(host, root).unwrap().unwrap(), own);
        sync(&own, false);
        let first = super::super::table(&without(&t.text(TABLE), START)).len();
        let (names, table) = (t.text(SONGS), t.text(TABLE));
        for (slot, label) in [(1, "forge_mus_1"), (2, "forge_mus_2"), (3, "mus_dummy"), (SLOTS, "mus_dummy")] {
            assert_eq!(super::super::numbers(&names)[id(slot).as_str()], first + slot - 1);
            assert_eq!(super::super::table(&table)[first + slot - 1], label);
        }
        assert_eq!(super::super::numbers(&names)["END_MUS"], first + SLOTS);
        let code = t.text(CODE);
        assert!(code.contains("\t.global forge_mus_1\n") && code.contains("\nforge_voces:\n"));
        let long = t.read("sound/forge/cancion_2.pcm").unwrap().len();
        let last = code.lines().rfind(|l| l.contains(".incbin \"sound/forge/cancion_2.pcm\"")).unwrap();
        let ends: usize = last.split(',').skip(1).map(|n| n.parse::<usize>().unwrap()).sum();
        assert_eq!(ends, long);
        // what is heard of a recording is made again when it is not there
        std::fs::write(std::path::Path::new(root).join("sound/forge/cancion_2.pcm"), b"").unwrap();
        sync(&own, false);
        assert_eq!(t.read("sound/forge/cancion_2.pcm").unwrap().len(), long);

        // the place of one that goes is the last to be used again
        gone(&mut own, "MUS_FORGE_1");
        assert_eq!(put(host, root, &mut own, tune("Otra", Kind::Midi), Some(&scale())).unwrap(), 3);
        gone(&mut own, "MUS_FORGE_2");
        gone(&mut own, "MUS_FORGE_3");
        assert_eq!(own.tune("MUS_FORGE_3").unwrap_err().code, "sound_none");
        sync(&own, true);
        assert_eq!(t.changed(), [SONGS, TABLE]);
        assert!(!t.text(TABLE).contains("forge_mus"));
        sync(&own, false);
        assert!(t.changed().is_empty(), "{:?}", t.changed());
        assert!(t.read("forge/sonido/1.mid").is_none_or(|b| b.is_empty()));
    }

    #[test]
    fn it_is_heard_as_loud_as_it_is_asked() {
        let Some(t) = Bench::new("loud", &[]) else { return };
        // four that sound at once, and not very hard
        let part = |chan: u8| {
            let note =
                move |n: u32| [(n * 480, on(chan, 48 + 5 * chan, 50)), (n * 480 + 470, on(chan, 48 + 5 * chan, 0))];
            (0..8).flat_map(note).map(|(at, what)| Event { at, what }).chain([Event { at: 3840, what: What::End }])
        };
        let file = midi::write(&Midi { beat: 480, tracks: (0..4).map(|c| part(c).collect()).collect() });
        for (kind, file) in [(Kind::Midi, file), (Kind::Audio, recording(13379, 4.0))] {
            let mut loud = Vec::new();
            for volume in [60, 100, 150] {
                let mut tune = Tune { volume, ..tune("a", kind) };
                let (ready, _) = work_out(&t.host, &t.root, &mut tune, &file).unwrap();
                let heard = play_for(4.0, 0.0, &ready.song, &ready.sounds(&t.host, &t.root).unwrap());
                loud.push(middle(&heard));
            }
            assert!((loud[1] - USUAL).abs() < 2.5, "{kind:?} {loud:?}");
            assert!(loud[0] < loud[1] * 0.75 && loud[2] > loud[1] * 1.25, "{kind:?} {loud:?}");
        }
    }

    #[test]
    fn what_cannot_be_is_told() {
        let Some(t) = Bench::new("bad", &[]) else { return };
        let (host, root) = (&t.host, t.root.as_str());
        let mut own = Own::default();
        let mut code = |tune: Tune, file: Option<&[u8]>| put(host, root, &mut own, tune, file).map_err(|e| e.code);
        assert_eq!(code(tune("Uno", Kind::Midi), Some(&scale())), Ok(1));
        assert_eq!(code(tune("uno", Kind::Midi), Some(&scale())), Err("sound_name_taken"));
        assert_eq!(code(tune("  ", Kind::Midi), Some(&scale())), Err("sound_name"));
        assert_eq!(code(tune("Dos", Kind::Midi), None), Err("sound_none"));
        assert_eq!(code(tune("Dos", Kind::Midi), Some(b"no")), Err("sound_midi"));
        assert_eq!(code(tune("Dos", Kind::Audio), Some(&scale())), Err("sound_wav"));
        assert_eq!(code(tune("Dos", Kind::Audio), Some(&wav::mono(20, &[900; 20 * 601]))), Err("sound_long"));
        // the same one with another name, and nothing else brought
        assert_eq!(code(Tune { slot: 1, ..tune("UNO", Kind::Audio) }, None), Ok(1));
        assert_eq!((own.songs.len(), own.songs[0].kind), (1, Kind::Midi));
    }
}
