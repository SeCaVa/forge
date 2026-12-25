//! What moves: things of the maps with drawings of the person's own that go round and round, and Pokémon that come out
//! moving another way.

use forge_core::build::{self, Kind};
use forge_core::drawings::{self, New, Sheet, Subject};
use forge_core::hooks::Spot;
use forge_core::pokemon::motion::{self, Beat, Motion, QUIET};
use forge_core::{boot, map, scene};
use serde_json::json;
use std::collections::BTreeMap;

use super::{drawn_in, missing_in, moved, pixels, places, say, told, Check, Named, Run};

const fn beat(pose: u32, ticks: u32) -> Beat {
    Beat { pose, ticks }
}

/// The one that is looked at in the game: two drawings of only a colour, that take the whole sprite.
const LAMP: [Beat; 2] = [beat(0, 17), beat(1, 23)];
/// The biggest there can be, there and back, with a rest that is more than the game counts in one go.
const MILL: [Beat; 6] = [beat(0, 150), beat(1, 9), beat(2, 9), beat(3, 9), beat(2, 9), beat(1, 9)];
/// Its two drawings, as no Pokémon of the game has them.
const OPENS: [Beat; 4] = [beat(1, 7), beat(0, 13), beat(1, 11), beat(0, 9)];

/// How the game keeps them.
fn kept(beats: &[Beat]) -> Vec<u8> {
    let mut out = Vec::new();
    for b in beats {
        let mut left = b.ticks;
        while left > 0 {
            out.extend([b.pose as u8, 0, left.min(60) as u8, 0]);
            left -= left.min(60);
        }
    }
    out
}

fn sheet(from: &Sheet, poses: &[u8]) -> Sheet {
    let points = from.width * from.height;
    let one = |c: &u8| char::from_digit(*c as u32, 16).unwrap_or('1').to_string().repeat(points);
    Sheet { poses: poses.iter().map(one).collect(), ..from.clone() }
}

/// Where whoever tries it stands, with room at their right.
fn spot(run: &Run, town: &str) -> Result<(String, i64, i64), String> {
    let v = map::render(&run.host, run.root(), town).named(town)?;
    let (w, h) = (v.width as i64, v.height as i64);
    let free = |x: i64, y: i64| {
        let i = (y * w + x) as usize;
        v.walk[i] >> 4 == 0
            && v.water.get(i).copied().unwrap_or(0) == 0
            && v.door.get(i).copied().unwrap_or(0) == 0
            && !v.events.iter().any(|e| (e.x as i64, e.y as i64) == (x, y))
    };
    let (x, y) = (2..h - 2)
        .flat_map(|y| (2..w - 3).map(move |x| (x, y)))
        .find(|&(x, y)| (0..3).all(|k| free(x + k, y)))
        .ok_or_else(|| format!("{town} no tiene tres casillas libres seguidas"))?;
    Ok((v.id, x, y))
}

/// The colour there is most of at the right of the player, where the lamp stands, and how much of it there is.
fn at_the_right(run: &Run, rom: &str, frames: u32) -> Result<([u8; 3], usize), String> {
    let shot = boot::untouched(&run.host, rom, frames).named("mirar el juego")?;
    let screen = pixels(&std::fs::read(run.host.host_path(&shot)).named(&shot)?)?;
    let mut all: BTreeMap<[u8; 3], usize> = BTreeMap::new();
    for y in 56..88 {
        for x in 128..144 {
            *all.entry(screen[y * 240 + x]).or_default() += 1;
        }
    }
    Ok(all.into_iter().max_by_key(|(_, n)| *n).unwrap_or_default())
}

pub fn parte(run: &mut Run) -> Check {
    let (host, root) = (run.host.clone(), run.root().to_string());
    let town = places(run.game()).town;
    let ready = build::prepare(&host, &run.project, Kind::Normal).named("antes de mover nada")?;
    told(&ready);
    let before = run.changed()?;

    // Two things, and one of them ends with more drawings than it began with.
    let mut things = Vec::new();
    for (name, size, colours, pace) in [
        ("Farol que parpadea", (16, 32), &[5u8, 11][..], &LAMP[..]),
        ("Molino */ «grande»", (64, 64), &[2, 7][..], &[beat(0, 5), beat(1, 5)][..]),
    ] {
        let blank = drawings::start_thing(&host, &root, None, size).named(name)?.sheet;
        let made = drawings::create_thing(&host, &root, name, &sheet(&blank, colours), pace.to_vec()).named(name)?;
        let Subject::Person { id } = &made else { return Err(format!("{name} no es de los mapas: {made:?}")) };
        things.push((id.clone(), blank));
    }
    let (mill, blank) = &things[1];
    drawings::set_thing(&host, &root, mill, &sheet(blank, &[2, 7, 9, 12]), MILL.to_vec()).named("cambiar el molino")?;
    let (id, x, y) = spot(run, town)?;
    let was = scene::load_map(&host, &root, town).named(town)?;
    let mut with = was.clone();
    for (n, (sprite, _)) in things.iter().enumerate() {
        let one =
            json!({ "id": format!("cosa_{n}"), "sprite": sprite, "x": x + 1 + n as i64, "y": y, "face_player": false });
        with.npcs.push(serde_json::from_value(one).named("poner una cosa")?);
    }
    scene::save_map(&host, &root, town, &with).named(town)?;

    // Three Pokémon: one opens its mouth another way, one moves another way and one does not move.
    let named = |id: &str| Some(id.to_string());
    let moves = [
        ("SPECIES_BULBASAUR", Motion { beats: Some(OPENS.to_vec()), ..Default::default() }),
        (
            "SPECIES_SQUIRTLE",
            Motion {
                front: named("ANIM_V_STRETCH"),
                wait: Some(30),
                back: named("BACK_ANIM_V_STRETCH"),
                ..Default::default()
            },
        ),
        ("SPECIES_PIKACHU", Motion { front: named(QUIET), back: named(QUIET), ..Default::default() }),
    ];
    for (species, how) in &moves {
        let now = motion::set_motion(&host, &root, species, how.clone()).named(species)?;
        if now.now == now.first {
            return Err(format!("{species} se mueve como antes"));
        }
    }
    say(&format!("dos cosas que se mueven en {town} ({x}, {y}) y tres Pokémon que se mueven de otra manera"));

    let here = Spot { map: id, x, y };
    let built = run.compile(Kind::Test(&here))?;
    let subjects: Vec<Subject> = things.iter().map(|(id, _)| Subject::Person { id: id.clone() }).collect();
    drawn_in(run, &built, &subjects)?;
    if let Some(b) = &built {
        let rom = std::fs::read(host.host_path(&b.rom)).named(&b.rom)?;
        let mut paces = vec![
            ("el ritmo del farol", kept(&LAMP)),
            ("el ritmo del molino", kept(&MILL)),
            ("los dibujos de Bulbasaur", kept(&OPENS)),
        ];
        // The two things begin again when they end.
        paces.iter_mut().take(2).for_each(|(_, p)| p.extend([0xFE, 0xFF, 0, 0]));
        let pieces: Vec<_> = paces.into_iter().map(|(what, p)| (what.to_string(), vec![p])).collect();
        let missing = missing_in(&rom, &pieces);
        if !missing.is_empty() {
            return Err(format!("no están en el juego: {}", missing.join("; ")));
        }
        // Nobody touches the buttons: the lamp changes on its own.
        let mut seen: BTreeMap<[u8; 3], u32> = BTreeMap::new();
        for frames in (900..1100).step_by(13) {
            let (colour, many) = at_the_right(run, &b.rom, frames)?;
            if many == 16 * 32 {
                seen.entry(colour).or_insert(frames);
            }
        }
        if seen.len() != LAMP.len() {
            return Err(format!("el farol no cambia en el juego: solo se ve {seen:?}"));
        }
        say(&format!("el farol se mueve solo en el juego: {seen:?}"));
    }
    run.boots(&built)?;

    scene::save_map(&host, &root, town, &was).named(town)?;
    for (id, _) in &things {
        drawings::remove(&host, &root, New::Thing, id).named(id)?;
    }
    for (species, _) in &moves {
        motion::set_motion(&host, &root, species, Motion::default()).named(species)?;
    }
    let built = run.compile(Kind::Normal)?;
    let after = run.changed()?;
    if moved(&before, &after) {
        return Err(format!("al quitar lo que se mueve, el motor no queda como estaba: {before:?} y ahora {after:?}"));
    }
    run.same_as_original(&built, "quitar lo que se mueve")
}
