//! Desktop shell: thin Tauri commands over `forge-core`.
//!
//! Long tasks run on a blocking thread and stream their output to the window
//! as `registro` events, so the interface can show a live log.

use forge_core::{
    base, boot, build, classes,
    copies::{self, pack},
    cover,
    drawings::{self, backdrops},
    env, fsx, gamedata, hooks,
    host::Host,
    items, map, mapedit, menus, moment, moves, movie, newgame, owntiles,
    picture::data_url,
    place, pokemon,
    progress::{self, Progress},
    project, rom, rules, scene,
    settings::Settings,
    sound, sprite, story, things, trainers, turn, wild, words, ForgeError,
};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::process::Command;
use tauri::{AppHandle, Emitter, Manager};

mod version;

type Res<T> = Result<T, ForgeError>;

fn config_dir(app: &AppHandle) -> PathBuf {
    app.path().app_config_dir().unwrap_or_else(|_| PathBuf::from("."))
}

fn settings(app: &AppHandle) -> Settings {
    Settings::read(&config_dir(app)).unwrap_or_else(|e| {
        diag(app, &format!("no se pueden leer los ajustes: {}", e.detail));
        Settings::default()
    })
}

fn host(app: &AppHandle) -> Host {
    Host::detect(settings(app).wsl_distro.as_deref())
}

fn log_file(app: &AppHandle) -> PathBuf {
    app.path().app_log_dir().unwrap_or_else(|_| config_dir(app)).join("forge.log")
}

/// Appends a line to `forge.log`, the file SeCaVa can send when something fails.
fn diag(app: &AppHandle, line: &str) {
    use std::io::Write;
    let path = log_file(app);
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
        let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let _ = writeln!(f, "[{secs}] {line}");
    }
}

/// With more than this in `forge.log` when Forge starts, a new one is begun. The one before it is kept.
const LOG_LIMIT: u64 = 5 * 1024 * 1024;

fn begin_log(path: &Path) {
    if std::fs::metadata(path).is_ok_and(|m| m.len() > LOG_LIMIT) {
        let _ = std::fs::rename(path, path.with_file_name("forge-anterior.log"));
    }
}

fn log(app: &AppHandle) -> impl FnMut(&str) + '_ {
    move |line: &str| {
        diag(app, line);
        let _ = app.emit("registro", line.to_string());
    }
}

/// How far a long task has got. Without `va`, it has ended.
#[derive(Clone, Serialize)]
struct Avance {
    /// Whose bar it is, a key of `STAGES` in `src/lib/progress.ts`.
    tarea: &'static str,
    /// The project it is for, if it is for one that is open.
    raiz: Option<String>,
    va: Option<Progress>,
}

/// Does a long task telling the window how it goes, as `progreso` events, for the bar that shows it.
fn followed<T>(app: &AppHandle, tarea: &'static str, root: Option<&str>, f: impl FnOnce() -> T) -> T {
    let say = {
        let (app, raiz) = (app.clone(), root.map(str::to_string));
        move |va| {
            let _ = app.emit("progreso", Avance { tarea, raiz: raiz.clone(), va });
        }
    };
    /// Also when the task breaks: the next one starts its bar from the beginning.
    struct Over<F: Fn(Option<Progress>)>(F);
    impl<F: Fn(Option<Progress>)> Drop for Over<F> {
        fn drop(&mut self) {
            (self.0)(None);
        }
    }
    let _over = Over(say.clone());
    progress::watch(move |va| say(Some(va)), f)
}

/// Runs a task on a thread where it can wait. Where in the code it broke, if it did, the panic hook has recorded.
async fn aside<T: Send + 'static>(
    app: &AppHandle,
    name: &str,
    f: impl FnOnce() -> Res<T> + Send + 'static,
) -> Res<(Res<T>, Cost)> {
    tauri::async_runtime::spawn_blocking(measured(name != AS_IT_IS, f)).await.map_err(|e| {
        diag(app, &format!("< {name} ERROR internal: {e}"));
        ForgeError::new("internal", e.to_string())
    })
}

/// Runs a long task off the main thread and records its start, end and any error.
async fn blocking<T: Send + 'static>(
    app: &AppHandle,
    name: &str,
    f: impl FnOnce() -> Res<T> + Send + 'static,
) -> Res<T> {
    diag(app, &format!("> {name}"));
    let (r, cost) = aside(app, name, f).await?;
    match &r {
        Ok(_) => diag(app, &format!("< {name} ok ({cost})")),
        Err(e) => diag(app, &format!("< {name} ERROR {}: {} ({cost})", e.code, e.detail)),
    }
    r.map_err(explain)
}

/// What a task took: time, and trips to the project's files (from Windows each one goes into WSL and back).
struct Cost {
    ms: u128,
    trips: u64,
    /// What those trips were expected to take, going by what each kind takes on a real PC.
    expected: u128,
    /// Times it asked for many files in one go and did not get them.
    misses: u64,
}

impl std::fmt::Display for Cost {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{} ms, {} viajes a los archivos que se calculan en {} ms", self.ms, self.trips, self.expected)?;
        if self.misses > 0 {
            write!(f, "; la lectura de muchos archivos de golpe no ha respondido y se leen uno a uno")?;
        }
        Ok(())
    }
}

/// The one thing the app is asked that does not begin by finishing the changes that were cut short: what the
/// person says about one of them. With the files answering again it would be finished just before they say to
/// leave the project as it is.
const AS_IT_IS: &str = "guardado_resolver";

/// `f`, also telling what it cost. The trips are counted on the thread that runs it.
fn measured<T>(mend: bool, f: impl FnOnce() -> Res<T>) -> impl FnOnce() -> (Res<T>, Cost) {
    move || {
        let (started, trips, wait, misses) = (std::time::Instant::now(), fsx::trips(), fsx::wait(), fsx::misses());
        // A change that was cut short because the files stopped answering is finished the first time they
        // answer again, whatever is asked then. While none is waiting this does not go to the files.
        if mend {
            fsx::mend();
        }
        // And nothing is answered from files that stopped answering halfway: a screen that showed a project
        // with what could not be read missing would write it away when saved.
        let out = fsx::whole(f);
        let cost = Cost {
            ms: started.elapsed().as_millis(),
            trips: fsx::trips() - trips,
            expected: (fsx::wait() - wait).as_millis(),
            misses: fsx::misses() - misses,
        };
        (out, cost)
    }
}

/// A file inside WSL that Windows could not reach, even after waking the
/// distribution and trying again: say that, not the name of the file.
fn explain(e: ForgeError) -> ForgeError {
    // A change that could not be saved has its own words, which say how the project is left: untouched, to
    // be tried again, or cut short, not to be tried again because it finishes by itself.
    if cfg!(windows) && fsx::lost_wsl(&e.detail) && !matches!(e.code, "save_failed" | "save_unfinished") {
        ForgeError::new("wsl_unreachable", e.detail)
    } else {
        e
    }
}

/// Like [`blocking`] but only records failures and the calls that kept the person waiting: for calls made while
/// typing.
async fn quiet<T: Send + 'static>(app: &AppHandle, name: &str, f: impl FnOnce() -> Res<T> + Send + 'static) -> Res<T> {
    /// A wait the person notices, in milliseconds.
    const SLOW: u128 = 400;
    let (r, cost) = aside(app, name, f).await?;
    match &r {
        Err(e) => diag(app, &format!("< {name} ERROR {}: {} ({cost})", e.code, e.detail)),
        Ok(_) if cost.ms >= SLOW => diag(app, &format!("< {name} lento ({cost})")),
        Ok(_) if cost.misses > 0 => diag(app, &format!("< {name} ok ({cost})")),
        Ok(_) => {}
    }
    r.map_err(explain)
}

/// Errors caught by the interface (render crashes, rejected promises).
#[tauri::command]
fn registrar_error(app: AppHandle, texto: String) {
    diag(&app, &format!("INTERFAZ {texto}"));
}

#[tauri::command]
fn ruta_registro(app: AppHandle) -> String {
    log_file(&app).to_string_lossy().into_owned()
}

#[tauri::command]
fn ajustes_leer(app: AppHandle) -> Res<Settings> {
    Settings::read(&config_dir(&app))
}

#[tauri::command]
async fn ajustes_guardar(app: AppHandle, mut ajustes: Settings) -> Res<()> {
    quiet(&app.clone(), "ajustes_guardar", move || {
        let dir = config_dir(&app);
        // A folder that will not do is told now, and not after answering everything about a new project.
        if ajustes.projects_dir.is_some() && ajustes.projects_dir != Settings::read(&dir)?.projects_dir {
            let h = Host::detect(ajustes.wsl_distro.as_deref());
            ajustes.projects_dir = Some(ajustes.projects_folder(&h)?);
        }
        ajustes.save(&dir)
    })
    .await
}

/// The folder of the projects as the desktop sees it, for the window that chooses a folder to start there.
#[tauri::command]
async fn proyectos_carpeta(app: AppHandle) -> Res<String> {
    let h = host(&app);
    quiet(&app.clone(), "proyectos_carpeta", move || {
        let folder = settings(&app).projects_folder(&h)?;
        Ok(h.host_path(&folder).to_string_lossy().into_owned())
    })
    .await
}

#[tauri::command]
async fn entorno_comprobar(app: AppHandle) -> Res<env::EnvReport> {
    let h = host(&app);
    blocking(&app.clone(), "entorno_comprobar", move || {
        let report = env::check(&h);
        if report.ready {
            h.keep_awake();
        }
        Ok(report)
    })
    .await
}

/// Runs every pending setup step. Returns true if the computer must restart.
#[tauri::command]
async fn entorno_preparar(app: AppHandle) -> Res<bool> {
    let h = host(&app);
    blocking(&app.clone(), "entorno_preparar", move || {
        let _turn =
            turn::take(&config_dir(&app), "preparar").ok_or_else(|| ForgeError::new("setup_busy", String::new()))?;
        followed(&app, "setup", None, || env::prepare(&h, &mut log(&app)))
    })
    .await
}

/// Puts the project first in the list of the recent ones. If it cannot be, the project is there all the same.
fn remember(app: &AppHandle, p: &project::Project) {
    let dir = config_dir(app);
    let noted = Settings::read(&dir).and_then(|mut s| {
        s.touch_recent(&p.manifest.name, &p.root);
        s.save(&dir)
    });
    if let Err(e) = noted {
        diag(app, &format!("no se ha podido apuntar el proyecto en los recientes: {}", e.detail));
    }
}

#[tauri::command]
async fn proyecto_crear(
    app: AppHandle,
    nombre: String,
    juego: project::Game,
    base: project::Base,
) -> Res<project::Project> {
    let h = host(&app);
    blocking(&app.clone(), "proyecto_crear", move || {
        let parent = settings(&app).projects_folder(&h)?;
        let p = followed(&app, "download", None, || project::create(&h, &parent, &nombre, juego, base, log(&app)))?;
        remember(&app, &p);
        Ok(p)
    })
    .await
}

#[tauri::command]
async fn proyecto_abrir(app: AppHandle, ruta: String) -> Res<project::Project> {
    let h = host(&app);
    blocking(&app.clone(), "proyecto_abrir", move || {
        let p = project::open(&h, &h.folder(&ruta)?)?;
        h.keep_awake();
        remember(&app, &p);
        // For the person to see: what it says of a change that has just been finished counts as seen. Last,
        // so that it only counts when the project does get to them.
        Ok(project::presented(&h, p))
    })
    .await
}

/// How the saving of the project stands: what has just been finished of a change that was cut short, and
/// what keeps one from being finished. It finishes it first if it can.
#[tauri::command]
async fn guardado_estado(app: AppHandle, raiz: String) -> Res<fsx::Saving> {
    let h = host(&app);
    quiet(&app.clone(), "guardado_estado", move || Ok(fsx::saving(&h, &raiz))).await
}

/// What the person says about a change that was cut short and Forge will not finish by itself: that the
/// change stays (`finish`) or that the project stays as it is (`leave`).
#[tauri::command]
async fn guardado_resolver(app: AppHandle, raiz: String, como: fsx::Resolve) -> Res<()> {
    let h = host(&app);
    blocking(&app.clone(), "guardado_resolver", move || fsx::resolve(&h, &raiz, como)).await
}

#[tauri::command]
async fn mapas_listar(app: AppHandle, raiz: String) -> Res<Vec<map::MapEntry>> {
    let h = host(&app);
    blocking(&app.clone(), "mapas_listar", move || map::list(&h, &raiz)).await
}

#[tauri::command]
async fn mapa_ver(app: AppHandle, raiz: String, nombre: String) -> Res<map::MapView> {
    let h = host(&app);
    blocking(&app.clone(), "mapa_ver", move || map::render(&h, &raiz, &nombre)).await
}

/// The tiles a map can be painted with.
#[tauri::command]
async fn mapa_paleta(app: AppHandle, raiz: String, nombre: String) -> Res<map::Palette> {
    let h = host(&app);
    blocking(&app.clone(), "mapa_paleta", move || map::palette(&h, &raiz, &nombre)).await
}

#[tauri::command]
async fn mapa_dibujo_propio(app: AppHandle, raiz: String, mapa: String) -> Res<String> {
    let h = host(&app);
    blocking(&app.clone(), "mapa_dibujo_propio", move || mapedit::own_layout(&h, &raiz, &mapa)).await
}

/// What a map has to do with the person's own graphics. Where one of these takes a map to work with their pieces,
/// it also takes `@` and one of their groups.
#[tauri::command]
async fn graficos_estado(app: AppHandle, raiz: String, mapa: String) -> Res<owntiles::State> {
    let h = host(&app);
    quiet(&app.clone(), "graficos_estado", move || owntiles::state(&h, &raiz, &mapa)).await
}

/// What can happen on a square of the person's in the game of the project.
#[tauri::command]
async fn graficos_que_pasa(app: AppHandle, raiz: String) -> Res<Vec<owntiles::Happens>> {
    let h = host(&app);
    quiet(&app.clone(), "graficos_que_pasa", move || Ok(owntiles::happens(project::game_of(&h, &raiz)))).await
}

/// Draws a map with the person's graphics from now on: with one of their groups, or the first for its kind of map.
#[tauri::command]
async fn graficos_usar(app: AppHandle, raiz: String, mapa: String, grupo: Option<String>) -> Res<()> {
    let h = host(&app);
    blocking(&app.clone(), "graficos_usar", move || owntiles::adopt(&h, &raiz, &mapa, grupo.as_deref())).await
}

/// Gives a map back the graphics of its place, as it was when it left them.
#[tauri::command]
async fn graficos_volver(app: AppHandle, raiz: String, mapa: String) -> Res<()> {
    let h = host(&app);
    blocking(&app.clone(), "graficos_volver", move || owntiles::give_back(&h, &raiz, &mapa)).await
}

/// The person's groups of images: the ones a map can be drawn with, or all.
#[tauri::command]
async fn graficos_grupos(app: AppHandle, raiz: String, mapa: Option<String>) -> Res<Vec<owntiles::Group>> {
    let h = host(&app);
    quiet(&app.clone(), "graficos_grupos", move || owntiles::groups(&h, &raiz, mapa.as_deref())).await
}

/// Makes a group for maps like `mapa`, or for any with `todo`: nothing of the game's in it. `con`: the group whose
/// common pieces it shares. Returns its id.
#[tauri::command]
async fn graficos_grupo_crear(
    app: AppHandle,
    raiz: String,
    mapa: Option<String>,
    titulo: String,
    todo: bool,
    con: Option<String>,
) -> Res<String> {
    let h = host(&app);
    blocking(&app.clone(), "graficos_grupo_crear", move || {
        owntiles::create_group(&h, &raiz, mapa.as_deref(), &titulo, todo, con.as_deref())
    })
    .await
}

#[tauri::command]
async fn graficos_grupo_nombre(app: AppHandle, raiz: String, grupo: String, titulo: String) -> Res<()> {
    let h = host(&app);
    blocking(&app.clone(), "graficos_grupo_nombre", move || owntiles::rename_group(&h, &raiz, &grupo, &titulo)).await
}

/// Takes away a group no map is drawn with, and its images.
#[tauri::command]
async fn graficos_grupo_quitar(app: AppHandle, raiz: String, grupo: String) -> Res<()> {
    let h = host(&app);
    blocking(&app.clone(), "graficos_grupo_quitar", move || owntiles::remove_group(&h, &raiz, &grupo)).await
}

/// An image of the person's as the piece it would make. Nothing is written.
#[tauri::command]
async fn graficos_vista(
    app: AppHandle,
    raiz: String,
    mapa: String,
    nueva: owntiles::New,
    pieza: Option<String>,
) -> Res<owntiles::Preview> {
    let h = host(&app);
    quiet(&app.clone(), "graficos_vista", move || {
        owntiles::preview(&h, &raiz, &mapa, &nueva.image, nueva.no_background, pieza.as_deref(), &nueva.look)
    })
    .await
}

/// Adds an image of the person's to their graphics and returns the piece it makes.
#[tauri::command]
async fn graficos_anadir(
    app: AppHandle,
    raiz: String,
    mapa: String,
    nueva: owntiles::New,
) -> Res<forge_core::pieces::Piece> {
    let h = host(&app);
    blocking(&app.clone(), "graficos_anadir", move || {
        owntiles::add(&h, &raiz, &mapa, &nueva.image, &nueva.name, nueva.no_background, &nueva.look)
    })
    .await
}

/// Adds many images in one go: all of them or none.
#[tauri::command]
async fn graficos_anadir_varias(
    app: AppHandle,
    raiz: String,
    mapa: String,
    nuevas: Vec<owntiles::New>,
) -> Res<Vec<owntiles::Added>> {
    let h = host(&app);
    blocking(&app.clone(), "graficos_anadir_varias", move || owntiles::add_all(&h, &raiz, &mapa, &nuevas)).await
}

/// One of the person's pieces as it is: its image, its answers and the maps it is painted on.
#[tauri::command]
async fn graficos_pieza(app: AppHandle, raiz: String, mapa: String, pieza: String) -> Res<owntiles::Mine> {
    let h = host(&app);
    quiet(&app.clone(), "graficos_pieza", move || owntiles::piece(&h, &raiz, &mapa, &pieza)).await
}

#[tauri::command]
async fn graficos_nombre(app: AppHandle, raiz: String, mapa: String, pieza: String, nombre: String) -> Res<()> {
    let h = host(&app);
    blocking(&app.clone(), "graficos_nombre", move || owntiles::rename(&h, &raiz, &mapa, &pieza, &nombre)).await
}

/// Makes a piece again from an image and its answers, also where it is already painted.
#[tauri::command]
async fn graficos_cambiar(
    app: AppHandle,
    raiz: String,
    mapa: String,
    pieza: String,
    nueva: owntiles::New,
) -> Res<forge_core::pieces::Piece> {
    let h = host(&app);
    blocking(&app.clone(), "graficos_cambiar", move || {
        owntiles::change(&h, &raiz, &mapa, &pieza, &nueva.image, &nueva.name, nueva.no_background, &nueva.look)
    })
    .await
}

/// Takes a piece away, also from the maps it is painted on.
#[tauri::command]
async fn graficos_quitar(app: AppHandle, raiz: String, mapa: String, pieza: String) -> Res<()> {
    let h = host(&app);
    blocking(&app.clone(), "graficos_quitar", move || owntiles::remove(&h, &raiz, &mapa, &pieza)).await
}

/// Paints squares of a map drawn with the person's graphics, each thing on its ground. Returns the drawing.
#[tauri::command]
async fn graficos_pintar(app: AppHandle, raiz: String, mapa: String, casillas: Vec<owntiles::Stroke>) -> Res<Vec<u16>> {
    let h = host(&app);
    blocking(&app.clone(), "graficos_pintar", move || owntiles::paint(&h, &raiz, &mapa, &casillas)).await
}

/// Paints a whole map in one go, with its grounds, their edges, its pieces and what goes around it.
#[tauri::command]
async fn graficos_pintar_mapa(
    app: AppHandle,
    raiz: String,
    mapa: String,
    plan: owntiles::Plan,
) -> Res<owntiles::Painted> {
    let h = host(&app);
    blocking(&app.clone(), "graficos_pintar_mapa", move || owntiles::paint_map(&h, &raiz, &mapa, &plan)).await
}

/// Leaves a map as it is said, from its size to what goes around it: it is made if it is not there.
#[tauri::command]
async fn graficos_mapa_entero(app: AppHandle, raiz: String, entero: owntiles::WholeMap) -> Res<owntiles::Painted> {
    let h = host(&app);
    blocking(&app.clone(), "graficos_mapa_entero", move || owntiles::place_map(&h, &raiz, &entero)).await
}

/// What goes around a map.
#[tauri::command]
async fn mapa_borde(app: AppHandle, raiz: String, mapa: String) -> Res<owntiles::Border> {
    let h = host(&app);
    quiet(&app.clone(), "mapa_borde", move || owntiles::border(&h, &raiz, &mapa)).await
}

#[tauri::command]
async fn mapa_borde_poner(app: AppHandle, raiz: String, mapa: String, borde: owntiles::Around) -> Res<()> {
    let h = host(&app);
    blocking(&app.clone(), "mapa_borde_poner", move || owntiles::set_border(&h, &raiz, &mapa, &borde)).await
}

/// Puts back what went around a map before Forge changed it.
#[tauri::command]
async fn mapa_borde_volver(app: AppHandle, raiz: String, mapa: String) -> Res<()> {
    let h = host(&app);
    blocking(&app.clone(), "mapa_borde_volver", move || owntiles::border_back(&h, &raiz, &mapa)).await
}

#[tauri::command]
async fn mapa_crear(app: AppHandle, raiz: String, nuevo: mapedit::NewMap) -> Res<String> {
    let h = host(&app);
    blocking(&app.clone(), "mapa_crear", move || mapedit::create(&h, &raiz, &nuevo)).await
}

#[tauri::command]
async fn mapa_nombre_libre(app: AppHandle, raiz: String, nombre: String) -> Res<bool> {
    let h = host(&app);
    quiet(&app.clone(), "mapa_nombre_libre", move || mapedit::name_free(&h, &raiz, &nombre)).await
}

#[tauri::command]
async fn mapa_pintar(app: AppHandle, raiz: String, mapa: String, casillas: Vec<mapedit::Cell>) -> Res<()> {
    let h = host(&app);
    quiet(&app.clone(), "mapa_pintar", move || mapedit::paint(&h, &raiz, &mapa, &casillas)).await
}

#[tauri::command]
async fn puertas_leer(app: AppHandle, raiz: String, mapa: String) -> Res<Vec<mapedit::Warp>> {
    let h = host(&app);
    quiet(&app.clone(), "puertas_leer", move || mapedit::warps(&h, &raiz, &mapa)).await
}

#[tauri::command]
async fn puertas_guardar(app: AppHandle, raiz: String, mapa: String, puertas: Vec<mapedit::Warp>) -> Res<()> {
    let h = host(&app);
    blocking(&app.clone(), "puertas_guardar", move || mapedit::set_warps(&h, &raiz, &mapa, &puertas)).await
}

#[tauri::command]
async fn puerta_grupo(app: AppHandle, raiz: String, mapa: String, indice: usize) -> Res<Vec<mapedit::DoorRef>> {
    let h = host(&app);
    quiet(&app.clone(), "puerta_grupo", move || mapedit::door_group(&h, &raiz, &mapa, indice)).await
}

#[tauri::command]
async fn puerta_quitar(app: AppHandle, raiz: String, mapa: String, indice: usize) -> Res<Vec<mapedit::DoorRef>> {
    let h = host(&app);
    blocking(&app.clone(), "puerta_quitar", move || mapedit::remove_door(&h, &raiz, &mapa, indice)).await
}

#[tauri::command]
async fn puertas_enlazar(app: AppHandle, raiz: String, a: mapedit::DoorEnd, b: mapedit::DoorEnd) -> Res<()> {
    let h = host(&app);
    blocking(&app.clone(), "puertas_enlazar", move || mapedit::link_doors(&h, &raiz, &a, &b)).await
}

#[tauri::command]
async fn conexiones_leer(app: AppHandle, raiz: String, mapa: String) -> Res<Vec<mapedit::Connection>> {
    let h = host(&app);
    quiet(&app.clone(), "conexiones_leer", move || mapedit::connections(&h, &raiz, &mapa)).await
}

#[tauri::command]
async fn conexiones_unir(
    app: AppHandle,
    raiz: String,
    mapa: String,
    lado: String,
    otro: String,
    desplazamiento: i64,
) -> Res<()> {
    let h = host(&app);
    blocking(&app.clone(), "conexiones_unir", move || mapedit::connect(&h, &raiz, &mapa, &lado, &otro, desplazamiento))
        .await
}

#[tauri::command]
async fn conexiones_quitar(app: AppHandle, raiz: String, mapa: String, lado: String, otro: Option<String>) -> Res<()> {
    let h = host(&app);
    blocking(&app.clone(), "conexiones_quitar", move || mapedit::disconnect(&h, &raiz, &mapa, &lado, otro.as_deref()))
        .await
}

/// Broken doors and connections of one map.
#[tauri::command]
async fn mapa_comprobar(app: AppHandle, raiz: String, mapa: String) -> Res<Vec<mapedit::MapIssue>> {
    let h = host(&app);
    quiet(&app.clone(), "mapa_comprobar", move || mapedit::check_map(&h, &raiz, &mapa)).await
}

/// What changing the size of a map would do, without doing it.
#[tauri::command]
async fn mapa_tamano_plan(
    app: AppHandle,
    raiz: String,
    mapa: String,
    cambio: mapedit::Resize,
) -> Res<mapedit::ResizePlan> {
    let h = host(&app);
    quiet(&app.clone(), "mapa_tamano_plan", move || mapedit::resize_plan(&h, &raiz, &mapa, &cambio)).await
}

#[tauri::command]
async fn mapa_tamano_cambiar(
    app: AppHandle,
    raiz: String,
    mapa: String,
    cambio: mapedit::Resize,
) -> Res<mapedit::ResizePlan> {
    let h = host(&app);
    blocking(&app.clone(), "mapa_tamano_cambiar", move || mapedit::resize(&h, &raiz, &mapa, &cambio)).await
}

/// What taking a map away would do, without doing it.
#[tauri::command]
async fn mapa_quitar_plan(app: AppHandle, raiz: String, mapa: String) -> Res<mapedit::RemovePlan> {
    let h = host(&app);
    quiet(&app.clone(), "mapa_quitar_plan", move || mapedit::remove_plan(&h, &raiz, &mapa)).await
}

#[tauri::command]
async fn mapa_quitar(app: AppHandle, raiz: String, mapa: String) -> Res<mapedit::RemovePlan> {
    let h = host(&app);
    blocking(&app.clone(), "mapa_quitar", move || mapedit::remove(&h, &raiz, &mapa)).await
}

#[tauri::command]
async fn juego_datos(app: AppHandle, raiz: String) -> Res<gamedata::GameData> {
    let h = host(&app);
    blocking(&app.clone(), "juego_datos", move || gamedata::load(&h, &raiz)).await
}

/// Pictures of overworld sprites as data URLs, by sprite constant.
#[tauri::command]
async fn sprites_ver(app: AppHandle, raiz: String, ids: Vec<String>) -> Res<HashMap<String, String>> {
    let h = host(&app);
    blocking(&app.clone(), "sprites_ver", move || {
        Ok(sprite::pictures(&h, &raiz, &ids)?.into_iter().map(|(k, v)| (k, data_url(&v))).collect())
    })
    .await
}

#[tauri::command]
async fn escenas_leer(app: AppHandle, raiz: String, mapa: String) -> Res<scene::MapScenes> {
    let h = host(&app);
    quiet(&app.clone(), "escenas_leer", move || scene::load_map(&h, &raiz, &mapa)).await
}

#[tauri::command]
async fn escenas_guardar(app: AppHandle, raiz: String, mapa: String, escenas: scene::MapScenes) -> Res<()> {
    let h = host(&app);
    quiet(&app.clone(), "escenas_guardar", move || scene::save_map(&h, &raiz, &mapa, &escenas)).await
}

/// Puts a sign, an object, a PC or a tile to look at on a map, or changes one, and paints it.
#[tauri::command]
async fn cosa_poner(
    app: AppHandle,
    raiz: String,
    mapa: String,
    cosa: scene::Thing,
    dibujo: Option<things::Drawing>,
) -> Res<things::Put> {
    let h = host(&app);
    let drawing = dibujo.unwrap_or_default();
    quiet(&app.clone(), "cosa_poner", move || things::put(&h, &raiz, &mapa, &cosa, drawing)).await
}

#[tauri::command]
async fn cosa_quitar(app: AppHandle, raiz: String, mapa: String, id: String) -> Res<scene::MapScenes> {
    let h = host(&app);
    quiet(&app.clone(), "cosa_quitar", move || things::remove(&h, &raiz, &mapa, &id)).await
}

/// What the graphics of a map have to draw a sign or a PC with.
#[tauri::command]
async fn cosas_aspectos(app: AppHandle, raiz: String, mapa: String) -> Res<things::Looks> {
    let h = host(&app);
    quiet(&app.clone(), "cosas_aspectos", move || things::looks(&h, &raiz, &mapa)).await
}

#[tauri::command]
async fn cosas_precios(app: AppHandle, raiz: String) -> Res<BTreeMap<String, u32>> {
    let h = host(&app);
    quiet(&app.clone(), "cosas_precios", move || things::prices(&h, &raiz)).await
}

#[tauri::command]
async fn cosas_medallas(app: AppHandle, raiz: String) -> Res<Vec<things::Badge>> {
    let h = host(&app);
    quiet(&app.clone(), "cosas_medallas", move || things::badges(&h, &raiz)).await
}

#[tauri::command]
async fn escenas_comprobar(app: AppHandle, raiz: String) -> Res<Vec<scene::Issue>> {
    let h = host(&app);
    quiet(&app.clone(), "escenas_comprobar", move || {
        let data = gamedata::load(&h, &raiz)?;
        scene::check(&h, &raiz, &data)
    })
    .await
}

/// What happens in a new game: the person's choices and the game's own speech.
#[tauri::command]
async fn partida_leer(app: AppHandle, raiz: String) -> Res<newgame::View> {
    let h = host(&app);
    blocking(&app.clone(), "partida_leer", move || newgame::view(&h, &project::open(&h, &raiz)?)).await
}

#[tauri::command]
async fn partida_guardar(app: AppHandle, raiz: String, partida: newgame::NewGame) -> Res<newgame::NewGame> {
    let h = host(&app);
    blocking(&app.clone(), "partida_guardar", move || newgame::save(&h, &project::open(&h, &raiz)?, &partida)).await
}

/// The title screen and the intro: the person's choices.
#[tauri::command]
async fn portada_leer(app: AppHandle, raiz: String) -> Res<cover::View> {
    let h = host(&app);
    blocking(&app.clone(), "portada_leer", move || cover::view(&h, &project::open(&h, &raiz)?)).await
}

/// How the title screen would look with those choices. `imagen` and `fondo`: the logo and the picture behind it
/// that the person has just picked, if any.
#[tauri::command]
async fn portada_vista(
    app: AppHandle,
    raiz: String,
    portada: cover::Cover,
    imagen: Option<String>,
    fondo: Option<String>,
) -> Res<cover::Preview> {
    let h = host(&app);
    quiet(&app.clone(), "portada_vista", move || {
        let new = cover::Uploads::read(imagen.as_deref(), fondo.as_deref())?;
        cover::preview(&h, &project::open(&h, &raiz)?, &portada, new.images())
    })
    .await
}

/// The same with the game's own drawing in each of the other colours there are.
#[tauri::command]
async fn portada_tonos(
    app: AppHandle,
    raiz: String,
    portada: cover::Cover,
    imagen: Option<String>,
) -> Res<Vec<cover::Tinted>> {
    let h = host(&app);
    quiet(&app.clone(), "portada_tonos", move || {
        let new = cover::Uploads::read(imagen.as_deref(), None)?;
        cover::tints(&h, &project::open(&h, &raiz)?, &portada, new.images())
    })
    .await
}

/// The logo, or the picture behind it, alone and to draw on it. `imagen`: the one that has just been picked, if any.
#[tauri::command]
async fn portada_suelta(app: AppHandle, raiz: String, logo: bool, imagen: Option<String>) -> Res<String> {
    let h = host(&app);
    quiet(&app.clone(), "portada_suelta", move || {
        let new = imagen.as_deref().map(cover::upload).transpose()?;
        Ok(data_url(&cover::alone(&h, &project::open(&h, &raiz)?, logo, new.as_deref())?))
    })
    .await
}

#[tauri::command]
async fn portada_guardar(
    app: AppHandle,
    raiz: String,
    portada: cover::Cover,
    imagen: Option<String>,
    fondo: Option<String>,
) -> Res<cover::Cover> {
    let h = host(&app);
    blocking(&app.clone(), "portada_guardar", move || {
        let new = cover::Uploads::read(imagen.as_deref(), fondo.as_deref())?;
        cover::save(&h, &project::open(&h, &raiz)?, &portada, new.images())
    })
    .await
}

/// The person's movies: the opening of the game and the ones a scene plays.
#[tauri::command]
async fn peliculas_leer(app: AppHandle, raiz: String) -> Res<movie::View> {
    let h = host(&app);
    blocking(&app.clone(), "peliculas_leer", move || movie::view(&h, &raiz)).await
}

/// How a movie would look, scene by scene, without keeping anything. `imagenes`: the pictures just picked, by the name
/// the scenes give them.
#[tauri::command]
async fn pelicula_vista(
    app: AppHandle,
    raiz: String,
    pelicula: movie::Movie,
    imagenes: BTreeMap<String, String>,
) -> Res<movie::Preview> {
    let h = host(&app);
    quiet(&app.clone(), "pelicula_vista", move || {
        movie::preview(&h, &project::open(&h, &raiz)?, &pelicula, &movie::Uploads::read(&imagenes)?)
    })
    .await
}

/// Keeps a movie and returns it as it was kept: a new one, with its id.
#[tauri::command]
async fn pelicula_guardar(
    app: AppHandle,
    raiz: String,
    pelicula: movie::Movie,
    imagenes: BTreeMap<String, String>,
) -> Res<movie::Movie> {
    let h = host(&app);
    blocking(&app.clone(), "pelicula_guardar", move || {
        movie::save(&h, &project::open(&h, &raiz)?, &pelicula, &movie::Uploads::read(&imagenes)?)
    })
    .await
}

#[tauri::command]
async fn pelicula_quitar(app: AppHandle, raiz: String, id: String) -> Res<()> {
    let h = host(&app);
    blocking(&app.clone(), "pelicula_quitar", move || movie::remove(&h, &raiz, &id)).await
}

/// The menus: the person's choices and the game's own words, colour and options.
#[tauri::command]
async fn menus_leer(app: AppHandle, raiz: String) -> Res<menus::View> {
    let h = host(&app);
    blocking(&app.clone(), "menus_leer", move || menus::view(&h, &project::open(&h, &raiz)?)).await
}

/// The game's window frames, as pictures to choose from.
#[tauri::command]
async fn menus_marcos(app: AppHandle, raiz: String) -> Res<Vec<String>> {
    let h = host(&app);
    quiet(&app.clone(), "menus_marcos", move || Ok(menus::frames(&h, &raiz)?.iter().map(|png| data_url(png)).collect()))
        .await
}

/// How a menu would look with these choices, as a picture of the game's screen.
#[tauri::command]
async fn menus_vista(app: AppHandle, raiz: String, menus: menus::Menus, cual: menus::Which) -> Res<String> {
    let h = host(&app);
    quiet(&app.clone(), "menus_vista", move || {
        Ok(data_url(&menus::preview(&h, &project::open(&h, &raiz)?, &menus, cual)?))
    })
    .await
}

/// What the game would show wrong with these words: too long, with a letter it lacks or on top of each other.
#[tauri::command]
async fn menus_mirar(app: AppHandle, raiz: String, menus: menus::Menus) -> Res<Vec<menus::Issue>> {
    let h = host(&app);
    quiet(&app.clone(), "menus_mirar", move || menus::check(&h, &project::open(&h, &raiz)?, &menus)).await
}

#[derive(Serialize)]
struct MenuRoom {
    id: menus::Room,
    pictures: Vec<String>,
}

/// The game's own screens with these colours; without `cuales`, all of them.
#[tauri::command]
async fn menus_pantallas(
    app: AppHandle,
    raiz: String,
    menus: menus::Menus,
    cuales: Option<Vec<menus::Room>>,
) -> Res<Vec<MenuRoom>> {
    let h = host(&app);
    quiet(&app.clone(), "menus_pantallas", move || {
        let shown = menus::screens(&h, &project::open(&h, &raiz)?, &menus, cuales.as_deref())?;
        Ok(shown
            .into_iter()
            .map(|s| MenuRoom { id: s.id, pictures: s.pictures.iter().map(|png| data_url(png)).collect() })
            .collect())
    })
    .await
}

#[tauri::command]
async fn menus_guardar(app: AppHandle, raiz: String, menus: menus::Menus) -> Res<menus::Menus> {
    let h = host(&app);
    blocking(&app.clone(), "menus_guardar", move || menus::save(&h, &project::open(&h, &raiz)?, &menus)).await
}

/// The story of the project by chapters, with the people standing in each place.
#[tauri::command]
async fn historia_leer(app: AppHandle, raiz: String) -> Res<story::View> {
    let h = host(&app);
    quiet(&app.clone(), "historia_leer", move || story::view(&h, &raiz)).await
}

#[tauri::command]
async fn historia_guardar(app: AppHandle, raiz: String, historia: story::Story) -> Res<story::Story> {
    let h = host(&app);
    quiet(&app.clone(), "historia_guardar", move || story::save(&h, &raiz, &historia)).await
}

/// What the project offers to make a trainer with: pictures (as images to choose from), kinds and room.
#[tauri::command]
async fn entrenadores_material(app: AppHandle, raiz: String) -> Res<serde_json::Value> {
    let h = host(&app);
    quiet(&app.clone(), "entrenadores_material", move || {
        let kit = trainers::kit(&h, &raiz, project::open(&h, &raiz)?.manifest.game)?;
        let pictures: HashMap<String, String> =
            trainers::pictures(&h, &raiz, &kit).into_iter().map(|(id, png)| (id, data_url(&png))).collect();
        Ok(serde_json::json!({ "kit": kit, "pictures": pictures }))
    })
    .await
}

/// The person's own Pokémon: the list, how each looks, what is wrong with them and where they are used.
#[tauri::command]
async fn pokemon_ver(app: AppHandle, raiz: String) -> Res<pokemon::View> {
    let h = host(&app);
    quiet(&app.clone(), "pokemon_ver", move || pokemon::view(&h, &raiz)).await
}

/// What the project offers to make a Pokémon with: the ones it can be like, types, moves and abilities.
#[tauri::command]
async fn pokemon_material(app: AppHandle, raiz: String) -> Res<pokemon::Kit> {
    let h = host(&app);
    quiet(&app.clone(), "pokemon_material", move || pokemon::kit(&h, &raiz)).await
}

/// What a Pokémon of the game is like and how it looks, with every tint there is to choose from.
#[tauri::command]
async fn pokemon_modelo(app: AppHandle, raiz: String, especie: String) -> Res<serde_json::Value> {
    let h = host(&app);
    quiet(&app.clone(), "pokemon_modelo", move || {
        let model = pokemon::model(&h, &raiz, &especie)?;
        Ok(serde_json::json!({ "model": model, "shown": pokemon::show(&h, &raiz, &especie)? }))
    })
    .await
}

/// How the person's drawings would look in the game, without saving anything. The ones that do not come are those
/// the Pokémon `id` has already; `con_detras`: there is one from behind too.
#[tauri::command]
async fn pokemon_vista(
    app: AppHandle,
    raiz: String,
    id: Option<String>,
    delante: Option<String>,
    detras: Option<String>,
    con_detras: bool,
) -> Res<pokemon::Shown> {
    let h = host(&app);
    quiet(&app.clone(), "pokemon_vista", move || {
        let front = delante.as_deref().map(cover::upload).transpose()?;
        let back = detras.as_deref().map(cover::upload).transpose()?;
        pokemon::show_own(&h, &raiz, id.as_deref(), front.as_deref(), back.as_deref(), con_detras)
    })
    .await
}

/// The text of the Pokédex in the lines the game would show it in.
#[tauri::command]
async fn pokemon_texto(app: AppHandle, raiz: String, texto: String) -> Res<pokemon::DexText> {
    let h = host(&app);
    quiet(&app.clone(), "pokemon_texto", move || pokemon::dex_text(&h, &raiz, &texto)).await
}

/// `delante`, `detras`: the drawings the person has just picked, if any.
#[tauri::command]
async fn pokemon_guardar(
    app: AppHandle,
    raiz: String,
    pokemon: pokemon::Monster,
    delante: Option<String>,
    detras: Option<String>,
) -> Res<pokemon::Monster> {
    let h = host(&app);
    blocking(&app.clone(), "pokemon_guardar", move || {
        let front = delante.as_deref().map(cover::upload).transpose()?;
        let back = detras.as_deref().map(cover::upload).transpose()?;
        pokemon::save(&h, &raiz, pokemon, front.as_deref(), back.as_deref())
    })
    .await
}

#[tauri::command]
async fn pokemon_quitar(app: AppHandle, raiz: String, id: String) -> Res<()> {
    let h = host(&app);
    blocking(&app.clone(), "pokemon_quitar", move || pokemon::remove(&h, &raiz, &id)).await
}

/// The small picture of each of these Pokémon, by their constant.
#[tauri::command]
async fn pokemon_iconos(app: AppHandle, raiz: String, especies: Vec<String>) -> Res<BTreeMap<String, String>> {
    let h = host(&app);
    quiet(&app.clone(), "pokemon_iconos", move || pokemon::icons(&h, &raiz, &especies)).await
}

/// The moves of the game with what the person has changed, and the new ones.
#[tauri::command]
async fn movimientos_ver(app: AppHandle, raiz: String) -> Res<moves::View> {
    let h = host(&app);
    quiet(&app.clone(), "movimientos_ver", move || moves::view(&h, &raiz)).await
}

/// What is said of a move of the game instead of what it says. Nothing: it is the original one again.
#[tauri::command]
async fn movimiento_cambiar(app: AppHandle, raiz: String, id: String, cambio: moves::Said) -> Res<moves::Said> {
    let h = host(&app);
    blocking(&app.clone(), "movimiento_cambiar", move || moves::change(&h, &raiz, &id, cambio)).await
}

/// Keeps a new move, made from one of the game.
#[tauri::command]
async fn movimiento_propio(app: AppHandle, raiz: String, movimiento: moves::Own) -> Res<moves::Own> {
    let h = host(&app);
    blocking(&app.clone(), "movimiento_propio", move || moves::save(&h, &raiz, movimiento)).await
}

#[tauri::command]
async fn movimiento_quitar(app: AppHandle, raiz: String, id: String) -> Res<()> {
    let h = host(&app);
    blocking(&app.clone(), "movimiento_quitar", move || moves::remove(&h, &raiz, &id)).await
}

/// The description of a move in the lines the game would show it in.
#[tauri::command]
async fn movimiento_texto(app: AppHandle, raiz: String, texto: String) -> Res<moves::Shown> {
    let h = host(&app);
    quiet(&app.clone(), "movimiento_texto", move || moves::text(&h, &raiz, &texto)).await
}

/// The items of the game with what the person has changed, and the new ones.
#[tauri::command]
async fn objetos_ver(app: AppHandle, raiz: String) -> Res<items::View> {
    let h = host(&app);
    quiet(&app.clone(), "objetos_ver", move || items::view(&h, &raiz)).await
}

/// What is said of an item of the game instead of what it says. Nothing: it is the original one again.
#[tauri::command]
async fn objeto_cambiar(app: AppHandle, raiz: String, id: String, cambio: items::Said) -> Res<items::Said> {
    let h = host(&app);
    blocking(&app.clone(), "objeto_cambiar", move || items::change(&h, &raiz, &id, cambio)).await
}

/// Keeps a new item: one like another of the game, or one that does nothing and is only for the story.
#[tauri::command]
async fn objeto_propio(app: AppHandle, raiz: String, objeto: items::Own) -> Res<items::Own> {
    let h = host(&app);
    blocking(&app.clone(), "objeto_propio", move || items::save(&h, &raiz, objeto)).await
}

#[tauri::command]
async fn objeto_quitar(app: AppHandle, raiz: String, id: String) -> Res<()> {
    let h = host(&app);
    blocking(&app.clone(), "objeto_quitar", move || items::remove(&h, &raiz, &id)).await
}

/// The description of an item in the lines the game would show it in, and how several of them are called.
#[tauri::command]
async fn objeto_texto(app: AppHandle, raiz: String, nombre: String, texto: String) -> Res<items::Shown> {
    let h = host(&app);
    quiet(&app.clone(), "objeto_texto", move || items::text(&h, &raiz, &nombre, &texto)).await
}

/// The Pokémon of the game the person has changed, with what is wrong with them.
#[tauri::command]
async fn pokemon_juego_ver(app: AppHandle, raiz: String) -> Res<pokemon::game::View> {
    let h = host(&app);
    quiet(&app.clone(), "pokemon_juego_ver", move || pokemon::game::view(&h, &raiz)).await
}

/// A Pokémon of the game as it came: what it is like, what it evolves into, how hard it is to catch.
#[tauri::command]
async fn pokemon_juego_modelo(app: AppHandle, raiz: String, especie: String) -> Res<pokemon::game::Whole> {
    let h = host(&app);
    quiet(&app.clone(), "pokemon_juego_modelo", move || pokemon::game::original(&h, &raiz, &especie)).await
}

/// What is said of a Pokémon of the game instead of what it says. Nothing: it is the original one again.
#[tauri::command]
async fn pokemon_juego_cambiar(
    app: AppHandle,
    raiz: String,
    especie: String,
    cambio: pokemon::game::Change,
) -> Res<pokemon::game::Change> {
    let h = host(&app);
    blocking(&app.clone(), "pokemon_juego_cambiar", move || pokemon::game::change(&h, &raiz, &especie, cambio)).await
}

/// How a Pokémon moves when it comes out, and the movements there are.
#[tauri::command]
async fn pokemon_movimiento(app: AppHandle, raiz: String, especie: String) -> Res<pokemon::motion::Moving> {
    let h = host(&app);
    quiet(&app.clone(), "pokemon_movimiento", move || pokemon::motion::motion(&h, &raiz, &especie)).await
}

#[tauri::command]
async fn pokemon_movimiento_guardar(
    app: AppHandle,
    raiz: String,
    especie: String,
    movimiento: pokemon::Motion,
) -> Res<pokemon::motion::Moving> {
    let h = host(&app);
    let work = move || pokemon::motion::set_motion(&h, &raiz, &especie, movimiento);
    blocking(&app.clone(), "pokemon_movimiento_guardar", work).await
}

/// The order of the Pokédex, and what there is to make another with.
#[tauri::command]
async fn pokemon_orden_ver(app: AppHandle, raiz: String) -> Res<pokemon::order::View> {
    let h = host(&app);
    quiet(&app.clone(), "pokemon_orden_ver", move || pokemon::order::view(&h, &raiz)).await
}

/// Keeps the order of the Pokédex. Returns it as it was kept.
#[tauri::command]
async fn pokemon_orden_guardar(
    app: AppHandle,
    raiz: String,
    orden: pokemon::order::Order,
) -> Res<pokemon::order::Order> {
    let h = host(&app);
    blocking(&app.clone(), "pokemon_orden_guardar", move || pokemon::order::save(&h, &raiz, orden)).await
}

/// The rules of the game the person has chosen, and what there is to choose in this engine.
#[tauri::command]
async fn reglas_leer(app: AppHandle, raiz: String) -> Res<rules::View> {
    let h = host(&app);
    quiet(&app.clone(), "reglas_leer", move || rules::view(&h, &raiz, project::open(&h, &raiz)?.manifest.game)).await
}

#[tauri::command]
async fn reglas_guardar(app: AppHandle, raiz: String, reglas: rules::Rules) -> Res<rules::Rules> {
    let h = host(&app);
    let save = move || rules::save(&h, &raiz, project::open(&h, &raiz)?.manifest.game, reglas);
    blocking(&app.clone(), "reglas_guardar", save).await
}

/// What the things of the world are called, and the name inside the file of the game.
#[tauri::command]
async fn palabras_leer(app: AppHandle, raiz: String) -> Res<words::View> {
    let h = host(&app);
    quiet(&app.clone(), "palabras_leer", move || words::view(&h, &project::open(&h, &raiz)?)).await
}

/// How the game would read with these words. Nothing is kept.
#[tauri::command]
async fn palabras_mirar(app: AppHandle, raiz: String, palabras: words::Words) -> Res<words::Look> {
    let h = host(&app);
    quiet(&app.clone(), "palabras_mirar", move || words::look(&h, &project::open(&h, &raiz)?, palabras)).await
}

#[tauri::command]
async fn palabras_guardar(app: AppHandle, raiz: String, palabras: words::Words) -> Res<words::Look> {
    let h = host(&app);
    let save = move || words::save(&h, &project::open(&h, &raiz)?, palabras);
    blocking(&app.clone(), "palabras_guardar", save).await
}

/// The kinds of trainer that are the person's own, and where somebody is of each.
#[tauri::command]
async fn clases_ver(app: AppHandle, raiz: String) -> Res<classes::View> {
    let h = host(&app);
    quiet(&app.clone(), "clases_ver", move || classes::view(&h, &raiz)).await
}

#[tauri::command]
async fn clase_guardar(app: AppHandle, raiz: String, clase: classes::Class) -> Res<classes::Class> {
    let h = host(&app);
    blocking(&app.clone(), "clase_guardar", move || classes::save(&h, &raiz, clase)).await
}

#[tauri::command]
async fn clase_quitar(app: AppHandle, raiz: String, id: String) -> Res<()> {
    let h = host(&app);
    blocking(&app.clone(), "clase_quitar", move || classes::remove(&h, &raiz, &id)).await
}

/// The backdrops of the battles that are the person's own, and where each one comes out.
#[tauri::command]
async fn fondos_ver(app: AppHandle, raiz: String) -> Res<backdrops::View> {
    let h = host(&app);
    quiet(&app.clone(), "fondos_ver", move || backdrops::view(&h, &raiz)).await
}

/// What a new one starts from: the one the game has for that ground, or nothing.
#[tauri::command]
async fn fondo_empezar(app: AppHandle, raiz: String, desde: Option<backdrops::Ground>) -> Res<drawings::Opened> {
    let h = host(&app);
    quiet(&app.clone(), "fondo_empezar", move || backdrops::start(&h, &raiz, desde)).await
}

/// How an image of the person's would look as one.
#[tauri::command]
async fn fondo_traer(app: AppHandle, imagen: String) -> Res<drawings::Brought> {
    quiet(&app.clone(), "fondo_traer", move || backdrops::bring(&cover::upload(&imagen)?)).await
}

/// `hoja`, `imagen`: its drawing, already made or to be made to fit. Without either, the one it has.
#[tauri::command]
async fn fondo_guardar(
    app: AppHandle,
    raiz: String,
    fondo: backdrops::Backdrop,
    hoja: Option<drawings::Sheet>,
    imagen: Option<String>,
) -> Res<backdrops::Kept> {
    let h = host(&app);
    let save = move || {
        let image = imagen.map(|image| cover::upload(&image)).transpose()?;
        backdrops::keep(&h, &raiz, fondo, hoja, image.as_deref())
    };
    blocking(&app.clone(), "fondo_guardar", save).await
}

#[tauri::command]
async fn fondo_quitar(app: AppHandle, raiz: String, id: String) -> Res<()> {
    let h = host(&app);
    blocking(&app.clone(), "fondo_quitar", move || backdrops::remove(&h, &raiz, &id)).await
}

/// What there is to draw in the project, and what the person has drawn.
#[tauri::command]
async fn dibujos_ver(app: AppHandle, raiz: String) -> Res<drawings::View> {
    let h = host(&app);
    quiet(&app.clone(), "dibujos_ver", move || drawings::view(&h, &raiz)).await
}

/// How each of these drawings looks, in their order. The ones that cannot be read come empty.
#[tauri::command]
async fn dibujos_fotos(app: AppHandle, raiz: String, cuales: Vec<drawings::Subject>) -> Res<Vec<Option<String>>> {
    let h = host(&app);
    quiet(&app.clone(), "dibujos_fotos", move || {
        Ok(drawings::pictures(&h, &raiz, &cuales)?.into_iter().map(|png| png.map(|p| data_url(&p))).collect())
    })
    .await
}

/// The picture of each item, by its constant.
#[tauri::command]
async fn dibujos_objetos(app: AppHandle, raiz: String) -> Res<BTreeMap<String, String>> {
    let h = host(&app);
    quiet(&app.clone(), "dibujos_objetos", move || {
        Ok(drawings::item_pictures(&h, &raiz)?.into_iter().map(|(id, png)| (id, data_url(&png))).collect())
    })
    .await
}

/// Which drawings there are of a Pokémon.
#[tauri::command]
async fn dibujo_partes(app: AppHandle, raiz: String, especie: String) -> Res<Vec<drawings::Which>> {
    let h = host(&app);
    quiet(&app.clone(), "dibujo_partes", move || drawings::parts(&h, &raiz, &especie)).await
}

#[tauri::command]
async fn dibujo_abrir(app: AppHandle, raiz: String, cual: drawings::Subject) -> Res<drawings::Opened> {
    let h = host(&app);
    quiet(&app.clone(), "dibujo_abrir", move || drawings::open(&h, &raiz, &cual)).await
}

/// `aparte`: if others have the same colours, only this one changes them.
#[tauri::command]
async fn dibujo_guardar(
    app: AppHandle,
    raiz: String,
    cual: drawings::Subject,
    hoja: drawings::Sheet,
    aparte: bool,
) -> Res<drawings::Opened> {
    let h = host(&app);
    blocking(&app.clone(), "dibujo_guardar", move || drawings::save(&h, &raiz, &cual, &hoja, aparte)).await
}

/// Leaves a drawing as the game came with it.
#[tauri::command]
async fn dibujo_devolver(app: AppHandle, raiz: String, cual: drawings::Subject) -> Res<drawings::Opened> {
    let h = host(&app);
    blocking(&app.clone(), "dibujo_devolver", move || drawings::give_back(&h, &raiz, &cual)).await
}

/// What somebody new starts from: the drawing of `desde`, or nothing, of that size.
#[tauri::command]
async fn dibujo_empezar(
    app: AppHandle,
    raiz: String,
    tipo: drawings::New,
    desde: Option<String>,
    tamano: Option<(usize, usize)>,
) -> Res<drawings::Opened> {
    let h = host(&app);
    quiet(&app.clone(), "dibujo_empezar", move || drawings::start(&h, &raiz, tipo, desde.as_deref(), tamano)).await
}

/// Adds somebody to the project. Returns who it is.
#[tauri::command]
async fn dibujo_nuevo(
    app: AppHandle,
    raiz: String,
    tipo: drawings::New,
    nombre: String,
    hoja: drawings::Sheet,
) -> Res<drawings::Subject> {
    let h = host(&app);
    blocking(&app.clone(), "dibujo_nuevo", move || drawings::create(&h, &raiz, tipo, &nombre, &hoja)).await
}

/// What a thing starts from: the drawing of `desde`, or nothing, of that size. It has only a pose.
#[tauri::command]
async fn cosa_empezar(
    app: AppHandle,
    raiz: String,
    desde: Option<String>,
    tamano: (usize, usize),
) -> Res<drawings::Opened> {
    let h = host(&app);
    quiet(&app.clone(), "cosa_empezar", move || drawings::start_thing(&h, &raiz, desde.as_deref(), tamano)).await
}

/// Adds a thing that goes through its poses at that pace. Returns which it is.
#[tauri::command]
async fn cosa_nueva(
    app: AppHandle,
    raiz: String,
    nombre: String,
    hoja: drawings::Sheet,
    ritmo: Vec<pokemon::motion::Beat>,
) -> Res<drawings::Subject> {
    let h = host(&app);
    blocking(&app.clone(), "cosa_nueva", move || drawings::create_thing(&h, &raiz, &nombre, &hoja, ritmo)).await
}

/// Leaves a thing with that drawing and that pace.
#[tauri::command]
async fn cosa_guardar(
    app: AppHandle,
    raiz: String,
    id: String,
    hoja: drawings::Sheet,
    ritmo: Vec<pokemon::motion::Beat>,
) -> Res<()> {
    let h = host(&app);
    blocking(&app.clone(), "cosa_guardar", move || drawings::set_thing(&h, &raiz, &id, &hoja, ritmo)).await
}

#[tauri::command]
async fn dibujo_nombre(app: AppHandle, raiz: String, tipo: drawings::New, id: String, nombre: String) -> Res<()> {
    let h = host(&app);
    blocking(&app.clone(), "dibujo_nombre", move || drawings::rename(&h, &raiz, tipo, &id, &nombre)).await
}

#[tauri::command]
async fn dibujo_quitar(app: AppHandle, raiz: String, tipo: drawings::New, id: String) -> Res<()> {
    let h = host(&app);
    blocking(&app.clone(), "dibujo_quitar", move || drawings::remove(&h, &raiz, tipo, &id)).await
}

/// An image of the person's in place of a pose, or of all of them. Nothing is saved.
#[tauri::command]
async fn dibujo_de_imagen(
    app: AppHandle,
    hoja: drawings::Sheet,
    pose: usize,
    imagen: String,
    colores: drawings::Colours,
    listas: Vec<Vec<[u8; 3]>>,
    suelo: Option<usize>,
) -> Res<drawings::Brought> {
    quiet(&app, "dibujo_de_imagen", move || {
        drawings::bring(&hoja, pose, &cover::upload(&imagen)?, colores, &listas, suelo)
    })
    .await
}

/// The pictures of something that moves, one under another in an image, in place of the poses of `hoja`. Nothing is saved.
#[tauri::command]
async fn dibujo_de_tira(
    app: AppHandle,
    hoja: drawings::Sheet,
    imagen: String,
    colores: drawings::Colours,
    listas: Vec<Vec<[u8; 3]>>,
    suelo: Option<usize>,
    ocupados: Vec<usize>,
) -> Res<drawings::Brought> {
    quiet(&app, "dibujo_de_tira", move || {
        drawings::bring_moving(&hoja, &cover::upload(&imagen)?, colores, &listas, suelo, &ocupados)
    })
    .await
}

/// The same for a drawing of the opening movie or of the credits.
#[tauri::command]
async fn dibujo_de_imagen_pelicula(
    app: AppHandle,
    raiz: String,
    id: String,
    hoja: drawings::Sheet,
    pose: usize,
    imagen: String,
) -> Res<drawings::Brought> {
    let h = host(&app);
    quiet(&app.clone(), "dibujo_de_imagen_pelicula", move || {
        drawings::bring_film(&h, &raiz, &id, &hoja, pose, &cover::upload(&imagen)?)
    })
    .await
}

/// How many different squares of 8×8 points one of those takes like that, and how many fit.
#[tauri::command]
async fn dibujo_cuadritos(app: AppHandle, raiz: String, id: String, hoja: drawings::Sheet) -> Res<(usize, usize)> {
    let h = host(&app);
    quiet(&app.clone(), "dibujo_cuadritos", move || drawings::squares(&h, &raiz, &id, &hoja)).await
}

/// Makes the squares that look alike the same one, until they fit. Nothing is saved.
#[tauri::command]
async fn dibujo_simplificar(app: AppHandle, raiz: String, id: String, hoja: drawings::Sheet) -> Res<drawings::Sheet> {
    let h = host(&app);
    quiet(&app.clone(), "dibujo_simplificar", move || drawings::simplify(&h, &raiz, &id, &hoja)).await
}

/// Has the first Pokémon of the team go behind the hero, or not.
#[tauri::command]
async fn dibujos_seguir(app: AppHandle, raiz: String, si: bool) -> Res<()> {
    let h = host(&app);
    blocking(&app.clone(), "dibujos_seguir", move || drawings::follow(&h, &raiz, si)).await
}

/// Keeps every pose of a drawing in an image, to open it with another program.
#[tauri::command]
async fn dibujo_exportar(app: AppHandle, hoja: drawings::Sheet, destino: String) -> Res<()> {
    quiet(&app, "dibujo_exportar", move || {
        std::fs::write(&destino, drawings::export(&hoja)?)
            .map_err(|e| ForgeError::new("drawing_export", format!("{destino}: {e}")))
    })
    .await
}

/// The small drawing of a Pokémon made from the one it has in a battle.
#[tauri::command]
async fn dibujo_icono(app: AppHandle, raiz: String, especie: String, cual: drawings::Which) -> Res<drawings::Sheet> {
    let h = host(&app);
    quiet(&app.clone(), "dibujo_icono", move || drawings::small(&h, &raiz, &especie, cual)).await
}

/// Who comes out in a map: in the grass, in the water, fishing and from the rocks.
#[tauri::command]
async fn salvajes_ver(app: AppHandle, raiz: String, mapa: String) -> Res<wild::View> {
    let h = host(&app);
    quiet(&app.clone(), "salvajes_ver", move || wild::view(&h, &raiz, &mapa)).await
}

/// `zona`: who comes out in that way; `null`, those of the original game.
#[tauri::command]
async fn salvajes_guardar(
    app: AppHandle,
    raiz: String,
    mapa: String,
    forma: wild::Kind,
    zona: Option<wild::Zone>,
) -> Res<()> {
    let h = host(&app);
    blocking(&app.clone(), "salvajes_guardar", move || wild::save(&h, &raiz, &mapa, forma, zona)).await
}

/// What a map is like: its name and its sign, its music, its weather and what can be done there.
#[tauri::command]
async fn lugar_ver(app: AppHandle, raiz: String, mapa: String) -> Res<place::View> {
    let h = host(&app);
    quiet(&app.clone(), "lugar_ver", move || place::view(&h, &raiz, &mapa)).await
}

/// `lugar`: only what changes.
#[tauri::command]
async fn lugar_guardar(app: AppHandle, raiz: String, mapa: String, lugar: place::Change) -> Res<()> {
    let h = host(&app);
    blocking(&app.clone(), "lugar_guardar", move || place::save(&h, &raiz, &mapa, &lugar)).await
}

/// Leaves it as the original game has it.
#[tauri::command]
async fn lugar_original(app: AppHandle, raiz: String, mapa: String) -> Res<()> {
    let h = host(&app);
    blocking(&app.clone(), "lugar_original", move || place::reset(&h, &raiz, &mapa)).await
}

/// The sign with a name, as the game draws it.
#[tauri::command]
async fn lugar_rotulo(app: AppHandle, raiz: String, nombre: String, marco: String) -> Res<String> {
    let h = host(&app);
    quiet(&app.clone(), "lugar_rotulo", move || Ok(data_url(&place::sign(&h, &raiz, &nombre, &marco)?))).await
}

/// The songs and the cries of the person's, the music of the battles and the room there is left.
#[tauri::command]
async fn sonido_ver(app: AppHandle, raiz: String) -> Res<sound::View> {
    let h = host(&app);
    quiet(&app.clone(), "sonido_ver", move || sound::view(&h, &raiz)).await
}

/// How a song, a sound or the cry of a Pokémon sounds in the game.
#[tauri::command]
async fn sonido_oir(app: AppHandle, raiz: String, que: String) -> Res<String> {
    let h = host(&app);
    quiet(&app.clone(), "sonido_oir", move || sound::hear(&h, &raiz, &que)).await
}

/// How a song of the person's would sound. `empalme`: only how its end meets its start again.
#[tauri::command]
async fn sonido_cancion_probar(
    app: AppHandle,
    raiz: String,
    cancion: sound::Tune,
    fichero: Option<String>,
    empalme: Option<bool>,
) -> Res<sound::Tried> {
    let h = host(&app);
    quiet(&app.clone(), "sonido_cancion_probar", move || {
        let file = fichero.as_deref().map(sound::given).transpose()?;
        sound::try_song(&h, &raiz, cancion, file.as_deref(), empalme.unwrap_or(false))
    })
    .await
}

/// `fichero`: the MIDI file or the recording (a WAV), if it is new.
#[tauri::command]
async fn sonido_cancion_guardar(
    app: AppHandle,
    raiz: String,
    cancion: sound::Tune,
    fichero: Option<String>,
) -> Res<sound::Song> {
    let h = host(&app);
    blocking(&app.clone(), "sonido_cancion_guardar", move || {
        let file = fichero.as_deref().map(sound::given).transpose()?;
        sound::save_song(&h, &raiz, cancion, file.as_deref())
    })
    .await
}

#[tauri::command]
async fn sonido_cancion_nombre(app: AppHandle, raiz: String, id: String, nombre: String) -> Res<()> {
    let h = host(&app);
    blocking(&app.clone(), "sonido_cancion_nombre", move || sound::name_song(&h, &raiz, &id, &nombre)).await
}

#[tauri::command]
async fn sonido_cancion_quitar(app: AppHandle, raiz: String, id: String) -> Res<()> {
    let h = host(&app);
    blocking(&app.clone(), "sonido_cancion_quitar", move || sound::remove_song(&h, &raiz, &id)).await
}

/// How a cry would sound before giving it to anybody.
#[tauri::command]
async fn sonido_grito_probar(
    app: AppHandle,
    raiz: String,
    grito: sound::CryFrom,
    fichero: Option<String>,
) -> Res<sound::Called> {
    let h = host(&app);
    quiet(&app.clone(), "sonido_grito_probar", move || {
        let file = fichero.as_deref().map(sound::given).transpose()?;
        sound::try_cry(&h, &raiz, &grito, file.as_deref())
    })
    .await
}

/// Without `grito`, the one the Pokémon came with.
#[tauri::command]
async fn sonido_grito_guardar(
    app: AppHandle,
    raiz: String,
    especie: String,
    grito: Option<sound::CryFrom>,
    fichero: Option<String>,
) -> Res<()> {
    let h = host(&app);
    blocking(&app.clone(), "sonido_grito_guardar", move || {
        let file = fichero.as_deref().map(sound::given).transpose()?;
        sound::save_cry(&h, &raiz, &especie, grito, file.as_deref())
    })
    .await
}

#[tauri::command]
async fn sonido_grito_quitar(app: AppHandle, raiz: String, especie: String) -> Res<()> {
    let h = host(&app);
    blocking(&app.clone(), "sonido_grito_quitar", move || sound::remove_cry(&h, &raiz, &especie)).await
}

#[tauri::command]
async fn sonido_combate_guardar(app: AppHandle, raiz: String, combate: sound::Battle) -> Res<()> {
    let h = host(&app);
    blocking(&app.clone(), "sonido_combate_guardar", move || sound::save_battle(&h, &raiz, combate)).await
}

/// How often each one would come out, being this common: nothing is read or kept.
#[tauri::command]
fn salvajes_reparto(sitios: Vec<u32>, comunes: Vec<u8>) -> Vec<u32> {
    wild::shares(&sitios, &comunes)
}

/// What the game has in a place: its people and what they say, its signs and the scenes that start by themselves.
#[tauri::command]
async fn base_lugar(app: AppHandle, raiz: String, mapa: String) -> Res<base::View> {
    let h = host(&app);
    quiet(&app.clone(), "base_lugar", move || base::place(&h, &raiz, &mapa)).await
}

/// How a text of the game will look with something else typed in it.
#[tauri::command]
async fn base_texto_vista(app: AppHandle, raiz: String, cual: String, texto: String) -> Res<base::Shown> {
    let h = host(&app);
    quiet(&app.clone(), "base_texto_vista", move || base::show_text(&h, &raiz, &cual, &texto)).await
}

/// `texto`: what it says from now on; `null`, what it says in the original game.
#[tauri::command]
async fn base_texto_guardar(app: AppHandle, raiz: String, cual: String, texto: Option<String>) -> Res<()> {
    let h = host(&app);
    blocking(&app.clone(), "base_texto_guardar", move || base::save_text(&h, &raiz, &cual, texto.as_deref())).await
}

/// `cambio`: everything that is not as in the original game of somebody of a map; `null`, nothing.
#[tauri::command]
async fn base_persona_guardar(
    app: AppHandle,
    raiz: String,
    mapa: String,
    persona: usize,
    cambio: Option<base::Change>,
) -> Res<()> {
    let h = host(&app);
    blocking(&app.clone(), "base_persona_guardar", move || base::save_person(&h, &raiz, &mapa, persona, cambio)).await
}

/// Somebody of the game becomes a person of the project's own, in their place.
#[tauri::command]
async fn base_persona_tomar(
    app: AppHandle,
    raiz: String,
    mapa: String,
    persona: usize,
    nombre: String,
) -> Res<scene::Npc> {
    let h = host(&app);
    blocking(&app.clone(), "base_persona_tomar", move || base::take(&h, &raiz, &mapa, persona, &nombre)).await
}

/// The one of the game comes back, and the person's own who was in their place goes.
#[tauri::command]
async fn base_persona_devolver(app: AppHandle, raiz: String, mapa: String, persona: usize) -> Res<()> {
    let h = host(&app);
    blocking(&app.clone(), "base_persona_devolver", move || base::give_back(&h, &raiz, &mapa, persona)).await
}

/// Takes a sign or a scene that starts by itself out of a place, or puts it back.
#[tauri::command]
async fn base_quitar(app: AppHandle, raiz: String, mapa: String, cual: String, quitado: bool) -> Res<()> {
    let h = host(&app);
    blocking(&app.clone(), "base_quitar", move || base::set_gone(&h, &raiz, &mapa, &cual, quitado)).await
}

/// Takes everything the game has in a place out of it. `cosas`: also what is on the floor.
#[tauri::command]
async fn base_lugar_vaciar(app: AppHandle, raiz: String, mapa: String, cosas: bool) -> Res<()> {
    let h = host(&app);
    blocking(&app.clone(), "base_lugar_vaciar", move || base::empty(&h, &raiz, &mapa, cosas)).await
}

/// Everything of a place back as the original game has it, but its texts.
#[tauri::command]
async fn base_lugar_original(app: AppHandle, raiz: String, mapa: String) -> Res<()> {
    let h = host(&app);
    blocking(&app.clone(), "base_lugar_original", move || base::restore(&h, &raiz, &mapa)).await
}

/// Every trainer the game comes with.
#[tauri::command]
async fn base_entrenadores(app: AppHandle, raiz: String) -> Res<Vec<base::Entry>> {
    let h = host(&app);
    quiet(&app.clone(), "base_entrenadores", move || base::trainers_list(&h, &raiz)).await
}

/// One of them: as they are now and as in the original game.
#[tauri::command]
async fn base_entrenador(app: AppHandle, raiz: String, cual: String) -> Res<base::Shape> {
    let h = host(&app);
    quiet(&app.clone(), "base_entrenador", move || base::trainer(&h, &raiz, &cual)).await
}

/// `entrenador`: who they are from now on; `null`, who they are in the original game.
#[tauri::command]
async fn base_entrenador_guardar(
    app: AppHandle,
    raiz: String,
    cual: String,
    entrenador: Option<base::Trainer>,
) -> Res<()> {
    let h = host(&app);
    blocking(&app.clone(), "base_entrenador_guardar", move || base::save_trainer(&h, &raiz, &cual, entrenador)).await
}

/// How a dialogue will look in the game's message box.
#[tauri::command]
async fn texto_vista(app: AppHandle, raiz: String, texto: String) -> Res<scene::Preview> {
    let h = host(&app);
    quiet(&app.clone(), "texto_vista", move || scene::preview_in(&h, &raiz, &texto)).await
}

/// The turn to make the game of a project, that lasts as long as whoever asks for it keeps it. It is still taken
/// when the person closes the project in the middle of a build and opens it again.
fn building(app: &AppHandle, h: &Host, raiz: &str) -> Res<turn::Turn> {
    turn::building(&config_dir(app), h, raiz).ok_or_else(|| ForgeError::new("build_busy", raiz))
}

/// How many files are compiled at the same time.
fn jobs() -> usize {
    std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4)
}

#[tauri::command]
async fn compilar(app: AppHandle, raiz: String) -> Res<build::BuildResult> {
    let h = host(&app);
    blocking(&app.clone(), "compilar", move || {
        let _turn = building(&app, &h, &raiz)?;
        let p = project::open(&h, &raiz)?;
        let made =
            followed(&app, "game", Some(&raiz), || build::build(&h, &p, jobs(), build::Kind::Normal, log(&app)))?;
        copy_when_built(&app, &h, &raiz, &made);
        Ok(made)
    })
    .await
}

#[derive(Serialize)]
struct Prueba {
    ok: bool,
    problema: Option<&'static str>,
    captura: Option<String>,
    /// The emulator was opened (only after a good boot check).
    emulador_abierto: bool,
    /// Boot check passed but no emulator is configured.
    falta_emulador: bool,
}

/// Boot check, then the user's emulator if the game boots.
fn boot_and_play(app: &AppHandle, h: &Host, rom_path: &str) -> Res<Prueba> {
    if !fsx::exists(h.host_path(rom_path)) {
        return Err(ForgeError::new("rom_not_built", rom_path.to_string()));
    }
    let report = boot::check(h, rom_path)?;
    let captura = report.screenshot.as_deref().and_then(|s| fsx::read(h.host_path(s)).ok()).map(|png| data_url(&png));
    let mut prueba =
        Prueba { ok: report.ok, problema: report.problem, captura, emulador_abierto: false, falta_emulador: false };
    if report.ok {
        match settings(app).emulator_path {
            Some(emu) => {
                Command::new(emu)
                    .arg(h.host_path(rom_path))
                    .spawn()
                    .map_err(|e| ForgeError::new("emulator_failed", e.to_string()))?;
                prueba.emulador_abierto = true;
            }
            None => prueba.falta_emulador = true,
        }
    }
    Ok(prueba)
}

#[derive(Serialize)]
struct Jugada {
    compilacion: build::BuildResult,
    prueba: Option<Prueba>,
}

/// Builds the game as the project is now and plays it: the ROM that is there may be from before the last changes,
/// or one of «Probar aquí». With nothing changed since, the build takes a moment.
fn build_and_play(app: &AppHandle, h: &Host, raiz: &str, kind: build::Kind) -> Res<Jugada> {
    let _turn = building(app, h, raiz)?;
    let p = project::open(h, raiz)?;
    let here = matches!(kind, build::Kind::Test(_) | build::Kind::TestAs(..));
    let compilacion = followed(app, "game", Some(raiz), || build::build(h, &p, jobs(), kind, log(app)))?;
    if !here {
        copy_when_built(app, h, raiz, &compilacion);
    }
    let prueba = if compilacion.ok { Some(boot_and_play(app, h, &p.rom_path())?) } else { None };
    Ok(Jugada { compilacion, prueba })
}

#[tauri::command]
async fn probar(app: AppHandle, raiz: String) -> Res<Jugada> {
    let h = host(&app);
    blocking(&app.clone(), "probar", move || build_and_play(&app, &h, &raiz, build::Kind::Normal)).await
}

/// «Probar aquí»: builds a test ROM that starts on the chosen tile and plays it, from the moment of the game that is
/// asked for.
#[tauri::command]
async fn probar_aqui(
    app: AppHandle,
    raiz: String,
    mapa: String,
    x: i64,
    y: i64,
    situacion: Option<moment::Moment>,
) -> Res<Jugada> {
    let h = host(&app);
    blocking(&app.clone(), "probar_aqui", move || {
        let spot = hooks::Spot { map: mapa, x, y };
        let Some(moment) = situacion else { return build_and_play(&app, &h, &raiz, build::Kind::Test(&spot)) };
        moment::remember(&h, &raiz, &moment)?;
        build_and_play(&app, &h, &raiz, build::Kind::TestAs(&spot, &moment))
    })
    .await
}

#[derive(Serialize)]
struct Exportacion {
    compilacion: build::BuildResult,
    parche: Option<rom::ExportResult>,
}

/// Builds the release ROM (no debug menus) and writes the patch from it.
#[tauri::command]
async fn exportar(app: AppHandle, raiz: String, destino: String, permitir_base_desconocida: bool) -> Res<Exportacion> {
    let h = host(&app);
    blocking(&app.clone(), "exportar", move || {
        let _turn = building(&app, &h, &raiz)?;
        let p = project::open(&h, &raiz)?;
        let s = settings(&app);
        let base = s.base_rom(p.manifest.game).ok_or_else(|| ForgeError::new("base_rom_missing", ""))?;
        // Before the build, that takes minutes.
        rom::check_out(destino.as_ref())?;
        let base = rom::read_base(base.as_ref(), p.manifest.game, permitir_base_desconocida)?;
        let compilacion =
            followed(&app, "export", Some(&raiz), || build::build(&h, &p, jobs(), build::Kind::Release, log(&app)))?;
        let parche = if compilacion.ok { Some(rom::export_bps(&h, &p, &base, destino.as_ref())?) } else { None };
        Ok(Exportacion { compilacion, parche })
    })
    .await
}

// ---- Copias del proyecto y proyectos en un archivo ----

/// The game has been made, and well: this is how the project was. The person does not wait for it.
fn copy_when_built(app: &AppHandle, h: &Host, raiz: &str, made: &build::BuildResult) {
    if !made.ok {
        return;
    }
    let (app, h, raiz) = (app.clone(), h.clone(), raiz.to_string());
    std::thread::spawn(move || {
        if let Err(e) = copies::built(&h, &raiz) {
            diag(&app, &format!("no se ha podido guardar una copia al compilar: {}: {}", e.code, e.detail));
        }
    });
}

/// Every order goes through here. Before one that may take a lot of work away ([`copies::BIG`]) how the project is gets
/// kept. If it cannot be, what the person has asked for is done all the same: the list of copies says why.
fn careful(
    orders: impl Fn(tauri::ipc::Invoke) -> bool + Send + Sync + 'static,
) -> impl Fn(tauri::ipc::Invoke) -> bool + Send + Sync + 'static {
    let orders = std::sync::Arc::new(orders);
    move |invoke| {
        let order = invoke.message.command().to_string();
        let root = match invoke.message.payload() {
            tauri::ipc::InvokeBody::Json(args) if copies::BIG.contains(&order.as_str()) => {
                args["raiz"].as_str().map(str::to_string)
            }
            _ => None,
        };
        let Some(root) = root else { return orders(invoke) };
        let app = invoke.message.webview_ref().app_handle().clone();
        let orders = orders.clone();
        tauri::async_runtime::spawn_blocking(move || {
            fsx::mend();
            if let Err(e) = copies::before(&host(&app), &root, &order) {
                diag(&app, &format!("no se ha podido guardar una copia antes de {order}: {}: {}", e.code, e.detail));
            }
            orders(invoke);
        });
        true
    }
}

/// Every copy of the project, the newest first, with what has changed since each.
#[tauri::command]
async fn copias_ver(app: AppHandle, raiz: String) -> Res<copies::View> {
    let h = host(&app);
    blocking(&app.clone(), "copias_ver", move || copies::view(&h, &raiz)).await
}

/// «Guardar una copia».
#[tauri::command]
async fn copia_guardar(app: AppHandle, raiz: String, nombre: String) -> Res<copies::Copy> {
    let h = host(&app);
    blocking(&app.clone(), "copia_guardar", move || copies::save(&h, &raiz, &nombre)).await
}

/// The project is on screen: what has changed since the last copy is kept, without anybody waiting for it.
#[tauri::command]
async fn copia_al_abrir(app: AppHandle, raiz: String) -> Res<Option<copies::Copy>> {
    let h = host(&app);
    blocking(&app.clone(), "copia_al_abrir", move || copies::opened(&h, &raiz)).await
}

/// What is different now from a copy, by name.
#[tauri::command]
async fn copia_cambios(app: AppHandle, raiz: String, copia: String) -> Res<Vec<copies::Thing>> {
    let h = host(&app);
    blocking(&app.clone(), "copia_cambios", move || copies::changes(&h, &raiz, &copia)).await
}

/// «Volver a esta copia». Never while the game is being made: it would be made of the two.
#[tauri::command]
async fn copia_volver(app: AppHandle, raiz: String, copia: String) -> Res<copies::Back> {
    let h = host(&app);
    blocking(&app.clone(), "copia_volver", move || {
        let _turn = building(&app, &h, &raiz)?;
        copies::go_back(&h, &raiz, &copia)
    })
    .await
}

#[tauri::command]
async fn copia_nombrar(app: AppHandle, raiz: String, copia: String, nombre: String) -> Res<()> {
    let h = host(&app);
    blocking(&app.clone(), "copia_nombrar", move || copies::rename(&h, &raiz, &copia, &nombre)).await
}

#[tauri::command]
async fn copia_borrar(app: AppHandle, raiz: String, copia: String) -> Res<()> {
    let h = host(&app);
    blocking(&app.clone(), "copia_borrar", move || copies::forget(&h, &raiz, &copia)).await
}

/// What the file of a project would have.
#[tauri::command]
async fn proyecto_archivo_plan(app: AppHandle, raiz: String) -> Res<pack::Plan> {
    let h = host(&app);
    blocking(&app.clone(), "proyecto_archivo_plan", move || {
        followed(&app, "download", None, || pack::plan(&h, &raiz, log(&app)))
    })
    .await
}

/// «Guardar el proyecto en un archivo». `sueltos`: with what there is in its folder that is not of the game.
#[tauri::command]
async fn proyecto_archivo_guardar(app: AppHandle, raiz: String, destino: String, sueltos: bool) -> Res<pack::Packed> {
    let h = host(&app);
    blocking(&app.clone(), "proyecto_archivo_guardar", move || {
        followed(&app, "download", None, || pack::save(&h, &raiz, &destino, sueltos, log(&app)))
    })
    .await
}

/// What is in the file of a project, without opening it yet.
#[tauri::command]
async fn proyecto_archivo_ver(app: AppHandle, archivo: String) -> Res<pack::Found> {
    let h = host(&app);
    blocking(&app.clone(), "proyecto_archivo_ver", move || {
        pack::look(&h, &settings(&app).projects_folder(&h)?, &archivo)
    })
    .await
}

/// «Abrir un proyecto guardado en un archivo»: a new project with what there is in it.
#[tauri::command]
async fn proyecto_archivo_abrir(app: AppHandle, archivo: String, nombre: String) -> Res<project::Project> {
    let h = host(&app);
    blocking(&app.clone(), "proyecto_archivo_abrir", move || {
        let parent = settings(&app).projects_folder(&h)?;
        let p = followed(&app, "download", None, || pack::open(&h, &parent, &archivo, &nombre, log(&app)))?;
        remember(&app, &p);
        Ok(p)
    })
    .await
}

// ---- Probar desde cualquier momento ----

#[tauri::command]
async fn situaciones_ver(app: AppHandle, raiz: String) -> Res<moment::View> {
    let h = host(&app);
    blocking(&app.clone(), "situaciones_ver", move || moment::view(&h, &project::open(&h, &raiz)?)).await
}

#[tauri::command]
async fn situacion_guardar(app: AppHandle, raiz: String, situacion: moment::Named) -> Res<Vec<moment::Named>> {
    let h = host(&app);
    blocking(&app.clone(), "situacion_guardar", move || moment::save(&h, &raiz, &situacion)).await
}

#[tauri::command]
async fn situacion_quitar(app: AppHandle, raiz: String, id: String) -> Res<Vec<moment::Named>> {
    let h = host(&app);
    blocking(&app.clone(), "situacion_quitar", move || moment::remove(&h, &raiz, &id)).await
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let app = app.handle().clone();
            begin_log(&log_file(&app));
            // The installed app has no console to say it on.
            std::panic::set_hook(Box::new(move |info| {
                eprintln!("{info}");
                diag(&app, &format!("FALLO DE FORGE {}", info.to_string().replace('\n', " ")));
            }));
            Ok(())
        })
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(careful(tauri::generate_handler![
            version::version_ver,
            version::version_buscar,
            version::version_poner,
            ajustes_leer,
            registrar_error,
            ruta_registro,
            ajustes_guardar,
            proyectos_carpeta,
            entorno_comprobar,
            entorno_preparar,
            proyecto_crear,
            proyecto_abrir,
            guardado_estado,
            guardado_resolver,
            mapas_listar,
            mapa_ver,
            mapa_crear,
            mapa_nombre_libre,
            mapa_pintar,
            mapa_paleta,
            mapa_dibujo_propio,
            graficos_estado,
            graficos_que_pasa,
            graficos_usar,
            graficos_volver,
            graficos_grupos,
            graficos_grupo_crear,
            graficos_grupo_nombre,
            graficos_grupo_quitar,
            graficos_vista,
            graficos_anadir,
            graficos_anadir_varias,
            graficos_pieza,
            graficos_nombre,
            graficos_cambiar,
            graficos_quitar,
            graficos_pintar,
            graficos_pintar_mapa,
            graficos_mapa_entero,
            mapa_borde,
            mapa_borde_poner,
            mapa_borde_volver,
            puertas_leer,
            puertas_guardar,
            puertas_enlazar,
            puerta_grupo,
            puerta_quitar,
            conexiones_leer,
            conexiones_unir,
            conexiones_quitar,
            mapa_comprobar,
            mapa_tamano_plan,
            mapa_tamano_cambiar,
            mapa_quitar_plan,
            mapa_quitar,
            juego_datos,
            sprites_ver,
            escenas_leer,
            escenas_guardar,
            cosa_poner,
            cosa_quitar,
            cosas_aspectos,
            cosas_precios,
            cosas_medallas,
            escenas_comprobar,
            partida_leer,
            partida_guardar,
            portada_leer,
            portada_vista,
            portada_tonos,
            portada_suelta,
            portada_guardar,
            peliculas_leer,
            pelicula_vista,
            pelicula_guardar,
            pelicula_quitar,
            menus_leer,
            menus_marcos,
            menus_vista,
            menus_mirar,
            menus_pantallas,
            menus_guardar,
            historia_leer,
            historia_guardar,
            entrenadores_material,
            pokemon_ver,
            pokemon_material,
            pokemon_modelo,
            pokemon_vista,
            pokemon_texto,
            pokemon_guardar,
            pokemon_quitar,
            pokemon_iconos,
            movimientos_ver,
            movimiento_cambiar,
            movimiento_propio,
            movimiento_quitar,
            movimiento_texto,
            objetos_ver,
            objeto_cambiar,
            objeto_propio,
            objeto_quitar,
            objeto_texto,
            pokemon_juego_ver,
            pokemon_juego_modelo,
            pokemon_juego_cambiar,
            pokemon_movimiento,
            pokemon_movimiento_guardar,
            pokemon_orden_ver,
            pokemon_orden_guardar,
            reglas_leer,
            reglas_guardar,
            palabras_leer,
            palabras_mirar,
            palabras_guardar,
            clases_ver,
            clase_guardar,
            clase_quitar,
            fondos_ver,
            fondo_empezar,
            fondo_traer,
            fondo_guardar,
            fondo_quitar,
            dibujos_ver,
            dibujos_fotos,
            dibujos_objetos,
            dibujo_partes,
            dibujo_abrir,
            dibujo_guardar,
            dibujo_devolver,
            dibujo_empezar,
            dibujo_nuevo,
            cosa_empezar,
            cosa_nueva,
            cosa_guardar,
            dibujo_nombre,
            dibujo_quitar,
            dibujo_de_imagen,
            dibujo_de_tira,
            dibujo_de_imagen_pelicula,
            dibujo_cuadritos,
            dibujo_simplificar,
            dibujos_seguir,
            dibujo_exportar,
            dibujo_icono,
            salvajes_ver,
            salvajes_guardar,
            salvajes_reparto,
            lugar_ver,
            lugar_guardar,
            lugar_original,
            lugar_rotulo,
            base_lugar,
            base_texto_vista,
            base_texto_guardar,
            base_persona_guardar,
            base_persona_tomar,
            base_persona_devolver,
            base_quitar,
            base_lugar_vaciar,
            base_lugar_original,
            base_entrenadores,
            base_entrenador,
            base_entrenador_guardar,
            sonido_ver,
            sonido_oir,
            sonido_cancion_probar,
            sonido_cancion_guardar,
            sonido_cancion_nombre,
            sonido_cancion_quitar,
            sonido_grito_probar,
            sonido_grito_guardar,
            sonido_grito_quitar,
            sonido_combate_guardar,
            texto_vista,
            compilar,
            probar,
            probar_aqui,
            exportar,
            copias_ver,
            copia_guardar,
            copia_al_abrir,
            copia_cambios,
            copia_volver,
            copia_nombrar,
            copia_borrar,
            proyecto_archivo_plan,
            proyecto_archivo_guardar,
            proyecto_archivo_ver,
            proyecto_archivo_abrir,
            situaciones_ver,
            situacion_guardar,
            situacion_quitar
        ]))
        .run(tauri::generate_context!())
        .expect("error al iniciar SeCaVa Forge");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_log_that_has_grown_too_much_is_put_aside() {
        let dir = std::env::temp_dir().join(format!("forge-registro-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (log, before) = (dir.join("forge.log"), dir.join("forge-anterior.log"));
        begin_log(&log);
        std::fs::write(&log, "poco").unwrap();
        begin_log(&log);
        assert!(log.exists() && !before.exists());
        std::fs::File::options().write(true).open(&log).unwrap().set_len(LOG_LIMIT + 1).unwrap();
        begin_log(&log);
        assert!(!log.exists() && before.exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
