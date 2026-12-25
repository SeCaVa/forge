//! A copy of the project, a story with things to have done already, a test that starts in the middle of it, the whole
//! project taken away in a file, and the way back to the copy.

use forge_core::copies::{self, pack};
use forge_core::hooks::Spot;
use forge_core::host::Host;
use forge_core::moment::{self, Moment, Named};
use forge_core::project::{Game, Project};
use forge_core::scene::{self, MapScenes};
use forge_core::story::{self, Chapter};
use forge_core::{gamedata, map, trainers};
use serde_json::{json, Value};

type Res<T> = Result<T, String>;

const COPY: &str = "Antes de la prueba";
const MOMENT: &str = "Antes del gimnasio";
/// Numbers nothing else in the game has together: they are looked for in it.
const LEVELS: [u16; 2] = [37, 41];
const AMOUNT: u16 = 73;
const COUNT: u16 = 4321;
const MONEY: u32 = 54_321;

fn town(game: Game) -> &'static str {
    match game {
        Game::Emerald => "LittlerootTown",
        Game::Firered => "PalletTown_Frlg",
    }
}

fn named<T, E: std::fmt::Display>(what: &str, r: Result<T, E>) -> Res<T> {
    r.map_err(|e| format!("{what}: {e}"))
}

/// Tiles of floor with nothing on them, every other one.
fn free(host: &Host, root: &str, name: &str, wanted: usize) -> Res<Vec<(i64, i64)>> {
    let v = named(name, map::render(host, root, name))?;
    let (w, h) = (v.width as i64, v.height as i64);
    let floor = |x: i64, y: i64| {
        let i = (y * w + x) as usize;
        v.walk[i] >> 4 == 0 && v.door.get(i).copied().unwrap_or(0) == 0 && v.events.iter().all(|e| (e.x, e.y) != (x, y))
    };
    let tiles: Vec<(i64, i64)> = (1..h - 1)
        .flat_map(|y| (1..w - 1).map(move |x| (x, y)))
        .filter(|&(x, y)| (x + y) % 2 == 0 && floor(x, y))
        .take(wanted)
        .collect();
    if tiles.len() < wanted {
        return Err(format!("{name} solo tiene {} casillas libres", tiles.len()));
    }
    Ok(tiles)
}

/// Keeps a copy, makes a story of one chapter in the first town and keeps the moment right after it with a name.
/// Gives where and from when the test starts.
pub fn poner(host: &Host, project: &Project) -> Res<(Spot, Moment)> {
    let root = project.root.as_str();
    let place = town(project.manifest.game);
    named("guardar una copia", copies::save(host, root, COPY))?;

    let kit = named("entrenadores", trainers::kit(host, root, project.manifest.game))?;
    let pic = kit.pics.iter().find(|p| !p.other_game && p.class.is_some()).ok_or("sin imágenes de entrenador")?;
    let data = named("datos del juego", gamedata::load(host, root))?;
    let sprite = &data.sprites.iter().find(|c| c.id == "OBJ_EVENT_GFX_BOY_1").ok_or("sin dibujos")?.id;
    let at = free(host, root, place, 4)?;
    let person = |n: usize, id: &str, more: Value| {
        let mut who = json!({ "id": id, "name": id, "sprite": sprite, "x": at[n].0, "y": at[n].1 });
        who.as_object_mut().unwrap().extend(more.as_object().cloned().unwrap_or_default());
        who
    };
    let give = json!({ "kind": "item", "item": "ITEM_POTION", "amount": 1, "before": "Toma.", "after": "¡Suerte!" });
    let fighter = json!({ "name": "Forjada", "pic": pic.id, "class": pic.class, "team": [{ "species": "SPECIES_RATTATA", "level": 9 }] });
    let scenes: MapScenes = named(
        "las escenas",
        serde_json::from_value(json!({
            "npcs": [
                person(0, "abuela", json!({ "does": give })),
                person(1, "rival", json!({ "does": { "kind": "battle", "fighter": fighter, "sight": 0,
                    "intro": "¡Ahora verás!", "defeat": "¡Vaya!", "after": "Bien." } })),
                person(2, "cartero", json!({ "scene": [
                    { "type": "say", "text": "Me voy." },
                    { "type": "set_flag", "flag": "carta entregada", "value": true },
                    { "type": "set_var", "var": "cartas", "op": "set", "value": COUNT },
                    { "type": "hide", "npc": "cartero" },
                ] })),
            ],
            "autos": [{ "id": "llegada", "when": { "kind": "arrive" }, "does": { "kind": "tell", "texts": ["Empieza la prueba."] } }],
        })),
    )?;
    named("guardar las escenas", scene::save_map(host, root, place, &scenes))?;
    let mut tale = named("la historia", story::load(host, root))?;
    tale.chapters.retain(|c| !c.places.iter().any(|p| p == place));
    tale.chapters.push(Chapter { name: "La carta forjada".into(), places: vec![place.into()], ..Default::default() });
    let tale = named("guardar la historia", story::save(host, root, &tale))?;

    let view = named("ver las situaciones", moment::view(host, project))?;
    let chapter = tale.chapters.last().unwrap();
    let done = &view.chapters.iter().find(|c| c.id == chapter.id).ok_or("sin el capítulo")?.played;
    let left = (done.items.get("ITEM_POTION"), done.beaten.len(), done.vars.get("cartas"), done.marks.len());
    if left != (Some(&1), 1, Some(&COUNT), 3) || view.flags != ["carta entregada"] {
        return Err(format!("jugar el capítulo no deja lo que tiene que dejar: {left:?}"));
    }
    let moment: Moment = named(
        "la situación",
        serde_json::from_value(json!({
            "team": { "kind": "own", "mons": [
                { "species": "SPECIES_TREECKO", "level": LEVELS[0], "moves": ["MOVE_SURF", "MOVE_FLY"] },
                { "species": "SPECIES_MUDKIP", "level": LEVELS[1] },
            ] },
            "badges": 3, "money": MONEY, "until": chapter.id,
            "items": [{ "item": "ITEM_POTION", "amount": AMOUNT - 1 }],
        })),
    )?;
    let kept = Named { id: String::new(), name: MOMENT.into(), moment };
    let all = named("guardar la situación", moment::save(host, root, &kept))?;
    let kept = all.into_iter().find(|n| n.name == MOMENT).ok_or("la situación no se ha guardado")?;
    named("recordar la situación", moment::remember(host, root, &kept.moment))?;
    let id = named(place, map::render(host, root, place))?.id;
    Ok((Spot { map: id, x: at[3].0, y: at[3].1 }, kept.moment))
}

const ROM: usize = 0x0800_0000;

/// What is in the lists the game of the test reads when it begins (see `moment/engine.rs`). `simbolos` is the list of
/// the linker (`.map`).
pub fn comprobar(rom: &[u8], simbolos: &str) -> Res<()> {
    let address = |name: &str| -> Res<usize> {
        let line = |line: &str| {
            let mut words = line.split_whitespace();
            let at = usize::from_str_radix(words.next()?.trim_start_matches("0x"), 16).ok()?;
            (words.last()? == name && (ROM..ROM + rom.len()).contains(&at)).then(|| at - ROM)
        };
        simbolos.lines().find_map(line).ok_or_else(|| format!("no está en el juego: {name}"))
    };
    let half = |at: usize| rom.get(at..at + 2).map_or(0, |b| u16::from_le_bytes([b[0], b[1]]));
    // The rows of a list, up to the one of nothing.
    let rows = |name: &str, wide: usize| -> Res<Vec<Vec<u16>>> {
        let at = address(&format!("gForgeSituacion{name}"))?;
        let row = |n: usize| (0..wide).map(|i| half(at + (n * wide + i) * 2)).collect::<Vec<_>>();
        Ok((0..200).map(row).take_while(|r| r[0] != 0).collect())
    };
    let check = |ok: bool, what: String| if ok { Ok(()) } else { Err(format!("la situación de la prueba: {what}")) };
    address("ForgeSituacion")?;
    let team = rows("Equipo", 6)?;
    // Treecko and Mudkip have their numbers of the Pokédex; the second one knows the moves of its level.
    let theirs: Vec<(u16, u16, usize)> =
        team.iter().map(|r| (r[0], r[1], r[2..].iter().filter(|&&m| m != 0).count())).collect();
    check(theirs == [(252, LEVELS[0], 2), (258, LEVELS[1], 0)], format!("el equipo es {theirs:?}"))?;
    let bag = rows("Bolsa", 2)?;
    check(bag.len() == 1 && bag[0][1] == AMOUNT, format!("la bolsa es {bag:?}"))?;
    let counters = rows("Contadores", 2)?;
    check(counters.len() == 1 && counters[0][1] == COUNT, format!("los contadores son {counters:?}"))?;
    let beaten = rows("Vencidos", 1)?.len();
    check(beaten == 1, format!("hay {beaten} entrenadores vencidos"))?;
    // Three badges, the team in the menu, the letter, the present, the scene of arriving and the postman who left.
    let on = rows("MarcasPuestas", 1)?;
    check(on.len() == 8 && on[1][0] == on[0][0] + 1 && on[2][0] == on[0][0] + 2, format!("las marcas son {on:?}"))?;
    let off = rows("MarcasQuitadas", 1)?;
    check(off.is_empty(), format!("se quitan {off:?}"))?;
    let money = MONEY.to_le_bytes();
    let code = address("ForgeSituacion")?;
    check(rom[code..(code + 0x200).min(rom.len())].windows(4).any(|w| w == money), "el dinero".into())
}

/// The project in a file, that has to be the same project, and back to the copy of the beginning.
pub fn quitar(host: &Host, project: &Project) -> Res<()> {
    let root = project.root.as_str();
    let file = std::env::temp_dir().join(format!("forge-prueba-{}.zip", std::process::id()));
    let path = file.to_string_lossy().to_string();
    let packed = pack::save(host, root, &path, false, |_| {});
    let parent = root.rsplit_once('/').map_or("/", |(dir, _)| dir);
    let found = pack::look(host, parent, &path);
    let _ = std::fs::remove_file(&file);
    let (packed, found) = (named("guardar en un archivo", packed)?, named("mirar el archivo", found)?);
    if found.files != packed.files || found.name != project.manifest.name {
        return Err(format!("en el archivo hay {} cosas y se guardaron {}", found.files, packed.files));
    }
    let view = named("ver las copias", copies::view(host, root))?;
    let copy = view.copies.iter().find(|c| c.name.as_deref() == Some(COPY)).ok_or("la copia no está")?;
    if copy.same || copy.touched.is_empty() {
        return Err("la lista de copias dice que no ha cambiado nada".into());
    }
    let back = named("volver a la copia", copies::go_back(host, root, &copy.id))?;
    if back.files == 0 || back.saved.is_none() {
        return Err("volver a la copia no cambia nada o no guarda cómo estaba".into());
    }
    let view = named("ver las copias", copies::view(host, root))?;
    if !view.copies.iter().any(|c| c.id == copy.id && c.same) {
        return Err("tras volver, el proyecto no es el de la copia".into());
    }
    let left = ["src/forge_situacion.c", moment::FILE].map(|rel| host.file(root, rel).exists());
    if left.contains(&true) {
        return Err(format!("tras volver se quedan archivos de la situación: {left:?}"));
    }
    Ok(())
}
