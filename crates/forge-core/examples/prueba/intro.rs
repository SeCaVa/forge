//! An opening of one's own and two movies that a scene of the game plays, one after the other: the first one gives
//! the game back and the last one ends it. All the pictures are made up here, with colours nobody else has.

use forge_core::cover::{self, Cover};
use forge_core::hooks::Spot;
use forge_core::host::Host;
use forge_core::movie::{self, Movie, Uploads, INTRO};
use forge_core::project::{Game, Project};
use forge_core::{boot, gamedata, map, scene};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};

type Res<T> = Result<T, String>;

/// The scene that plays the two movies, when the player arrives somewhere.
const SCENE: &str = "peliculas";
/// The names Forge gives them, from «A mitad» and «El final».
pub const BETWEEN: &str = "amitad";
pub const LAST: &str = "elfinal";
const W: usize = 240;
const H: usize = 160;

fn named<T, E: std::fmt::Display>(what: &str, r: Result<T, E>) -> Res<T> {
    r.map_err(|e| format!("{what}: {e}"))
}

/// A town where nothing of the game's own happens on arriving.
fn town(game: Game) -> &'static str {
    match game {
        Game::Emerald => "OldaleTown",
        Game::Firered => "LavenderTown_Frlg",
    }
}

/// The colours of a picture, as the console has them: five bits each, and no two pictures share any.
fn colours(n: usize) -> [[u8; 3]; 6] {
    let n = n as u8;
    [0u8, 1, 2, 3, 4, 5].map(|k| [3 + k * 4 + n % 2, 29 - k * 4 - n, 5 + n * 5 + (k & 1)])
}

/// Triangles of those six colours, different from one picture to another, up to every edge of the screen.
fn drawn(n: usize) -> Vec<u8> {
    let palette = colours(n);
    let px: Vec<[u8; 4]> = (0..W * H)
        .map(|i| {
            let (x, y) = (i % W, i / W);
            let side = if (x % 48) * 40 > (y % 40) * 48 { 3 } else { 0 };
            let [r, g, b] = palette[(x / 48 + (y / 40) * (n + 1)) % 3 + side].map(|c| c << 3 | c >> 2);
            [r, g, b, 255]
        })
        .collect();
    crate::png(W, H, &px)
}

fn movies(project: &Project, person: &str) -> Vec<Movie> {
    let (song, creature) = match project.manifest.game {
        Game::Emerald => ("MUS_LITTLEROOT", "SPECIES_TREECKO"),
        Game::Firered => ("MUS_RG_PALLET", "SPECIES_BULBASAUR"),
    };
    let movie = |value: serde_json::Value| -> Movie { serde_json::from_value(value).expect("película") };
    vec![
        // One scene of each kind: letters alone, a picture that stays still (the one that is looked for on the
        // screen), pictures that take turns with a Pokémon in front, one that moves and one that shakes.
        movie(json!({ "id": INTRO, "music": song, "scenes": [
            { "text": "SeCaVa Forge\npresenta", "place": "middle", "seconds": 2 },
            { "pictures": ["dibujo0"], "text": "Un dibujo quieto y dos\nrenglones de prueba.", "seconds": 5 },
            { "pictures": ["dibujo1", "dibujo2"], "every": 0.5, "seconds": 3, "enter": "slide", "leave": "blinds",
              "front": { "who": { "kind": "pokemon", "id": creature, "which": "battle" }, "how": "cross", "from": "right" } },
            { "pictures": ["dibujo1"], "seconds": 3, "motion": "left", "points": 40, "enter": "white", "leave": "cut",
              "front": { "who": { "kind": "person", "id": person }, "how": "arrive", "from": "left", "x": 60, "y": 140 } },
            { "colour": "#284878", "text": "Y un cuadro, para acabar.", "box": true, "seconds": 3, "motion": "shake", "enter": "cut", "leave": "slide" }
        ] })),
        movie(json!({ "name": "A mitad", "music": song, "after": "play", "scenes": [
            { "pictures": ["dibujo3"], "text": "Esto pasa a mitad.", "place": "top", "seconds": 5 }
        ] })),
        movie(json!({ "name": "El final", "after": "title", "scenes": [
            { "pictures": ["dibujo4"], "text": "Fin de la prueba.", "dark": true, "seconds": 5, "enter": "white", "leave": "white" }
        ] })),
    ]
}

/// The opening, and the movies in a scene of a town, with the functions the app calls.
pub fn poner(host: &Host, project: &Project) -> Res<()> {
    let root = project.root.as_str();
    let data = named("datos del juego", gamedata::load(host, root))?;
    let person = &data.sprites.first().ok_or("no hay personas")?.id;
    let mut ids = Vec::new();
    for m in movies(project, person) {
        let names: BTreeSet<&String> = m.scenes.iter().flat_map(|s| &s.pictures).collect();
        let sent = |name: &&String| {
            let n = name.trim_start_matches("dibujo").parse().expect("un número");
            (name.to_string(), forge_core::picture::data_url(&drawn(n)))
        };
        let pictures: BTreeMap<String, String> = names.iter().map(sent).collect();
        let pictures = named("imágenes", Uploads::read(&pictures))?;
        let shown = named("ver una película", movie::preview(host, project, &m, &pictures))?;
        if shown.scenes.iter().any(|s| s.fewer_colours || s.pictures.is_empty()) {
            return Err(format!("«{}» pierde colores", m.name));
        }
        let kept = named("guardar una película", movie::save(host, project, &m, &pictures))?;
        ids.push(kept.id);
    }
    if ids != [INTRO, BETWEEN, LAST] {
        return Err(format!("se han guardado como {ids:?}"));
    }
    let mine = Cover { own_intro: true, ..Cover::default() };
    named("portada", cover::save(host, project, &mine, Default::default()))?;

    let place = town(project.manifest.game);
    let mut scenes = named("escenas", scene::load_map(host, root, place))?;
    let blocks = json!([{ "type": "movie", "movie": BETWEEN }, { "type": "wait", "seconds": 1 }, { "type": "movie", "movie": LAST }]);
    let auto = json!({ "id": SCENE, "when": { "kind": "arrive" }, "once": false, "scene": blocks });
    scenes.autos = vec![named("escenas", serde_json::from_value(auto))?];
    named("escenas", scene::save_map(host, root, place, &scenes))?;
    let issues = named("comprobar escenas", scene::check(host, root, &data))?;
    if !issues.is_empty() {
        return Err(format!("las escenas tienen problemas: {issues:?}"));
    }
    Ok(())
}

/// Where to start the game for that scene to start.
pub fn sitio(host: &Host, project: &Project) -> Res<Spot> {
    let place = town(project.manifest.game);
    let v = named(place, map::render(host, &project.root, place))?;
    let (w, h) = (v.width, v.height);
    let free = |&i: &usize| v.walk[i] >> 4 == 0 && v.door.get(i).copied().unwrap_or(0) == 0;
    let taken = |&i: &usize| !v.events.iter().any(|e| (e.x, e.y) == ((i % w) as i64, (i / w) as i64));
    let mut from_the_middle = (h / 2 * w..w * h).chain(0..h / 2 * w).filter(free);
    let i = from_the_middle.find(taken).ok_or_else(|| format!("{place} no tiene suelo libre"))?;
    Ok(Spot { map: v.id.clone(), x: (i % w) as i64, y: (i / w) as i64 })
}

/// The game has the code of the three and the colours of every picture, as they were drawn.
pub fn comprobar(rom: &[u8], simbolos: &str) -> Res<()> {
    let names = ["ForgeIntro".to_string(), format!("ForgePelicula_{BETWEEN}"), format!("ForgePelicula_{LAST}")];
    if let Some(gone) = names.iter().find(|n| !simbolos.contains(n.as_str())) {
        return Err(format!("el juego no tiene {gone}"));
    }
    let word = |[r, g, b]: [u8; 3]| u16::from(r) | u16::from(g) << 5 | u16::from(b) << 10;
    let words: Vec<u16> = rom.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect();
    // One after another, in whatever order. The two that take turns have them together.
    for scene in [&[0][..], &[1, 2], &[1], &[3], &[4]] {
        let want: BTreeSet<u16> = scene.iter().flat_map(|&n| colours(n)).map(word).collect();
        let there = |run: &[u16]| want.contains(&run[0]) && run.iter().copied().collect::<BTreeSet<u16>>() == want;
        if want.len() != scene.len() * 6 || !words.windows(want.len()).any(there) {
            return Err(format!("en el juego no están los colores de los dibujos {scene:?}"));
        }
    }
    Ok(())
}

/// The still picture with letters of a movie, as Forge shows it, seen on the screen of the game with nobody touching
/// the buttons.
pub fn se_ve(host: &Host, project: &Project, rom: &str, id: &str) -> Res<String> {
    let all = named("películas", movie::load(host, &project.root))?;
    let m = all.iter().find(|m| m.id == id).ok_or_else(|| format!("falta «{id}»"))?;
    let shown = named("ver una película", movie::preview(host, project, m, &Uploads::default()))?;
    let still = |s: &&movie::ShownScene| (s.width, s.height) == (W, H) && s.took.len() == 1 && s.figure.is_none();
    let s = shown.scenes.iter().find(still).ok_or("no tiene un dibujo quieto")?;
    let mut want = crate::pixels(s.pictures[0].bytes())?;
    if let Some(words) = &s.words {
        for (at, over) in want.iter_mut().zip(letters(words.bytes())?) {
            *at = over.unwrap_or(*at);
        }
    }
    // The emulator's screen and Forge's round a colour of the game in the same way, or almost.
    let near = |a: &[u8; 3], b: &[u8; 3]| (0..3).all(|c| a[c].abs_diff(b[c]) <= 8);
    let mut best = (0.0f32, 0);
    for frames in (200..=3000).step_by(80) {
        let shot = named("pantalla", boot::untouched(host, rom, frames))?;
        let now = crate::pixels(&named(&shot, std::fs::read(host.host_path(&shot)))?)?;
        let same = now.iter().zip(&want).filter(|(a, b)| near(a, b)).count() as f32 * 100.0 / want.len() as f32;
        if same > best.0 {
            best = (same, frames);
        }
        if same > 99.5 {
            break;
        }
    }
    if best.0 > 99.5 {
        return Ok(format!("a los {} fotogramas, el {:.1} % de la pantalla es como Forge la enseña", best.1, best.0));
    }
    Err(format!(
        "«{id}» no se ve como Forge la enseña: lo que más se parece, a los {} fotogramas, es el {:.1} %",
        best.1, best.0
    ))
}

/// The points of a picture that is see-through where there is nothing.
fn letters(bytes: &[u8]) -> Res<Vec<Option<[u8; 3]>>> {
    let mut reader = named("letras", png::Decoder::new(std::io::Cursor::new(bytes)).read_info())?;
    let mut px = vec![0; reader.output_buffer_size().ok_or("letras")?];
    named("letras", reader.next_frame(&mut px))?;
    Ok(px.chunks_exact(4).map(|c| (c[3] > 0).then_some([c[0], c[1], c[2]])).collect())
}

/// The game's own opening again, no scene that plays anything, and no movies.
pub fn quitar(host: &Host, project: &Project) -> Res<()> {
    let root = project.root.as_str();
    let place = town(project.manifest.game);
    let mut scenes = named("escenas", scene::load_map(host, root, place))?;
    scenes.autos.retain(|a| a.id != SCENE);
    named("escenas", scene::save_map(host, root, place, &scenes))?;
    if movie::remove(host, root, INTRO).is_ok() {
        return Err("se ha podido quitar la intro que sale en el juego".into());
    }
    named("portada", cover::save(host, project, &Cover::default(), Default::default()))?;
    for id in [INTRO, BETWEEN, LAST] {
        named("quitar una película", movie::remove(host, root, id))?;
    }
    let left = named("películas", movie::load(host, root))?.len();
    let pictures = std::fs::read_dir(host.file(root, "forge/peliculas")).map_or(0, |d| d.count());
    match left + pictures {
        0 => Ok(()),
        _ => Err(format!("quedan {left} películas y {pictures} imágenes")),
    }
}
