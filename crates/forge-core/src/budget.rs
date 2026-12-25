//! What the screens cost.
//!
//! On Windows every file of the project is a trip into WSL and back, and a screen that reads the whole project one
//! file at a time (more than 900 maps, 400 sprites) takes many seconds there for what is instant on Linux. These
//! tests run the calls the screens make over a real engine (`FORGE_TEST_DECOMP`, which is only read), fetching the
//! way the app does on Windows, and add up what their trips take there (see [`fsx::wait`]): one of them going back
//! to reading the project file by file fails here, where no test of what it answers would notice.

use crate::drawings::{self, New, Subject, Which};
use crate::host::Host;
use crate::project::{Base, Engine, Game, Manifest, Project, MANIFEST_FORMAT};
use crate::{cover, fsx, gamedata, map, mapedit, menus, movie, pokemon, scene, sound, sprite, things, trainers};

/// What `op` answers, the trips it took and the milliseconds they take from Windows.
fn cost<T>(op: impl FnOnce() -> T) -> (T, u64, u128) {
    let (trips, wait) = (fsx::trips(), fsx::wait());
    let out = op();
    (out, fsx::trips() - trips, (fsx::wait() - wait).as_millis())
}

/// Runs `op` fetching as on Windows and holds it to a wait of `most` milliseconds there. Gives its answer.
fn within<T>(what: &str, most: u128, op: impl FnOnce() -> T) -> T {
    fsx::anywhere(true);
    let (out, trips, ms) = cost(op);
    fsx::anywhere(false);
    println!("{what}: {trips} viajes a los archivos, unos {ms} ms en Windows (tope {most})");
    assert!(ms <= most, "{what}: {trips} viajes a los archivos, unos {ms} ms en Windows, y no debería pasar de {most}");
    out
}

fn text<T: serde::Serialize>(v: &T) -> String {
    serde_json::to_string(v).unwrap()
}

#[test]
fn the_screens_do_not_keep_anyone_waiting() {
    let Ok(root) = std::env::var("FORGE_TEST_DECOMP") else { return };
    let (h, root) = (Host::Native, root.as_str());
    // The most each one may take, in milliseconds on Windows: about twice what it takes today, and a small part of
    // the three to six seconds that reading the 941 maps of a project one by one takes there.
    for (game, town) in [(Game::Emerald, "LittlerootTown"), (Game::Firered, "PalletTown_Frlg")] {
        // Opening the project: the list of maps, the game's lists and every sprite to choose from.
        let maps = within("lista de mapas", 250, || map::list(&h, root).unwrap());
        assert!(maps.len() > 400, "{}", maps.len());
        let data = within("datos del juego", 150, || gamedata::load_as(&h, root, game, Base::Castellano).unwrap());
        let ids: Vec<String> = data.sprites.iter().map(|s| s.id.clone()).collect();
        let pics = within("imágenes de personajes", 350, || sprite::pictures(&h, root, &ids).unwrap());
        assert!(pics.len() > 200, "{}", pics.len());

        // Opening a map: its drawing, what it can be painted with, what is wrong with it, its doors.
        let view = within("ver un mapa", 300, || map::render(&h, root, town).unwrap());
        let palette = within("con qué se pinta un mapa", 450, || map::palette(&h, root, town).unwrap());
        within("comprobar un mapa", 300, || mapedit::check_map(&h, root, town).unwrap());
        within("comprobar todos los mapas", 400, || mapedit::check(&h, root).unwrap());
        within("puertas que van juntas", 250, || mapedit::door_group(&h, root, town, 0).unwrap());
        within("dibujo propio", 250, || mapedit::own_layout(&h, root, town).unwrap());
        // A new map: its name is looked up among the maps of the two games as soon as it is typed.
        assert!(within("nombre para un mapa nuevo", 300, || mapedit::name_free(&h, root, "PuebloAzahar").unwrap()));

        // The scenes of the whole project, and what a trainer is made with.
        within("comprobar las escenas", 500, || scene::check(&h, root, &data).unwrap());
        let kit = within("material de entrenadores", 100, || trainers::kit(&h, root, game).unwrap());
        let faces = within("imágenes de entrenadores", 250, || trainers::pictures(&h, root, &kit));
        assert!(faces.len() > 50, "{}", faces.len());

        // The person's own Pokémon: the list, what one is made with, and the one it is like with its tints.
        within("Pokémon propios", 100, || pokemon::view(&h, root).unwrap());
        within("material de un Pokémon", 250, || pokemon::kit(&h, root).unwrap());
        within("cómo es un Pokémon", 250, || pokemon::model(&h, root, "SPECIES_TREECKO").unwrap());
        within("cómo se ve un Pokémon", 300, || pokemon::show(&h, root, "SPECIES_TREECKO").unwrap());

        // What there is to draw, choosing it by its picture, and each kind of drawing opened to be changed.
        let there = within("qué se puede dibujar", 150, || drawings::view(&h, root).unwrap());
        let items = within("imágenes de los objetos", 250, || drawings::item_pictures(&h, root).unwrap());
        assert!(items.len() > 400, "{}", items.len());
        let hero: Vec<Subject> = there.heroes[0].iter().map(|p| p.subject.clone()).collect();
        let heroes = within("los dibujos del protagonista", 350, || drawings::pictures(&h, root, &hero).unwrap());
        assert!(heroes.iter().all(Option::is_some));
        let which = within("los dibujos de un Pokémon", 150, || drawings::parts(&h, root, "SPECIES_TREECKO").unwrap());
        let mon = |which| Subject::Pokemon { id: "SPECIES_TREECKO".into(), which };
        let looks: Vec<Subject> = which.into_iter().map(mon).collect();
        let faces_of = within("cómo se ve cada uno", 250, || drawings::pictures(&h, root, &looks).unwrap());
        for (what, most, subject) in [
            ("dibujar a alguien", 150, Subject::Person { id: "OBJ_EVENT_GFX_BOY_1".into() }),
            ("dibujar a un entrenador", 100, there.trainers[0].clone()),
            ("dibujar un objeto", 100, Subject::Item { id: "ITEM_POTION".into() }),
            ("dibujar un Pokémon", 250, mon(Which::Battle)),
            ("dibujar un icono", 250, mon(Which::Icon)),
        ] {
            let opened = within(what, most, || drawings::open(&h, root, &subject).unwrap());
            assert_eq!(text(&opened), text(&drawings::open(&h, root, &subject).unwrap()));
        }
        within("dibujar a alguien nuevo", 100, || {
            drawings::start(&h, root, New::Person, there.walkers.first().map(String::as_str), None).unwrap()
        });
        within("el icono, del combate", 350, || {
            drawings::small(&h, root, "SPECIES_TREECKO", drawings::Which::Icon).unwrap()
        });

        // What a map is given to read and to pick up: how it can be drawn, what things cost and the badges.
        within("carteles y PC con que dibujar", 600, || things::looks(&h, root, town).unwrap());
        within("precios", 100, || things::prices(&h, root).unwrap());
        within("medallas", 60, || things::badges(&h, root).unwrap());

        // The person's songs and cries, and hearing the game's: the first of each, which reads all there is to know
        // of its instruments and of its Pokémon.
        within("música y sonidos", 150, || sound::view(&h, root).unwrap());
        within("oír una canción", 400, || sound::hear(&h, root, "MUS_SURF").unwrap());
        within("oír un grito", 400, || sound::hear(&h, root, "SPECIES_TREECKO").unwrap());

        // The menus, with the frames of their windows.
        let engine = Engine { repo: String::new(), tag: String::new() };
        let manifest = Manifest { format: MANIFEST_FORMAT, name: "Prueba".into(), game, engine };
        let project = Project::new(root.to_string(), manifest);
        within("portada", 100, || cover::view(&h, &project).unwrap());
        // With other colours, which is asked for eleven times at once.
        let tinted = cover::Cover { back: cover::Back::Tint, tint: 90, ..Default::default() };
        within("cómo queda la portada", 200, || cover::preview(&h, &project, &tinted, Default::default()).unwrap());
        within("la portada en cada color", 200, || cover::tints(&h, &project, &tinted, Default::default()).unwrap());

        // The person's movies: each scene is looked at again with every change.
        within("tus películas", 100, || movie::view(&h, root).unwrap());
        let front = serde_json::json!({ "who": { "kind": "pokemon", "id": "SPECIES_TREECKO", "which": "battle" } });
        let scene = serde_json::json!({ "text": "Hola", "box": true, "front": front });
        let film = serde_json::from_value(serde_json::json!({ "id": movie::INTRO, "scenes": [scene] })).unwrap();
        within("cómo se ve una escena de la intro", 250, || {
            movie::preview(&h, &project, &film, &Default::default()).unwrap()
        });

        within("menús", 250, || menus::view(&h, &project).unwrap());
        let plain = menus::Menus::default();
        within("los colores de las pantallas", 350, || menus::screens(&h, &project, &plain, None).unwrap());
        let frames = within("marcos de las ventanas", 250, || menus::frames(&h, root).unwrap());

        // And what comes in one go is what comes file by file.
        assert_eq!(text(&maps), text(&map::list(&h, root).unwrap()));
        assert_eq!(text(&data), text(&gamedata::load_as(&h, root, game, Base::Castellano).unwrap()));
        assert_eq!(pics, sprite::pictures(&h, root, &ids).unwrap());
        assert_eq!(text(&view), text(&map::render(&h, root, town).unwrap()));
        assert_eq!(text(&palette), text(&map::palette(&h, root, town).unwrap()));
        assert_eq!(faces, trainers::pictures(&h, root, &kit));
        assert_eq!(frames, menus::frames(&h, root).unwrap());
        assert_eq!(text(&there), text(&drawings::view(&h, root).unwrap()));
        assert_eq!(items, drawings::item_pictures(&h, root).unwrap());
        assert_eq!(heroes, drawings::pictures(&h, root, &hero).unwrap());
        assert_eq!(faces_of, drawings::pictures(&h, root, &looks).unwrap());
    }
}

/// The same calls with the files near, as on Linux and macOS: nothing is fetched, and each file is one trip.
#[test]
fn near_files_are_read_one_by_one() {
    let Ok(root) = std::env::var("FORGE_TEST_DECOMP") else { return };
    if std::env::var_os("FORGE_LEER_DE_GOLPE").is_some() {
        return;
    }
    let (maps, trips, _) = cost(|| map::list(&Host::Native, &root).unwrap());
    assert!(trips as usize > maps.len(), "{trips} viajes para {} mapas", maps.len());
}
