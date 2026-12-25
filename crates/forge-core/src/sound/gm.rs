//! The instruments of any MIDI file, played with the engine's own samples.
//!
//! A MIDI file only gives the number of each instrument, out of a list of 128 that everybody shares (General MIDI),
//! and a channel for the drums. The engine has some forty instruments, and a song of the game brings its own list of
//! them. This is the one for the person's songs: for each of the 128, the sample of the engine that is closest,
//! with the volumes the game's own songs use it with. The families that have no sample of their own go to the one
//! that does the same job in a song (a saxophone carries a melody as the oboe does; a pad fills in as the strings).

use super::voices::{Bank, Source, Voice};

/// The list of instruments of the person's songs.
pub(super) const ALL: &str = "forge_voces";
/// The drums take the place of the last instrument, a gunshot, that hardly any song has.
pub(super) const DRUMS: u8 = 127;
const KIT: &str = "forge_tambores";
/// The keys of the drums that sound.
pub(super) const KEYS: std::ops::RangeInclusive<u8> = 35..=81;

enum Made {
    /// Several samples, each for a part of the keyboard: its list, where each ends, and how it sounds.
    Many(&'static [(&'static str, u8, [u8; 4])]),
    One(&'static str, [u8; 4]),
    Square(u8, [u8; 4]),
    Noise(u8, [u8; 4]),
}
use Made::*;

const PIANO: Made = Many(&[
    ("sc88pro_piano1_48", 55, [255, 252, 0, 239]),
    ("sc88pro_piano1_60", 70, [255, 250, 0, 221]),
    ("sc88pro_piano1_72", 91, [255, 250, 0, 221]),
    ("sc88pro_piano1_84", 128, [255, 247, 0, 221]),
]);
const STRINGS: Made = Many(&[
    ("sc88pro_string_ensemble_60", 69, [255, 0, 255, 196]),
    ("sc88pro_string_ensemble_72", 81, [255, 0, 255, 196]),
    ("sc88pro_string_ensemble_84", 128, [255, 0, 255, 196]),
]);
const SLOW: Made = Many(&[
    ("sc88pro_string_ensemble_60", 69, [20, 0, 255, 220]),
    ("sc88pro_string_ensemble_72", 81, [20, 0, 255, 220]),
    ("sc88pro_string_ensemble_84", 128, [20, 0, 255, 220]),
]);
const TRUMPET: Made = Many(&[
    ("sc88pro_trumpet_60", 66, [255, 0, 193, 127]),
    ("sc88pro_trumpet_72", 84, [255, 0, 193, 127]),
    ("sc88pro_trumpet_84", 128, [255, 0, 193, 127]),
]);
const TUBA: Made = Many(&[("sc88pro_tuba_39", 42, [255, 0, 255, 165]), ("sc88pro_tuba_51", 128, [255, 0, 255, 165])]);
const HORN: Made =
    Many(&[("sc88pro_french_horn_60", 66, [255, 0, 224, 165]), ("sc88pro_french_horn_72", 128, [255, 0, 218, 165])]);

/// What each instrument sounds with, and how many keys higher it has to be played to be at its pitch: some of the
/// engine's samples are an octave or two away from the rest.
fn made(n: u8) -> (Made, i8) {
    const LONG: [u8; 4] = [255, 0, 255, 165];
    match n {
        0..=3 => (PIANO, 0),
        4 => (One("sd90_classical_detuned_ep1_low", [255, 188, 128, 226]), 0),
        5 => (One("sd90_classical_detuned_ep1_high", [255, 204, 77, 246]), -12),
        6 => (One("unknown_koto_low", [255, 235, 0, 188]), 0),
        7 => (One("sc88pro_nylon_str_guitar", [255, 235, 0, 127]), 0),
        8 | 9 | 96 | 98 | 112 => (One("sc88pro_glockenspiel", [255, 165, 51, 242]), 0),
        10 => (One("sc88pro_harp", [255, 235, 0, 235]), 0),
        11 => (One("sd90_classical_detuned_ep1_low", [255, 230, 0, 235]), 0),
        12 | 13 | 108 => (One("sc88pro_xylophone", [255, 235, 0, 204]), 0),
        14 | 93 => (One("sc88pro_tubular_bell", [255, 165, 90, 216]), 0),
        15 | 46 | 100 => (One("sc88pro_harp", [255, 242, 51, 242]), 0),
        16..=18 => (One("sc88pro_organ2", LONG), 12),
        19 => (One("sc88pro_church_organ3_high", [255, 76, 154, 188]), 0),
        20..=23 | 109 => (One("sc88pro_accordion", LONG), 0),
        24 | 25 | 99 => (One("sc88pro_nylon_str_guitar", [255, 249, 25, 127]), 0),
        26 | 27 => (One("sc88pro_nylon_str_guitar", [128, 249, 25, 127]), 0),
        28 => (One("sc88pro_pizzicato_strings", [255, 204, 0, 99]), 0),
        29 | 84 => (One("sd90_classical_overdrive_guitar", [255, 0, 255, 127]), 0),
        30 => (One("sd90_classical_distortion_guitar_high", [255, 0, 255, 127]), 0),
        31 => (One("sc88pro_harp", [255, 246, 0, 204]), 0),
        32 | 33 => (One("sc88pro_fingered_bass", [255, 253, 0, 149]), 0),
        34 | 36 | 37 => (One("sc88pro_slap_bass", [255, 235, 128, 99]), 0),
        35 => (One("sc88pro_fretless_bass", [255, 253, 0, 188]), 0),
        38 | 39 | 87 => (One("sc88pro_synth_bass", [255, 252, 0, 115]), 0),
        40..=44 | 48 | 50 | 55 | 110 => (STRINGS, 0),
        45 => (One("sc88pro_pizzicato_strings", [255, 216, 0, 165]), 0),
        47 => (One("sc88pro_timpani", [255, 246, 0, 226]), 0),
        49 | 51 | 88 | 89 | 92 | 95 | 97 | 103 => (SLOW, 0),
        52 | 53 | 85 => (One("classical_choir_voice_ahhs", [128, 165, 128, 188]), 0),
        91 | 94 | 101 => (One("classical_choir_voice_ahhs", [32, 0, 200, 220]), 0),
        54 => (One("unused_unknown_male_voice", [128, 165, 128, 188]), 0),
        56 | 57 | 59 | 61..=63 => (TRUMPET, 0),
        58 => (TUBA, 0),
        60 => (HORN, 0),
        64..=70 | 111 => (One("sd90_classical_oboe", [43, 188, 103, 165]), 0),
        71 | 90 => (One("sc88pro_square_wave", [255, 0, 200, 127]), 0),
        72..=74 | 76 | 79 | 82 => (One("sc88pro_flute", LONG), 0),
        75 => (One("sd90_enhanced_delay_shaku", [255, 191, 97, 165]), -12),
        77 => (One("sd90_classical_shakuhachi", [255, 0, 255, 204]), -12),
        78 | 123 => (One("sd90_classical_whistle", [255, 0, 255, 127]), -24),
        // These are what the old console made by itself, and the engine still does.
        80 => (Square(2, [0, 1, 9, 1]), 0),
        81 => (Square(1, [0, 1, 9, 1]), 0),
        83 => (Square(0, [0, 1, 9, 1]), 0),
        86 => (Square(3, [0, 1, 9, 1]), 0),
        102 => (One("sd90_classical_detuned_ep1_low", [64, 249, 0, 235]), 0),
        104..=107 => (One("unknown_koto_low", [255, 0, 206, 242]), 0),
        113 => (One("sd90_cowbell", [255, 0, 255, 242]), 0),
        114 => (One("heart_of_asia_gamelan", [255, 235, 0, 226]), 12),
        115 => (One("ethnic_flavours_hyoushigi", [255, 0, 255, 0]), 0),
        116 => (One("sc88pro_taiko", [255, 0, 255, 0]), 0),
        117 | 118 => (One("sd90_ambient_tom", [255, 0, 255, 226]), 0),
        119 => (One("sc88pro_orchestra_cymbal_crash", [8, 0, 255, 216]), 0),
        120 => (One("register_noise", [255, 0, 255, 76]), 0),
        121 => (One("sc88pro_wind", [255, 0, 255, 127]), 0),
        124 => (One("bicycle_bell", [255, 0, 255, 0]), 0),
        // The sea, a helicopter, applause: noise.
        _ => (Noise(0, [2, 0, 9, 3]), 0),
    }
}

/// How many keys higher an instrument has to be played.
pub(super) fn shift(n: u8) -> i8 {
    made(n).1
}

/// What each key of the drums sounds with: the key it is played at, where it sounds from, and if at its own pace.
fn drum(key: u8) -> (Made, u8, u8, bool) {
    const HIT: [u8; 4] = [255, 0, 255, 0];
    const RING: [u8; 4] = [255, 0, 255, 242];
    const CRASH: [u8; 4] = [255, 235, 0, 231];
    let tom = One("sd90_ambient_tom", [255, 0, 255, 226]);
    match key {
        35 => (One("sc88pro_rnd_kick", HIT), 60, 64, false),
        36 => (One("drum_and_percussion_kick", HIT), 60, 64, true),
        38 => (One("sd90_solo_snare", [255, 180, 175, 228]), 60, 64, true),
        39 => (One("sc88pro_tr909_hand_clap", [255, 255, 255, 127]), 60, 54, true),
        40 => (One("sc88pro_rnd_snare", RING), 60, 64, true),
        41 => (tom, 64, 24, false),
        43 => (tom, 68, 34, false),
        45 => (tom, 72, 44, false),
        47 => (tom, 76, 84, false),
        48 => (tom, 80, 94, false),
        50 => (tom, 84, 104, false),
        // What closes over itself: noise, that takes no sample's place.
        42 | 44 => (Noise(0, [0, 1, 0, 0]), 76, 0, false),
        69 | 70 | 73 | 74 | 82 => (Noise(0, [0, 1, 0, 0]), 80, 0, false),
        46 => (Noise(0, [0, 3, 0, 1]), 76, 0, false),
        49 => (One("sc88pro_orchestra_cymbal_crash", CRASH), 60, 54, true),
        52 | 57 => (One("sc88pro_orchestra_cymbal_crash", CRASH), 63, 80, false),
        51 | 53 | 59 => (One("dance_drums_ride_bell", [255, 165, 103, 231]), 60, 24, true),
        54 => (One("sc88pro_tambourine", [255, 127, 77, 204]), 60, 34, true),
        55 => (One("trinity_cymbal_crash", [255, 231, 0, 188]), 60, 14, true),
        56 | 67 => (One("sd90_cowbell", RING), 60, 89, true),
        68 => (One("sd90_cowbell", RING), 55, 89, false),
        60 | 62 | 65 => (One("sc88pro_mute_high_conga", HIT), 60, 34, true),
        61 | 63 | 66 => (One("sc88pro_open_low_conga", HIT), 63, 34, false),
        64 | 78 | 79 => (One("sc88pro_open_low_conga", HIT), 60, 90, true),
        71 | 72 => (One("sd90_classical_whistle", [255, 0, 255, 127]), 58, 64, false),
        37 | 58 | 75 | 76 => (One("ethnic_flavours_hyoushigi", HIT), 60, 84, true),
        77 => (One("ethnic_flavours_hyoushigi", HIT), 55, 84, false),
        80 => (One("sd90_open_triangle", [255, 165, 0, 0]), 60, 39, true),
        _ => (One("sd90_open_triangle", [255, 242, 103, 188]), 60, 39, true),
    }
}

/// Puts the list with the engine's. A sample that this engine does not have leaves its place to a plain wave.
pub(super) fn add(bank: &mut Bank) {
    let known = |name: &str| format!("DirectSoundWaveData_{name}");
    let one = |bank: &Bank, made: &Made, key: u8, pan: u8, fixed: bool| -> Voice {
        let voice = |source, shape| Voice { source, fixed, back: false, packed: false, key, pan, shape };
        match made {
            One(name, shape) if bank.file(&known(name)).is_some() => voice(Source::Sample(known(name)), *shape),
            Noise(short, shape) => Voice { fixed: true, ..voice(Source::Noise(*short), *shape) },
            Square(duty, shape) => {
                let first = duty % 2 == 0;
                Voice { fixed: true, ..voice(Source::Square { first, duty: *duty, sweep: 0 }, *shape) }
            }
            _ => Voice { fixed: true, ..voice(Source::Square { first: false, duty: 2, sweep: 0 }, [0, 1, 0, 1]) },
        }
    };
    let mut all = Vec::new();
    for n in 0..DRUMS {
        let (made, _) = made(n);
        let Many(parts) = &made else {
            all.push(one(bank, &made, 60, 0, false));
            continue;
        };
        // The same ones go in the same list.
        let name = format!("forge_{}_{}", parts[0].0, parts[0].2[0]);
        if !bank.has(&name) {
            let inside = parts.iter().map(|(name, _, shape)| one(bank, &One(name, *shape), 60, 0, false)).collect();
            bank.put(&name, inside);
            let mut table = Vec::new();
            for (which, (_, end, _)) in parts.iter().enumerate() {
                table.resize(*end as usize, which as u8);
            }
            bank.put_table(&name, table);
        }
        all.push(Voice::list(Source::Split(name.clone(), name)));
    }
    all.push(Voice::list(Source::Drums(KIT.into())));
    bank.put(ALL, all);
    let kit = (0..=*KEYS.end()).map(|key| {
        let (made, plays, pan, fixed) = drum(key);
        one(bank, &made, plays, pan, fixed)
    });
    let kit = kit.collect();
    bank.put(KIT, kit);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_instrument_has_a_sound_and_it_is_in_tune() {
        let Some((host, root)) = super::super::tests::engine() else { return };
        let mut bank = Bank::load(&host, &root).unwrap();
        add(&mut bank);
        let mut seen = std::collections::HashSet::new();
        for n in 0..DRUMS {
            let voice = bank.voice(ALL, n).unwrap();
            for key in [40u8, 60, 80] {
                let (v, ..) = bank.sounding(voice, key).unwrap_or_else(|| panic!("{n} {key}"));
                let Source::Sample(name) = &v.source else { continue };
                let file = bank.file(name).unwrap_or_else(|| panic!("{n}: {name}"));
                // The ones that are only a noise have no pitch to be at.
                if !seen.insert((name.clone(), shift(n))) || n >= 112 || (8..=14).contains(&n) || n == 47 {
                    continue;
                }
                let bytes = std::fs::read(std::path::Path::new(&root).join(file)).unwrap();
                let s = super::super::voices::sample(&bytes).unwrap();
                let data: Vec<f32> = s.data.iter().map(|v| *v as f32).collect();
                let got = super::super::tests::pitch_of(&data, s.pitch as f64 / 1024.0);
                let keys = 12.0 * (got / 440.0).log2() + 69.0 + shift(n) as f64;
                assert!((keys - 60.0).abs() < 0.7, "{n} {name}: {keys}");
            }
        }
        assert!(seen.len() > 30);
        let drums = bank.voice(ALL, DRUMS).unwrap();
        for key in KEYS {
            let (v, _, drum) = bank.sounding(drums, key).unwrap();
            assert!(drum && !matches!(v.source, Source::Square { .. }), "{key}");
        }
    }
}
