//! What the options screen and the menu of the battles say, and the colours of the game's own screens.

use forge_core::host::Host;
use forge_core::menus::{self, Menus, Room, Which};
use forge_core::project::{Game, Project};

type Res<T> = Result<T, String>;

/// Made up, and with nothing but plain letters: they are looked for in the game letter by letter.
const TITLE: &str = "Ajustes de Prueba";
const LINES: [(&str, &str); 7] = [
    ("opt_speed", "Prisa al leer"),
    ("opt_scene", "Ver ataques"),
    ("opt_style", "Al relevar"),
    ("opt_sound", "Altavoces"),
    ("opt_buttons", "Botones L R"),
    ("opt_frame", "Orla"),
    ("opt_exit", "Dejarlo como queda"),
];
const ANSWERS: [(&str, &str); 13] = [
    ("opt_slow", "Baja"),
    ("opt_mid", "Media"),
    ("opt_fast", "Alta"),
    ("opt_scene_on", "Siempre"),
    ("opt_scene_off", "Nunca"),
    ("opt_shift", "Relevo"),
    ("opt_set", "Aguanta"),
    ("opt_mono", "Uno"),
    ("opt_stereo", "Dos"),
    ("opt_normal", "Nada"),
    ("opt_lr", "Pasan"),
    ("opt_la", "Elige"),
    ("opt_type", "Num"),
];
const BATTLE: [(&str, &str); 4] =
    [("battle_fight", "Pega"), ("battle_bag", "Alforja"), ("battle_pokemon", "Grupo"), ("battle_run", "Corre")];
const SAFARI: [&str; 4] = ["Lanza", "Echa", "Sigilo", "Vuelve"];

/// The colour of all the screens but one, and its own.
const ORANGE: &str = "#ee8331";
const VIOLET: &str = "#6a4a94";
/// The orange as the console has it.
const BACKGROUND: [u16; 3] = [29, 16, 6];

fn named<T, E: std::fmt::Display>(what: &str, r: Result<T, E>) -> Res<T> {
    r.map_err(|e| format!("{what}: {e}"))
}

fn safari(game: Game) -> [&'static str; 4] {
    match game {
        Game::Emerald => ["safari_ball", "safari_block", "safari_near", "safari_run"],
        Game::Firered => ["safari_ball", "safari_bait", "safari_rock", "safari_run"],
    }
}

/// Everything this part offers, with the functions the app calls.
pub fn poner(host: &Host, project: &Project) -> Res<()> {
    let view = named("los menús", menus::view(host, project))?;
    if view.rooms.len() != menus::ROOMS.len() {
        return Err(format!("solo se pueden cambiar los colores de {} pantallas", view.rooms.len()));
    }
    let safari = safari(project.manifest.game).into_iter().zip(SAFARI);
    let all = LINES.into_iter().chain(ANSWERS).chain(BATTLE).chain(safari).chain([("opt_title", TITLE)]);
    // What the other parts have said of the menus stays.
    let mut mine: Menus = view.settings;
    let words: Vec<(&str, &str)> = all.collect();
    mine.words.extend(words.iter().map(|(id, word)| (id.to_string(), word.to_string())));
    for room in menus::ROOMS {
        mine.tints.insert(room, if room == Room::Shop { VIOLET } else { ORANGE }.into());
    }
    let wrong = named("las palabras", menus::check(host, project, &mine))?;
    if !wrong.is_empty() {
        return Err(format!("no caben: {wrong:?}"));
    }
    let kept = named("los menús", menus::save(host, project, &mine))?;
    if kept != mine {
        return Err("no se guarda todo lo que se ha puesto".into());
    }
    for which in [Which::Options, Which::Battle, Which::Safari] {
        named("una vista previa", menus::preview(host, project, &mine, which))?;
    }
    let shown = named("las pantallas", menus::screens(host, project, &mine, None))?;
    if shown.iter().map(|s| s.pictures.len()).sum::<usize>() < menus::ROOMS.len() {
        return Err("falta la vista de alguna pantalla".into());
    }
    Ok(())
}

/// Takes it all back. What the other parts have said of the menus stays.
pub fn quitar(host: &Host, project: &Project) -> Res<()> {
    let mut left = named("los menús", menus::load(host, &project.root))?;
    let mine = ["opt_", "battle_", "safari_"];
    left.words.retain(|id, _| !mine.iter().any(|m| id.starts_with(m)));
    left.tints.clear();
    named("los menús", menus::save(host, project, &left)).map(|_| ())
}

// ---------------------------------------------------------------- the game that came out

/// Where something is in the ROM. The linker says it as `0x08123456  name`.
fn at(symbols: &str, name: &str) -> Res<usize> {
    let place = |line: &str| {
        let mut words = line.split_whitespace();
        let at = usize::from_str_radix(words.next()?.trim_start_matches("0x"), 16).ok()?;
        (words.last()? == name).then_some(at & 0x1FF_FFFF)
    };
    symbols.lines().find_map(place).ok_or_else(|| format!("no está en el juego: {name}"))
}

/// The data of a file of the engine.
fn data<'a>(rom: &'a [u8], symbols: &str, file: &str) -> Res<&'a [u8]> {
    let number = |word: &str| usize::from_str_radix(word.trim_start_matches("0x"), 16).ok();
    let place = |line: &str| match line.split_whitespace().collect::<Vec<_>>()[..] {
        [".rodata", at, size, f] if f.ends_with(&format!("/{file}.o")) => {
            Some((number(at)? & 0x1FF_FFFF, number(size)?)).filter(|p| p.1 > 0)
        }
        _ => None,
    };
    let found = symbols.lines().find_map(place).and_then(|(at, size)| rom.get(at..at + size));
    found.ok_or_else(|| format!("no está en el juego: {file}"))
}

/// A text as the game keeps it.
fn text(words: &str) -> Vec<u8> {
    let one = |c: char| match c {
        'A'..='Z' => 0xBB + (c as u8 - b'A'),
        'a'..='z' => 0xD5 + (c as u8 - b'a'),
        _ => 0,
    };
    words.chars().map(one).collect()
}

/// The whole of a text, with the mark of its end.
fn whole(words: &str) -> Vec<u8> {
    [text(words), vec![0xFF]].concat()
}

/// The text that four bytes of the game point at, without the mark of its end. `None`: they point at nothing.
fn told<'a>(rom: &'a [u8], four: &[u8]) -> Option<&'a [u8]> {
    let place = u32::from_le_bytes(four.try_into().ok()?);
    let from = rom.get((place >> 25 == 4).then_some(place as usize & 0x1FF_FFFF)?..)?;
    from.split(|b| *b == 0xFF).next()
}

/// Two lines of two words, with the order that leaves the second ones in their column.
fn orders(words: [&str; 4]) -> Vec<u8> {
    const COLUMN: [u8; 3] = [0xFC, 0x13, 56];
    let [a, b, c, d] = words.map(text);
    [a, COLUMN.to_vec(), b, vec![0xFE], c, COLUMN.to_vec(), d, vec![0xFF]].concat()
}

/// The lists of colours the game has by name, and the place of each where there is one that was turned.
const TURNED: [(&str, usize); 15] = [
    ("gPartyMenuBg_Pal", 16 + 5),
    ("gPartyMenuBg_Pal", 3 * 16 + 5),
    ("gSummaryScreen_Pal", 12),
    ("gSummaryScreen_Pal", 16 + 15),
    ("gSummaryScreen_Pal", 2 * 16 + 15),
    ("gSummaryScreen_Pal", 3 * 16 + 15),
    ("gSummaryScreen_Pal", 4 * 16 + 3),
    ("gBagScreenMale_Pal", 12),
    ("gBagScreenFemale_Pal", 12),
    ("gPokedexBgHoenn_Pal", 12),
    ("gPokedexBgNational_Pal", 12),
    ("gPokedexSearchMenu_Pal", 13),
    ("gStorageSystemPartyMenu_Pal", 5),
    ("gNamingScreenMenu_Pal", 13),
    ("gNamingScreenMenu_Pal", 16 + 13),
];

/// Looks inside the compiled game for what [`poner`] did. `simbolos`: what each thing is called and where it is, as
/// the `.map` next to the ROM says it.
pub fn comprobar(rom: &[u8], simbolos: &str) -> Res<()> {
    let options = data(rom, simbolos, "option_menu")?;
    let has = |piece: &[u8]| options.windows(piece.len()).any(|w| w == piece);
    if !has(&whole(TITLE)) {
        return Err(format!("la pantalla de opciones no dice «{TITLE}»"));
    }
    // The names of the lines are anywhere in the game: what the screen has is where each one is, in their order.
    let list: Vec<&[u8]> = options.chunks_exact(4).filter_map(|four| told(rom, four)).collect();
    if !list.windows(LINES.len()).any(|seven| seven.iter().zip(LINES).all(|(line, (_, word))| *line == text(word))) {
        return Err("la pantalla de opciones no tiene los nombres de las líneas".into());
    }
    // Each answer after the orders that give it its colour.
    for (_, word) in ANSWERS {
        if !has(&[vec![0xFC, 1, 6, 0xFC, 3, 7], text(word), vec![0xFF]].concat()) {
            return Err(format!("la pantalla de opciones no tiene la respuesta «{word}»"));
        }
    }
    let [r, g, b] = BACKGROUND;
    if !has(&(r | g << 5 | b << 10).to_le_bytes()) {
        return Err("el fondo de la pantalla de opciones no es el elegido".into());
    }

    if !rom[at(simbolos, "gText_BattleMenu")?..].starts_with(&orders(BATTLE.map(|w| w.1))) {
        return Err("el menú de los combates no dice lo que se puso".into());
    }
    let red = rom.get(0xAC..0xAF) == Some(b"BPR");
    let safari = &rom[at(simbolos, if red { "gText_SafariZoneMenuFrlg" } else { "gText_SafariZoneMenu" })?..];
    // The one of FireRed begins with the orders about its colours.
    if !(0..12).any(|n| safari[n..].starts_with(&orders(SAFARI))) {
        return Err("el menú de la Zona Safari no dice lo que se puso".into());
    }

    let colour = |name: &str, place: usize| -> Res<[u16; 3]> {
        let at = at(simbolos, name)? + place * 2;
        let c = rom.get(at..at + 2).map(|b| u16::from_le_bytes([b[0], b[1]])).ok_or(format!("{name} se sale"))?;
        Ok([c & 31, c >> 5 & 31, c >> 10 & 31])
    };
    for (name, place) in TURNED {
        let [r, g, b] = colour(name, place)?;
        // More red than green and more green than blue. None of them is like that in the game.
        if r < g + 2 || g < b + 2 {
            return Err(format!("un color de {name} no se ha vuelto naranja: {:?}", [r, g, b]));
        }
    }
    let [r, g, b] = colour("gShopMenu_Pal", 10)?;
    if b < r + 2 || r <= g {
        return Err(format!("la tienda no se ha vuelto violeta: {:?}", [r, g, b]));
    }
    Ok(())
}
