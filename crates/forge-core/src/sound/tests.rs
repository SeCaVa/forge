use super::midi::{Do, Event, Midi, What};
use super::*;

/// The engine's folder the tests are run with, if there is one.
pub(super) fn engine() -> Option<(Host, String)> {
    Some((Host::Native, std::env::var("FORGE_TEST_DECOMP").ok()?))
}

/// A project with what the sound of the real game needs, to write in it. It goes away with the test.
pub(super) struct Bench {
    pub host: Host,
    pub root: String,
    from: std::path::PathBuf,
}

impl Bench {
    pub(super) fn new(name: &str, more: &[&str]) -> Option<Bench> {
        let (host, from) = engine()?;
        let from = std::path::PathBuf::from(from);
        let dir = std::env::temp_dir().join(format!("forge-sound-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for rel in [SONGS, TABLE, "sound", "include/constants/cries.h"].iter().chain(more) {
            copy(&from.join(rel), &dir.join(rel));
        }
        Some(Bench { host, root: dir.to_string_lossy().to_string(), from })
    }

    pub(super) fn read(&self, rel: &str) -> Option<Vec<u8>> {
        std::fs::read(std::path::Path::new(&self.root).join(rel)).ok()
    }

    /// The one of the engine.
    pub(super) fn original(&self, rel: &str) -> Vec<u8> {
        std::fs::read(self.from.join(rel)).unwrap()
    }

    pub(super) fn text(&self, rel: &str) -> String {
        String::from_utf8(self.read(rel).unwrap()).unwrap()
    }

    /// The files that are not as they came, without the ones that are only Forge's.
    pub(super) fn changed(&self) -> Vec<String> {
        fn walk(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
            for e in std::fs::read_dir(dir).unwrap().flatten() {
                if e.path().is_dir() {
                    walk(&e.path(), out);
                } else {
                    out.push(e.path());
                }
            }
        }
        let root = std::path::Path::new(&self.root);
        let mut all = Vec::new();
        walk(root, &mut all);
        let rels = all.iter().map(|p| p.strip_prefix(root).unwrap()).filter(|p| !p.starts_with("forge"));
        let same =
            |rel: &std::path::Path| std::fs::read(root.join(rel)).ok() == std::fs::read(self.from.join(rel)).ok();
        let mut out: Vec<String> = rels.filter(|p| !same(p)).map(|p| p.to_string_lossy().to_string()).collect();
        out.sort();
        out
    }
}

impl Drop for Bench {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn copy(from: &std::path::Path, to: &std::path::Path) {
    if from.is_dir() {
        std::fs::create_dir_all(to).unwrap();
        for e in std::fs::read_dir(from).unwrap().flatten() {
            copy(&e.path(), &to.join(e.file_name()));
        }
    } else {
        std::fs::create_dir_all(to.parent().unwrap()).unwrap();
        std::fs::copy(from, to).unwrap();
    }
}

/// How much there is of a note in a sound.
fn there_is(samples: &[f32], rate: f64, hertz: f64) -> f64 {
    let (sin, cos) = (std::f64::consts::TAU * hertz / rate).sin_cos();
    let (mut x, mut y) = (1.0, 0.0);
    let (mut re, mut im) = (0.0, 0.0);
    for s in samples {
        re += *s as f64 * x;
        im += *s as f64 * y;
        (x, y) = (x * cos - y * sin, x * sin + y * cos);
    }
    (re * re + im * im).sqrt() * 2.0 / samples.len() as f64
}

/// The note that sounds in it, in turns a second: the shortest time after which it is the same again.
pub(super) fn pitch_of(samples: &[f32], rate: f64) -> f64 {
    let n = samples.len().min(4096);
    let s = &samples[(samples.len() - n) / 2..][..n];
    let (low, high) = (rate as usize / 2500, n / 2);
    let far = |lag: usize| -> f64 {
        let pairs = s[lag..].iter().zip(s);
        pairs.map(|(a, b)| (*a as f64 - *b as f64).powi(2)).sum::<f64>() / (n - lag) as f64
    };
    let all: Vec<f64> = (0..high).map(far).collect();
    let mean = all[low..].iter().sum::<f64>() / (high - low) as f64;
    // The first of the good ones, and not a double of it.
    let found = (low.max(1)..high - 1).find(|&l| all[l] < mean * 0.15 && all[l] <= all[l - 1] && all[l] <= all[l + 1]);
    let Some(l) = found else { return 0.0 };
    // Many turns later it is still the same, and what a sample is long matters less.
    let (mut turn, mut many) = (l as f64, 1);
    while (turn * many as f64) < (high - 4) as f64 {
        let near = (turn * many as f64).round() as usize;
        let l = (near.max(3) - 2..=near + 2).min_by(|a, b| all[*a].total_cmp(&all[*b])).unwrap_or(near);
        let (a, b, c) = (all[l - 1], all[l], all[l + 1]);
        let part = if a + c > 2.0 * b { (a - c) / (2.0 * (a + c - 2.0 * b)) } else { 0.0 };
        turn = (l as f64 + part) / many as f64;
        many *= 2;
    }
    rate / turn
}

fn one_side(heard: &Heard) -> Vec<f32> {
    heard.samples.chunks(2).map(|s| s[0] + s[1]).collect()
}

/// A song of one track that plays those notes, each for that many ticks.
pub(super) fn tune(notes: &[(u8, u32)], beat: u32) -> Vec<u8> {
    let mut events =
        vec![Event { at: 0, what: What::Tempo(500_000) }, Event { at: 0, what: What::Program { chan: 0, which: 0 } }];
    let mut at = 0;
    for (key, len) in notes {
        events.push(Event { at, what: What::On { chan: 0, key: *key, vel: 100 } });
        at += len;
        events.push(Event { at, what: What::Off { chan: 0, key: *key } });
    }
    events.push(Event { at, what: What::End });
    midi::write(&Midi { beat, tracks: vec![events] })
}

/// A list of one instrument, with a sample that is a wave of 32 of its own: 418 turns a second at 13379.
fn made_up(voice: &str) -> (Bank, Arc<Sample>) {
    let mut bank = Bank::default();
    bank.groups(&format!("voice_group mia\n {voice}\n"));
    let turn = |n: usize| ((n as f64 / 32.0 * std::f64::consts::TAU).sin() * 100.0) as i8;
    let pitch = (32.0 * 261.6256 * 1024.0) as u32;
    (bank, Arc::new(Sample { data: (0..320).map(turn).collect(), pitch, repeat: Some(0) }))
}

fn play_notes(voice: &str, notes: &[(u8, u32)]) -> Heard {
    let (bank, sample) = made_up(voice);
    let tracks = midi::score(&midi::read(&tune(notes, 24)).unwrap(), true);
    let mut wave = [0u8; 16];
    wave[..8].fill(0xFF);
    let sounds =
        Sounds { bank: &bank, samples: [("Onda".into(), sample)].into(), waves: [("Cuadro".into(), wave)].into() };
    let options = Options { voices: "voicegroup_mia".into(), volume: 100, reverb: 0, exact: true };
    play(&Score { tracks, options }, &sounds)
}

#[test]
fn every_kind_of_voice_is_in_tune() {
    for voice in [
        "voice_directsound 60, 0, Onda, 255, 0, 255, 0",
        "voice_square_1 60, 0, 0, 2, 0, 0, 15, 0",
        "voice_square_2 60, 0, 1, 0, 0, 15, 0",
        "voice_square_2_alt 60, 0, 1, 0, 0, 15, 0",
        "voice_programmable_wave 60, 0, Cuadro, 0, 0, 15, 0",
    ] {
        for key in [48, 60, 67, 72, 79] {
            // A beat of a song at 120 a minute is half a second.
            let heard = play_notes(voice, &[(key, 24)]);
            let sound = one_side(&heard);
            assert!((sound.len() as f64 / mixer::RATE as f64 - 0.5).abs() < 0.05, "{voice}: {}", sound.len());
            // The voice with the drawn wave plays an octave lower, as the console does.
            let down = if voice.contains("wave 60") { 12.0 } else { 0.0 };
            let wanted = 440.0 * 2f64.powf((key as f64 - 69.0 - down) / 12.0);
            let got = pitch_of(&sound, mixer::RATE as f64);
            assert!((1200.0 * (got / wanted).log2()).abs() < 15.0, "{voice}, {key}: {got} y no {wanted}");
        }
    }
}

#[test]
fn a_song_lasts_what_its_notes_say_and_goes_round() {
    let voice = "voice_directsound 60, 0, Onda, 255, 0, 255, 0";
    let heard = play_notes(voice, &[(60, 24), (62, 48), (64, 24)]);
    assert!(!heard.repeats);
    assert!((heard.samples.len() as f64 / 2.0 / mixer::RATE as f64 - 2.0).abs() < 0.06);
    // each note where it goes
    let sound = one_side(&heard);
    let half = mixer::RATE as usize / 2;
    for (part, key) in [(0, 60), (1, 62), (2, 62), (3, 64)] {
        let got = pitch_of(&sound[part * half + 1500..(part + 1) * half - 1500], mixer::RATE as f64);
        assert!((12.0 * (got / 440.0).log2() + 69.0 - key as f64).abs() < 0.15, "{part}: {got}");
    }
    // with its marks it goes on for as long as it is listened to
    let mut midi = midi::read(&tune(&[(60, 24), (62, 48)], 24)).unwrap();
    let end = midi.tracks[0].len() - 1;
    midi.tracks[0].insert(end, Event { at: 72, what: What::Text("]".into()) });
    midi.tracks[0].insert(2, Event { at: 0, what: What::Text("[".into()) });
    let (bank, sample) = made_up(voice);
    let sounds = Sounds { bank: &bank, samples: [("Onda".into(), sample)].into(), waves: HashMap::new() };
    let options = Options { voices: "voicegroup_mia".into(), volume: 100, reverb: 50, exact: true };
    let tracks = midi::score(&midi::read(&midi::write(&midi)).unwrap(), true);
    let heard = play(&Score { tracks, options }, &sounds);
    let seconds = heard.samples.len() as f64 / 2.0 / mixer::RATE as f64;
    assert!(heard.repeats && (LONGEST / 2.0 - 1.0..=LONGEST + 0.1).contains(&seconds), "{seconds}");
    let sound = one_side(&heard);
    let third = |n: usize| &sound[n * half + 1500..(n + 1) * half - 1500];
    // 1.5 seconds later it is the same note again
    assert!((pitch_of(third(0), 26758.0) - pitch_of(third(3), 26758.0)).abs() < 3.0);
    // and it fades away
    assert!(wav::peak(&sound[sound.len() - 2000..]) < wav::peak(third(0)) * 0.1);
}

#[test]
fn a_drum_sounds_where_its_list_says() {
    let heard = play_notes("voice_directsound 60, 100, Onda, 255, 0, 255, 0", &[(60, 24)]);
    let sides = |h: &Heard| [0, 1].map(|s| h.samples.iter().skip(s).step_by(2).fold(0.0f32, |m, v| m.max(v.abs())));
    // where it sounds is only of the drums: by itself it is in the middle
    let [left, right] = sides(&heard);
    assert!((left / right - 1.0).abs() < 0.1);
    let mut bank = Bank::default();
    bank.groups("voice_group mia\n voice_keysplit_all voicegroup_tambor\nvoice_group tambor, 60\n voice_directsound 60, 100, Onda, 255, 0, 255, 0\n");
    let (_, sample) = made_up("");
    let sounds = Sounds { bank: &bank, samples: [("Onda".into(), sample)].into(), waves: HashMap::new() };
    let options = Options { voices: "voicegroup_mia".into(), volume: 100, reverb: 0, exact: true };
    let tracks = midi::score(&midi::read(&tune(&[(60, 24)], 24)).unwrap(), true);
    let [left, right] = sides(&play(&Score { tracks, options }, &sounds));
    assert!(right > left * 1.5, "{left} {right}");
}

#[test]
fn the_steps_of_a_song_are_the_engines() {
    let mut events = Vec::new();
    let mut say = |at, what| events.push(Event { at, what });
    say(0, What::Tempo(600_000));
    say(0, What::Control { chan: 3, which: 7, value: 90 });
    say(10, What::On { chan: 3, key: 60, vel: 61 });
    say(10, What::Bend { chan: 3, value: -4096 });
    say(500, What::Off { chan: 3, key: 60 });
    say(500, What::On { chan: 3, key: 64, vel: 127 });
    say(3000, What::On { chan: 3, key: 64, vel: 0 });
    say(3000, What::End);
    let midi = Midi { beat: 480, tracks: vec![events] };
    assert_eq!(midi::read(&midi::write(&midi)).unwrap().tracks[0].len(), midi.tracks[0].len());
    let midi = midi::read(&midi::write(&midi)).unwrap();
    let steps = midi::score(&midi, false);
    // 24 ticks for each beat; the lengths it cannot say are cut short; the long ones wait for their end
    let note = |key, vel, len| Do::Note { key, vel, len };
    let wanted = vec![
        (0, Do::Tempo(600_000)),
        (0, Do::Bend(-32)),
        (0, Do::Control(7, 90)),
        (0, note(60, 64, Some(24))),
        (25, note(64, 127, None)),
        (150, Do::Untie(64)),
        (150, Do::End),
    ];
    let mut got = steps[0].clone();
    got.sort_by_key(|(at, w)| (*at, wanted.iter().position(|(_, o)| o == w)));
    assert_eq!(got, wanted);
    // and with «-E» as long as they are
    assert!(midi::score(&midi, true)[0].contains(&(0, note(60, 64, Some(24)))));
    assert_eq!(
        Options::read(" -E -R50 -G_route101 -V080 -P5"),
        Options { voices: "voicegroup_route101".into(), volume: 80, reverb: 50, exact: true }
    );
}

/// The songs of both games that are listened to in the tests.
const HEARD: [&[&str]; 2] = [
    &[
        "MUS_LITTLEROOT",
        "MUS_ROUTE101",
        "MUS_ROUTE104",
        "MUS_ROUTE110",
        "MUS_ROUTE119",
        "MUS_ROUTE120",
        "MUS_OLDALE",
        "MUS_PETALBURG",
        "MUS_RUSTBORO",
        "MUS_SLATEPORT",
        "MUS_FORTREE",
        "MUS_LILYCOVE",
        "MUS_SOOTOPOLIS",
        "MUS_VS_WILD",
        "MUS_VS_TRAINER",
        "MUS_VS_GYM_LEADER",
        "MUS_VS_CHAMPION",
        "MUS_TITLE",
        "MUS_GYM",
        "MUS_POKE_CENTER",
        "MUS_SURF",
        "MUS_CYCLING",
        "MUS_VICTORY_WILD",
        "MUS_EVOLUTION",
    ],
    &[
        "MUS_RG_PALLET",
        "MUS_RG_ROUTE1",
        "MUS_RG_ROUTE3",
        "MUS_RG_ROUTE11",
        "MUS_RG_ROUTE24",
        "MUS_RG_PEWTER",
        "MUS_RG_CELADON",
        "MUS_RG_VERMILLION",
        "MUS_RG_CINNABAR",
        "MUS_RG_FUCHSIA",
        "MUS_RG_VIRIDIAN_FOREST",
        "MUS_RG_MT_MOON",
        "MUS_RG_VS_WILD",
        "MUS_RG_VS_TRAINER",
        "MUS_RG_VS_GYM_LEADER",
        "MUS_RG_VS_CHAMPION",
        "MUS_RG_TITLE",
        "MUS_RG_GYM",
        "MUS_RG_POKE_CENTER",
        "MUS_RG_SURF",
        "MUS_RG_SS_ANNE",
        "MUS_RG_OAK",
        "MUS_RG_SILPH",
        "MUS_RG_VICTORY_WILD",
    ],
];

/// Every track by itself: of its long notes, how many sound at the pitch they are written at.
fn in_tune(song: &Score, sounds: &Sounds) -> (usize, usize) {
    let (mut good, mut all) = (0, 0);
    let rate = mixer::RATE as f64;
    for (n, track) in song.tracks.iter().enumerate() {
        // The one with the tempo comes along to all of them.
        let common = song.tracks[0].iter().filter(|(_, w)| matches!(w, Do::Tempo(_)));
        let mut alone: Vec<Step> = track.clone();
        if n > 0 {
            alone.extend(common.clone());
            alone.sort_by_key(|(at, _)| *at);
        }
        alone.retain(|(_, w)| !matches!(w, Do::Again | Do::Start));
        let mut clock = vec![(0u32, 0.0f64, 48.0f64)];
        for (at, w) in song.tracks[0].iter() {
            if let Do::Tempo(t) = w {
                let (from, time, pace) = clock[clock.len() - 1];
                clock.push((*at, time + (*at - from) as f64 / pace, 24.0 * 1e6 / *t as f64));
            }
        }
        let time = |at: u32| {
            let (from, time, pace) = clock.iter().rev().find(|c| c.0 <= at).copied().unwrap_or(clock[0]);
            time + (at - from) as f64 / pace
        };
        let heard = play_for(
            14.0,
            FADE,
            &Score { tracks: vec![alone.clone()], options: Options { reverb: 0, ..song.options.clone() } },
            sounds,
        );
        let sound = one_side(&heard);
        let mut voice = None;
        let mut quiet = 0;
        let mut taken = 0;
        for (i, (at, w)) in alone.iter().enumerate() {
            match w {
                Do::Voice(v) => voice = sounds.bank.voice(&song.options.voices, *v),
                Do::Bend(b) => quiet = *b as i32,
                Do::Note { key, len, .. } if taken < 5 => {
                    let Some(v) = voice.and_then(|v| sounds.bank.sounding(v, *key)) else { continue };
                    if v.2 || matches!(v.0.source, Source::Noise(_)) || v.0.fixed || quiet != 0 {
                        continue;
                    }
                    // Alone in its track for as long as it is listened to, and without its pitch being bent.
                    let len = len.map_or(96, |l| l as u32);
                    let near =
                        |(o, w): &&Step| *o > *at && *o < at + len && !matches!(w, Do::Untie(_) | Do::Control(..));
                    let chord =
                        alone.iter().enumerate().any(|(j, (o, w))| j != i && o == at && matches!(w, Do::Note { .. }));
                    if chord || alone[i + 1..].iter().any(|s| near(&s)) {
                        continue;
                    }
                    let (from, to) = (time(*at) + 0.05, time(at + len) - 0.02);
                    let (from, to) = ((from * rate) as usize, (to * rate) as usize);
                    if to.saturating_sub(from) < 4500 || to > sound.len() {
                        continue;
                    }
                    // Fading in and out, or its edges would sound like every note.
                    let piece = &sound[from..to.min(from + 6000)];
                    let turn = |n: usize| (std::f32::consts::TAU * n as f32 / piece.len() as f32).cos();
                    let piece =
                        &piece.iter().enumerate().map(|(n, s)| s * (0.5 - 0.5 * turn(n))).collect::<Vec<_>>()[..];
                    if wav::peak(piece) < 1.0 {
                        continue;
                    }
                    taken += 1;
                    all += 1;
                    // Its own harmonics are louder than those of any other note of the scale.
                    let loud = |shift: i32| -> f64 {
                        let base = 440.0 * 2f64.powf((*key as f64 + shift as f64 - 69.0) / 12.0);
                        [0.5, 1.0, 2.0, 4.0].iter().map(|h| there_is(piece, rate, base * h)).sum()
                    };
                    let own = loud(0);
                    good += (-6..6).all(|s| s == 0 || loud(s) <= own) as usize;
                }
                _ => {}
            }
        }
    }
    (good, all)
}

#[test]
fn the_songs_of_the_real_games_are_in_tune_and_never_too_loud() {
    let Some((host, root)) = engine() else { return };
    let bank = Bank::load(&host, &root).unwrap();
    for songs in HEARD {
        let (mut good, mut all) = (0, 0);
        for id in songs {
            let started = std::time::Instant::now();
            let song = engine_song(&host, &root, id).unwrap();
            let sounds = sounds(&host, &root, &bank, &song).unwrap();
            let heard = play(&song, &sounds);
            assert!(started.elapsed().as_secs_f32() < 20.0, "{id}");
            let seconds = heard.samples.len() as f64 / 2.0 / mixer::RATE as f64;
            assert!((if heard.repeats { 30.0 } else { 2.0 }..=LONGEST + 0.1).contains(&seconds), "{id}: {seconds}");
            let loudest = wav::peak(&heard.samples) * GAIN;
            assert!((4000.0..32767.0).contains(&loudest), "{id}: {loudest}");
            let (g, a) = in_tune(&song, &sounds);
            println!("{id}: {seconds:.1} s, {loudest:.0}, {g}/{a}");
            good += g;
            all += a;
        }
        println!("afinadas {good} de {all}");
        assert!(all > 200 && good * 100 >= all * 90, "{good} de {all}");
    }
}

#[test]
fn every_song_and_sound_of_the_list_can_be_heard() {
    let Some((host, root)) = engine() else { return };
    let f = files(&host, &root);
    let songs = f.text(SONGS).unwrap();
    let (mut heard, mut silent) = (0, Vec::new());
    for id in numbers(&songs).into_keys().filter(|id| id.starts_with("MUS_") || id.starts_with("SE_")) {
        if ["MUS_DUMMY", "MUS_NONE"].contains(&id) {
            continue;
        }
        match engine_song(&host, &root, id) {
            Ok(song) if !song.tracks.is_empty() => heard += 1,
            _ => silent.push(id),
        }
    }
    assert!(heard > 450 && silent.is_empty(), "{heard}, {silent:?}");
}

#[test]
fn every_cry_can_be_heard() {
    let Some((host, root)) = engine() else { return };
    let bank = Bank::load(&host, &root).unwrap();
    let cries = voices::cries(&host, &root).unwrap();
    let f = files(&host, &root);
    let names = f.text("include/constants/cries.h").unwrap();
    // All but the one that is none and the one that counts them.
    let wanted = names.lines().filter(|l| l.trim().starts_with("CRY_")).count() - 2;
    assert_eq!(cries.len(), wanted);
    for (id, name) in &cries {
        let file = bank.file(name).unwrap_or_else(|| panic!("{id} {name}"));
        let sample = voices::sample(&f.bytes(&file).unwrap()).unwrap();
        let long = sample.data.len() as f64 / (sample.pitch as f64 / 1024.0);
        // One or two of them go round, and the game stops them.
        let long = if sample.repeat.is_some() { 3.5 } else { long.min(3.5) };
        let heard = bark(sample);
        let seconds = heard.samples.len() as f64 / 2.0 / mixer::RATE as f64;
        assert!((seconds - long).abs() < 0.06, "{id}: {seconds} y no {long}");
        let loudest = wav::peak(&heard.samples) * GAIN;
        assert!((2000.0..32767.0).contains(&loudest), "{id}: {loudest}");
    }
}
