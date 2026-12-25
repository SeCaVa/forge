//! «Música y sonidos», from one end to the other: songs out of a MIDI file and out of recordings, cries, and what
//! sounds in the battles. Everything that is heard is made here, note by note.
//!
//! [`poner`] does it with the functions of the app, [`comprobar`] looks for it in the game that came out and
//! [`quitar`] takes it all back.

use forge_core::host::Host;
use forge_core::place::{self, Change};
use forge_core::project::{Game, Project};
use forge_core::sound::{self, Battle, CryFrom};
use forge_core::{cover, gamedata};
use serde_json::json;
use std::collections::{BTreeMap, HashMap};
use std::f64::consts::TAU;
use std::hash::{DefaultHasher, Hash, Hasher};

type Check = Result<(), String>;

/// The song of the MIDI file: its notes, and the first of the ones that repeat.
const MELODY: [u8; 12] = [60, 64, 67, 72, 71, 67, 64, 62, 65, 69, 74, 72];
const AGAIN: usize = 4;
/// The recordings, by how many times a second they go up and down, and how long they are.
const WHOLE: (f64, f64) = (440.0, 3.0);
const HALF: (f64, f64) = (330.0, 4.0);
/// The cry the person brings.
const CRY: (f64, f64) = (700.0, 0.6);

const PIKACHU: (&str, usize) = ("SPECIES_PIKACHU", 25);
const CHARMANDER: (&str, usize) = ("SPECIES_CHARMANDER", 4);
const ABRA: (&str, usize) = ("SPECIES_ABRA", 63);
const ONIX: (&str, usize) = ("SPECIES_ONIX", 95);

fn town(game: Game) -> &'static str {
    match game {
        Game::Emerald => "LittlerootTown",
        Game::Firered => "PalletTown_Frlg",
    }
}

fn named<T, E: std::fmt::Display>(r: Result<T, E>, what: &str) -> Result<T, String> {
    r.map_err(|e| format!("{what}: {e}"))
}

/// A sound file with one note, 16 bits and two channels, as many programs write it.
fn recording((turns, seconds): (f64, f64)) -> Vec<u8> {
    const RATE: u32 = 32000;
    let body: Vec<u8> = (0..(RATE as f64 * seconds) as usize)
        .flat_map(|n| {
            let v = ((n as f64 / RATE as f64 * turns * TAU).sin() * 12000.0) as i16;
            [v.to_le_bytes(), v.to_le_bytes()].concat()
        })
        .collect();
    let mut out = b"RIFF".to_vec();
    out.extend((36 + body.len() as u32).to_le_bytes());
    out.extend(b"WAVEfmt \x10\0\0\0\x01\0\x02\0");
    out.extend(RATE.to_le_bytes());
    out.extend((RATE * 4).to_le_bytes());
    out.extend(b"\x04\0\x10\0data");
    out.extend((body.len() as u32).to_le_bytes());
    out.extend(body);
    out
}

/// A MIDI file: a piano with the melody, a bass, a drum, and where it repeats written in it.
fn midi() -> Vec<u8> {
    const BEAT: u8 = 96;
    let mark = |text: &str| [&[0, 0xFF, 6, text.len() as u8][..], text.as_bytes()].concat();
    let mut tracks = vec![vec![0, 0xFF, 0x51, 3, 0x07, 0xA1, 0x20]];
    for (chan, voice) in [(0u8, 0u8), (1, 33), (9, 0)] {
        let mut t = vec![0, 0xC0 | chan, voice, 0, 0xB0 | chan, 7, 100];
        for (n, key) in MELODY.iter().enumerate() {
            if chan == 0 && n == AGAIN {
                t.extend(mark("["));
            }
            let key = [*key, 36 + key % 12, 36][(chan as usize).min(2)];
            t.extend([0, 0x90 | chan, key, 100, BEAT, 0x80 | chan, key, 0]);
        }
        if chan == 0 {
            t.extend(mark("]"));
        }
        tracks.push(t);
    }
    let mut out = b"MThd\0\0\0\x06\0\x01".to_vec();
    out.extend([0, tracks.len() as u8, 0, BEAT]);
    for mut t in tracks {
        t.extend([0, 0xFF, 0x2F, 0]);
        out.extend(b"MTrk");
        out.extend((t.len() as u32).to_be_bytes());
        out.extend(t);
    }
    out
}

/// Something that is heard: a sound file of more than nothing.
fn heard(sound: &str, what: &str) -> Check {
    let bytes = named(sound::given(sound), what)?;
    if !bytes.starts_with(b"RIFF") || bytes.len() < 4000 || bytes[44..].iter().all(|b| *b == bytes[44]) {
        return Err(format!("{what}: no se oye nada"));
    }
    Ok(())
}

/// Brings a song as the app does, hearing it first, and gives its constant.
fn bring(host: &Host, root: &str, mut song: serde_json::Value, file: &[u8]) -> Result<String, String> {
    let name = song["name"].as_str().unwrap_or_default().to_string();
    let tune = |v: &serde_json::Value| named(serde_json::from_value(v.clone()), &name);
    let first = named(sound::try_song(host, root, tune(&song)?, Some(file), false), &name)?;
    heard(&first.sound, &name)?;
    if let Some(marks) = first.marks {
        song["again"] = json!(marks);
    }
    let saved = named(sound::save_song(host, root, tune(&song)?, Some(file)), &name)?;
    heard(&named(sound::hear(host, root, &saved.id), &name)?, &name)?;
    println!(
        "  · {name}: {:.1} s, {} bytes, se repite: {:?}",
        saved.tune.made.seconds, saved.tune.made.bytes, saved.tune.again
    );
    Ok(saved.id)
}

/// Three songs, three cries, a place and the title screen with a song of their own and other music in the battles.
pub fn poner(host: &Host, project: &Project) -> Check {
    let root = project.root.as_str();
    let audio = |name: &str, small: bool| json!({"name": name, "kind": "audio", "volume": 100, "small": small});
    let march = bring(host, root, json!({"name": "Marcha de prueba", "kind": "midi"}), &midi())?;
    let whole = bring(host, root, audio("Grabación entera", false), &recording(WHOLE))?;
    let mut half = audio("Otra", true);
    half["again"] = json!({"from": 1.0});
    let half = bring(host, root, half, &recording(HALF))?;
    named(sound::name_song(host, root, &half, "Grabación a la mitad"), "cambiar el nombre")?;
    let gone = bring(host, root, audio("La que sobra", true), &recording(CRY))?;
    named(sound::remove_song(host, root, &gone), "quitar una canción")?;

    let data = named(gamedata::load(host, root), "datos del juego")?;
    let first: Vec<&str> = data.music.iter().take(3).map(|m| m.name.as_str()).collect();
    if first != ["Marcha de prueba", "Grabación entera", "Grabación a la mitad"] {
        return Err(format!("las canciones propias no salen las primeras: {first:?}"));
    }

    let cry = |from| named(serde_json::from_value::<CryFrom>(from), "grito");
    let mine = cry(json!({"kind": "own"}))?;
    let changed = cry(json!({"kind": "changed", "species": CHARMANDER.0, "pitch": 70, "speed": 85}))?;
    let other = cry(json!({"kind": "other", "species": ONIX.0}))?;
    let given = [(PIKACHU.0, mine.clone(), Some(recording(CRY))), (CHARMANDER.0, changed, None), (ABRA.0, other, None)];
    for (who, from, file) in given {
        heard(&named(sound::try_cry(host, root, &from, file.as_deref()), who)?.sound, who)?;
        named(sound::save_cry(host, root, who, Some(from), file.as_deref()), who)?;
        heard(&named(sound::hear(host, root, who), who)?, who)?;
    }
    // And one of the person's own Pokémon, where there is one.
    if let Some(own) = data.species.iter().find(|s| s.id.starts_with("SPECIES_FORGE_")) {
        named(sound::save_cry(host, root, &own.id, Some(mine), Some(&recording(HALF))), &own.name)?;
        println!("  · {} grita con una grabación", own.name);
    }

    let view = named(sound::view(host, root), "música y sonidos")?;
    let mut battle = Battle {
        wild: Some(march.clone()),
        trainer: Some(half.clone()),
        leader: Some(whole.clone()),
        wild_win: Some(half.clone()),
        // The engine's own of the leaders, that get another at the same time.
        trainer_win: Some("MUS_VICTORY_GYM_LEADER".into()),
        leader_win: Some(march.clone()),
        ..Default::default()
    };
    if let Some(who) = view.trainers.first() {
        battle.people.insert(who.key.clone(), whole.clone());
        println!("  · {} tiene su propia música", who.name);
    }
    named(sound::save_battle(host, root, battle), "la música de los combates")?;

    let there = Change { music: Some(march.clone()), ..Default::default() };
    named(place::save(host, root, town(project.manifest.game), &there), "la música de un lugar")?;
    let mut title = named(cover::view(host, project), "portada")?.settings;
    title.music = Some(whole);
    named(cover::save(host, project, &title, Default::default()), "la música de la portada")?;

    let view = named(sound::view(host, root), "música y sonidos")?;
    let of = |id: &str| -> Vec<&str> {
        view.songs.iter().filter(|s| s.id == id).flat_map(|s| &s.uses).map(|u| u.kind).collect()
    };
    let uses = of(&march);
    if !["place", "battle"].iter().all(|k| uses.contains(k)) {
        return Err(format!("no se sabe dónde suena la marcha: {uses:?}"));
    }
    println!("  · la marcha suena en {uses:?}; en el juego, {} bytes nuevos", view.space.own);
    Ok(())
}

/// Takes everything back, by the same way as the person.
pub fn quitar(host: &Host, project: &Project) -> Check {
    let root = project.root.as_str();
    let view = named(sound::view(host, root), "música y sonidos")?;
    for who in view.cries.keys() {
        named(sound::save_cry(host, root, who, None, None), who)?;
    }
    // The songs go without leaving first the places they are heard in: those go back by themselves.
    for song in &view.songs {
        named(sound::remove_song(host, root, &song.id), &song.tune.name)?;
    }
    let view = named(sound::view(host, root), "música y sonidos")?;
    if view.battle.wild.is_some() || view.battle.leader.is_some() || !view.battle.people.is_empty() {
        return Err(format!("en los combates sigue una canción que ya no está: {:?}", view.battle));
    }
    if named(cover::view(host, project), "portada")?.settings.music.is_some() {
        return Err("en la portada sigue una canción que ya no está".into());
    }
    named(sound::save_battle(host, root, Battle::default()), "la música de los combates")
}

/// What is not as the engine has it, outside of the project's own folder, and what each of those files has in it.
pub fn estado(host: &Host, project: &Project) -> Result<BTreeMap<String, u64>, String> {
    let git =
        ["-C", project.root.as_str(), "-c", "core.quotepath=off", "status", "--porcelain", "--untracked-files=all"];
    let out = named(host.command("git", &git, None).output(), "git status")?;
    if !out.status.success() {
        return Err(format!("git status: {}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let files = text.lines().filter_map(|l| l.get(3..)).filter(|f| !f.starts_with("forge/"));
    let inside = |file: &str| {
        let mut sum = DefaultHasher::new();
        std::fs::read(host.file(&project.root, file)).ok().hash(&mut sum);
        sum.finish()
    };
    Ok(files.map(|f| (f.to_string(), inside(f))).collect())
}

// ---------------------------------------------------------------- inside the game that came out

/// The compiled game and where its things are.
struct Rom<'a> {
    bytes: &'a [u8],
    names: BTreeMap<&'a str, usize>,
}

impl<'a> Rom<'a> {
    /// `simbolos` is the `.map` of the linker, or what `nm` says: a line has a place and, at its end, a name.
    fn new(bytes: &'a [u8], simbolos: &'a str) -> Rom<'a> {
        let line = |l: &'a str| {
            let words: Vec<&str> = l.split_whitespace().collect();
            let at = usize::from_str_radix(words.first()?.trim_start_matches("0x"), 16).ok()?;
            Some((*words.last()?, at)).filter(|_| words.len() == 2 || words.len() == 3)
        };
        let names = simbolos.lines().filter_map(line).filter_map(|(name, at)| Some((name, Rom::place(at)?)));
        Rom { bytes, names: names.collect() }
    }

    /// Where in the file something is, by where the console sees it.
    fn place(at: usize) -> Option<usize> {
        (0x0800_0000..0x0A00_0000).contains(&at).then(|| at - 0x0800_0000)
    }

    fn at(&self, name: &str) -> Result<usize, String> {
        self.names.get(name).copied().ok_or_else(|| format!("en el juego no está {name}"))
    }

    fn byte(&self, at: usize) -> u8 {
        self.bytes.get(at).copied().unwrap_or(0)
    }

    fn half(&self, at: usize) -> u16 {
        u16::from_le_bytes([self.byte(at), self.byte(at + 1)])
    }

    fn word(&self, at: usize) -> usize {
        self.half(at) as usize | (self.half(at + 2) as usize) << 16
    }

    fn points(&self, at: usize) -> Option<usize> {
        Rom::place(self.word(at)).filter(|p| *p < self.bytes.len())
    }

    /// The samples of a sound, from its heading.
    fn sample(&self, at: usize) -> Vec<i8> {
        const STEPS: [i8; 16] = [0, 1, 4, 9, 16, 25, 36, 49, -64, -49, -36, -25, -16, -9, -4, -1];
        let count = self.word(at + 12).min(1 << 21);
        let from = at + 16;
        if self.byte(at) == 0 {
            return (0..count).map(|n| self.byte(from + n) as i8).collect();
        }
        // Blocks of 64 in 33 bytes: the first one whole, and half a byte for what each of the others adds to it.
        let mut now = 0i8;
        (0..count)
            .map(|n| {
                let (block, k) = (from + n / 64 * 33, n % 64);
                let two = self.byte(block + 1 + k / 2);
                now = match k {
                    0 => self.byte(block) as i8,
                    _ => now.wrapping_add(STEPS[(if k % 2 == 1 { two & 15 } else { two >> 4 }) as usize]),
                };
                now
            })
            .collect()
    }

    /// The rows of a table that point to something, by their number.
    fn rows(&self, table: &str, size: usize, off: usize, what: &str) -> Result<Vec<usize>, String> {
        let (table, what) = (self.at(table)?, self.at(what)?);
        let rows = (0..4096).map(|n| (n, self.points(table + n * size + off)));
        Ok(rows.filter(|(_, p)| *p == Some(what)).map(|(n, _)| n).collect())
    }

    /// Where what is known of a map begins. It has no name in the game: it is the one that points to who is in the map.
    fn map(&self, name: &str) -> Result<usize, String> {
        let who = self.at(&format!("{name}_MapEvents"))?;
        let mut places = (0..self.bytes.len()).step_by(4);
        places.find(|at| self.points(at + 4) == Some(who)).ok_or_else(|| format!("en el juego no está el mapa {name}"))
    }

    fn slots<'b>(&'b self, prefix: &'b str) -> impl Iterator<Item = &'a str> + 'b {
        self.names.keys().copied().filter(move |n| {
            n.strip_prefix(prefix).is_some_and(|rest| !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()))
        })
    }

    /// What there is in a function: whether it can say this number. A small one goes in the order itself, alone or
    /// doubled some times, and any other one in a word after the function; or out of one of those, adding a little.
    fn says(&self, from: usize, number: usize) -> bool {
        let end = self.names.values().filter(|at| **at > from).min().copied().unwrap_or(from).min(from + 4096);
        let orders: Vec<u16> = (from..end).step_by(2).map(|at| self.half(at)).collect();
        let words = (from..end).step_by(4).map(|at| self.word(at));
        let mut known: Vec<usize> = words.collect();
        let small = |o: u16| (o >> 11 == 0b00100).then_some((o & 0xFF) as usize);
        for n in orders.iter().filter_map(|o| small(*o)) {
            let turns = orders.iter().filter(|o| *o >> 11 == 0).map(|o| (*o >> 6 & 31) as usize);
            known.extend(turns.filter(|by| *by < 16).map(|by| n << by));
            known.push(n);
        }
        let added = |o: &u16| match o >> 9 {
            0b0001110 => Some((o >> 6 & 7) as usize),
            _ if o >> 11 == 0b00110 => Some((o & 0xFF) as usize),
            _ => None,
        };
        let more: Vec<usize> = orders.iter().filter_map(added).chain([0]).collect();
        known.iter().any(|n| more.iter().any(|m| n + m == number))
    }
}

/// A track as the engine reads it: its notes, the instrument of each and which of them it goes back to.
#[derive(Default)]
struct Track {
    notes: Vec<u8>,
    voices: Vec<usize>,
    again: Option<usize>,
}

fn track(rom: &Rom, start: usize) -> Result<Track, String> {
    let mut t = Track::default();
    let (mut at, mut voice, mut seen) = (start, 0, HashMap::new());
    for _ in 0..100_000 {
        seen.insert(at, t.notes.len());
        let b = rom.byte(at);
        at += match b {
            0xB1 => return Ok(t),
            0xB2 => {
                t.again = rom.points(at + 1).and_then(|p| seen.get(&p)).copied();
                return Ok(t);
            }
            0xBD => {
                voice = rom.byte(at + 1) as usize;
                2
            }
            0xBA..=0xC8 | 0xCE => 2,
            0xCF..=0xFF => {
                t.notes.push(rom.byte(at + 1));
                t.voices.push(voice);
                3
            }
            _ => 1,
        };
    }
    Err("una pista de una canción no se acaba".into())
}

/// Times a second it goes up and down. What is nearly nothing is not counted.
fn turns(sound: &[i8], rate: f64) -> f64 {
    let loudest = sound.iter().map(|s| s.unsigned_abs()).max().unwrap_or(0) / 4;
    let sides: Vec<bool> = sound.iter().filter(|s| s.unsigned_abs() > loudest).map(|s| *s > 0).collect();
    sides.windows(2).filter(|w| w[0] != w[1]).count() as f64 / 2.0 / (sound.len().max(1) as f64 / rate)
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < b * 0.03
}

/// The samples of a recording that is a song, all its pieces one after the other, and the times a second they go.
fn recorded(rom: &Rom, song: usize) -> Result<(Vec<i8>, f64, Option<usize>), String> {
    let voices = rom.points(song + 4).ok_or("una canción no tiene instrumentos")?;
    let t = track(rom, rom.points(song + 8).ok_or("una canción no tiene notas")?)?;
    let (mut out, mut rate, mut back) = (Vec::new(), 0.0, None);
    // Each instrument it asks for is a list of pieces of the recording, one for each key.
    for (n, (key, list)) in t.notes.iter().zip(&t.voices).enumerate() {
        let drums = rom.points(voices + list * 12 + 4).ok_or("falta una lista de trozos")?;
        let piece = rom.points(drums + *key as usize * 12 + 4).ok_or("falta un trozo de una grabación")?;
        if t.again == Some(n) {
            back = Some(out.len());
        }
        rate = rom.word(piece + 4) as f64 / 1024.0;
        out.extend(rom.sample(piece));
    }
    Ok((out, rate, back))
}

/// Looks in the game that was made for everything [`poner`] put in it. `simbolos`: the text of its `.map`, or what
/// `arm-none-eabi-nm` says of its `.elf`.
pub fn comprobar(rom: &[u8], simbolos: &str) -> Check {
    let rom = Rom::new(rom, simbolos);
    // The songs, by what they have inside, and the number the game asks for each with.
    let (mut march, mut whole, mut half) = (None, None, None);
    let songs: Vec<&str> = rom.slots("forge_mus_").collect();
    for name in &songs {
        let song = rom.at(name)?;
        let number = *rom.rows("gSongTable", 8, 0, name)?.first().ok_or(format!("{name} no está en la lista"))?;
        let starts = (0..rom.byte(song) as usize).filter_map(|n| rom.points(song + 8 + n * 4));
        let tracks = starts.map(|at| track(&rom, at)).collect::<Result<Vec<_>, _>>()?;
        if tracks.len() == 3 && tracks.iter().any(|t| t.notes == MELODY && t.again == Some(AGAIN)) {
            march = Some(number);
        } else if tracks.len() == 1 {
            let (sound, rate, back) = recorded(&rom, song)?;
            let (seconds, turns) = (sound.len() as f64 / rate, turns(&sound, rate));
            println!("  · {name}: {seconds:.2} s a {rate:.0}, {turns:.0} vueltas por segundo, vuelve a {back:?}");
            if near(turns, WHOLE.0) && near(seconds, WHOLE.1) && back.is_none() {
                whole = Some(number);
            } else if near(turns, HALF.0) && near(seconds, HALF.1) && back.is_some_and(|b| near(b as f64 / rate, 1.0)) {
                half = Some(number);
            }
        }
    }
    let there =
        |what: &str, song: Option<usize>| song.ok_or(format!("en el juego no está la {what} (canciones: {songs:?})"));
    let march = there("marcha", march)?;
    let whole = there("grabación entera", whole)?;
    let half = there("grabación a la mitad", half)?;
    println!("  · las canciones son la {march}, la {whole} y la {half} del juego");

    // The cries, in the two lists the engine has.
    let (mut mine, mut new) = (None, Vec::new());
    for name in rom.slots("Forge_grito_") {
        let number = *rom.rows("gCryTable", 12, 4, name)?.first().ok_or(format!("{name} no está en la lista"))?;
        if !rom.rows("gCryTable_Reverse", 12, 4, name)?.contains(&number) {
            return Err(format!("{name} no está en la lista de los gritos al revés"));
        }
        let at = rom.at(name)?;
        let (sound, rate) = (rom.sample(at), rom.word(at + 4) as f64 / 1024.0);
        let (seconds, turns) = (sound.len() as f64 / rate, turns(&sound, rate));
        println!("  · {name}: el grito {}, {seconds:.2} s, {turns:.0} vueltas por segundo", number + 1);
        if near(turns, CRY.0) && near(seconds, CRY.1) {
            mine = Some(number + 1);
        }
        new.push(number + 1);
    }
    let mine = mine.ok_or("en el juego no está el grito que se trajo")?;
    // Each Pokémon has its own among what is known of it: wherever that is, all three have to fit. The first of the
    // list is the number one, because zero is no cry.
    let known = rom.at("gSpeciesInfo")?;
    let cry = |size: usize, off: usize, who: usize| rom.half(known + who * size + off) as usize;
    let fits = |size: usize, off: usize| {
        cry(size, off, PIKACHU.1) == mine
            && cry(size, off, CHARMANDER.1) != mine
            && new.contains(&cry(size, off, CHARMANDER.1))
            && cry(size, off, ABRA.1) == cry(size, off, ONIX.1)
            && cry(size, off, ABRA.1) != 0
    };
    // The number is one of the fields that share a word with others: it may begin in any byte.
    let place = (64..=512).step_by(4).flat_map(|size| (0..size - 1).map(move |off| (size, off)));
    let (size, off) =
        place.into_iter().find(|(s, o)| fits(*s, *o)).ok_or("los Pokémon no gritan como se les ha dicho")?;
    println!("  · Pikachu, Charmander y Abra tienen el grito que se les dio ({off} de {size})");

    // The battles and the place.
    let asked = rom.at("GetBattleBGM")?;
    for (what, song) in [("los salvajes", march), ("los entrenadores", half), ("los líderes", whole)] {
        if !rom.says(asked, song) {
            return Err(format!("contra {what} no suena la canción {song}"));
        }
    }
    // The engine's function that starts the title screen, in one game and in the other.
    let titles = ["CB2_InitTitleScreen", "CB2_InitTitleScreenFrlg"];
    if !titles.iter().any(|name| rom.at(name).is_ok_and(|at| rom.says(at, whole))) {
        return Err(format!("en la portada no suena la canción {whole}"));
    }
    let towns = [Game::Emerald, Game::Firered].map(town);
    if !towns.iter().any(|name| rom.map(name).is_ok_and(|at| rom.half(at + 16) as usize == march)) {
        return Err(format!("en {towns:?} no suena la marcha"));
    }
    println!("  · en los combates, en el pueblo y en la portada suena lo que se eligió");
    Ok(())
}
