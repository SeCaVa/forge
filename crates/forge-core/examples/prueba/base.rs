//! What the game brings, changed: what its people say, how they look and where they are, one who is somebody of the
//! person's own from then on, one who is no more, a whole place empty, and two of its trainers.

use forge_core::base::{self, Change, Kind, Line, Mon, Person, Trainer, View, Way};
use forge_core::host::Host;
use forge_core::project::{Game, Project};
use forge_core::scene::{Dir, Tile};
use forge_core::trainers::Skill;
use forge_core::{gamedata, map};

type Res<T> = Result<T, String>;

/// Made up: nothing the game brings says any of this.
const SAID: &str = "SeCaVa Forge me ha dado estas palabras";
const SIGN: &str = "Cartel puesto por SeCaVa Forge";
const FIGHTER: &str = "Zurbano";
const OWN: &str = "Vecina inventada";

/// Where things are changed: a town, the way out of it, where a trainer is, and a place that is left empty.
struct Places {
    town: &'static str,
    fights: &'static str,
    empty: &'static str,
}

fn places(game: Game) -> Places {
    match game {
        Game::Emerald => Places { town: "OldaleTown", fights: "Route102", empty: "PetalburgWoods" },
        Game::Firered => Places { town: "ViridianCity_Frlg", fights: "Route3_Frlg", empty: "ViridianForest_Frlg" },
    }
}

fn named<T, E: std::fmt::Display>(what: &str, r: Result<T, E>) -> Res<T> {
    r.map_err(|e| format!("{what}: {e}"))
}

fn there(host: &Host, project: &Project, map: &str) -> Res<View> {
    named(map, base::place(host, &project.root, map))
}

/// The first line that can be changed of a list of them.
fn first(says: &[Line]) -> Option<(&Line, &base::Saying)> {
    says.iter().find_map(|l| Some((l, l.text.as_ref().filter(|t| !t.word && !t.original.is_empty())?)))
}

/// Everything this part offers, with the functions the app calls.
pub fn poner(host: &Host, project: &Project) -> Res<()> {
    let root = project.root.as_str();
    let pl = places(project.manifest.game);

    let town = there(host, project, pl.town)?;
    let talks =
        |p: &&Person| p.kind == Kind::Person && first(&p.says).is_some() && p.movable && p.change == Change::default();
    let mut who = town.people.iter().filter(talks);
    let (Some(one), Some(two)) = (who.next(), who.next()) else {
        return Err(format!("{} no tiene dos personas que hablen", pl.town));
    };

    // What one of them says, with the player's name, and what the last sign reads.
    let (line, text) = first(&one.says).ok_or("nadie dice nada")?;
    let new = format!("{SAID}, {{JUGADOR}}.\n\n{}", text.original);
    let shown = named("ver un texto", base::show_text(host, root, &line.id, &new))?;
    if shown.problem.is_some() || !shown.boxes.concat().join(" ").contains("{JUGADOR}") {
        return Err(format!("el texto nuevo no se ve bien: {shown:?}"));
    }
    named("cambiar un texto", base::save_text(host, root, &line.id, Some(&new)))?;
    let sign = town.signs.iter().rev().find_map(|s| first(&s.says)).ok_or("ningún cartel dice nada")?;
    named("cambiar un cartel", base::save_text(host, root, &sign.0.id, Some(SIGN)))?;

    // The same one, looking and standing otherwise, one tile to the side.
    let data = named("datos del juego", gamedata::load(host, root))?;
    let look = data.sprites.iter().find(|s| s.id != one.sprite).ok_or("no hay más aspectos")?;
    let view = named(pl.town, map::render(host, root, pl.town))?;
    let to = [(one.x + 1, one.y), (one.x - 1, one.y), (one.x, one.y + 1), (one.x, one.y - 1)]
        .into_iter()
        .find(|&(x, y)| (0..view.width as i64).contains(&x) && (0..view.height as i64).contains(&y))
        .ok_or("no hay sitio al lado")?;
    let change = Change {
        sprite: Some(look.id.clone()),
        way: Some(Way::Still),
        facing: Some(Dir::Up),
        at: Some(Tile { x: to.0, y: to.1 }),
        ..Change::default()
    };
    named("cambiar a alguien", base::save_person(host, root, pl.town, one.n, Some(change.clone())))?;
    let now = there(host, project, pl.town)?;
    let is = now.people.iter().find(|p| p.n == one.n).ok_or("se ha ido")?;
    if is.change != change || (is.x, is.y) != to || is.sprite != look.id {
        return Err(format!("no ha quedado como se pidió: {is:?}"));
    }

    // Another one does what the person says, in their place.
    let npc = named("tomar a alguien", base::take(host, root, pl.town, two.n, OWN))?;
    if (npc.x, npc.y) != (two.x, two.y) {
        return Err(format!("no está en su sitio: {npc:?}"));
    }

    // A place with nobody, no signs and nothing that starts by itself.
    named("vaciar un lugar", base::empty(host, root, pl.empty, true))?;
    let left = there(host, project, pl.empty)?;
    if left.people.iter().any(|p| !p.change.gone) || left.signs.iter().chain([]).any(|s| !s.gone) {
        return Err(format!("{} no se ha vaciado", pl.empty));
    }
    if left.scenes.iter().any(|s| !s.gone) {
        return Err(format!("en {} todavía empieza algo solo", pl.empty));
    }

    // Two trainers, reached from the people who fight: one is somebody else altogether, and the other is only stronger.
    let fighters = fighters(host, project)?;
    let one = named("un entrenador", base::trainer(host, root, &fighters[0]))?;
    let two = named("otro entrenador", base::trainer(host, root, &fighters[1]))?;
    let team = vec![
        Mon {
            species: "SPECIES_PIKACHU".into(),
            level: 12,
            item: Some("ITEM_ORAN_BERRY".into()),
            moves: vec!["MOVE_THUNDER_SHOCK".into(), "MOVE_QUICK_ATTACK".into()],
        },
        Mon { species: "SPECIES_EEVEE".into(), level: 11, item: None, moves: Vec::new() },
    ];
    let new = Trainer {
        name: FIGHTER.into(),
        skill: Some(Skill::Hard),
        items: vec!["ITEM_POTION".into()],
        team,
        ..one.original.clone()
    };
    named("cambiar un entrenador", base::save_trainer(host, root, &fighters[0], Some(new)))?;
    let mut stronger = two.original.clone();
    stronger.team.iter_mut().for_each(|m| m.level = (m.level + 10).min(100));
    named("subir un equipo", base::save_trainer(host, root, &fighters[1], Some(stronger)))?;
    let list = named("los entrenadores", base::trainers_list(host, root))?;
    if list.iter().filter(|t| t.changed).count() != 2 || list.len() < 600 {
        return Err(format!("la lista tiene {} y no dice cuáles han cambiado", list.len()));
    }
    Ok(())
}

/// Two trainers who are in the map of the fights.
fn fighters(host: &Host, project: &Project) -> Res<Vec<String>> {
    let map = places(project.manifest.game).fights;
    let mut out: Vec<String> = Vec::new();
    for f in there(host, project, map)?.people.iter().filter_map(|p| p.fights.first()) {
        if !out.contains(&f.trainer) {
            out.push(f.trainer.clone());
        }
    }
    if out.len() < 2 {
        return Err(format!("en {map} no hay dos entrenadores"));
    }
    Ok(out)
}

/// Everything back as the game has it.
pub fn quitar(host: &Host, project: &Project) -> Res<()> {
    let root = project.root.as_str();
    let pl = places(project.manifest.game);
    for id in fighters(host, project)?.iter().take(2) {
        named("devolver un entrenador", base::save_trainer(host, root, id, None))?;
    }
    for map in [pl.town, pl.empty] {
        let view = there(host, project, map)?;
        let says = view.people.iter().flat_map(|p| &p.says).chain(view.signs.iter().flat_map(|s| &s.says));
        for line in says.filter(|l| l.text.as_ref().is_some_and(|t| t.changed)) {
            named("devolver un texto", base::save_text(host, root, &line.id, None))?;
        }
        for p in view.people.iter().filter(|p| p.instead.is_some()) {
            named("devolver a alguien", base::give_back(host, root, map, p.n))?;
        }
        named("devolver un lugar", base::restore(host, root, map))?;
    }
    if host.file(root, base::FILE).exists() {
        return Err(format!("queda {} sin nada que contar", base::FILE));
    }
    Ok(())
}

// ---------------------------------------------------------------- inside the game

/// A text of plain letters as the game keeps it.
fn letters(text: &str) -> Vec<u8> {
    let one = |c: char| match c {
        'A'..='Z' => 0xBB + (c as u8 - b'A'),
        'a'..='z' => 0xD5 + (c as u8 - b'a'),
        '0'..='9' => 0xA1 + (c as u8 - b'0'),
        _ => 0,
    };
    text.chars().map(one).collect()
}

fn has(rom: &[u8], what: &[u8]) -> bool {
    rom.windows(what.len()).any(|w| w == what)
}

/// Where a name is in the game: from the list of the linker (`.map`), or from `nm` or `objdump -t`.
fn address(symbols: &str, name: &str) -> Option<usize> {
    let of = |line: &str| {
        let words: Vec<&str> = line.split_whitespace().collect();
        (words.last() == Some(&name)).then_some(())?;
        let at = usize::from_str_radix(words.first()?.trim_start_matches("0x"), 16).ok()?;
        (0x0800_0000..0x0A00_0000).contains(&at).then(|| at - 0x0800_0000)
    };
    symbols.lines().find_map(of)
}

/// Looks inside the compiled game for what [`poner`] did. `simbolos`: what each thing is called and where it is, as
/// the `.map` or the `.sym` next to the ROM says it.
pub fn comprobar(rom: &[u8], simbolos: &str) -> Res<()> {
    let pl = places(if rom.get(0xAC..0xAF) == Some(b"BPR") { Game::Firered } else { Game::Emerald });
    // The letters go in lines: each word is looked for with the next one, that is on its same line at the beginning.
    for (what, text) in
        [("lo que dice alguien", "SeCaVa Forge me ha"), ("el cartel", "Cartel puesto por"), ("el entrenador", FIGHTER)]
    {
        if !has(rom, &letters(text)) {
            return Err(format!("{what} no está en el juego: «{text}»"));
        }
    }
    let half = |at: usize| rom.get(at..at + 2).map(|b| u16::from_le_bytes([b[0], b[1]])).unwrap_or_default();
    let word = |at: usize| half(at) as usize | (half(at + 2) as usize) << 16;
    /// The mark of the ones who are not there (`SPECIAL_FLAGS_END`), and what each one of a map takes.
    const GONE: u16 = 0x407F;
    const EACH: usize = 24;
    let events = |map: &str| -> Res<([u8; 4], usize)> {
        let at =
            address(simbolos, &format!("{map}_MapEvents")).ok_or_else(|| format!("no se sabe dónde está {map}"))?;
        let counts = rom.get(at..at + 4).ok_or("fuera del juego")?;
        let gone = |n: usize| half((word(at + 4) & 0x1FF_FFFF) + n * EACH + 20) == GONE;
        Ok(([counts[0], counts[1], counts[2], counts[3]], (0..counts[0] as usize).filter(|&n| gone(n)).count()))
    };
    let ([people, _, _, _], gone) = events(pl.town)?;
    // One of the game's is not there, and in their place is the last one of the list.
    if gone != 1 || people < 3 {
        return Err(format!("en {} faltan {gone} de {people} personas, y tenía que ser 1", pl.town));
    }
    let ([people, _, steps, signs], gone) = events(pl.empty)?;
    if gone != people as usize || steps + signs != 0 {
        return Err(format!("{} no está vacío: {gone} de {people} no están, y quedan {steps} y {signs}", pl.empty));
    }
    Ok(())
}
