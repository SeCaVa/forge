//! The order of the Pokédex: a list of three with nobody else, and the person's own before the game's.

use forge_core::host::Host;
use forge_core::pokemon::{
    self,
    order::{self, Kind, Order},
};
use forge_core::project::Project;

type Res<T> = Result<T, String>;

/// Three that are not together in either of the two games, with the number they have everywhere.
const THREE: [(&str, u32); 3] = [("SPECIES_RALTS", 280), ("SPECIES_MEW", 151), ("SPECIES_ABRA", 63)];
/// One of the game's that goes among the person's.
const AMONG: (&str, u32) = ("SPECIES_ABRA", 63);
/// The ones the lists of the two games begin with.
const FIRST: [u32; 2] = [252, 1];

fn named<T, E: std::fmt::Display>(what: &str, r: Result<T, E>) -> Res<T> {
    r.map_err(|e| format!("{what}: {e}"))
}

/// A Pokédex of three: the shortest there can be is not much shorter.
pub fn poner(host: &Host, project: &Project) -> Res<()> {
    let root = &project.root;
    let seen = named("el orden de la Pokédex", order::view(host, root))?;
    if !seen.available || seen.game.len() < 150 || seen.choices.len() < 1000 {
        return Err(format!("el orden de la Pokédex: {} del juego y {} a elegir", seen.game.len(), seen.choices.len()));
    }
    let list = THREE.map(|(id, _)| id.to_string()).to_vec();
    named("guardar el orden", order::save(host, root, Order { kind: Kind::Only, list, ..Default::default() }))?;
    Ok(())
}

/// The person's own go first, from the last one to the first and with one of the game's after the second.
pub fn con_los_propios(host: &Host, project: &Project) -> Res<()> {
    let root = &project.root;
    let own = named("Pokémon propios", pokemon::load(host, root))?;
    let mut list: Vec<String> = own.iter().rev().map(|m| pokemon::constant(&m.id)).collect();
    list.insert(2.min(list.len()), AMONG.0.to_string());
    let order = Order { kind: Kind::MineFirst, list, ..Default::default() };
    named("guardar el orden", order::save(host, root, order))?;
    Ok(())
}

/// The game's goes on in the order when the person's are taken away; then so does it.
pub fn sin_los_propios(host: &Host, project: &Project) -> Res<()> {
    let left = named("el orden", order::load(host, &project.root))?.list;
    if left != [AMONG.0] {
        return Err(format!("al quitar los Pokémon propios quedan en el orden de la Pokédex: {left:?}"));
    }
    quitar(host, project)
}

pub fn quitar(host: &Host, project: &Project) -> Res<()> {
    named("quitar el orden", order::save(host, &project.root, Order::default()))?;
    match host.file(&project.root, order::FILE).exists() {
        true => Err(format!("sigue estando {}", order::FILE)),
        false => Ok(()),
    }
}

// ---------------------------------------------------------------- the game that came out

/// The number that comes after those ones in the table that says who has each number of the region
/// (`sHoennToNationalOrder`, `sKantoToNationalOrder`). The linker does not say where it is, but it does say where the
/// data of its file are.
fn after(rom: &[u8], symbols: &str, numbers: &[u32]) -> Res<u32> {
    let number = |word: &str| usize::from_str_radix(word.trim_start_matches("0x"), 16).ok();
    let place = |line: &str| match line.split_whitespace().collect::<Vec<_>>()[..] {
        [kind, at, size, file] if kind.starts_with(".rodata") && file.ends_with("src/pokemon.o") => {
            Some((number(at)? & 0x1FF_FFFF, number(size)?)).filter(|p| p.1 > 0)
        }
        _ => None,
    };
    let parts = symbols.lines().filter_map(place).filter_map(|(at, size)| rom.get(at..at + size));
    // One takes two bytes or four, depending on how the engine is compiled.
    for part in parts {
        for wide in [4, 2] {
            let bytes = |n: &u32| n.to_le_bytes()[..wide].to_vec();
            let wanted: Vec<u8> = numbers.iter().flat_map(bytes).collect();
            let at = (0..part.len()).step_by(wide).find(|at| part[*at..].starts_with(&wanted));
            if let Some(next) = at.and_then(|at| part.get(at + wanted.len()..at + wanted.len() + wide)) {
                return Ok(next.iter().rev().fold(0, |n, b| n << 8 | u32::from(*b)));
            }
        }
    }
    Err(format!("la Pokédex del juego no va en el orden elegido: {numbers:?}"))
}

/// The three are there, one after another, and the game's do not follow them.
pub fn comprobar(rom: &[u8], simbolos: &str) -> Res<()> {
    let next = after(rom, simbolos, &THREE.map(|(_, n)| n))?;
    match FIRST.contains(&next) {
        true => Err("detrás de los tres de la Pokédex siguen los del juego".into()),
        false => Ok(()),
    }
}

/// The person's go first, in their order, and the game's follow them as they always have.
pub fn comprobar_propios(host: &Host, project: &Project, rom: &[u8], simbolos: &str) -> Res<()> {
    let text = named("la Pokédex", std::fs::read_to_string(host.file(&project.root, "include/constants/pokedex.h")))?;
    // What each one is called, in the order of its number.
    let all = text.split_once("enum NationalDexOrder").and_then(|t| t.1.split_once('{')?.1.split_once("};"));
    let names: Vec<&str> = (all.ok_or("no se entiende la Pokédex")?.0.lines())
        .map(|l| l.split("//").next().unwrap_or("").trim().trim_end_matches(','))
        .filter(|l| l.starts_with("NATIONAL_DEX_"))
        .collect();
    let numbered = |id: &String| {
        let name = id.replacen("SPECIES_", "NATIONAL_DEX_", 1);
        let n = names.iter().position(|one| *one == name).ok_or_else(|| format!("{name} no tiene número"))?;
        Ok::<_, String>(n as u32)
    };
    let list = named("el orden", order::load(host, &project.root))?.list;
    let numbers = list.iter().map(numbered).collect::<Res<Vec<u32>>>()?;
    if !numbers.contains(&AMONG.1) || numbers.len() < 3 {
        return Err(format!("el orden no es el que se puso: {list:?}"));
    }
    match after(rom, simbolos, &numbers)? {
        next if FIRST.contains(&next) => Ok(()),
        next => Err(format!("detrás de los propios no siguen los del juego, sino el {next}")),
    }
}
