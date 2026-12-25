//! What the app asks: hearing anything, the person's songs, the cries and the music of the battles.

use super::arrange::Again;
use super::battle::{self, Battle};
use super::calls::{self, Cry};
use super::own::{self, Own, Tune, PREFIX, START};
use super::uses::{self, Use};
use super::{bank, bark, engine_song, file, files, mixer, play, play_for, SONGS};
use crate::error::{ForgeError, Result};
use crate::fsx as fs;
use crate::gamedata::Choice;
use crate::host::Host;
use crate::page::without;
use crate::pokemon::Fits;
use base64::Engine as _;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Arc, Mutex};

// ---------------------------------------------------------------- hearing

/// What has been heard lately, so that hearing it again takes no time. The last one goes last.
static HEARD: Mutex<Vec<(u64, Arc<String>)>> = Mutex::new(Vec::new());
/// What all of it takes at most.
const KEPT: usize = 80 << 20;

/// The sound that comes of making it, or the one that came the last time it was the same.
fn remembered(of: impl Hash, make: impl FnOnce() -> Result<Vec<u8>>) -> Result<String> {
    let mut hash = DefaultHasher::new();
    of.hash(&mut hash);
    let key = hash.finish();
    let lock = || HEARD.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, sound)) = lock().iter().find(|h| h.0 == key) {
        return Ok(sound.to_string());
    }
    let wav = make()?;
    let sound = Arc::new(format!("data:audio/wav;base64,{}", base64::engine::general_purpose::STANDARD.encode(wav)));
    let mut all = lock();
    all.push((key, sound.clone()));
    while all.iter().map(|h| h.1.len()).sum::<usize>() > KEPT && all.len() > 1 {
        all.remove(0);
    }
    Ok(sound.to_string())
}

/// A song or a sound (`MUS_…`, `SE_…`), of the game or of the person's, or the cry of a Pokémon (`SPECIES_…`), as they
/// are in the project now: a sound file, written as text.
pub fn hear(host: &Host, root: &str, what: &str) -> Result<String> {
    if what.starts_with("SPECIES_") {
        let own = Own::load(host, root)?.unwrap_or_default();
        let cry = calls::now(host, root, &own, what)?;
        return remembered((&cry.data, cry.pitch), || Ok(file(&bark(cry.clone()))));
    }
    if what.starts_with(PREFIX) {
        let own = Own::load(host, root)?.unwrap_or_default();
        let mut tune = own.tune(what)?.clone();
        let source = own::source(host, root, &tune)?;
        return remembered((root, serde_json::to_string(&tune)?, &source), || {
            let (ready, _) = own::work_out(host, root, &mut tune, &source)?;
            Ok(file(&play(&ready.song, &ready.sounds(host, root)?)))
        });
    }
    let song = engine_song(host, root, what)?;
    remembered((root, format!("{:?}", song)), || {
        Ok(file(&play(&song, &super::sounds(host, root, &*bank(host, root)?, &song)?)))
    })
}

/// The bytes of a file the interface sends as text.
pub fn given(text: &str) -> Result<Vec<u8>> {
    let data = text.rsplit_once("base64,").map_or(text, |(_, data)| data).trim();
    base64::engine::general_purpose::STANDARD.decode(data).map_err(|e| ForgeError::new("sound_wav", e.to_string()))
}

// ---------------------------------------------------------------- the person's songs

/// A song before it is saved.
#[derive(Debug, Clone, Serialize)]
pub struct Tried {
    pub song: Tune,
    /// Where the file itself says it repeats.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub marks: Option<Again>,
    pub sound: String,
}

/// What is heard around the place a song goes back, in seconds.
const AROUND: f64 = 6.0;

/// Hears a song as it would be in the game. `seam` is to hear only how its end meets its start again.
pub fn try_song(host: &Host, root: &str, mut tune: Tune, new: Option<&[u8]>, seam: bool) -> Result<Tried> {
    let source = match new {
        Some(new) => own::keep(tune.kind, new)?,
        None => {
            let own = Own::load(host, root)?.unwrap_or_default();
            tune.kind = own.tune(&own::id(tune.slot))?.kind;
            own::source(host, root, &tune)?
        }
    };
    let asked = tune.clone();
    let (ready, marks) = own::work_out(host, root, &mut tune, &source)?;
    let sounds = ready.sounds(host, root)?;
    let sound = remembered((root, serde_json::to_string(&asked)?, &source, seam), || {
        if !seam {
            return Ok(file(&play(&ready.song, &sounds)));
        }
        let mut heard = play_for(tune.made.seconds + AROUND, 1.0, &ready.song, &sounds);
        let from = (tune.made.seconds - AROUND).max(0.0) * mixer::RATE as f64;
        heard.samples.drain(..(from as usize * 2).min(heard.samples.len()));
        Ok(file(&heard))
    })?;
    Ok(Tried { song: tune, marks, sound })
}

/// A song with the constant it is asked for by, and where it is.
#[derive(Debug, Clone, Serialize)]
pub struct Song {
    pub id: String,
    #[serde(flatten)]
    pub tune: Tune,
    pub uses: Vec<Use>,
}

/// Changes what the person has done with the sound, whole or not at all.
fn change<T>(host: &Host, root: &str, what: impl FnOnce(&mut Own) -> Result<T>) -> Result<T> {
    fs::together(host, root, || {
        let mut own = Own::load(host, root)?.unwrap_or_default();
        let out = what(&mut own)?;
        own.save(host, root)?;
        Ok(out)
    })
}

/// Saves a song: a new one, with the file it is made from, or one there is, that keeps its own if there is no other.
pub fn save_song(host: &Host, root: &str, tune: Tune, new: Option<&[u8]>) -> Result<Song> {
    if !available(host, root)? {
        return Err(ForgeError::new("sound_engine", ""));
    }
    change(host, root, |own| {
        let id = own::id(own::put(host, root, own, tune, new)?);
        let tune = own.tune(&id)?.clone();
        Ok(Song { id, tune, uses: Vec::new() })
    })
}

pub fn name_song(host: &Host, root: &str, id: &str, name: &str) -> Result<()> {
    change(host, root, |own| {
        let tune = Tune { name: name.to_string(), ..own.tune(id)?.clone() };
        let name = own::named(&tune, own)?;
        own.songs.iter_mut().filter(|s| s.slot == tune.slot).for_each(|s| s.name = name.clone());
        Ok(())
    })
}

/// Takes a song away. Where it was heard, the game's is again.
pub fn remove_song(host: &Host, root: &str, id: &str) -> Result<()> {
    change(host, root, |own| {
        own::take_away(host, root, own, id)?;
        uses::forget(host, root, own, id)
    })
}

/// They go in the list of music the first ones, as everything that is the person's.
pub(crate) fn choices(host: &Host, root: &str) -> Result<Vec<Choice>> {
    let own = Own::load(host, root)?.unwrap_or_default();
    Ok(own.songs.iter().map(|s| Choice { id: own::id(s.slot), name: s.name.clone(), ..Default::default() }).collect())
}

/// The list of songs of the engine without the ones of the person's.
pub(crate) fn plain(text: &str) -> String {
    without(text, START)
}

// ---------------------------------------------------------------- the cries

/// A cry before it is saved.
#[derive(Debug, Clone, Serialize)]
pub struct Called {
    pub seconds: f64,
    pub sound: String,
}

/// Hears a cry as it would be in the game.
pub fn try_cry(host: &Host, root: &str, from: &calls::From, new: Option<&[u8]>) -> Result<Called> {
    let cry = calls::made(host, root, from, new)?;
    let seconds = cry.data.len() as f64 / (cry.pitch.max(1) as f64 / 1024.0);
    let sound = remembered((&cry.data, cry.pitch), || Ok(file(&bark(cry.clone()))))?;
    Ok(Called { seconds, sound })
}

/// Gives a Pokémon a cry, or the one it came with if there is none to give.
pub fn save_cry(host: &Host, root: &str, species: &str, from: Option<calls::From>, new: Option<&[u8]>) -> Result<()> {
    change(host, root, |own| calls::give(host, root, own, species, from, new))
}

/// Gives a Pokémon back the cry it came with. If it had a recording of the person's, it goes too.
pub fn remove_cry(host: &Host, root: &str, species: &str) -> Result<()> {
    save_cry(host, root, species, None, None)
}

/// One of the person's Pokémon is no longer there.
pub(crate) fn forget(host: &Host, root: &str, species: &str) -> Result<()> {
    let Some(mut own) = Own::load(host, root)?.filter(|o| o.cries.contains_key(species)) else { return Ok(()) };
    calls::drop(host, root, &mut own, species)?;
    own.save(host, root)
}

/// What the entries of the Pokémon have to say again, so that each has its cry.
pub(crate) fn said(host: &Host, root: &str, fits: &mut Fits) -> Result<()> {
    match Own::load(host, root)?.filter(|o| !o.cries.is_empty()) {
        Some(own) => calls::said(host, root, &own, fits),
        None => Ok(()),
    }
}

// ---------------------------------------------------------------- the battles

pub fn save_battle(host: &Host, root: &str, mut battle: Battle) -> Result<()> {
    battle.only_of(&crate::scene::people(host, root)?);
    let songs = files(host, root).text(SONGS)?;
    let known = super::numbers(&songs);
    change(host, root, |own| {
        for (song, _) in battle.each() {
            let good = if song.starts_with(PREFIX) {
                own.tune(song).is_ok()
            } else {
                song.starts_with("MUS_") && known.contains_key(song.as_str())
            };
            if !good {
                return Err(ForgeError::new("sound_none", song.clone()));
            }
        }
        own.battle = battle;
        Ok(())
    })
}

// ---------------------------------------------------------------- all of it

/// A trainer of the person's, to choose what is heard against them.
#[derive(Debug, Clone, Serialize)]
pub struct Rival {
    /// `Map/person`.
    pub key: String,
    pub name: String,
    pub map: String,
}

/// What the game takes and what there is room for, in bytes.
#[derive(Debug, Clone, Serialize)]
pub struct Space {
    pub size: u64,
    /// What it took the last time it was made, with what has changed here since. `None`: it has never been made.
    pub used: Option<u64>,
    /// What the songs and the cries of the person's take of it.
    pub own: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct View {
    /// This engine can have songs and cries of the person's.
    pub available: bool,
    pub songs: Vec<Song>,
    /// Songs there can be.
    pub room: usize,
    /// The Pokémon whose cry is not the one they came with.
    pub cries: BTreeMap<String, Cry>,
    pub battle: Battle,
    pub trainers: Vec<Rival>,
    pub space: Space,
}

pub fn view(host: &Host, root: &str) -> Result<View> {
    let mut own = Own::load(host, root)?.unwrap_or_default();
    let people = crate::scene::people(host, root)?;
    own.battle.only_of(&people);
    let mut uses = if own.songs.is_empty() { BTreeMap::new() } else { uses::uses(host, root, &own, &people)? };
    let song = |tune: &Tune| {
        let id = own::id(tune.slot);
        Song { uses: uses.remove(&id).unwrap_or_default(), id, tune: tune.clone() }
    };
    let rival = |t: crate::trainers::Own| {
        let map = t.key.split('/').next().unwrap_or_default().to_string();
        Rival { map, name: t.fighter.name.clone(), key: t.key }
    };
    Ok(View {
        available: available(host, root)?,
        songs: own.songs.iter().map(song).collect(),
        room: own::SLOTS,
        cries: own.cries.clone(),
        trainers: crate::trainers::own(&people).into_iter().map(rival).collect(),
        space: space(host, root, &own)?,
        battle: own.battle,
    })
}

/// The engine has the lists that Forge adds to, written as it knows them.
pub fn available(host: &Host, root: &str) -> Result<bool> {
    let places = own::PLACES;
    let rels: Vec<&str> = places.iter().map(|p| p.0).collect();
    let _kept = fs::warm(host, root, &rels);
    let f = files(host, root);
    for (rel, line) in places {
        let text = f.maybe(rel)?.unwrap_or_default();
        if !String::from_utf8_lossy(&text).lines().any(|l| l.trim_start().starts_with(line)) {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Puts all of it in the game, or leaves the game as it came. What has never been touched is not even looked at.
pub fn sync(host: &Host, root: &str) -> Result<()> {
    let Some(mut own) = Own::load(host, root)? else { return Ok(()) };
    fs::together(host, root, || {
        let people = crate::scene::people(host, root)?;
        let asked = own.songs.is_empty() && uses::any(host, root, &own, &people)?;
        let there: Vec<String> = own.songs.iter().map(|s| own::id(s.slot)).collect();
        own.battle.only(|s| !s.starts_with(PREFIX) || there.iter().any(|t| t == s));
        let trainers = crate::trainers::own(&people).into_iter().map(|t| (t.key, t.constant)).collect();
        battle::sync(host, root, &own.battle, &trainers)?;
        own::sync(host, root, &own, asked)
    })
}

// ---------------------------------------------------------------- the room there is

/// What the game took the last time it was made, and what was the person's sound of it.
const SPACE: &str = "forge/espacio.json";
const SIZE: u64 = 32 << 20;

#[derive(Serialize, Deserialize)]
struct Measured {
    used: u64,
    own: u64,
}

fn space(host: &Host, root: &str, own: &Own) -> Result<Space> {
    let before: Option<Measured> = files(host, root).own(SPACE)?;
    let now = own.bytes() as u64;
    let used = before.map(|b| (b.used + now).saturating_sub(b.own));
    Ok(Space { size: SIZE, used, own: now })
}

/// `             ROM:    25165824 B        32 MB     75.00%` → what it takes, in bytes.
fn told(line: &str) -> Option<u64> {
    let mut words = line.trim().strip_prefix("ROM:")?.split_whitespace();
    let (much, unit) = (words.next()?.parse::<u64>().ok()?, words.next()?);
    Some(much << ["B", "KB", "MB", "GB"].iter().position(|u| *u == unit)? * 10)
}

/// Keeps what the program that puts the game together says it takes, from the lines of the whole.
pub(crate) fn measured<'a>(host: &Host, root: &str, lines: impl DoubleEndedIterator<Item = &'a String>) -> Result<()> {
    let Some(used) = lines.rev().find_map(|l| told(l)) else { return Ok(()) };
    fs::together(host, root, || {
        let own = Own::load(host, root)?.unwrap_or_default().bytes() as u64;
        files(host, root).write_json(SPACE, &Measured { used, own })
    })
}

#[cfg(test)]
mod tests {
    use super::super::own::Kind;
    use super::super::tests::{tune as notes, Bench};
    use super::*;
    use crate::{cover, place};

    #[test]
    fn reads_what_the_game_takes() {
        assert_eq!(told("             ROM:    25165824 B        32 MB     75.00%"), Some(25_165_824));
        assert_eq!(told("             ROM:       24576 KB        32 MB     75.00%"), Some(24 << 20));
        assert_eq!(told("           EWRAM:      262144 B       256 KB    100.00%"), None);
    }

    #[test]
    fn nothing_is_heard_twice() {
        let mut times = 0;
        for _ in 0..3 {
            let sound = remembered("the same", || {
                times += 1;
                Ok(b"x".to_vec())
            });
            assert_eq!(sound.unwrap(), "data:audio/wav;base64,eA==");
        }
        assert!(remembered("another", || Err(ForgeError::new("sound_none", ""))).is_err());
        assert_eq!(times, 1);
        assert_eq!(given("data:audio/midi;base64,TVRoZA==").unwrap(), b"MThd");
        assert_eq!(given("¡no!").unwrap_err().code, "sound_wav");
    }

    #[test]
    fn a_song_that_goes_leaves_everything_as_it_was() {
        let needed = [
            "src/pokemon.c",
            "src/battle_main.c",
            "src/battle_script_commands.c",
            "data/maps",
            "src/data/region_map",
            "src/map_name_popup.c",
        ];
        let Some(t) = Bench::new("app", &needed) else { return };
        let (host, root) = (&t.host, t.root.as_str());
        sync(host, root).unwrap();
        assert!(!view(host, root).unwrap().songs.iter().any(|_| true) && t.changed().is_empty());

        let scale = notes(&[60, 64, 67, 72].map(|key| (key, 480)), 480);
        let tune = |name: &str| Tune {
            slot: 0,
            name: name.into(),
            kind: Kind::Midi,
            again: Some(Again::default()),
            volume: 100,
            small: false,
            made: Default::default(),
        };
        let tried = try_song(host, root, tune("Mar"), Some(&scale), false).unwrap();
        assert!(tried.sound.len() > 100_000 && tried.song.made.seconds == 2.0);
        let seam = try_song(host, root, tune("Mar"), Some(&scale), true).unwrap();
        assert!(seam.sound != tried.sound);
        assert_eq!(save_song(host, root, tune("Mar"), Some(&scale)).unwrap().id, "MUS_FORGE_1");
        assert_eq!(save_song(host, root, tune("Costa"), Some(&scale)).unwrap().id, "MUS_FORGE_2");
        // the same as was heard before saving it
        assert_eq!(hear(host, root, "MUS_FORGE_1").unwrap(), tried.sound);
        assert_eq!(name_song(host, root, "MUS_FORGE_2", "mar").unwrap_err().code, "sound_name_taken");
        name_song(host, root, "MUS_FORGE_2", "Playa").unwrap();
        let names: Vec<String> = choices(host, root).unwrap().into_iter().map(|c| c.name).collect();
        assert_eq!(names, ["Mar", "Playa"]);

        let song = Some("MUS_FORGE_1".to_string());
        place::save(host, root, "Route101", &place::Change { music: song.clone(), ..Default::default() }).unwrap();
        let title = cover::Cover { music: song.clone(), ..Default::default() };
        files(host, root).write_json(cover::FILE, &title).unwrap();
        let odd = Battle { wild: Some("MUS_NOBODY".into()), ..Default::default() };
        assert_eq!(save_battle(host, root, odd).unwrap_err().code, "sound_none");
        let battle = Battle { wild: song, trainer_win: Some("MUS_CYCLING".into()), ..Default::default() };
        save_battle(host, root, battle).unwrap();
        sync(host, root).unwrap();
        let seen = view(host, root).unwrap();
        let used: Vec<(&str, &str)> = seen.songs[0].uses.iter().map(|u| (u.kind, u.name.as_str())).collect();
        assert_eq!(used, [("cover", ""), ("battle", ""), ("place", "Route101")]);
        assert!(seen.songs[1].uses.is_empty() && seen.available && seen.space.own > 6000);

        remove_song(host, root, "MUS_FORGE_1").unwrap();
        let seen = view(host, root).unwrap();
        assert_eq!((seen.songs.len(), seen.battle.wild.as_ref()), (1, None));
        assert_eq!(seen.battle.trainer_win.as_deref(), Some("MUS_CYCLING"));
        assert_eq!(cover::load(host, root).unwrap().music, None);
        remove_song(host, root, "MUS_FORGE_2").unwrap();
        save_battle(host, root, Battle::default()).unwrap();
        sync(host, root).unwrap();
        let changed = t.changed();
        // that is written its own way, and says the same
        let same = |rel: &str| {
            let read = |b: Vec<u8>| serde_json::from_slice::<serde_json::Value>(&b).unwrap();
            read(t.read(rel).unwrap()) == read(t.original(rel))
        };
        assert!(changed.iter().all(|rel| rel.ends_with(".json") && same(rel)), "{changed:?}");
    }

    /// A trainer of the person's that goes takes the song of their battle along: nobody could take it off afterwards.
    #[test]
    fn a_trainer_that_goes_leaves_no_song_behind() {
        let needed = ["src/pokemon.c", "src/battle_main.c", "src/battle_script_commands.c", "data/maps"];
        let Some(t) = Bench::new("app_people", &needed) else { return };
        let (host, root) = (&t.host, t.root.as_str());
        let scale = notes(&[60, 64, 67, 72].map(|key| (key, 480)), 480);
        let tune = serde_json::json!({"name": "Duelo", "kind": "midi"});
        let song = save_song(host, root, serde_json::from_value(tune).unwrap(), Some(&scale)).unwrap().id;
        let people = |ids: &[&str]| {
            let one = |id: &&str| {
                serde_json::json!({"id": id, "sprite": "", "x": 1, "y": 1, "does": {
                    "kind": "battle", "sight": 0, "intro": "", "defeat": "", "after": "",
                    "fighter": {"name": id.to_uppercase(), "pic": "", "class": "", "team": []},
                }})
            };
            let all = serde_json::json!({"npcs": ids.iter().map(one).collect::<Vec<_>>()});
            files(host, root).write_json("forge/mapas/LittlerootTown.json", &all).unwrap();
        };
        people(&["ana", "luis"]);
        let of = |who: &str| (format!("LittlerootTown/{who}"), song.clone());
        let battle = Battle { people: [of("ana"), of("luis"), of("nadie")].into(), ..Default::default() };
        save_battle(host, root, battle).unwrap();
        let kept = || Own::load(host, root).unwrap().unwrap().battle.people.into_keys().collect::<Vec<_>>();
        // one that is not there is not kept
        assert_eq!(kept(), ["LittlerootTown/ana", "LittlerootTown/luis"]);

        people(&["luis"]);
        let seen = view(host, root).unwrap();
        let used: Vec<(&str, &str)> = seen.songs[0].uses.iter().map(|u| (u.kind, u.name.as_str())).collect();
        assert_eq!(used, [("trainer", "LUIS")]);
        assert_eq!(seen.battle.people.keys().collect::<Vec<_>>(), ["LittlerootTown/luis"]);
        // and the project forgets the one that went the next time it is saved
        save_battle(host, root, seen.battle).unwrap();
        assert_eq!(kept(), ["LittlerootTown/luis"]);
    }
}
