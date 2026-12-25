use super::*;
use crate::fsx::cuts::files;
use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

pub(super) const H: Host = Host::Native;

/// How the project was downloaded.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Git {
    /// As a ZIP file: it has no git.
    None,
    Whole,
    /// As Forge downloads it: only the last version.
    Shallow,
}

pub(super) fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(["-c", "user.name=x", "-c", "user.email=x@example.org"])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(out.status.success(), "{args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

pub(super) fn put(dir: &Path, rel: &str, bytes: impl AsRef<[u8]>) {
    let path = dir.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
}

/// A small engine with what matters of the real one: line ends that git changes, lists of what it ignores and files
/// that can be run.
pub(super) fn game(tag: &str, how: Git) -> (PathBuf, String) {
    let base = std::env::temp_dir().join(format!("forge-copias-{tag}-{how:?}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let (from, dir) = (base.join("motor"), base.join("juego"));
    for (rel, text) in [
        (".gitattributes", "*.pal text eol=crlf\n*.c text eol=lf\n"),
        (".gitignore", "*.o\nbuild/\n*.4bpp\n*.gba\n*.elf\nprefabs.json\nsrc/data/trainers.h\n"),
        ("Makefile", "all:\n"),
        ("data/maps/.gitignore", "**/events.inc\n**/header.inc\n**/connections.inc\n"),
        ("data/maps/map_groups.json", "{}\n"),
        ("data/maps/Pueblo/map.json", "{ \"id\": \"MAP_PUEBLO\", \"object_events\": [] }\n"),
        ("data/maps/Ruta/map.json", "{ \"id\": \"MAP_RUTA\", \"object_events\": [] }\n"),
        ("src/juego.c", "int a;\n"),
        ("src/viejo.c", "int v;\n"),
        ("graphics/uno.pal", "JASC-PAL\n0100\n16\n"),
        ("README.md", "El motor\n"),
    ] {
        put(&from, rel, text);
    }
    put(&from, "graphics/uno.png", [0x89, b'P', 0, 255, 13, 10]);
    put(&from, "tools/hacer.sh", "#!/bin/sh\n");
    run(&from, "chmod +x tools/hacer.sh");
    git(&from, &["init", "-q", "-b", "main"]);
    git(&from, &["add", "-A"]);
    git(&from, &["commit", "-q", "-m", "uno"]);
    git(&from, &["commit", "-q", "--allow-empty", "-m", "dos"]);
    git(&from, &["tag", "v1"]);
    let source = format!("file://{}", from.display());
    let target = dir.to_str().unwrap();
    match how {
        Git::Whole => git(&base, &["clone", "-q", &source, target]),
        _ => git(&base, &["clone", "-q", "--depth", "1", "--branch", "v1", &source, target]),
    };
    if how == Git::None {
        std::fs::remove_dir_all(dir.join(".git")).unwrap();
    }
    assert_eq!(std::fs::read(dir.join("graphics/uno.pal")).unwrap(), b"JASC-PAL\r\n0100\r\n16\r\n");
    put(
        &dir,
        "forge/proyecto.json",
        "{\"format\":1,\"name\":\"X\",\"game\":\"emerald\",\"engine\":{\"repo\":\"r\",\"tag\":\"v1\"}}",
    );
    let root = target.to_string();
    (dir, root)
}

pub(super) fn run(dir: &Path, script: &str) {
    assert!(Command::new("sh").args(["-c", script]).current_dir(dir).status().unwrap().success(), "{script}");
}

pub(super) fn done(dir: &Path, root: &str) {
    fs::restart(&H, root);
    std::fs::remove_dir_all(dir.parent().unwrap()).unwrap();
}

/// Everything there is but what is the project's own git, with whether each file can be run.
pub(super) fn state(dir: &Path) -> BTreeMap<String, (Vec<u8>, bool)> {
    use std::os::unix::fs::PermissionsExt;
    let runs = |rel: &str| std::fs::metadata(dir.join(rel)).unwrap().permissions().mode() & 0o100 != 0;
    let all = files(dir).into_iter().filter(|(rel, _)| !rel.starts_with(".git/"));
    all.map(|(rel, bytes)| (rel.clone(), (bytes, runs(&rel)))).collect()
}

fn dates(dir: &Path) -> BTreeMap<String, SystemTime> {
    state(dir)
        .into_keys()
        .map(|rel| (rel.clone(), std::fs::metadata(dir.join(rel)).unwrap().modified().unwrap()))
        .collect()
}

/// A morning of work, with Forge and with other programs.
pub(super) fn work(dir: &Path) {
    put(dir, "forge/mapas/Pueblo.json", "{\"npcs\":[{\"id\":\"rosa\",\"name\":\"Rosa\"},{\"id\":\"el_guardia\"}]}");
    put(dir, "forge/pokemon.json", "{\"pokemon\":[{\"id\":\"SPECIES_X\",\"name\":\"Xis\"}]}");
    put(dir, "forge/original/dibujo.4bpp", "lo del motor");
    put(dir, "data/maps/Nuevo/map.json", "{ \"object_events\": [] }\n");
    put(dir, "data/maps/Pueblo/map.json", "{ \"id\": \"MAP_PUEBLO\", \"object_events\": [], \"music\": 1 }\n");
    put(dir, "src/juego.c", "int a;\r\nint b;\n");
    put(dir, "src/con espacio y ñ.c", "int e;\n");
    put(dir, "graphics/uno.pal", "JASC-PAL\n0100\n17\n");
    put(dir, "graphics/uno.png", [0, 1, 2, 0xff, 0xfe]);
    put(dir, "prefabs.json", "[]");
    put(dir, "vacio.mk", "");
    std::fs::remove_file(dir.join("src/viejo.c")).unwrap();
    run(dir, "chmod -x tools/hacer.sh; chmod +x Makefile");
}

/// What the compiler leaves, that is nobody's work.
pub(super) fn compile(dir: &Path, what: &str) {
    for rel in ["build/juego.o", "graphics/uno.4bpp", "juego.gba", "pokeemerald.elf", "src/data/trainers.h"] {
        put(dir, rel, what);
    }
    put(dir, "data/maps/Ruta/events.inc", what);
}

#[test]
fn going_back_leaves_everything_as_it_was_and_can_be_undone() {
    for how in [Git::None, Git::Whole, Git::Shallow] {
        let (dir, root) = game("volver", how);
        let mine = |dir: &Path| {
            let read = |rel: &str| std::fs::read(dir.join(".git").join(rel)).ok();
            (how != Git::None).then(|| (read("index"), read("HEAD"), git(dir, &["for-each-ref"]), git(dir, &["log"])))
        };
        let person = mine(&dir);
        let start = state(&dir);
        let first = save(&H, &root, "  Antes   de nada ").unwrap();
        assert_eq!((first.name.as_deref(), first.why, first.same), (Some("Antes de nada"), Why::Asked, true));
        assert_eq!(state(&dir), start, "making a copy changes nothing");

        std::thread::sleep(Duration::from_millis(20));
        work(&dir);
        put(&dir, "data/maps/Nuevo/events.inc", "made");
        compile(&dir, "one");
        let worked = state(&dir);
        let when = dates(&dir);
        let back = go_back(&H, &root, &first.id).unwrap();
        assert_eq!(back.files, 13, "{how:?}");
        let mut now = state(&dir);
        // What the compiler made stays, but for what it made of a map that is gone and what has to be put together again.
        for rel in
            ["build/juego.o", "graphics/uno.4bpp", "juego.gba", "src/data/trainers.h", "data/maps/Ruta/events.inc"]
        {
            assert_eq!(now.remove(rel).unwrap().0, b"one", "{rel}");
        }
        // Nor does what is next to the game and not of it go.
        assert_eq!(now.remove("prefabs.json").unwrap().0, b"[]");
        assert_eq!(now, start, "{how:?}");
        assert!(!dir.join("data/maps/Nuevo").exists() && !dir.join("pokeemerald.elf").exists());
        // Nothing else has a new date: it would be made again.
        let kept = dates(&dir);
        for rel in ["src/juego.c", "graphics/uno.pal"] {
            assert!(kept[rel] > when[rel], "{rel}");
        }
        for rel in ["data/maps/Ruta/map.json", "README.md", ".gitignore", "forge/proyecto.json"] {
            assert_eq!(kept[rel], when[rel], "{rel}");
        }

        // How it was before going back is there to go forward again.
        let saved = back.saved.unwrap();
        assert_eq!((saved.why, saved.about.as_deref(), saved.to), (Why::Back, Some("Antes de nada"), Some(first.at)));
        go_back(&H, &root, &saved.id).unwrap();
        let mut again = state(&dir);
        let mut worked = worked;
        for made in ["pokeemerald.elf", "data/maps/Nuevo/events.inc"] {
            assert!(worked.remove(made).is_some());
            assert!(again.remove(made).is_none());
        }
        assert_eq!(again, worked, "{how:?}");
        assert_eq!(go_back(&H, &root, &saved.id).unwrap().files, 0);
        assert_eq!(mine(&dir), person, "their git is as it was");
        if how != Git::None {
            assert!(!git(&dir, &["status", "--porcelain", "-uall"]).contains("copias"));
        }
        done(&dir, &root);
    }
}

#[test]
fn a_cut_while_going_back_leaves_no_project_half_way() {
    use std::cell::RefCell;
    let ids = RefCell::new(BTreeMap::new());
    let times = std::cell::Cell::new(0);
    let fresh = || {
        times.set(times.get() + 1);
        let (dir, root) = game(&format!("corte-{}", times.get()), Git::Shallow);
        let first = save(&H, &root, "Antes").unwrap();
        work(&dir);
        std::fs::remove_dir_all(dir.join(".git")).unwrap();
        ids.borrow_mut().insert(root.clone(), first.id);
        root
    };
    let writes = fs::cuts::everywhere(fresh, |root| {
        let id = ids.borrow()[root].clone();
        go_back(&H, root, &id).map(drop)
    });
    // The note twice and the thirteen files but the two that only change in whether they can be run.
    assert_eq!(writes, 2 + 11);
    for root in ids.borrow().keys() {
        std::fs::remove_dir_all(Path::new(root).parent().unwrap()).unwrap();
    }
}

#[test]
fn forge_makes_them_by_itself_and_throws_the_old_ones() {
    let (dir, root) = game("solas", Git::Shallow);
    assert_eq!(view(&H, &root).unwrap().copies.len(), 0);
    let first = opened(&H, &root).unwrap().unwrap();
    assert_eq!((first.why, first.name), (Why::First, None));
    // Nothing has changed: there is no need for another.
    assert!(opened(&H, &root).unwrap().is_none() && built(&H, &root).unwrap().is_none());
    assert!(before(&H, &root, "objeto_quitar").unwrap().is_none());
    let change = |n: usize| put(&dir, "forge/historia.json", format!("{{\"n\":{n}}}"));
    change(1000);
    assert!(before(&H, &root, "mapa_ver").unwrap().is_none(), "not a big one");
    let big = before(&H, &root, "objeto_quitar").unwrap().unwrap();
    assert_eq!((big.why, big.about.as_deref()), (Why::Before, Some("objeto_quitar")));
    rename(&H, &root, &big.id, "Con el bosque").unwrap();
    change(1001);
    assert_eq!(opened(&H, &root).unwrap().unwrap().why, Why::Opened);
    // The last one was made by another version of Forge.
    let s = store(&H, &root);
    let last = s.refs().unwrap().pop().unwrap();
    s.rewrite(&last.id, &last.note.replace(FORGE, "0.0.1")).unwrap();
    assert!(opened(&H, &root).unwrap().is_none());
    change(1002);
    assert_eq!(opened(&H, &root).unwrap().unwrap().why, Why::Version);
    for n in 0..LAST + 1 {
        change(n);
        assert_eq!(built(&H, &root).unwrap().unwrap().why, Why::Built);
    }
    let v = view(&H, &root).unwrap();
    let loose = v.copies.iter().filter(|c| c.name.is_none());
    assert_eq!((v.copies.len(), loose.count(), v.last), (LAST + 1, LAST, LAST));
    assert!(v.copies.windows(2).all(|w| w[0].id > w[1].id), "the newest first");
    assert!(v.copies[0].same && !v.copies[1].same);
    assert_eq!(v.copies[1].touched, [Touched { kind: "story", count: 0 }]);
    // The one with a name is still there, and only the person takes it away.
    let named = v.copies.last().unwrap();
    assert_eq!((named.id.as_str(), named.name.as_deref()), (big.id.as_str(), Some("Con el bosque")));
    forget(&H, &root, &big.id).unwrap();
    assert_eq!(forget(&H, &root, &big.id).unwrap_err().code, "copies_gone");
    assert_eq!(go_back(&H, &root, &big.id).unwrap_err().code, "copies_gone");
    assert_eq!(rename(&H, &root, &big.id, "x").unwrap_err().code, "copies_gone");
    assert_eq!(view(&H, &root).unwrap().copies.len(), LAST);
    for name in ["", "  ", &"a".repeat(NAME_MAX + 1), "a\u{7}b"] {
        assert_eq!(save(&H, &root, name).unwrap_err().code, "copies_name");
    }
    // A name is kept as it is written, whatever it has.
    let odd = "«$(rm -rf x)» 'y' \"z\" \\ %s `w` ñ 🌲";
    save(&H, &root, odd).unwrap();
    assert_eq!(view(&H, &root).unwrap().copies[0].name.as_deref(), Some(odd));
    done(&dir, &root);
}

/// Rules, a class and a backdrop of the person's: before they go, how the project was is kept.
#[test]
fn what_is_drawn_or_chosen_is_kept_before_it_goes() {
    use crate::rules::{self, Rules};
    let (dir, root) = game("antes", Git::Shallow);
    let about = || view(&H, &root).unwrap().copies.into_iter().map(|c| c.about.unwrap()).collect::<Vec<_>>();
    let rules = |rules| rules::save(&H, &root, crate::project::Game::Emerald, rules).unwrap();
    // The game's own where there was nothing else: there is nothing to lose.
    rules(Rules::default());
    assert_eq!(about(), Vec::<String>::new());
    put(&dir, "include/config/overworld.h", "#define OW_RUNNING_SHOES_INDOORS GEN_LATEST\n");
    put(&dir, crate::rules::FILE, "{\"format\":1,\"walk_indoors\":true}");
    let mine = store(&H, &root);
    rules(Rules::default());
    assert_eq!(about(), ["reglas_original"]);
    let copy = mine.refs().unwrap().remove(0);
    let kept = mine.contents(&[&format!("{}:{}", copy.tree, crate::rules::FILE)]).unwrap().remove(0);
    assert!(String::from_utf8(kept).unwrap().contains("walk_indoors"));
    rules(Rules::default());
    assert_eq!(about().len(), 1);
    put(&dir, "forge/clases.json", "{}");
    for order in ["clase_quitar", "fondo_quitar"] {
        put(&dir, "forge/historia.json", order);
        before(&H, &root, order).unwrap().unwrap();
        assert_eq!(about()[0], order);
    }
    assert!(!BIG.contains(&RULES));
    done(&dir, &root);
}

/// Somebody of the person's who goes with everything they say, and something that happens by itself.
#[test]
fn whoever_goes_from_a_place_is_kept_before() {
    use crate::scene::{save_map, MapScenes};
    let (dir, root) = game("gente", Git::Shallow);
    let about = || view(&H, &root).unwrap().copies.into_iter().map(|c| c.about.unwrap()).collect::<Vec<_>>();
    let says = serde_json::json!([{ "type": "say", "text": "Hola." }]);
    let person = |id: &str, scene: &serde_json::Value| serde_json::json!({ "id": id, "sprite": "OBJ_EVENT_GFX_BOY_1", "x": 1, "y": 1, "scene": scene });
    let auto = serde_json::json!({ "id": "llegada", "when": { "kind": "arrive" }, "scene": says });
    let save = |npcs: &[serde_json::Value], autos: &[serde_json::Value]| {
        let scenes: MapScenes = serde_json::from_value(serde_json::json!({ "npcs": npcs, "autos": autos })).unwrap();
        save_map(&H, &root, "Pueblo", &scenes).unwrap();
    };
    let (ana, luis, nobody) = (person("ana", &says), person("luis", &says), person("nadie", &serde_json::json!([])));
    save(&[ana.clone(), luis.clone(), nobody], &[auto.clone()]);
    // Who had nothing to say yet is no loss, and neither is what is only changed.
    save(&[ana.clone(), person("luis", &serde_json::json!([]))], &[auto.clone()]);
    save(&[ana.clone(), luis.clone()], &[auto.clone()]);
    assert_eq!(about(), Vec::<String>::new());
    save(&[luis.clone()], &[auto]);
    assert_eq!(about(), ["persona_quitar"]);
    let mine = store(&H, &root);
    let copy = mine.refs().unwrap().remove(0);
    let kept = mine.contents(&[&format!("{}:forge/mapas/Pueblo.json", copy.tree)]).unwrap().remove(0);
    assert!(String::from_utf8(kept).unwrap().contains("\"ana\""));
    save(&[luis], &[]);
    assert_eq!(about(), ["escena_quitar", "persona_quitar"]);
    done(&dir, &root);
}

#[test]
fn what_is_only_the_persons_is_kept_and_left_alone() {
    let (dir, root) = game("suyo", Git::Shallow);
    put(&dir, "notas.txt", "uno");
    put(&dir, "mis dibujos/a.aseprite", "uno");
    let first = save(&H, &root, "Antes").unwrap();
    put(&dir, "notas.txt", "dos");
    put(&dir, "mis dibujos/b.aseprite", "dos");
    put(&dir, "src/juego.c", "int z;\n");
    put(&dir, "README.md", "otro");
    std::fs::remove_file(dir.join("mis dibujos/a.aseprite")).unwrap();
    std::os::unix::fs::symlink("/etc/hostname", dir.join("src/enlace.c")).unwrap();
    assert_eq!(view(&H, &root).unwrap().copies[0].touched, [Touched { kind: "game", count: 0 }]);
    assert_eq!(go_back(&H, &root, &first.id).unwrap().files, 3);
    let read = |rel: &str| std::fs::read_to_string(dir.join(rel)).unwrap();
    assert_eq!((read("notas.txt").as_str(), read("mis dibujos/b.aseprite").as_str()), ("dos", "dos"));
    assert_eq!((read("mis dibujos/a.aseprite").as_str(), read("src/juego.c").as_str()), ("uno", "int a;\n"));
    // The engine's own, also one that nobody would know by its name.
    assert_eq!(read("README.md"), "El motor\n");
    // A link is neither followed nor taken away.
    assert!(dir.join("src/enlace.c").is_symlink());
    done(&dir, &root);
}

/// The game was played with a map painted and saved there: going back to how the map was leaves the saved game, and the
/// next game still knows of it.
#[test]
fn going_back_does_not_forget_that_there_are_saved_games() {
    use crate::mapedit::{guards_saves, paint, Cell};
    let (dir, root) = game("partidas", Git::Shallow);
    let drawing = "data/layouts/Pueblo/map.bin";
    put(&dir, drawing, [1, 0, 2, 0]);
    put(
        &dir,
        "data/layouts/layouts.json",
        format!("{{\"layouts\":[{{\"id\":\"LAYOUT_PUEBLO\",\"width\":2,\"height\":1,\"blockdata_filepath\":\"{drawing}\"}}]}}"),
    );
    put(&dir, "data/maps/Pueblo/map.json", "{ \"id\": \"MAP_PUEBLO\", \"layout\": \"LAYOUT_PUEBLO\" }\n");
    let guarded = || guards_saves(&H, &root).unwrap().is_some();
    assert!(!guarded());
    let start = state(&dir);
    let first = save(&H, &root, "Antes").unwrap();
    paint(&H, &root, "Pueblo", &[Cell { x: 0, y: 0, block: 9 }]).unwrap();
    assert!(guarded());
    put(&dir, "pokeemerald.sav", "una partida");
    go_back(&H, &root, &first.id).unwrap();
    let mut now = state(&dir);
    assert_eq!(now.remove("pokeemerald.sav").unwrap().0, b"una partida");
    assert!(now.remove(crate::mapedit::GUARDED).is_some());
    assert_eq!(now, start);
    assert!(guarded());
    std::fs::remove_file(dir.join("pokeemerald.sav")).unwrap();
    assert!(!guarded());
    done(&dir, &root);
}

#[test]
fn copies_outlive_what_happens_to_them() {
    let (dir, root) = game("aguante", Git::Shallow);
    let start = state(&dir);
    let first = save(&H, &root, "Uno").unwrap();
    let copies = dir.join(store::DIR);
    // The project's git goes: what was borrowed from it is still there.
    std::fs::remove_dir_all(dir.join(".git")).unwrap();
    put(&dir, "src/juego.c", "int dos;\n");
    let second = save(&H, &root, "Dos").unwrap();
    // Cut in the middle of getting ready, or of anything git does.
    std::fs::remove_file(copies.join("listo")).unwrap();
    put(&dir, "forge/copias/index.lock", "");
    put(&dir, "forge/copias/index", "nonsense");
    put(&dir, "forge/copias/refs/copias/1", "");
    put(&dir, "forge/copias/refs/copias/2", format!("{}\n", "1".repeat(40)));
    // And what somebody else could have put there is not run.
    put(&dir, "forge/copias/hooks/reference-transaction", "#!/bin/sh\ntouch ../../intruso\n");
    put(&dir, "forge/copias/config", "[core]\n\tfsmonitor = touch intruso\n\thooksPath = hooks\n");
    run(&dir, "chmod +x forge/copias/hooks/*");
    put(&dir, "src/juego.c", "int tres;\n");
    // Nor does what git was writing when it was cut short take up room for ever.
    let half = ["objects/pack/tmp_pack_a1b2", "objects/7f/tmp_obj_c3d4"].map(|rel| copies.join(rel));
    for file in &half {
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, "a medias").unwrap();
    }
    save(&H, &root, "Tres").unwrap();
    assert!(half.iter().all(|file| !file.exists()));
    assert!(!dir.join("intruso").exists() && !dir.join("forge/intruso").exists());
    let names = |v: View| v.copies.into_iter().filter_map(|c| c.name).collect::<Vec<_>>();
    assert_eq!(names(view(&H, &root).unwrap()), ["Tres", "Dos", "Uno"]);
    // Something of what they are made of is lost: what is still in the project is written down again, whole.
    put(&dir, "src/juego.c", "int cuatro;\n");
    save(&H, &root, "Casi").unwrap();
    let lose = || {
        let id = git(&dir, &["hash-object", "--no-filters", "src/juego.c"]);
        std::fs::remove_file(copies.join("objects").join(&id[..2]).join(&id[2..])).unwrap();
        id
    };
    let lost = lose();
    put(&dir, "src/otro.c", "int o;\n");
    save(&H, &root, "Cuatro").unwrap();
    assert_eq!(git(&copies, &["cat-file", "-p", &lost]), "int cuatro;");
    // So is what git knows of the project, if it is what breaks.
    put(&dir, "forge/copias/index", "nonsense");
    assert!(opened(&H, &root).unwrap().is_none());
    go_back(&H, &root, &second.id).unwrap();
    assert_eq!(std::fs::read(dir.join("src/juego.c")).unwrap(), b"int dos;\n");
    assert!(!dir.join("src/otro.c").exists());
    // One that is not whole any more is not gone back to by halves.
    put(&dir, "src/juego.c", "int cinco;\n");
    let five = save(&H, &root, "Cinco").unwrap();
    lose();
    put(&dir, "src/juego.c", "int seis;\n");
    std::fs::remove_file(dir.join("README.md")).unwrap();
    let now = state(&dir);
    assert_eq!(go_back(&H, &root, &five.id).unwrap_err().code, "copies_broken");
    assert_eq!(state(&dir), now);
    go_back(&H, &root, &first.id).unwrap();
    assert_eq!(state(&dir), start);
    done(&dir, &root);
}

#[test]
fn a_project_in_the_middle_of_a_change_is_not_copied() {
    let (dir, root) = game("a-medias", Git::Shallow);
    let first = save(&H, &root, "Uno").unwrap();
    // Another window of Forge is writing.
    put(&dir, fs::NOTE, "{");
    assert_eq!(save(&H, &root, "Dos").unwrap_err().code, "copies_busy");
    put(&dir, "src/juego.c", "int z;\n");
    assert_eq!(opened(&H, &root).unwrap_err().code, "copies_busy");
    assert_eq!(go_back(&H, &root, &first.id).unwrap_err().code, "copies_busy");
    assert_eq!(std::fs::read(dir.join("src/juego.c")).unwrap(), b"int z;\n");
    std::fs::remove_file(dir.join(fs::NOTE)).unwrap();
    // Why there was none is said until there is.
    assert_eq!(view(&H, &root).unwrap().problem.map(|e| e.code), Some("copies_busy"));
    assert!(opened(&H, &root).unwrap().is_some());
    assert!(view(&H, &root).unwrap().problem.is_none());
    // One of this same Forge that was cut short is finished first, and the copy has it whole.
    fs::cut_after(Some(1));
    let cut = fs::together(&H, &root, || Ok(fs::write(dir.join("src/juego.c"), "int entero;\n")?));
    fs::cut_after(None);
    assert_eq!(cut.unwrap_err().code, "save_unfinished");
    save(&H, &root, "Tres").unwrap();
    assert_eq!(std::fs::read(dir.join("src/juego.c")).unwrap(), b"int entero;\n");
    assert!(!dir.join(fs::NOTE).exists());
    // The folder of the copies, or Forge's, is somewhere else: nothing is written there.
    std::fs::rename(dir.join("forge"), dir.join("lejos")).unwrap();
    std::os::unix::fs::symlink("lejos", dir.join("forge")).unwrap();
    assert_eq!(save(&H, &root, "Cuatro").unwrap_err().code, "save_through_link");
    done(&dir, &root);
}

/// Whoever runs the tests as the one who can do everything sees nothing of this.
#[test]
fn a_disk_with_no_room_left_is_said_to_be_that() {
    let (dir, root) = game("lleno", Git::Shallow);
    save(&H, &root, "Uno").unwrap();
    work(&dir);
    let now = state(&dir);
    // The system has a file where nothing ever fits.
    for scratch in ["lista", "hueco"] {
        run(&dir, &format!("ln -s /dev/full forge/copias/{scratch}"));
    }
    assert_eq!(save(&H, &root, "Dos").unwrap_err().code, "disk_full");
    assert_eq!(state(&dir), now);
    save(&H, &root, "Dos").unwrap();
    assert_eq!(view(&H, &root).unwrap().copies.len(), 2);
    done(&dir, &root);
}

#[test]
fn what_cannot_be_read_or_written_leaves_the_project_as_it_was() {
    let (dir, root) = game("cerrado", Git::Shallow);
    let first = save(&H, &root, "Uno").unwrap();
    work(&dir);
    let mode = |rel: &str, mode: &str| run(&dir, &format!("chmod {mode} '{rel}'"));
    let how_many = || view(&H, &root).unwrap().copies.len();

    // A file nobody may look at, one that has changed: there is no copy without it, and it is said which.
    mode("src/juego.c", "000");
    if std::fs::read(dir.join("src/juego.c")).is_ok() {
        println!("se puede leer todo: nada que comprobar");
        mode("src/juego.c", "644");
        return done(&dir, &root);
    }
    for failed in [save(&H, &root, "Dos").unwrap_err(), opened(&H, &root).unwrap_err()] {
        assert_eq!(failed.code, "copies_unreadable");
        assert!(failed.detail.contains("src/juego.c"), "{failed:?}");
    }
    assert_eq!(go_back(&H, &root, &first.id).unwrap_err().code, "copies_unreadable");
    mode("src/juego.c", "644");
    // The same with a whole folder.
    mode("data/maps", "000");
    assert_eq!(save(&H, &root, "Dos").unwrap_err().code, "copies_unreadable");
    assert_eq!(go_back(&H, &root, &first.id).unwrap_err().code, "copies_unreadable");
    mode("data/maps", "755");
    assert_eq!(how_many(), 1);
    let now = state(&dir);

    // A folder where nothing can be written: going back changes nothing at all, and how it was is kept.
    mode("src", "555");
    let failed = go_back(&H, &root, &first.id).unwrap_err();
    assert!(!["copies_failed", "internal"].contains(&failed.code.as_ref()), "{failed:?}");
    mode("src", "755");
    fs::restart(&H, &root);
    fs::finish(&H, &root);
    assert_eq!(state(&dir), now);
    assert_eq!(how_many(), 2);

    // Nor can a copy be made where the copies are, and the project does not notice.
    run(&dir, "chmod -R a-w forge/copias");
    put(&dir, "src/juego.c", "int cerrado;\n");
    save(&H, &root, "Tres").unwrap_err();
    go_back(&H, &root, &first.id).unwrap_err();
    assert_eq!(std::fs::read(dir.join("src/juego.c")).unwrap(), b"int cerrado;\n");
    run(&dir, "chmod -R u+w forge/copias");
    save(&H, &root, "Tres").unwrap();

    // With all of it open again, everything works.
    go_back(&H, &root, &first.id).unwrap();
    assert!(view(&H, &root).unwrap().copies.iter().any(|c| c.id == first.id && c.same));
    done(&dir, &root);
}

#[test]
fn a_folder_with_a_git_of_its_own_is_kept_too() {
    let (dir, root) = game("nido", Git::Whole);
    for nest in ["data/nido", "data/huevo"] {
        put(&dir, &format!("{nest}/uno/a.txt"), "uno");
        git(&dir.join(nest), &["init", "-q"]);
    }
    git(&dir.join("data/nido"), &["add", "-A"]);
    git(&dir.join("data/nido"), &["commit", "-q", "-m", "x"]);
    let first = save(&H, &root, "Uno").unwrap();
    put(&dir, "data/nido/uno/a.txt", "dos");
    put(&dir, "data/nido/b.txt", "dos");
    std::fs::remove_file(dir.join("data/huevo/uno/a.txt")).unwrap();
    assert_eq!(go_back(&H, &root, &first.id).unwrap().files, 3);
    assert_eq!(std::fs::read(dir.join("data/nido/uno/a.txt")).unwrap(), b"uno");
    assert_eq!(std::fs::read(dir.join("data/huevo/uno/a.txt")).unwrap(), b"uno");
    assert!(!dir.join("data/nido/b.txt").exists());
    done(&dir, &root);
}

#[test]
fn what_has_changed_is_said_by_name() {
    let (dir, root) = game("nombres", Git::Shallow);
    work(&dir);
    let first = save(&H, &root, "Uno").unwrap();
    put(
        &dir,
        "forge/mapas/Pueblo.json",
        "{\"npcs\":[{\"id\":\"rosa\",\"name\":\"Rosa\",\"x\":3},{\"id\":\"ana\",\"name\":\"Ana\"}]}",
    );
    put(&dir, "forge/pokemon.json", "{\"pokemon\":[]}");
    put(&dir, "forge/clases.json", "{\"classes\":[{\"id\":\"TRAINER_CLASS_SABIO\",\"name\":\"Sabio\"}]}");
    put(&dir, "data/maps/Bosque/map.json", "{ \"object_events\": [] }\n");
    std::fs::remove_dir_all(dir.join("data/maps/Nuevo")).unwrap();
    // Only the people of Forge's in it: that is not the map.
    let theirs = "{ \"id\": \"MAP_RUTA\", \"object_events\": [{ \"local_id\": \"LOCALID_FORGE_RUTA_ANA\" }] }";
    put(&dir, "data/maps/Ruta/map.json", theirs);
    let list = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<Vec<_>>();
    let copy = view(&H, &root).unwrap().copies.remove(0);
    let kinds: Vec<_> = copy.touched.iter().map(|t| (t.kind, t.count)).collect();
    assert_eq!(kinds, [("maps", 2), ("people", 1), ("mons", 0), ("classes", 0)]);
    let all = changes(&H, &root, &first.id).unwrap();
    let thing = |kind, place: Option<&str>, new: &[&str], changed: &[&str], gone: &[&str]| Thing {
        kind,
        place: place.map(str::to_string),
        new: list(new),
        changed: list(changed),
        gone: list(gone),
    };
    assert_eq!(
        all,
        [
            thing("maps", None, &["Bosque"], &[], &["Nuevo"]),
            thing("people", Some("Pueblo"), &["Ana"], &["Rosa"], &["El guardia"]),
            thing("mons", None, &[], &[], &["Xis"]),
            thing("classes", None, &["Sabio"], &[], &[]),
        ]
    );
    // The order of the Pokédex, on its own, is about the Pokémon too.
    let second = save(&H, &root, "Dos").unwrap();
    put(&dir, crate::pokemon::order::FILE, "{\"kind\":\"only\",\"list\":[\"SPECIES_MEW\"]}");
    assert_eq!(changes(&H, &root, &second.id).unwrap(), [thing("mons", None, &[], &[], &[])]);
    done(&dir, &root);
}

/// With a real engine: what has to be kept is, and how long it takes.
#[test]
fn a_real_project_is_copied_in_no_time() {
    let Ok(engine) = std::env::var("FORGE_TEST_DECOMP") else { return };
    let base = std::env::temp_dir().join(format!("forge-copias-motor-{}", std::process::id()));
    std::fs::create_dir_all(&base).unwrap();
    let dir = base.join("juego");
    run(&base, &format!("cp -a '{engine}' juego"));
    let root = dir.to_str().unwrap().to_string();
    // Nothing that git follows in the engine is taken for something the compiler makes.
    let list = base.join("fabricado");
    std::fs::write(&list, store::compiled().replace(' ', "\n")).unwrap();
    let both = |what: &str| git(&dir, &["ls-files", "-c", "-i", what]).lines().map(str::to_string).collect::<Vec<_>>();
    let ours = both(&format!("--exclude-from={}", list.display()));
    let theirs = both("--exclude-per-directory=.gitignore");
    assert_eq!(ours.iter().filter(|f| theirs.contains(f)).collect::<Vec<_>>(), Vec::<&String>::new());
    let timed = |what: &str, f: &mut dyn FnMut()| {
        let t = std::time::Instant::now();
        f();
        eprintln!("[copias] {what}: {} ms", t.elapsed().as_millis());
        t.elapsed()
    };
    timed("la primera", &mut || drop(opened(&H, &root).unwrap().unwrap()));
    crate::project::open(&H, &root).unwrap();
    let first = save(&H, &root, "Como vino").unwrap();
    let new = crate::mapedit::NewMap {
        name: "BosqueMio".into(),
        title: Some("Bosque mío".into()),
        width: 20,
        height: 20,
        template: "LittlerootTown".into(),
        group: None,
        copy: false,
        own: false,
        own_group: None,
    };
    crate::mapedit::create(&H, &root, &new).unwrap();
    // A second or two on a machine with nothing else to do; this is only to notice if it reads all of it every time.
    let limit = Duration::from_secs(20);
    assert!(timed("otra", &mut || drop(save(&H, &root, "Con el bosque").unwrap())) < limit);
    assert!(timed("la lista", &mut || drop(view(&H, &root).unwrap())) < limit);
    let took = timed("volver", &mut || assert!(go_back(&H, &root, &first.id).unwrap().files > 3));
    assert!(took < limit);
    assert_eq!(git(&dir, &["status", "--porcelain"]), "?? forge/");

    // In a file and out again: the same, down to the last one.
    crate::mapedit::create(&H, &root, &new).unwrap();
    std::fs::remove_file(dir.join("data/maps/Route101/scripts.inc")).unwrap();
    let mut manifest = crate::project::read_manifest(&H, &root).unwrap().unwrap();
    let tag = git(&dir, &["tag"]).lines().next().unwrap().to_string();
    manifest.engine = crate::project::Engine { repo: format!("file://{engine}"), tag };
    crate::project::write_manifest(&H, &root, &manifest).unwrap();
    let zip = base.join("juego.zip").to_str().unwrap().to_string();
    let quiet = |_: &str| ();
    let mut made = None;
    timed("a un archivo", &mut || made = Some(pack::save(&H, &root, &zip, true, quiet).unwrap()));
    let made = made.unwrap();
    eprintln!("[copias] {} archivos, {} kB", made.files, made.bytes / 1024);
    assert!(!made.whole && made.files < 40 && made.bytes < 1 << 20, "{made:?}");
    let parent = base.join("otros").to_str().unwrap().to_string();
    let mut out = String::new();
    timed("de un archivo", &mut || out = pack::open(&H, &parent, &zip, &manifest.name, quiet).unwrap().root);
    // The date of each manifest and the like are the same too: it is the same project.
    assert_eq!(store(&H, &out).now().unwrap(), store(&H, &root).now().unwrap());
    std::fs::remove_dir_all(&base).unwrap();
}
