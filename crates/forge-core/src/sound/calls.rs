//! The cry of each Pokémon: the person's own ones and any of the game's, with another one's cry, with one that is
//! higher or lower, or with one the person has brought.
//!
//! The engine asks for a cry by its number and looks it up in two tables, one of them for the cries played backwards.
//! The person's go after all of its own, with room for as many as there can be, and the entry of the Pokémon says
//! which one it has (see [`crate::pokemon::Fits`]). Nothing of the engine's cries is touched.

use super::cry::{self, Change};
use super::own::{Own, BROUGHT, PLAYED, START};
use super::voices::{self, Sample};
use super::{code, files, wav};
use crate::error::{ForgeError, Result};
use crate::fsx as fs;
use crate::host::Host;
use crate::page::{without, Page};
use crate::pokemon::{self, Fits, Part, Reader};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};

/// Cries of the person's there can be in a project.
pub(super) const SLOTS: usize = 128;
pub(super) const NAMES: &str = "include/constants/cries.h";
pub(super) const ROWS: &str = "sound/cry_tables.inc";
/// What the places without a cry have.
const NONE: &str = "Forge_grito_ninguno";

/// Where the cry of a Pokémon comes from.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum From {
    /// The one another Pokémon of the game has in it.
    Other { species: String },
    /// That one, higher or lower and quicker or slower.
    Changed {
        species: String,
        #[serde(flatten)]
        change: Change,
    },
    /// One the person has brought.
    Own,
}

/// The cry the person has given to a Pokémon.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Cry {
    #[serde(flatten)]
    pub from: From,
    /// Its place among the new ones, from 1, if it is not one of the game's.
    #[serde(default)]
    pub(super) slot: usize,
    #[serde(default)]
    pub seconds: f64,
    /// What it takes in the game.
    #[serde(default)]
    pub bytes: usize,
    #[serde(default)]
    samples: usize,
}

impl Cry {
    fn brought(&self) -> String {
        format!("{BROUGHT}/grito_{}.wav", self.slot)
    }

    /// As the songs' ones: a `.bin` of sound is for the engine and for the copies of the project something that the
    /// compiler makes, and whoever goes back to a copy would keep the one there is.
    fn played(&self) -> String {
        format!("{PLAYED}/grito_{}.pcm", self.slot)
    }
}

/// The cry each Pokémon of the game has in the engine, by its constant.
type Engine = HashMap<String, String>;

/// Going over all of them takes a while, and Forge never changes what they say.
static KNOWN: Mutex<Vec<(String, Arc<Engine>)>> = Mutex::new(Vec::new());

fn engine(host: &Host, root: &str) -> Result<Arc<Engine>> {
    if let Some((_, known)) = KNOWN.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|k| k.0 == root) {
        return Ok(known.clone());
    }
    // As they came: what is said of them again asks here for the cries.
    let all = Reader::bare(host, root).everyone()?;
    let cry = |parts: Vec<Part>| parts.iter().rfind(|p| p.name == "cryId").map(|p| p.value().to_string());
    let all: Arc<Engine> = Arc::new(all.into_iter().filter_map(|(id, parts)| Some((id, cry(parts)?))).collect());
    let mut known = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    known.retain(|k| k.0 != root);
    known.push((root.to_string(), all.clone()));
    Ok(all)
}

/// The cry a Pokémon has if nobody gives it another. One of the person's own has the one of the Pokémon it is like.
fn natural(host: &Host, root: &str, own: &Own, species: &str) -> Result<From> {
    let Some(id) = species.strip_prefix(&pokemon::constant("")) else {
        if !engine(host, root)?.contains_key(species) {
            return Err(ForgeError::new("sound_none", species));
        }
        return Ok(From::Other { species: species.to_string() });
    };
    let all = pokemon::load(host, root)?;
    let like = all.into_iter().find(|m| m.id == id).ok_or_else(|| ForgeError::new("sound_none", species))?.base;
    Ok(own.cries.get(&like).map_or(From::Other { species: like }, |c| c.from.clone()))
}

/// The sample of the cry a Pokémon of the game has in the engine.
fn sample_of(host: &Host, root: &str, species: &str) -> Result<Sample> {
    let none = || ForgeError::new("sound_none", species);
    let cry = engine(host, root)?.get(species).cloned().ok_or_else(none)?;
    let label = voices::cries(host, root)?.remove(&cry).ok_or_else(none)?;
    let f = files(host, root);
    let file = voices::samples(&f.text(voices::SAMPLES)?).remove(&label).ok_or_else(none)?;
    // The list has the packed one, that is made from this when the game is.
    let file = format!("{}.wav", file.trim_end_matches(".bin"));
    voices::sample(&f.maybe(&file)?.ok_or_else(none)?)
}

/// The sample that comes of what the person has chosen. `file` is what they have just brought.
pub(super) fn made(host: &Host, root: &str, from: &From, file: Option<&[u8]>) -> Result<Sample> {
    match from {
        From::Other { species } => sample_of(host, root, species),
        From::Changed { species, change } => Ok(cry::changed(&sample_of(host, root, species)?, *change)),
        From::Own => cry::brought(&wav::read(file.ok_or_else(|| ForgeError::new("sound_none", ""))?)?),
    }
}

/// The cry a Pokémon has now in the project.
pub(super) fn now(host: &Host, root: &str, own: &Own, species: &str) -> Result<Sample> {
    let from = |cry: &Cry| -> Result<Sample> {
        let file = if cry.from == From::Own { Some(files(host, root).bytes(&cry.brought())?) } else { None };
        made(host, root, &cry.from, file.as_deref())
    };
    if let Some(cry) = own.cries.get(species) {
        return from(cry);
    }
    match natural(host, root, own, species)? {
        // It is the one of the Pokémon it is like, and that one has it.
        From::Own => {
            let like = pokemon::load(host, root)?.into_iter().find(|m| pokemon::constant(&m.id) == species);
            from(like.and_then(|m| own.cries.get(&m.base)).ok_or_else(|| ForgeError::new("sound_none", species))?)
        }
        other => made(host, root, &other, None),
    }
}

/// Gives a cry to a Pokémon, or its own back.
pub(super) fn give(
    host: &Host,
    root: &str,
    own: &mut Own,
    species: &str,
    from: Option<From>,
    file: Option<&[u8]>,
) -> Result<()> {
    let f = files(host, root);
    // There has to be such a Pokémon, and with a cry.
    let like = natural(host, root, own, species)?;
    let kept = match (&from, own.cries.get(species)) {
        (Some(From::Own), Some(c)) if file.is_none() && c.from == From::Own => Some(f.bytes(&c.brought())?),
        _ => None,
    };
    drop(host, root, own, species)?;
    let Some(mut from) = from else { return Ok(()) };
    if let From::Changed { species, change } = &mut from {
        *change = change.sane();
        if *change == Change::default() {
            from = From::Other { species: species.clone() };
        }
    }
    if from != From::Own && from == like {
        return Ok(());
    }
    let file = file.map(<[u8]>::to_vec).or(kept);
    let sample = made(host, root, &from, file.as_deref())?;
    let seconds = sample.data.len() as f64 / (sample.pitch as f64 / 1024.0);
    let mut cry = Cry { from, slot: 0, seconds, bytes: 0, samples: 0 };
    if !matches!(cry.from, From::Other { .. }) {
        let taken = |n: &usize| own.cries.values().any(|c| c.slot == *n);
        cry.slot =
            (1..=SLOTS).find(|n| !taken(n)).ok_or_else(|| ForgeError::new("sound_cries_full", SLOTS.to_string()))?;
        cry.samples = sample.data.len();
        cry.bytes = cry::room(cry.samples) + 16;
        f.write(&cry.played(), &cry::pack(&sample.data))?;
        if let (From::Own, Some(file)) = (&cry.from, &file) {
            f.write(&cry.brought(), file)?;
        }
    }
    own.cries.insert(species.to_string(), cry);
    Ok(())
}

/// Takes away the cry a Pokémon had been given.
pub(super) fn drop(host: &Host, root: &str, own: &mut Own, species: &str) -> Result<()> {
    let f = files(host, root);
    if let Some(c) = own.cries.remove(species).filter(|c| c.slot > 0) {
        f.retire(&c.played())?;
        if c.from == From::Own {
            f.retire(&c.brought())?;
        }
    }
    Ok(())
}

/// The ones of when they were `.bin`. Another cry's could be in them.
fn leave_old(host: &Host, root: &str) -> Result<()> {
    let f = files(host, root);
    let names = match fs::names(f.path(PLAYED)) {
        Ok(names) => names,
        Err(e) if fs::absent(&e) => return Ok(()),
        Err(e) => return Err(f.bad(format!("{PLAYED}: {e}"))),
    };
    let old = names.iter().filter(|n| n.starts_with("grito_") && n.ends_with(".bin"));
    old.map(|n| f.retire(&format!("{PLAYED}/{n}"))).collect()
}

fn label(slot: usize) -> String {
    format!("Forge_grito_{slot}")
}

/// What the entries of the Pokémon have to say again, so that each asks for the cry it has been given.
pub(super) fn said(host: &Host, root: &str, own: &Own, fits: &mut Fits) -> Result<()> {
    let mine: Vec<String> = pokemon::load(host, root)?.iter().map(|m| pokemon::constant(&m.id)).collect();
    let engine = engine(host, root)?;
    for (species, cry) in &own.cries {
        if species.starts_with(&pokemon::constant("")) && !mine.contains(species) {
            continue;
        }
        let value = match &cry.from {
            From::Other { species } => {
                engine.get(species).ok_or_else(|| ForgeError::new("sound_none", species))?.clone()
            }
            _ => format!("CRY_FORGE_{}", cry.slot),
        };
        fits.entry(species.clone()).or_default().insert("cryId".to_string(), value);
    }
    Ok(())
}

/// The files a project's cries are in, to be read in one go.
pub(super) fn wanted(own: &Own) -> Vec<String> {
    let new = own.cries.values().filter(|c| c.slot > 0).map(Cry::played);
    [NAMES, ROWS].map(String::from).into_iter().chain(new).collect()
}

pub(super) fn any(own: &Own) -> bool {
    own.cries.values().any(|c| c.slot > 0)
}

/// Puts the new cries after the engine's, or its two lists as they came.
pub(super) fn sync(host: &Host, root: &str, own: &Own) -> Result<()> {
    let f = files(host, root);
    let (names, rows) = (without(&f.text(NAMES)?, START), without(&f.text(ROWS)?, START));
    leave_old(host, root)?;
    if !any(own) {
        f.write(NAMES, names.as_bytes())?;
        return f.write(ROWS, rows.as_bytes());
    }
    let mut page = Page::new(NAMES, &names, START, "sound_engine");
    let end = page.find(0, |l| l.starts_with("CRY_COUNT"))?;
    let all: Vec<String> = (1..=SLOTS).map(|n| format!("    CRY_FORGE_{n},")).collect();
    page.put(end, &all);
    f.write(NAMES, page.text().as_bytes())?;

    let mut page = Page::new(ROWS, &rows, START, "sound_engine");
    let last = |page: &Page, word: &str| page.lines.iter().rposition(|l| l.split_whitespace().next() == Some(word));
    for word in ["cry", "cry_reverse"] {
        // After the last one of all, and out of the condition that one is in.
        let at = last(&page, word).ok_or_else(|| f.bad(ROWS))?;
        let at =
            if page.lines.get(at + 1).is_some_and(|l| l.trim_start().starts_with(".endif")) { at + 2 } else { at + 1 };
        let used = |n: usize| own.cries.values().any(|c| c.slot == n);
        let row = |n: usize| format!("\t{word} {}", if used(n) { label(n) } else { NONE.to_string() });
        page.put(at, &(1..=SLOTS).map(row).collect::<Vec<_>>());
    }
    f.write(ROWS, page.text().as_bytes())?;

    for cry in own.cries.values().filter(|c| c.slot > 0) {
        if f.maybe(&cry.played())?.is_none_or(|now| now.len() != cry::room(cry.samples)) {
            let file = if cry.from == From::Own { Some(f.bytes(&cry.brought())?) } else { None };
            f.write(&cry.played(), &cry::pack(&made(host, root, &cry.from, file.as_deref())?.data))?;
        }
    }
    Ok(())
}

/// The samples of the new cries, in the engine's words.
pub(super) fn written(out: &mut String, own: &Own) {
    out.push_str(&format!("\t.global {NONE}\n"));
    code::silence(out, NONE);
    let new: BTreeMap<usize, &Cry> = own.cries.values().filter(|c| c.slot > 0).map(|c| (c.slot, c)).collect();
    for (slot, cry) in new {
        let name = label(slot);
        out.push_str(&format!("\t.global {name}\n"));
        code::sample(out, &name, &cry.played(), (0, cry::room(cry.samples), cry.samples), true);
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::Bench;
    use super::*;

    const NEEDED: [&str; 7] = [
        NAMES,
        "include/config",
        "include/constants",
        "src/data/pokemon/species_info",
        "src/data/pokemon/species_info.h",
        "src/data/graphics/pokemon.h",
        "src/data/pokemon/level_up_learnsets",
    ];

    fn voice(seconds: f64) -> Vec<u8> {
        whistle(seconds, 500.0)
    }

    fn whistle(seconds: f64, turns: f64) -> Vec<u8> {
        let turn = |n: usize| ((n as f64 / 22050.0 * turns * std::f64::consts::TAU).sin() * 12000.0) as i16;
        wav::mono(22050, &(0..(22050.0 * seconds) as usize).map(turn).collect::<Vec<_>>())
    }

    #[test]
    fn every_pokemon_of_the_real_game_has_its_cry() {
        let Some((host, root)) = super::super::tests::engine() else { return };
        let all = engine(&host, &root).unwrap();
        let known = voices::cries(&host, &root).unwrap();
        assert_eq!((all["SPECIES_PIKACHU"].as_str(), known["CRY_PIKACHU"].as_str()), ("CRY_PIKACHU", "Cry_Pikachu"));
        let data = crate::gamedata::load(&host, &root).unwrap();
        for c in &data.species {
            let cry = all.get(&c.id).unwrap_or_else(|| panic!("{} no dice su grito", c.id));
            assert!(known.contains_key(cry), "{}: {cry}", c.id);
        }
        // from the first one to the last, the sample that is played is the one of the list
        for species in ["SPECIES_BULBASAUR", "SPECIES_PECHARUNT"] {
            assert!(sample_of(&host, &root, species).unwrap().data.len() > 2000);
        }
    }

    /// What was learnt of the engine is kept while the program is open: the next day it has to be learnt again, with
    /// the cries already given.
    #[test]
    fn the_cries_are_there_the_next_day() {
        let Some(t) = Bench::new("calls_next", &NEEDED) else { return };
        let (host, root) = (&t.host, t.root.as_str());
        let mut own = Own::default();
        let abra = From::Other { species: "SPECIES_ABRA".into() };
        fs::together(host, root, || {
            give(host, root, &mut own, "SPECIES_EEVEE", Some(abra), None)?;
            own.save(host, root)
        })
        .unwrap();
        KNOWN.lock().unwrap().clear();
        let entry = Reader::new(host, root).unwrap().entry("SPECIES_EEVEE").unwrap();
        assert_eq!(entry.iter().find(|p| p.name == "cryId").unwrap().value(), "CRY_ABRA");
        assert_eq!(engine(host, root).unwrap()["SPECIES_EEVEE"], "CRY_EEVEE");
    }

    /// Two recordings that are cut to the same length: going back to a copy with the first one brings it back to the
    /// game too, also in a project where the game had already stayed with the second.
    #[test]
    fn going_back_to_a_copy_brings_back_the_cry_of_the_game() {
        let Some(t) = Bench::new("calls_back", &[&NEEDED[..], &[".gitignore"]].concat()) else { return };
        let (host, root) = (&t.host, t.root.as_str());
        let put = |turns: f64| {
            let own = fs::together(host, root, || {
                let mut own = Own::load(host, root)?.unwrap_or_default();
                give(host, root, &mut own, "SPECIES_MEW", Some(From::Own), Some(&whistle(3.0, turns)))?;
                own.save(host, root)?;
                super::super::own::sync(host, root, &own, false)
            });
            own.unwrap();
            t.read("sound/forge/grito_1.pcm").unwrap()
        };
        let again = || {
            let own = Own::load(host, root).unwrap().unwrap();
            fs::together(host, root, || super::super::own::sync(host, root, &own, false)).unwrap();
            t.read("sound/forge/grito_1.pcm").unwrap()
        };
        let first = put(500.0);
        let copy = crate::copies::save(host, root, "Con el primero").unwrap();
        let second = put(900.0);
        assert!(first.len() == second.len() && first != second);
        crate::copies::go_back(host, root, &copy.id).unwrap();
        assert!(again() == first);

        // One of before, that had the second one where nobody would look at it again.
        let dir = std::path::Path::new(root).join("sound/forge");
        std::fs::remove_file(dir.join("grito_1.pcm")).unwrap();
        std::fs::write(dir.join("grito_1.bin"), &second).unwrap();
        assert!(again() == first);
        assert!(!dir.join("grito_1.bin").exists());
    }

    /// The recording of the person's is only in the project: before it goes there is a copy with it.
    #[test]
    fn a_recording_that_is_taken_away_can_be_brought_back() {
        let Some(t) = Bench::new("calls_away", &[&NEEDED[..], &[".gitignore"]].concat()) else { return };
        let (host, root) = (&t.host, t.root.as_str());
        let recording = voice(1.0);
        super::super::app::save_cry(host, root, "SPECIES_MEW", Some(From::Own), Some(&recording)).unwrap();
        let copy = crate::copies::before(host, root, "sonido_grito_quitar").unwrap().unwrap();
        super::super::app::remove_cry(host, root, "SPECIES_MEW").unwrap();
        assert!(t.read("forge/sonido/grito_1.wav").is_none());
        crate::copies::go_back(host, root, &copy.id).unwrap();
        assert!(t.read("forge/sonido/grito_1.wav").unwrap() == recording);
    }

    #[test]
    fn a_pokemon_gets_another_cry_and_then_its_own_back() {
        let Some(t) = Bench::new("calls", &NEEDED) else { return };
        let (host, root) = (&t.host, t.root.as_str());
        let mut own = Own::default();
        let mut set = |species: &str, from: Option<From>, file: Option<&[u8]>| {
            fs::together(host, root, || give(host, root, &mut own, species, from, file)).map_err(|e| e.code)?;
            Ok::<_, &str>(own.clone())
        };
        let other = |s: &str| Some(From::Other { species: s.into() });
        let change = Change { pitch: 130, speed: 80 };
        let odd = Some(From::Changed { species: "SPECIES_PIKACHU".into(), change });
        assert_eq!(set("SPECIES_NOBODY", Some(From::Own), Some(&voice(1.0))), Err("sound_none"));
        assert_eq!(set("SPECIES_EEVEE", Some(From::Own), None), Err("sound_none"));
        set("SPECIES_EEVEE", other("SPECIES_ABRA"), None).unwrap();
        set("SPECIES_ZUBAT", odd, None).unwrap();
        // the same one as it had is not another
        let own = set("SPECIES_ABRA", other("SPECIES_ABRA"), None).unwrap();
        assert_eq!(own.cries.keys().collect::<Vec<_>>(), ["SPECIES_EEVEE", "SPECIES_ZUBAT"]);
        let own = set("SPECIES_MEW", Some(From::Own), Some(&voice(3.0))).unwrap();
        assert_eq!((own.cries["SPECIES_ZUBAT"].slot, own.cries["SPECIES_MEW"].slot), (1, 2));
        assert!((own.cries["SPECIES_MEW"].seconds - cry::LONGEST).abs() < 0.01);

        let mut fits = Fits::new();
        said(host, root, &own, &mut fits).unwrap();
        let of = |species: &str| fits[species]["cryId"].as_str();
        assert_eq!(
            [of("SPECIES_EEVEE"), of("SPECIES_ZUBAT"), of("SPECIES_MEW")],
            ["CRY_ABRA", "CRY_FORGE_1", "CRY_FORGE_2"]
        );

        super::super::own::sync(host, root, &own, false).unwrap();
        // each name is at the same height in the list of names and in both of the samples
        let names = without(&t.text(NAMES), START);
        let first = voices::cries(host, root).unwrap().len();
        assert_eq!(
            names.lines().filter(|l| l.trim().starts_with("CRY_") && l.trim().ends_with(',')).count(),
            first + 2
        );
        let text = t.text(ROWS);
        for (word, table) in ["cry", "cry_reverse"].iter().zip(text.split("gCryTable_Reverse::")) {
            let rows: Vec<&str> = table.lines().filter_map(|l| l.trim().strip_prefix(&format!("{word} "))).collect();
            assert_eq!(rows.len(), first + SLOTS, "{word}");
            assert_eq!(rows[first..first + 3], ["Forge_grito_1", "Forge_grito_2", NONE]);
            // in the condition of all the cries, and out of the one of the last Pokémon
            let after = table.split(START).nth(1).unwrap().split(crate::page::END).nth(1).unwrap();
            assert_eq!(after.lines().filter(|l| l.starts_with(".endif")).count(), 1, "{after}");
        }
        let code = t.text("data/forge_sonido.s");
        let size = t.read("sound/forge/grito_2.pcm").unwrap().len();
        assert!(code.contains(&format!("\t.incbin \"sound/forge/grito_2.pcm\",0,{size}\n")), "{code}");

        // what is heard is what goes in the game
        let zubat = now(host, root, &own, "SPECIES_ZUBAT").unwrap();
        assert_eq!(cry::pack(&zubat.data), t.read("sound/forge/grito_1.pcm").unwrap());
        assert!(
            now(host, root, &own, "SPECIES_EEVEE").unwrap().data == sample_of(host, root, "SPECIES_ABRA").unwrap().data
        );

        set("SPECIES_ZUBAT", None, None).unwrap();
        set("SPECIES_EEVEE", other("SPECIES_EEVEE"), None).unwrap();
        // one that is brought stays when it is saved again without bringing it
        assert_eq!(set("SPECIES_MEW", Some(From::Own), None).unwrap().cries["SPECIES_MEW"].slot, 1);
        let own = set("SPECIES_MEW", None, None).unwrap();
        assert!(own.cries.is_empty());
        fs::together(host, root, || super::super::own::sync(host, root, &own, false)).unwrap();
        assert!(t.changed().is_empty(), "{:?}", t.changed());
    }
}
