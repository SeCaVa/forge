//! Development bridge: answers the interface's calls over HTTP with the real
//! core, so the screens can be tried in a plain browser against a real
//! project (the desktop app talks to the same functions through Tauri).
//!
//! ```text
//! cargo run -p forge-core --example puente -- 5198 /path/to/a/copy/of/the/project
//! VITE_FORGE_PUENTE=http://127.0.0.1:5198 npm run dev
//! ```
//!
//! It writes to that project, and to nothing else: it listens on this machine
//! only, answers only pages served from this machine, and refuses any other
//! folder. «Crear el juego» only prepares the game's files (scenes, new game…);
//! compiling and testing the game are left to the desktop app.

use forge_core::{
    base, build, classes, cover, drawings, gamedata, host::Host, items, map, mapedit, menus, moves, movie, newgame,
    owntiles, picture::data_url, place, pokemon, project, rules, scene, settings::Settings, sound, sprite, story,
    things, trainers, wild, words, ForgeError,
};
use serde::de::DeserializeOwned;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};

type Res<T> = Result<T, ForgeError>;

fn arg<T: DeserializeOwned>(args: &Value, key: &str) -> Res<T> {
    serde_json::from_value(args[key].clone()).map_err(|e| ForgeError::new("internal", format!("{key}: {e}")))
}

fn out<T: serde::Serialize>(v: T) -> Res<Value> {
    Ok(serde_json::to_value(v)?)
}

/// An image of the person's with its answers: under `nueva`, or among the rest of what is said.
fn own_piece(a: &Value) -> Res<owntiles::New> {
    let new = if a["nueva"].is_object() { &a["nueva"] } else { a };
    serde_json::from_value(new.clone()).map_err(|e| ForgeError::new("internal", format!("nueva: {e}")))
}

/// One call of `src/lib/api.ts`, with the names and shapes of `src-tauri/src/lib.rs`.
fn call(cmd: &str, a: &Value, recent: &str) -> Res<Value> {
    // As the app does before each thing it is asked to do, and with its answer. All but what the person says
    // about a change that was cut short: it is not finished behind them just before they say to leave it.
    if cmd != "guardado_resolver" {
        forge_core::fsx::mend();
    }
    forge_core::fsx::whole(|| asked(cmd, a, recent))
}

/// The copies of the project, and the project in a file. Those that come out of a file go next to the one of the bridge.
fn copies(cmd: &str, a: &Value, recent: &str) -> Res<Value> {
    use forge_core::copies::{self, pack};
    let h = Host::Native;
    let text = |key: &str| arg::<String>(a, key);
    let line = |line: &str| eprintln!("  {line}");
    let parent = recent.rsplit_once('/').map_or("/", |(dir, _)| dir).to_string() + "/abiertos";
    match cmd {
        "copias_ver" => out(copies::view(&h, &text("raiz")?)?),
        "copia_guardar" => out(copies::save(&h, &text("raiz")?, &text("nombre")?)?),
        "copia_al_abrir" => out(copies::opened(&h, &text("raiz")?)?),
        "copia_cambios" => out(copies::changes(&h, &text("raiz")?, &text("copia")?)?),
        "copia_volver" => out(copies::go_back(&h, &text("raiz")?, &text("copia")?)?),
        "copia_nombrar" => out(copies::rename(&h, &text("raiz")?, &text("copia")?, &text("nombre")?)?),
        "copia_borrar" => out(copies::forget(&h, &text("raiz")?, &text("copia")?)?),
        "proyecto_archivo_plan" => out(pack::plan(&h, &text("raiz")?, line)?),
        "proyecto_archivo_guardar" => out(pack::save(&h, &text("raiz")?, &text("destino")?, arg(a, "sueltos")?, line)?),
        "proyecto_archivo_ver" => out(pack::look(&h, &parent, &text("archivo")?)?),
        "proyecto_archivo_abrir" => {
            let made = pack::open(&h, &parent, &text("archivo")?, &text("nombre")?, line)?;
            MADE.lock().unwrap().push(made.root.clone());
            out(made)
        }
        _ => Err(ForgeError::new("internal", format!("orden desconocida: {cmd}"))),
    }
}

/// The moments of the game a test can start in, and what is done before such a test is compiled.
fn moments(cmd: &str, a: &Value) -> Res<Value> {
    use forge_core::{hooks::Spot, moment};
    let h = Host::Native;
    let raiz = arg::<String>(a, "raiz")?;
    match cmd {
        "situaciones_ver" => out(moment::view(&h, &project::open(&h, &raiz)?)?),
        "situacion_guardar" => out(moment::save(&h, &raiz, &arg(a, "situacion")?)?),
        "situacion_quitar" => out(moment::remove(&h, &raiz, &arg::<String>(a, "id")?)?),
        "probar_aqui" => {
            let spot = Spot { map: arg(a, "mapa")?, x: arg(a, "x")?, y: arg(a, "y")? };
            let moment: moment::Moment = arg::<Option<_>>(a, "situacion")?.unwrap_or_default();
            moment::remember(&h, &raiz, &moment)?;
            let kind = build::Kind::TestAs(&spot, &moment);
            out(json!({ "compilacion": ready(build::prepare(&h, &project::open(&h, &raiz)?, kind)?), "prueba": null }))
        }
        _ => Err(ForgeError::new("internal", format!("orden desconocida: {cmd}"))),
    }
}

/// Everything a build does before `make`: the engine's files are left as the game would be compiled.
fn ready(done: build::BuildResult) -> build::BuildResult {
    let not_here = build::Diagnosis {
        code: "unknown",
        file: None,
        line: None,
        message: "El puente deja preparados los archivos del juego, pero no compila.".into(),
    };
    if done.ok {
        build::BuildResult { ok: false, diagnosis: Some(not_here), ..done }
    } else {
        done
    }
}

/// The projects that have come out of a file here: the bridge answers for them too.
static MADE: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
/// The language chosen for Forge, that is all there is of its settings here.
static LANGUAGE: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

fn asked(cmd: &str, a: &Value, recent: &str) -> Res<Value> {
    let h = Host::Native;
    let text = |key: &str| arg::<String>(a, key);
    // Only the project this bridge was started for.
    for key in ["raiz", "ruta"] {
        let ours = |root: &str| root == recent || MADE.lock().unwrap().iter().any(|made| made == root);
        if a[key].as_str().is_some_and(|root| !ours(root)) {
            return Err(ForgeError::new("internal", format!("el puente solo abre {recent}")));
        }
    }
    if forge_core::copies::BIG.contains(&cmd) {
        // As the app does before each of these.
        forge_core::copies::before(&h, &text("raiz")?, cmd)?;
    }
    if cmd.starts_with("copia") || cmd.starts_with("proyecto_archivo") {
        return copies(cmd, a, recent);
    }
    if cmd.starts_with("situacion") || cmd == "probar_aqui" {
        return moments(cmd, a);
    }
    match cmd {
        "ajustes_leer" => out(json!({
            "emulator_path": null, "base_rom_emerald": null, "base_rom_firered": null, "wsl_distro": null,
            "projects_dir": null, "no_look_for_versions": false, "language": *LANGUAGE.lock().unwrap(),
            "recent": [{ "name": "Proyecto real", "root": recent }],
        })),
        "ajustes_guardar" => {
            *LANGUAGE.lock().unwrap() = arg::<Settings>(a, "ajustes")?.language;
            out(())
        }
        "registrar_error" => out(()),
        "ruta_registro" => out(""),
        "version_ver" => out(json!({ "actual": env!("CARGO_PKG_VERSION"), "se_actualiza": false })),
        "version_buscar" => out(()),
        "proyectos_carpeta" => out(h.host_path(&Settings::default().projects_folder(&h)?)),
        "entorno_comprobar" => out(json!({ "host": { "kind": "native" }, "ready": true, "checks": [] })),
        "proyecto_abrir" => out(project::present(&h, &text("ruta")?)?),
        "guardado_estado" => out(forge_core::fsx::saving(&h, &text("raiz")?)),
        "guardado_resolver" => out(forge_core::fsx::resolve(&h, &text("raiz")?, arg(a, "como")?)?),
        "mapas_listar" => out(map::list(&h, &text("raiz")?)?),
        "mapa_ver" => out(map::render(&h, &text("raiz")?, &text("nombre")?)?),
        "mapa_paleta" => out(map::palette(&h, &text("raiz")?, &text("nombre")?)?),
        "mapa_dibujo_propio" => out(mapedit::own_layout(&h, &text("raiz")?, &text("mapa")?)?),
        "graficos_estado" => out(owntiles::state(&h, &text("raiz")?, &text("mapa")?)?),
        "graficos_que_pasa" => out(owntiles::happens(project::game_of(&h, &text("raiz")?))),
        "graficos_usar" => {
            let group: Option<String> = arg(a, "grupo")?;
            out(owntiles::adopt(&h, &text("raiz")?, &text("mapa")?, group.as_deref())?)
        }
        "graficos_volver" => out(owntiles::give_back(&h, &text("raiz")?, &text("mapa")?)?),
        "graficos_grupos" => {
            let map: Option<String> = arg(a, "mapa")?;
            out(owntiles::groups(&h, &text("raiz")?, map.as_deref())?)
        }
        "graficos_grupo_crear" => {
            let (map, with): (Option<String>, Option<String>) = (arg(a, "mapa")?, arg(a, "con")?);
            let (root, title) = (text("raiz")?, text("titulo")?);
            out(owntiles::create_group(&h, &root, map.as_deref(), &title, arg(a, "todo")?, with.as_deref())?)
        }
        "graficos_grupo_nombre" => out(owntiles::rename_group(&h, &text("raiz")?, &text("grupo")?, &text("titulo")?)?),
        "graficos_grupo_quitar" => out(owntiles::remove_group(&h, &text("raiz")?, &text("grupo")?)?),
        "graficos_vista" => {
            let (new, instead): (_, Option<String>) = (own_piece(a)?, arg(a, "pieza")?);
            let (root, map) = (text("raiz")?, text("mapa")?);
            out(owntiles::preview(&h, &root, &map, &new.image, new.no_background, instead.as_deref(), &new.look)?)
        }
        "graficos_anadir" => {
            let (root, map, new) = (text("raiz")?, text("mapa")?, own_piece(a)?);
            out(owntiles::add(&h, &root, &map, &new.image, &new.name, new.no_background, &new.look)?)
        }
        "graficos_anadir_varias" => {
            let all: Vec<owntiles::New> = arg(a, "nuevas")?;
            out(owntiles::add_all(&h, &text("raiz")?, &text("mapa")?, &all)?)
        }
        "graficos_pieza" => out(owntiles::piece(&h, &text("raiz")?, &text("mapa")?, &text("pieza")?)?),
        "graficos_nombre" => {
            out(owntiles::rename(&h, &text("raiz")?, &text("mapa")?, &text("pieza")?, &text("nombre")?)?)
        }
        "graficos_cambiar" => {
            let (root, map, id, new) = (text("raiz")?, text("mapa")?, text("pieza")?, own_piece(a)?);
            out(owntiles::change(&h, &root, &map, &id, &new.image, &new.name, new.no_background, &new.look)?)
        }
        "graficos_quitar" => out(owntiles::remove(&h, &text("raiz")?, &text("mapa")?, &text("pieza")?)?),
        "graficos_pintar" => {
            let strokes: Vec<owntiles::Stroke> = arg(a, "casillas")?;
            out(owntiles::paint(&h, &text("raiz")?, &text("mapa")?, &strokes)?)
        }
        "graficos_pintar_mapa" => out(owntiles::paint_map(&h, &text("raiz")?, &text("mapa")?, &arg(a, "plan")?)?),
        "graficos_mapa_entero" => {
            out(owntiles::place_map(&h, &text("raiz")?, &arg::<owntiles::WholeMap>(a, "entero")?)?)
        }
        "mapa_borde" => out(owntiles::border(&h, &text("raiz")?, &text("mapa")?)?),
        "mapa_borde_poner" => out(owntiles::set_border(&h, &text("raiz")?, &text("mapa")?, &arg(a, "borde")?)?),
        "mapa_borde_volver" => out(owntiles::border_back(&h, &text("raiz")?, &text("mapa")?)?),
        "mapa_crear" => out(mapedit::create(&h, &text("raiz")?, &arg(a, "nuevo")?)?),
        "mapa_nombre_libre" => out(mapedit::name_free(&h, &text("raiz")?, &text("nombre")?)?),
        "mapa_pintar" => {
            out(mapedit::paint(&h, &text("raiz")?, &text("mapa")?, &arg::<Vec<mapedit::Cell>>(a, "casillas")?)?)
        }
        "mapa_tamano_plan" => out(mapedit::resize_plan(&h, &text("raiz")?, &text("mapa")?, &arg(a, "cambio")?)?),
        "mapa_quitar_plan" => out(mapedit::remove_plan(&h, &text("raiz")?, &text("mapa")?)?),
        "mapa_quitar" => out(mapedit::remove(&h, &text("raiz")?, &text("mapa")?)?),
        "mapa_tamano_cambiar" => out(mapedit::resize(&h, &text("raiz")?, &text("mapa")?, &arg(a, "cambio")?)?),
        "puertas_leer" => out(mapedit::warps(&h, &text("raiz")?, &text("mapa")?)?),
        "puertas_guardar" => {
            out(mapedit::set_warps(&h, &text("raiz")?, &text("mapa")?, &arg::<Vec<mapedit::Warp>>(a, "puertas")?)?)
        }
        "puertas_enlazar" => out(mapedit::link_doors(&h, &text("raiz")?, &arg(a, "a")?, &arg(a, "b")?)?),
        "puerta_grupo" => out(mapedit::door_group(&h, &text("raiz")?, &text("mapa")?, arg(a, "indice")?)?),
        "puerta_quitar" => out(mapedit::remove_door(&h, &text("raiz")?, &text("mapa")?, arg(a, "indice")?)?),
        "conexiones_leer" => out(mapedit::connections(&h, &text("raiz")?, &text("mapa")?)?),
        "conexiones_unir" => out(mapedit::connect(
            &h,
            &text("raiz")?,
            &text("mapa")?,
            &text("lado")?,
            &text("otro")?,
            arg(a, "desplazamiento")?,
        )?),
        "conexiones_quitar" => out(mapedit::disconnect(
            &h,
            &text("raiz")?,
            &text("mapa")?,
            &text("lado")?,
            arg::<Option<String>>(a, "otro")?.as_deref(),
        )?),
        "mapa_comprobar" => out(mapedit::check_map(&h, &text("raiz")?, &text("mapa")?)?),
        "juego_datos" => out(gamedata::load(&h, &text("raiz")?)?),
        "sprites_ver" => {
            let pictures = sprite::pictures(&h, &text("raiz")?, &arg::<Vec<String>>(a, "ids")?)?;
            out(pictures.into_iter().map(|(k, v)| (k, data_url(&v))).collect::<std::collections::HashMap<_, _>>())
        }
        "escenas_leer" => out(scene::load_map(&h, &text("raiz")?, &text("mapa")?)?),
        "escenas_guardar" => out(scene::save_map(&h, &text("raiz")?, &text("mapa")?, &arg(a, "escenas")?)?),
        "cosa_poner" => {
            let drawing = arg::<Option<things::Drawing>>(a, "dibujo")?.unwrap_or_default();
            out(things::put(&h, &text("raiz")?, &text("mapa")?, &arg(a, "cosa")?, drawing)?)
        }
        "cosa_quitar" => out(things::remove(&h, &text("raiz")?, &text("mapa")?, &text("id")?)?),
        "cosas_aspectos" => out(things::looks(&h, &text("raiz")?, &text("mapa")?)?),
        "cosas_precios" => out(things::prices(&h, &text("raiz")?)?),
        "cosas_medallas" => out(things::badges(&h, &text("raiz")?)?),
        "escenas_comprobar" => {
            let root = text("raiz")?;
            out(scene::check(&h, &root, &gamedata::load(&h, &root)?)?)
        }
        "texto_vista" => out(scene::preview_in(&h, &text("raiz")?, &text("texto")?)?),
        "partida_leer" => out(newgame::view(&h, &project::open(&h, &text("raiz")?)?)?),
        "partida_guardar" => out(newgame::save(&h, &project::open(&h, &text("raiz")?)?, &arg(a, "partida")?)?),
        "portada_leer" => out(cover::view(&h, &project::open(&h, &text("raiz")?)?)?),
        "portada_vista" | "portada_tonos" | "portada_guardar" => {
            let picked = |key: &str| arg::<Option<String>>(a, key);
            let new = cover::Uploads::read(picked("imagen")?.as_deref(), picked("fondo")?.as_deref())?;
            let (project, chosen) = (project::open(&h, &text("raiz")?)?, arg(a, "portada")?);
            match cmd {
                "portada_vista" => out(cover::preview(&h, &project, &chosen, new.images())?),
                "portada_tonos" => out(cover::tints(&h, &project, &chosen, new.images())?),
                _ => out(cover::save(&h, &project, &chosen, new.images())?),
            }
        }
        "portada_suelta" => {
            let new = arg::<Option<String>>(a, "imagen")?.as_deref().map(cover::upload).transpose()?;
            let one = cover::alone(&h, &project::open(&h, &text("raiz")?)?, arg(a, "logo")?, new.as_deref())?;
            out(data_url(&one))
        }
        "peliculas_leer" => out(movie::view(&h, &text("raiz")?)?),
        "pelicula_vista" | "pelicula_guardar" => {
            let new = movie::Uploads::read(&arg(a, "imagenes")?)?;
            let (project, chosen) = (project::open(&h, &text("raiz")?)?, arg(a, "pelicula")?);
            match cmd {
                "pelicula_vista" => out(movie::preview(&h, &project, &chosen, &new)?),
                _ => out(movie::save(&h, &project, &chosen, &new)?),
            }
        }
        "pelicula_quitar" => out(movie::remove(&h, &text("raiz")?, &text("id")?)?),
        "menus_leer" => out(menus::view(&h, &project::open(&h, &text("raiz")?)?)?),
        "menus_marcos" => out(menus::frames(&h, &text("raiz")?)?.iter().map(|png| data_url(png)).collect::<Vec<_>>()),
        "menus_vista" => {
            out(data_url(&menus::preview(&h, &project::open(&h, &text("raiz")?)?, &arg(a, "menus")?, arg(a, "cual")?)?))
        }
        "menus_mirar" => out(menus::check(&h, &project::open(&h, &text("raiz")?)?, &arg(a, "menus")?)?),
        "menus_pantallas" => {
            let only: Option<Vec<menus::Room>> = arg(a, "cuales")?;
            let shown = menus::screens(&h, &project::open(&h, &text("raiz")?)?, &arg(a, "menus")?, only.as_deref())?;
            let urls = |s: &menus::Shown| s.pictures.iter().map(|png| data_url(png)).collect::<Vec<_>>();
            out(shown.iter().map(|s| json!({ "id": s.id, "pictures": urls(s) })).collect::<Vec<_>>())
        }
        "menus_guardar" => out(menus::save(&h, &project::open(&h, &text("raiz")?)?, &arg(a, "menus")?)?),
        "historia_leer" => out(story::view(&h, &text("raiz")?)?),
        "historia_guardar" => out(story::save(&h, &text("raiz")?, &arg(a, "historia")?)?),
        "entrenadores_material" => {
            let root = text("raiz")?;
            let kit = trainers::kit(&h, &root, project::open(&h, &root)?.manifest.game)?;
            let pictures: std::collections::HashMap<String, String> =
                trainers::pictures(&h, &root, &kit).into_iter().map(|(id, png)| (id, data_url(&png))).collect();
            out(json!({ "kit": kit, "pictures": pictures }))
        }
        "pokemon_ver" => out(pokemon::view(&h, &text("raiz")?)?),
        "pokemon_material" => out(pokemon::kit(&h, &text("raiz")?)?),
        "pokemon_modelo" => {
            let (root, species) = (text("raiz")?, text("especie")?);
            let model = pokemon::model(&h, &root, &species)?;
            out(json!({ "model": model, "shown": pokemon::show(&h, &root, &species)? }))
        }
        "pokemon_vista" => {
            let image = |key: &str| arg::<Option<String>>(a, key)?.as_deref().map(cover::upload).transpose();
            let (id, front, back) = (arg::<Option<String>>(a, "id")?, image("delante")?, image("detras")?);
            let behind = arg(a, "conDetras")?;
            let (front, back) = (front.as_deref(), back.as_deref());
            out(pokemon::show_own(&h, &text("raiz")?, id.as_deref(), front, back, behind)?)
        }
        "pokemon_texto" => out(pokemon::dex_text(&h, &text("raiz")?, &text("texto")?)?),
        "pokemon_guardar" => {
            let image = |key: &str| arg::<Option<String>>(a, key)?.as_deref().map(cover::upload).transpose();
            let (front, back) = (image("delante")?, image("detras")?);
            out(pokemon::save(&h, &text("raiz")?, arg(a, "pokemon")?, front.as_deref(), back.as_deref())?)
        }
        "pokemon_quitar" => out(pokemon::remove(&h, &text("raiz")?, &text("id")?)?),
        "pokemon_iconos" => out(pokemon::icons(&h, &text("raiz")?, &arg::<Vec<String>>(a, "especies")?)?),
        "movimientos_ver" => out(moves::view(&h, &text("raiz")?)?),
        "movimiento_cambiar" => out(moves::change(&h, &text("raiz")?, &text("id")?, arg(a, "cambio")?)?),
        "movimiento_propio" => out(moves::save(&h, &text("raiz")?, arg(a, "movimiento")?)?),
        "movimiento_quitar" => out(moves::remove(&h, &text("raiz")?, &text("id")?)?),
        "movimiento_texto" => out(moves::text(&h, &text("raiz")?, &text("texto")?)?),
        "objetos_ver" => out(items::view(&h, &text("raiz")?)?),
        "objeto_cambiar" => out(items::change(&h, &text("raiz")?, &text("id")?, arg(a, "cambio")?)?),
        "objeto_propio" => out(items::save(&h, &text("raiz")?, arg(a, "objeto")?)?),
        "objeto_quitar" => out(items::remove(&h, &text("raiz")?, &text("id")?)?),
        "objeto_texto" => out(items::text(&h, &text("raiz")?, &text("nombre")?, &text("texto")?)?),
        "pokemon_juego_ver" => out(pokemon::game::view(&h, &text("raiz")?)?),
        "pokemon_juego_modelo" => out(pokemon::game::original(&h, &text("raiz")?, &text("especie")?)?),
        "pokemon_juego_cambiar" => {
            out(pokemon::game::change(&h, &text("raiz")?, &text("especie")?, arg(a, "cambio")?)?)
        }
        "pokemon_movimiento" => out(pokemon::motion::motion(&h, &text("raiz")?, &text("especie")?)?),
        "pokemon_movimiento_guardar" => {
            out(pokemon::motion::set_motion(&h, &text("raiz")?, &text("especie")?, arg(a, "movimiento")?)?)
        }
        "pokemon_orden_ver" => out(pokemon::order::view(&h, &text("raiz")?)?),
        "pokemon_orden_guardar" => out(pokemon::order::save(&h, &text("raiz")?, arg(a, "orden")?)?),
        "reglas_leer" => {
            let root = text("raiz")?;
            out(rules::view(&h, &root, project::open(&h, &root)?.manifest.game)?)
        }
        "reglas_guardar" => {
            let root = text("raiz")?;
            out(rules::save(&h, &root, project::open(&h, &root)?.manifest.game, arg(a, "reglas")?)?)
        }
        "palabras_leer" => out(words::view(&h, &project::open(&h, &text("raiz")?)?)?),
        "palabras_mirar" => out(words::look(&h, &project::open(&h, &text("raiz")?)?, arg(a, "palabras")?)?),
        "palabras_guardar" => out(words::save(&h, &project::open(&h, &text("raiz")?)?, arg(a, "palabras")?)?),
        "clases_ver" => out(classes::view(&h, &text("raiz")?)?),
        "clase_guardar" => out(classes::save(&h, &text("raiz")?, arg(a, "clase")?)?),
        "clase_quitar" => out(classes::remove(&h, &text("raiz")?, &text("id")?)?),
        "fondos_ver" => out(drawings::backdrops::view(&h, &text("raiz")?)?),
        "fondo_empezar" => out(drawings::backdrops::start(&h, &text("raiz")?, arg(a, "desde")?)?),
        "fondo_traer" => out(drawings::backdrops::bring(&cover::upload(&text("imagen")?)?)?),
        "fondo_guardar" => {
            let image = arg::<Option<String>>(a, "imagen")?.map(|image| cover::upload(&image)).transpose()?;
            let (one, sheet) = (arg(a, "fondo")?, arg(a, "hoja")?);
            out(drawings::backdrops::keep(&h, &text("raiz")?, one, sheet, image.as_deref())?)
        }
        "fondo_quitar" => out(drawings::backdrops::remove(&h, &text("raiz")?, &text("id")?)?),
        "dibujos_ver" => out(drawings::view(&h, &text("raiz")?)?),
        "dibujos_fotos" => {
            let all = drawings::pictures(&h, &text("raiz")?, &arg::<Vec<drawings::Subject>>(a, "cuales")?)?;
            out(all.iter().map(|png| png.as_ref().map(|p| data_url(p))).collect::<Vec<_>>())
        }
        "dibujos_objetos" => {
            let all = drawings::item_pictures(&h, &text("raiz")?)?;
            out(all.iter().map(|(id, png)| (id, data_url(png))).collect::<std::collections::BTreeMap<_, _>>())
        }
        "dibujo_partes" => out(drawings::parts(&h, &text("raiz")?, &text("especie")?)?),
        "dibujo_abrir" => out(drawings::open(&h, &text("raiz")?, &arg(a, "cual")?)?),
        "dibujo_guardar" => {
            out(drawings::save(&h, &text("raiz")?, &arg(a, "cual")?, &arg(a, "hoja")?, arg(a, "aparte")?)?)
        }
        "dibujo_devolver" => out(drawings::give_back(&h, &text("raiz")?, &arg(a, "cual")?)?),
        "dibujo_empezar" => {
            let from = arg::<Option<String>>(a, "desde")?;
            out(drawings::start(&h, &text("raiz")?, arg(a, "tipo")?, from.as_deref(), arg(a, "tamano")?)?)
        }
        "dibujo_nuevo" => {
            out(drawings::create(&h, &text("raiz")?, arg(a, "tipo")?, &text("nombre")?, &arg(a, "hoja")?)?)
        }
        "cosa_empezar" => {
            let from = arg::<Option<String>>(a, "desde")?;
            out(drawings::start_thing(&h, &text("raiz")?, from.as_deref(), arg(a, "tamano")?)?)
        }
        "cosa_nueva" => {
            out(drawings::create_thing(&h, &text("raiz")?, &text("nombre")?, &arg(a, "hoja")?, arg(a, "ritmo")?)?)
        }
        "cosa_guardar" => {
            out(drawings::set_thing(&h, &text("raiz")?, &text("id")?, &arg(a, "hoja")?, arg(a, "ritmo")?)?)
        }
        "dibujo_nombre" => out(drawings::rename(&h, &text("raiz")?, arg(a, "tipo")?, &text("id")?, &text("nombre")?)?),
        "dibujo_quitar" => out(drawings::remove(&h, &text("raiz")?, arg(a, "tipo")?, &text("id")?)?),
        "dibujo_de_imagen" => {
            let (sheet, image) = (arg(a, "hoja")?, cover::upload(&text("imagen")?)?);
            let lists = arg::<Vec<Vec<[u8; 3]>>>(a, "listas")?;
            out(drawings::bring(&sheet, arg(a, "pose")?, &image, arg(a, "colores")?, &lists, arg(a, "suelo")?)?)
        }
        "dibujo_de_tira" => {
            let (sheet, image) = (arg(a, "hoja")?, cover::upload(&text("imagen")?)?);
            let (lists, busy) = (arg::<Vec<Vec<[u8; 3]>>>(a, "listas")?, arg::<Vec<usize>>(a, "ocupados")?);
            out(drawings::bring_moving(&sheet, &image, arg(a, "colores")?, &lists, arg(a, "suelo")?, &busy)?)
        }
        "dibujo_de_imagen_pelicula" => {
            let (sheet, image) = (arg(a, "hoja")?, cover::upload(&text("imagen")?)?);
            out(drawings::bring_film(&h, &text("raiz")?, &text("id")?, &sheet, arg(a, "pose")?, &image)?)
        }
        "dibujo_cuadritos" => out(drawings::squares(&h, &text("raiz")?, &text("id")?, &arg(a, "hoja")?)?),
        "dibujo_simplificar" => out(drawings::simplify(&h, &text("raiz")?, &text("id")?, &arg(a, "hoja")?)?),
        "dibujos_seguir" => out(drawings::follow(&h, &text("raiz")?, arg(a, "si")?)?),
        "dibujo_icono" => out(drawings::small(&h, &text("raiz")?, &text("especie")?, arg(a, "cual")?)?),
        "salvajes_ver" => out(wild::view(&h, &text("raiz")?, &text("mapa")?)?),
        "salvajes_guardar" => out(wild::save(&h, &text("raiz")?, &text("mapa")?, arg(a, "forma")?, arg(a, "zona")?)?),
        "salvajes_reparto" => out(wild::shares(&arg::<Vec<u32>>(a, "sitios")?, &arg::<Vec<u8>>(a, "comunes")?)),
        "lugar_ver" => out(place::view(&h, &text("raiz")?, &text("mapa")?)?),
        "lugar_guardar" => out(place::save(&h, &text("raiz")?, &text("mapa")?, &arg(a, "lugar")?)?),
        "lugar_original" => out(place::reset(&h, &text("raiz")?, &text("mapa")?)?),
        "lugar_rotulo" => out(data_url(&place::sign(&h, &text("raiz")?, &text("nombre")?, &text("marco")?)?)),
        "base_lugar" => out(base::place(&h, &text("raiz")?, &text("mapa")?)?),
        "base_texto_vista" => out(base::show_text(&h, &text("raiz")?, &text("cual")?, &text("texto")?)?),
        "base_texto_guardar" => {
            let words = arg::<Option<String>>(a, "texto")?;
            out(base::save_text(&h, &text("raiz")?, &text("cual")?, words.as_deref())?)
        }
        "base_persona_guardar" => {
            out(base::save_person(&h, &text("raiz")?, &text("mapa")?, arg(a, "persona")?, arg(a, "cambio")?)?)
        }
        "base_persona_tomar" => {
            out(base::take(&h, &text("raiz")?, &text("mapa")?, arg(a, "persona")?, &text("nombre")?)?)
        }
        "base_persona_devolver" => out(base::give_back(&h, &text("raiz")?, &text("mapa")?, arg(a, "persona")?)?),
        "base_quitar" => out(base::set_gone(&h, &text("raiz")?, &text("mapa")?, &text("cual")?, arg(a, "quitado")?)?),
        "base_lugar_vaciar" => out(base::empty(&h, &text("raiz")?, &text("mapa")?, arg(a, "cosas")?)?),
        "base_lugar_original" => out(base::restore(&h, &text("raiz")?, &text("mapa")?)?),
        "base_entrenadores" => out(base::trainers_list(&h, &text("raiz")?)?),
        "base_entrenador" => out(base::trainer(&h, &text("raiz")?, &text("cual")?)?),
        "base_entrenador_guardar" => {
            out(base::save_trainer(&h, &text("raiz")?, &text("cual")?, arg(a, "entrenador")?)?)
        }
        "sonido_ver" => out(sound::view(&h, &text("raiz")?)?),
        "sonido_oir" => out(sound::hear(&h, &text("raiz")?, &text("que")?)?),
        "sonido_cancion_probar" => {
            let file = arg::<Option<String>>(a, "fichero")?.as_deref().map(sound::given).transpose()?;
            let seam = arg::<Option<bool>>(a, "empalme")?.unwrap_or(false);
            out(sound::try_song(&h, &text("raiz")?, arg(a, "cancion")?, file.as_deref(), seam)?)
        }
        "sonido_cancion_guardar" => {
            let file = arg::<Option<String>>(a, "fichero")?.as_deref().map(sound::given).transpose()?;
            out(sound::save_song(&h, &text("raiz")?, arg(a, "cancion")?, file.as_deref())?)
        }
        "sonido_cancion_nombre" => out(sound::name_song(&h, &text("raiz")?, &text("id")?, &text("nombre")?)?),
        "sonido_cancion_quitar" => out(sound::remove_song(&h, &text("raiz")?, &text("id")?)?),
        "sonido_grito_probar" => {
            let file = arg::<Option<String>>(a, "fichero")?.as_deref().map(sound::given).transpose()?;
            out(sound::try_cry(&h, &text("raiz")?, &arg(a, "grito")?, file.as_deref())?)
        }
        "sonido_grito_guardar" => {
            let file = arg::<Option<String>>(a, "fichero")?.as_deref().map(sound::given).transpose()?;
            out(sound::save_cry(&h, &text("raiz")?, &text("especie")?, arg(a, "grito")?, file.as_deref())?)
        }
        "sonido_grito_quitar" => out(sound::remove_cry(&h, &text("raiz")?, &text("especie")?)?),
        "sonido_combate_guardar" => out(sound::save_battle(&h, &text("raiz")?, arg(a, "combate")?)?),
        "compilar" => out(ready(build::prepare(&h, &project::open(&h, &text("raiz")?)?, build::Kind::Normal)?)),
        other => Err(ForgeError::new("internal", format!("el puente no hace «{other}»"))),
    }
}

fn answer(mut stream: TcpStream, recent: &str) -> std::io::Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut first = String::new();
    reader.read_line(&mut first)?;
    let mut length = 0;
    // A page of this machine is welcome; any other website open in the browser is not.
    let local = |v: &str| {
        let host = v.trim().trim_start_matches("http://");
        ["127.0.0.1", "localhost"]
            .iter()
            .any(|h| host == *h || host.strip_prefix(h).is_some_and(|p| p.starts_with(':')))
    };
    let (mut origin, mut welcome) = (String::new(), true);
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line)? == 0 || line.trim().is_empty() {
            break;
        }
        if let Some((name, value)) = line.split_once(':') {
            if name.eq_ignore_ascii_case("content-length") {
                length = value.trim().parse().unwrap_or(0);
            } else if name.eq_ignore_ascii_case("origin") {
                origin = value.trim().to_string();
                welcome &= local(&origin);
            } else if name.eq_ignore_ascii_case("host") {
                welcome &= local(value);
            }
        }
    }
    if !welcome {
        return write!(stream, "HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body)?;
    let mut parts = first.split_whitespace();
    let (method, path) = (parts.next().unwrap_or(""), parts.next().unwrap_or("/"));
    let (status, reply) = if method != "POST" {
        ("204 No Content", String::new())
    } else {
        let cmd = path.trim_start_matches('/');
        let started = std::time::Instant::now();
        let result = serde_json::from_slice(&body).map_err(ForgeError::from).and_then(|a| call(cmd, &a, recent));
        let (status, reply) = match &result {
            Ok(v) => ("200 OK", v.to_string()),
            Err(e) => ("400 Bad Request", json!({ "code": e.code, "detail": e.detail }).to_string()),
        };
        // What the call costs: every request has its own thread, so these are its trips to the project's files
        // (from Windows each one goes into WSL and back), what they take there, and the size of what the screen
        // receives.
        eprintln!(
            "{cmd}: {} ({:?}, {} viajes, unos {} ms en Windows, {} kB)",
            if result.is_ok() { "ok" } else { "ERROR" },
            started.elapsed(),
            forge_core::fsx::trips(),
            forge_core::fsx::wait().as_millis(),
            reply.len().div_ceil(1024)
        );
        (status, reply)
    };
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nAccess-Control-Allow-Origin: {origin}\r\nVary: Origin\r\nAccess-Control-Allow-Headers: *\r\nAccess-Control-Allow-Methods: POST, OPTIONS\r\nConnection: close\r\n\r\n{reply}",
        reply.len()
    )
}

fn main() {
    let mut args = std::env::args().skip(1);
    let (Some(port), Some(recent)) = (args.next(), args.next()) else {
        eprintln!("Uso: puente <puerto> <carpeta de una copia del proyecto>");
        std::process::exit(2);
    };
    // The project is offered on the first screen, as if it had been opened before.
    let listener = TcpListener::bind(format!("127.0.0.1:{port}")).expect("puerto ocupado");
    eprintln!("Puente de SeCaVa Forge en http://127.0.0.1:{port} para {recent}");
    for stream in listener.incoming().flatten() {
        let recent = recent.clone();
        std::thread::spawn(move || {
            let _ = answer(stream, &recent);
        });
    }
}
