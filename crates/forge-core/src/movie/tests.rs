use super::*;
use crate::cover::tests::image;
use std::path::Path;

/// A project with letters and frames of its own, made up.
fn project(tag: &str) -> (std::path::PathBuf, Project) {
    let (dir, p) = crate::menus::tests::fixture(&format!("movie-{tag}"));
    std::fs::create_dir_all(dir.join(SONGS).parent().unwrap()).unwrap();
    std::fs::write(dir.join(SONGS), "#define MUS_TOY 1\n#define MUS_OTHER 2 // Not MUS_X\n").unwrap();
    (dir, p)
}

fn scene() -> Scene {
    serde_json::from_str("{}").unwrap()
}

fn text(text: &str) -> Scene {
    Scene { text: text.into(), ..scene() }
}

fn movie(id: &str, scenes: Vec<Scene>) -> Movie {
    Movie { id: id.into(), name: "Final del faro".into(), music: None, scenes, skip: false, after: After::Title }
}

/// A picture of the size of the screen, different for each number.
fn drawn(n: u8) -> Vec<u8> {
    image(240, 160, |x, y| [(x / 8 * 8) as u8, (y / 8 * 8) as u8 + n % 8, n, 255])
}

fn uploads(list: &[(&str, Vec<u8>)]) -> Uploads {
    Uploads(list.iter().map(|(name, bytes)| (name.to_string(), bytes.clone())).collect())
}

fn listed(dir: &Path, rel: &str) -> Vec<String> {
    let Ok(all) = std::fs::read_dir(dir.join(rel)) else { return Vec::new() };
    let mut names: Vec<String> = all.map(|e| e.unwrap().file_name().to_string_lossy().into()).collect();
    names.sort();
    names
}

#[test]
fn a_movie_is_kept_with_its_pictures_and_only_them() {
    let (dir, p) = project("kept");
    let host = Host::Native;
    assert_eq!(load(&host, &p.root).unwrap(), []);
    assert!(!has_intro(&host, &p.root).unwrap());

    let with = |names: &[&str]| Scene { pictures: names.iter().map(|n| n.to_string()).collect(), ..scene() };
    let new = uploads(&[("a", drawn(1)), ("b", drawn(2)), ("c", drawn(1))]);
    let intro = movie(INTRO, vec![with(&["a", "b", "c"]), text("AAA")]);
    let kept = save(&host, &p, &intro, &new).unwrap();
    // The same picture twice is one file, and the opening is always skipped and has no name.
    assert_eq!(kept.scenes[0].pictures[0], kept.scenes[0].pictures[2]);
    assert!(kept.skip && kept.name.is_empty() && kept.after == After::Title);
    let mut names = kept.scenes[0].pictures[..2].to_vec();
    names.sort();
    assert_eq!(listed(&dir, PICTURES), names);
    assert_eq!(load(&host, &p.root).unwrap(), [kept.clone()]);
    assert!(has_intro(&host, &p.root).unwrap());

    // Kept again as it came, without its pictures: nothing changes.
    let json = std::fs::read(dir.join(FILE)).unwrap();
    assert_eq!(save(&host, &p, &kept, &Uploads::default()).unwrap(), kept);
    assert_eq!(std::fs::read(dir.join(FILE)).unwrap(), json);

    // A new one has an id from its name, and never the one of the opening.
    let first = save(&host, &p, &movie("", vec![with(&["b"])]), &new).unwrap();
    let second = save(&host, &p, &movie("", vec![text("A")]), &new).unwrap();
    assert_eq!((first.id.as_str(), second.id.as_str()), ("finaldelfaro", "finaldelfaro2"));
    let named = Movie { name: "¡Intro!".into(), ..movie("", vec![text("A")]) };
    assert_eq!(save(&host, &p, &named, &new).unwrap().id, "intro2");
    assert_eq!(load(&host, &p.root).unwrap()[0].id, INTRO);

    // What nobody uses any more goes, and what the other movie uses stays.
    std::fs::write(dir.join(PICTURES).join("foto.png"), b"not Forge's").unwrap();
    remove(&host, &p.root, INTRO).unwrap();
    assert_eq!(listed(&dir, PICTURES), [first.scenes[0].pictures[0].clone(), "foto.png".into()]);
    for id in ["finaldelfaro", "finaldelfaro2", "intro2"] {
        remove(&host, &p.root, id).unwrap();
    }
    assert_eq!(listed(&dir, PICTURES), ["foto.png"]);
    assert!(!dir.join(FILE).exists());
    assert_eq!(remove(&host, &p.root, INTRO).unwrap_err().code, "movie_missing");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn what_cannot_be_is_said_and_nothing_is_kept() {
    let (dir, p) = project("wrong");
    let host = Host::Native;
    let new = uploads(&[("a", drawn(1)), ("no", b"no".to_vec())]);
    let with = |name: &str| Scene { pictures: vec![name.into()], ..scene() };
    let fails = |m: Movie| save(&host, &p, &m, &new).unwrap_err().to_string();
    let one = |s: Scene| fails(movie(INTRO, vec![with("a"), s]));
    for (said, why) in [
        (fails(movie(INTRO, vec![])), "movie_empty"),
        (fails(movie(INTRO, vec![scene(); 13])), "movie_scenes: 13/12"),
        (fails(Movie { name: " ".into(), ..movie("", vec![scene()]) }), "movie_name"),
        (fails(Movie { name: "a".repeat(41), ..movie("", vec![scene()]) }), "movie_name_long: 40"),
        (fails(Movie { music: Some("MUS_X; hola".into()), ..movie("", vec![scene()]) }), "movie_music: MUS_X; hola"),
        (fails(Movie { music: Some("MUS_X".into()), ..movie("", vec![scene()]) }), "movie_music: MUS_X"),
        (fails(Movie { music: Some("MUS_TO".into()), ..movie("", vec![scene()]) }), "movie_music: MUS_TO"),
        (fails(movie("nadie", vec![scene()])), "movie_missing: nadie"),
        (fails(movie("../x", vec![scene()])), "movie_missing: ../x"),
        // What is wrong with a scene says which one it is.
        (one(with("no")), "movie_picture_bad: 2: "),
        (one(with("b")), "movie_picture_missing: b"),
        (one(with("../../forge/proyecto.json")), "movie_picture_missing: ../../forge/proyecto.json"),
        (one(Scene { pictures: vec!["a".into(); 4], ..scene() }), "movie_pictures: 4/3"),
        (one(Scene { colour: Some("rojo".into()), ..scene() }), "movie_colour: 2: rojo"),
        (one(text("A★")), "movie_letter: 2: ★"),
        (one(text("A {JUGADOR}")), "movie_tag: 2: "),
        (one(text("A\nA\nA\nA\nA")), "movie_text_long: 2: 5/4"),
        (one(text(&"A".repeat(50))), "movie_word_long: 2: "),
        (
            one(Scene {
                front: Some(Front {
                    who: Subject::Person { id: "OBJ_EVENT_GFX_NOBODY".into() },
                    how: How::Stay,
                    from: Side::Left,
                    x: 1,
                    y: 1,
                }),
                ..scene()
            }),
            "movie_front_gone: 2: ",
        ),
    ] {
        assert!(said.starts_with(why), "{said} / {why}");
    }
    assert!(!dir.join(FILE).exists() && !dir.join(PICTURES).exists());
    // What is left of the file when another program does not let it go is a project without movies, that can have one.
    std::fs::write(dir.join(FILE), "").unwrap();
    assert_eq!(load(&host, &p.root).unwrap(), []);
    assert!(!has_intro(&host, &p.root).unwrap());
    save(&host, &p, &movie(INTRO, vec![with("a")]), &new).unwrap();
    assert!(has_intro(&host, &p.root).unwrap());
    // A file nobody can read is not a project without movies.
    std::fs::write(dir.join(FILE), "{").unwrap();
    assert!(load(&host, &p.root).is_err() && has_intro(&host, &p.root).is_err());
    std::fs::write(dir.join(FILE), r#"{"format": 2, "movies": [{"scenes": 3}]}"#).unwrap();
    assert_eq!(load(&host, &p.root).unwrap_err().code, "project_too_new");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn what_is_asked_for_stays_within_what_there_can_be() {
    let wild = Scene { seconds: 900.0, every: 0.0, motion: Motion::Shake, points: 90, ..scene() };
    let odd = Scene { seconds: f32::NAN, motion: Motion::Left, points: 90, ..scene() };
    let still = Scene { points: 12, ..scene() };
    let usual = Scene { motion: Motion::Up, ..scene() };
    let tidied = tidy(movie(INTRO, vec![wild, odd, still, usual])).unwrap().scenes;
    let seen: Vec<_> = tidied.iter().map(|s| (s.seconds, s.points)).collect();
    assert_eq!(seen, [(60.0, 4), (0.5, 40), (4.0, 0), (4.0, 8)]);
    assert_eq!(tidied[0].every, 0.1);
    // Coming and going are part of what it lasts, and there is always a moment in between.
    let short = Scene { seconds: 0.5, ..scene() }.times();
    assert_eq!((short.enter, short.stay, short.leave), (32, 1, 32));
    let cut = Scene { seconds: 2.0, enter: Crossing::Cut, leave: Crossing::White, ..scene() }.times();
    assert_eq!((cut.enter, cut.stay, cut.leave, cut.total()), (0, 88, 32, 120));
}

#[test]
fn the_interface_sees_what_the_game_will_have() {
    let (dir, p) = project("seen");
    let host = Host::Native;
    let of = |scenes: Vec<Scene>, new: &Uploads| preview(&host, &p, &movie(INTRO, scenes), new).unwrap();
    let white = image(240, 160, |_, _| [255; 4]);
    let new = uploads(&[("a", drawn(1)), ("white", white)]);
    let with = |name: &str| Scene { pictures: vec![name.into()], ..scene() };

    let scenes = vec![
        Scene { motion: Motion::Right, points: 8, ..with("a") },
        Scene { wait: true, ..text("A A") },
        Scene { text: "A".into(), ..with("white") },
        Scene { text: "A".into(), dark: true, ..with("white") },
        Scene { wait: true, colour: Some("#ff0000".into()), ..scene() },
    ];
    let seen = of(scenes, &new);
    let s = &seen.scenes;
    assert_eq!((s[0].width, s[0].height, s[0].left, s[0].above, s[0].way), (248, 160, 8, 0, [(0, 0), (-8, 0)]));
    assert_eq!((s[0].words.is_none(), s[0].arrow, s[0].took.len()), (true, None, 1));
    // Two letters and a space of six points, from the middle of the last of its lines: the arrow goes after them.
    assert_eq!((s[1].arrow, s[4].arrow), (Some((111 + 18 + 3, 17 * 8 + 5)), Some(NO_WORDS_ARROW)));
    let hard: Vec<bool> = s.iter().map(|s| s.hard_to_read).collect();
    assert_eq!(hard, [false, false, true, false, false]);
    assert_eq!(seen.frames, 5 * 240);
    assert_eq!(seen.bytes, s.iter().map(|s| s.bytes).sum::<usize>());
    // The list of colours, a map and two squares.
    assert_eq!(s[4].bytes, 512 + 2048 + 128);
    // What the words are made of is what is shown.
    let written = letters::write(
        &Kit::load(&files(&host, &p.root), "graphics/text_window/1.png").unwrap(),
        &Scene { boxed: true, ..text("A") },
    );
    let written = written.unwrap().unwrap();
    for (at, n) in written.px.iter().enumerate() {
        let place = written.map[at / 240 / 8 * 32 + at % 240 / 8];
        let tile = usize::from((place & 0x3FF) - letters::FIRST_TILE) * 32 + at / 240 % 8 * 4 + at % 8 / 2;
        let point = written.tiles[tile] >> (at % 2 * 4) & 15;
        let said = if point == 0 { 0 } else { ((place >> 12) as u8 - 14) * 16 + point };
        assert_eq!(said, *n, "{at}");
    }
    assert!(written.ink.is_empty() && written.px[17 * 240 + 4] == 0);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_box_of_the_words_does_not_hide_who_is_in_front() {
    let (dir, p) = project("covered");
    let kit = Kit::load(&files(&Host::Native, &p.root), "graphics/text_window/1.png").unwrap();
    // Someone of 16×32 points whose feet are at that height.
    let look = |words: &Scene, feet: i32, x: [i32; 2]| {
        let words = letters::write(&kit, words).unwrap();
        let beat = Beat { pose: 0, flip: false, frames: 60 };
        let (poses, colours) = (vec![vec![1; 16 * 32]], vec![[0; 3], [31; 3]]);
        let (walk, still, top) = (vec![], vec![beat], feet - 32);
        let figure = Figure {
            width: 16,
            height: 32,
            shape: 2,
            size: 2,
            poses,
            colours,
            walk,
            still,
            x,
            top,
            when: [0, 0],
            appears: false,
        };
        let painted = paint::paint(&[], [0; 3], scene().motion().0).unwrap();
        let times = scene().times();
        let shot = Shot { times, painted, way: [(0, 0); 2], every: 60, words, figure: Some(figure) };
        let shown = shot.shown(&scene()).unwrap();
        (shown.floor, shown.covered)
    };
    let boxed = |lines: &str, place: Place| Scene { boxed: true, place, ..text(lines) };
    let here = [100, 100];
    // The feet on the box, however tall it is. Under it, only the head is seen.
    assert_eq!(look(&boxed("A", Place::Bottom), 128, here), (128, false));
    assert_eq!(look(&boxed("A\nA", Place::Bottom), 128, here), (112, false));
    assert_eq!(look(&boxed("A\nA", Place::Bottom), 129, here), (112, true));
    assert_eq!(look(&boxed("A\nA", Place::Bottom), 112, here), (112, false));
    assert_eq!(look(&boxed("A\nA\nA\nA", Place::Bottom), 112, here), (80, true));
    // Whoever crosses, or comes from a side, is looked at where they are seen.
    for x in [[-16, 240], [240, 100], [100, -16]] {
        assert_eq!(look(&boxed("A\nA", Place::Bottom), 150, x), (112, true));
    }
    // In the middle, below it; over it, where they usually are; and letters alone hide nobody.
    assert_eq!(look(&boxed("A\nA", Place::Middle), 160, here), (160, false));
    assert_eq!(look(&boxed("A\nA", Place::Middle), 100, here), (160, true));
    assert_eq!(look(&boxed("A\nA", Place::Top), 128, here), (128, false));
    assert_eq!(look(&text("A\nA"), 150, here), (128, false));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_engine_only_has_the_movies_it_needs() {
    let (dir, p) = project("engine");
    let host = Host::Native;
    let new = uploads(&[("a", drawn(1)), ("b", drawn(2))]);
    let with = |name: &str| Scene { pictures: vec![name.into()], ..scene() };
    save(&host, &p, &movie(INTRO, vec![with("a"), text("A")]), &new).unwrap();
    save(&host, &p, &movie("", vec![with("b")]), &new).unwrap();
    let other = Movie { after: After::Play, music: Some("MUS_OTHER".into()), ..movie("", vec![text("A")]) };
    save(&host, &p, &other, &new).unwrap();
    let before = crate::drawings::tests::everything(&dir);
    let needed =
        |intro: bool, scenes: &[&str]| Needed { intro, scenes: scenes.iter().map(|s| s.to_string()).collect() };

    sync(&host, &p, &Needed::default()).unwrap();
    assert!(crate::drawings::tests::everything(&dir) == before);

    sync(&host, &p, &needed(true, &["finaldelfaro"])).unwrap();
    assert_eq!(listed(&dir, code::DATA), ["finaldelfaro_0.bin", "intro_0.bin", "intro_1.bin"]);
    let c = std::fs::read_to_string(dir.join(CODE_FILE)).unwrap();
    assert!(
        c.contains("void ForgeIntro(void)\n")
            && c.contains("void ForgePelicula_finaldelfaro(struct ScriptContext *ctx)\n")
    );
    assert!(c.contains("    .despues = CB2_ForgeAlPrincipio,\n    .musica = MUS_NONE,\n"));
    assert!(!c.contains("finaldelfaro2") && !c.contains("CB2_ForgeCreditos") && !c.contains("MUS_OTHER"));

    sync(&host, &p, &needed(false, &["finaldelfaro2"])).unwrap();
    assert_eq!(listed(&dir, code::DATA), ["finaldelfaro2_0.bin"]);
    let c = std::fs::read_to_string(dir.join(CODE_FILE)).unwrap();
    assert!(c.contains(".despues = CB2_ReturnToFieldContinueScriptPlayMapMusic,\n    .musica = MUS_OTHER,\n"));
    assert!(!c.contains("ForgeIntro") && !c.contains("ForgeAlPrincipio"));

    assert_eq!(sync(&host, &p, &needed(false, &["nadie"])).unwrap_err().code, "movie_missing");
    // Not needed any more: not a trace of them.
    sync(&host, &p, &Needed::default()).unwrap();
    assert!(crate::drawings::tests::everything(&dir) == before);
    let _ = std::fs::remove_dir_all(&dir);
}

// ---------------------------------------------------------------- what the code does

/// The code of the movies with what a small made-up engine gives it, ready for any compiler.
fn toy(dir: &Path, start: &str) -> String {
    let c = std::fs::read_to_string(dir.join(CODE_FILE)).unwrap();
    let mut out = String::from(include_str!("toy.h"));
    for line in c.lines().filter(|l| !l.starts_with("#include")) {
        if let Some((before, rel)) = line.split_once("INCBIN_U32(\"") {
            let bytes = std::fs::read(dir.join(rel.trim_end_matches("\");"))).unwrap();
            let words = bytes.chunks_exact(4).map(|b| format!("{}u", u32::from_le_bytes(b.try_into().unwrap())));
            out += &format!("{before}{{{}}};\n", words.collect::<Vec<_>>().join(","));
        } else {
            out += &format!("{line}\n");
        }
    }
    if start != "ForgeIntro" {
        out += &format!(
            "static void Start(void) {{ static struct ScriptContext ctx; {start}(&ctx); }}\n#define START Start\n"
        );
    } else {
        out += "#define START ForgeIntro\n";
    }
    out + include_str!("toy.c")
}

/// What a movie shows frame by frame with some buttons pressed, by the code the game would have. `None` without a
/// compiler.
fn shot(dir: &Path, start: &str, presses: &[(i32, i32)]) -> Option<serde_json::Value> {
    let (source, program) = (dir.join("toy.c"), dir.join("toy.exe"));
    std::fs::write(&source, toy(dir, start)).unwrap();
    let flags = ["-std=gnu17", "-O1", "-Wall", "-Werror", "-o"];
    let made = std::process::Command::new("cc").args(flags).arg(&program).arg(&source).output().ok()?;
    assert!(made.status.success(), "{}", String::from_utf8_lossy(&made.stderr));
    let args = presses.iter().flat_map(|(frame, button)| [frame.to_string(), button.to_string()]);
    let out = std::process::Command::new(&program).args(args).output().unwrap();
    assert!(out.status.success());
    Some(serde_json::from_slice(&out.stdout).unwrap())
}

/// A movie with one of each thing.
fn everything() -> (Movie, Uploads) {
    let with = |names: &[&str]| Scene { pictures: names.iter().map(|n| n.to_string()).collect(), ..scene() };
    let quick = |enter, leave, s: Scene| Scene { enter, leave, seconds: 1.3, ..s };
    let new = uploads(&[("a", drawn(1)), ("b", drawn(2)), ("c", drawn(3))]);
    let scenes = vec![
        quick(Crossing::Black, Crossing::White, Scene { every: 0.2, ..with(&["a", "b", "c"]) }),
        quick(Crossing::White, Crossing::Cut, Scene { motion: Motion::Left, points: 40, ..with(&["a"]) }),
        quick(
            Crossing::Cut,
            Crossing::Slide,
            Scene { motion: Motion::Down, points: 7, text: "A".into(), ..with(&["b"]) },
        ),
        quick(Crossing::Slide, Crossing::Blinds, Scene { motion: Motion::Shake, points: 3, ..with(&["a"]) }),
        quick(Crossing::Blinds, Crossing::Black, Scene { wait: true, ..text("AAA") }),
    ];
    let after = After::Title;
    (Movie { id: "".into(), name: "Todo".into(), music: Some("MUS_TOY".into()), scenes, skip: true, after }, new)
}

/// The song of the map in the small engine the movies are run with (`MUS_MAP`).
const MAP: i32 = 9;

/// What the interface plays is compared with this, that is what the code of the game does (see `movie.test.ts`).
const SHOWN: &str = "../../src/lib/movie.trace.json";

/// The frames the game shows are kept in a file the tests of the interface read. `FORGE_REHACER=1` writes it again.
#[test]
fn the_interface_plays_what_the_game_plays() {
    let (dir, p) = project("plays");
    let host = Host::Native;
    let (m, new) = everything();
    let mut seen = serde_json::to_value(preview(&host, &p, &m, &new).unwrap()).unwrap();
    save(&host, &p, &m, &new).unwrap();
    sync(&host, &p, &Needed { intro: false, scenes: ["todo".to_string()].into() }).unwrap();
    for scene in seen["scenes"].as_array_mut().unwrap() {
        // Only what moves: the drawings are the same data in both places.
        for picture in scene["pictures"].as_array_mut().unwrap() {
            *picture = "".into();
        }
        scene["words"] = if scene["words"].is_null() { scene["words"].clone() } else { "".into() };
    }
    let (a, start) = (1, 8);
    let mut runs = Vec::new();
    // To the end; skipped while the first one comes, goes and in the middle of the others; and too soon, or with the wrong button.
    for presses in [
        vec![(430, a)],
        vec![(10, a)],
        vec![(60, a)],
        vec![(100, start)],
        vec![(230, a)],
        vec![(310, start)],
        vec![(330, a), (350, a)],
        vec![(400, 16), (420, start)],
    ] {
        let Some(shown) = shot(&dir, "ForgePelicula_todo", &presses) else { return };
        assert_eq!(shown["end"], "DoSoftReset");
        assert_eq!((&shown["song"], &shown["fading"] != 0), (&0.into(), true), "{presses:?}");
        runs.push(serde_json::json!({"presses": presses, "frames": shown["frames"]}));
    }
    let rows = |frames: &serde_json::Value| {
        let each = frames.as_array().unwrap().iter().map(|f| f.to_string());
        each.collect::<Vec<_>>().join(",\n")
    };
    let runs: Vec<String> = runs
        .iter()
        .map(|r| format!("{{\"presses\": {}, \"frames\": [\n{}\n]}}", r["presses"], rows(&r["frames"])))
        .collect();
    let now = format!("{{\"movie\": {seen},\n\"runs\": [\n{}\n]}}\n", runs.join(",\n"));
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join(SHOWN);
    if std::env::var_os("FORGE_REHACER").is_some() {
        std::fs::write(&file, &now).unwrap();
    }
    let kept = std::fs::read_to_string(&file).unwrap().replace('\r', "");
    assert!(kept == now, "{}", file.display());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_opening_ends_in_the_title_screen_and_the_others_where_they_say() {
    let (dir, p) = project("ends");
    let host = Host::Native;
    let (mut m, new) = everything();
    let play = |m: &Movie, start: &str, game: Game, presses: &[(i32, i32)]| {
        let kept = save(&host, &p, m, &new).unwrap();
        let mut p = p.clone();
        p.manifest.game = game;
        let intro = kept.id == INTRO;
        let scenes = if intro { BTreeSet::new() } else { [kept.id.clone()].into() };
        sync(&host, &p, &Needed { intro, scenes }).unwrap();
        let shown = shot(&dir, start, presses);
        remove(&host, &p.root, &kept.id).unwrap();
        shown
    };
    m.id = INTRO.into();
    // Skipped, it goes to the colour the title screen comes from.
    let Some(emerald) = play(&m, "ForgeIntro", Game::Emerald, &[(130, 1)]) else { return };
    assert_eq!((&emerald["end"], &emerald["black"]), (&"CB2_InitTitleScreen".into(), &0.into()));
    let firered = play(&m, "ForgeIntro", Game::Firered, &[(130, 1)]).unwrap();
    assert_eq!((&firered["end"], &firered["black"]), (&"CB2_InitTitleScreen".into(), &1.into()));
    // A movie that cannot be skipped goes on whatever is pressed, and leaves the song of the map alone.
    let calm = Movie { music: None, skip: false, after: After::Play, id: "".into(), ..m.clone() };
    let whole = play(&calm, "ForgePelicula_todo", Game::Emerald, &[(10, 8), (130, 1), (430, 8)]).unwrap();
    assert_eq!((&whole["end"], &whole["fading"]), (&"CB2_ReturnToFieldContinueScript".into(), &0.into()));
    assert_eq!(whole["song"], MAP);
    // One with a song of its own leaves the map with its music again, also when it is skipped.
    let loud = Movie { music: Some("MUS_TOY".into()), skip: true, ..calm.clone() };
    for presses in [&[(430, 1)][..], &[(60, 1)]] {
        let whole = play(&loud, "ForgePelicula_todo", Game::Emerald, presses).unwrap();
        assert_eq!(whole["end"], "CB2_ReturnToFieldContinueScriptPlayMapMusic");
        assert_eq!(whole["song"], MAP, "{presses:?}");
    }
    let credits = Movie { after: After::Credits, ..calm };
    let whole = play(&credits, "ForgePelicula_todo", Game::Firered, &[(430, 1)]).unwrap();
    assert_eq!(whole["fading"], 2);
    let _ = std::fs::remove_dir_all(&dir);
}

/// With `FORGE_TEST_DECOMP`: the engine says of everything the code of the movies uses what the code counts on.
#[test]
fn the_engine_has_what_the_code_calls() {
    let Ok(root) = std::env::var("FORGE_TEST_DECOMP") else { return };
    let read = |rel: &str| std::fs::read_to_string(Path::new(&root).join(rel)).unwrap_or_default().replace('\r', "");
    let code = include_str!("cine.c");
    for name in code.lines().filter_map(|l| l.strip_prefix("#include \"")).map(|l| l.trim_end_matches('"')) {
        assert!(name == "forge.h" || !read(&format!("include/{name}")).is_empty(), "{name}");
    }
    for (file, said) in [
        ("include/credits.h", "void CB2_StartCreditsSequence(void);"),
        ("include/credits_frlg.h", "void CB2_StartCreditsSequence(void);"),
        ("include/gpu_regs.h", "void SetGpuReg(u8 regOffset, u16 value);"),
        ("include/m4a.h", "void m4aMPlayAllStop(void);"),
        ("include/main.h", "void SetMainCallback2(MainCallback callback);"),
        ("include/main.h", "void SetVBlankCallback(IntrCallback callback);"),
        ("include/main.h", "void SetHBlankCallback(IntrCallback callback);"),
        ("include/main.h", "typedef void (*MainCallback)(void);"),
        ("include/main.h", "void DoSoftReset(void);"),
        ("include/main.h", "u16 newKeys;"),
        ("include/main.h", "struct OamData oamBuffer[128];"),
        ("include/malloc.h", "void InitHeap(void *heapStart, u32 heapSize);"),
        ("include/malloc.h", "extern u8 gHeap[HEAP_SIZE];"),
        ("include/overworld.h", "void CleanupOverworldWindowsAndTilemaps(void);"),
        ("include/overworld.h", "void CB2_ReturnToFieldContinueScript(void);"),
        ("include/overworld.h", "void CB2_ReturnToFieldContinueScriptPlayMapMusic(void);"),
        ("include/palette.h", "void ResetPaletteFade(void);"),
        ("include/scanline_effect.h", "void ScanlineEffect_Stop(void);"),
        ("include/scanline_effect.h", "gScanlineEffectRegBuffers[2][0x3C0];"),
        ("include/scanline_effect.h", "#define SCANLINE_EFFECT_DMACNT_16BIT (((DMA_ENABLE | DMA_START_HBLANK | DMA_REPEAT | DMA_SRC_INC | DMA_DEST_INC | DMA_16BIT | DMA_DEST_RELOAD) << 16) | 1)"),
        ("include/script.h", "struct ScriptContext\n{"),
        ("include/sound.h", "void PlayBGM(u16 songNum);"),
        ("include/sound.h", "void ResetMapMusic(void);"),
        // Back in the game, the song of the map only starts if it is not the one the engine believes that sounds.
        ("src/overworld.c", "    if (music != GetCurrentMapMusic())\n        PlayNewMapMusic(music);\n"),
        ("include/sound.h", "void FadeOutBGM(u8 speed);"),
        ("include/sprite.h", "void LoadOam(void);"),
        ("include/sprite.h", "void ResetSpriteData(void);"),
        ("include/sprite.h", "void FreeAllSpritePalettes(void);"),
        ("include/sprite.h", "extern const struct OamData gDummyOamData;"),
        ("include/task.h", "void ResetTasks(void);"),
        ("include/title_screen.h", "void CB2_InitTitleScreen(void);"),
        ("include/constants/songs.h", "#define MUS_NONE "),
        ("include/constants/rgb.h", "#define RGB_WHITE "),
        ("include/gba/types.h", "    /*0x00*/ u32 y:8;\n"),
        ("include/gba/types.h", " u32 matrixNum:5; "),
        ("include/gba/types.h", " u16 paletteNum:4;\n"),
        ("include/gba/types.h", "#define ST_OAM_HFLIP     0x08\n"),
        ("include/gba/types.h", "#define ST_OAM_OBJ_BLEND  1\n"),
        ("include/gba/defines.h", "#define OBJ_VRAM0      (VRAM + 0x10000)\n"),
        ("include/gba/defines.h", "#define OBJ_PLTT      (PLTT + BG_PLTT_SIZE)\n"),
        ("include/gba/defines.h", "#define PLTT_SIZE_4BPP PLTT_SIZEOF(16)\n"),
        ("include/gba/defines.h", "#define EWRAM_DATA __attribute__((section(\".sbss\")))"),
        ("include/gba/io_reg.h", "#define WIN_RANGE(a, b) (((a) << 8) | (b))\n"),
        ("include/gba/io_reg.h", "#define BLDALPHA_BLEND(target1, target2) (((target2) << 8) | (target1))\n"),
        ("include/gba/io_reg.h", "#define WINOUT_WIN01_CLR "),
        ("include/gba/macro.h", "#define DmaStop(dmaNum) "),
        ("include/gba/macro.h", "#define DmaCopy32(dmaNum, src, dest, size) "),
        ("include/global.h", "#define INCBIN_U32 "),
        // The registers of the screen are the console's own as long as nobody asks for another value.
        ("src/main.c", "    if (gMain.vblankCallback)\n        gMain.vblankCallback();\n"),
        ("src/main.c", "    CopyBufferedValuesToGpuRegs();\n"),
    ] {
        assert!(read(file).contains(said), "{file}: {said}");
    }
}

/// With `FORGE_TEST_DECOMP`: anybody of the game can be in front, and walks to where they are going.
#[test]
fn anybody_can_be_in_front() {
    use crate::drawings::{tests::engine, Which};
    let host = Host::Native;
    let Some((root, dir)) = engine("movie", Game::Emerald) else { return };
    let times = Times { enter: 32, stay: 400, leave: 32 };
    let person = |id: &str| Subject::Person { id: format!("OBJ_EVENT_GFX_{id}") };
    let of = |who: Subject, how: How, from: Side| {
        front::figure(&host, &root, &Front { who, how, from, x: 100, y: 128 }, &times).unwrap()
    };
    let still = of(person("TWIN"), How::Stay, Side::Left);
    assert_eq!((still.width, still.height, still.x, still.walk.len()), (16, 32, [92, 92], 0));
    // Their feet are where they were asked for: the first row without anything of theirs.
    let last = still.poses[0].iter().rposition(|n| *n != 0).unwrap() / 16;
    assert_eq!(still.top + last as i32 + 1, 128);
    let right = of(person("TWIN"), How::Cross, Side::Left);
    let left = of(person("TWIN"), How::Cross, Side::Right);
    assert_eq!((right.x, left.x), ([-16, 240], [240, -16]));
    assert!(right.walk.len() == 4 && right.walk.iter().all(|b| b.flip) && left.walk.iter().all(|b| !b.flip));
    // A point a frame, in the middle of the time there is.
    assert_eq!(right.when, [32 + (400 - 256) / 2, 32 + (400 + 256) / 2]);
    assert_eq!(of(person("TWIN"), How::Arrive, Side::Right).x, [240, 92]);
    let leaves = of(person("TWIN"), How::Leave, Side::Right);
    assert_eq!((leaves.x, leaves.when), ([92, 240], [464 - 148, 464]));
    assert!(leaves.walk.iter().all(|b| b.flip));
    let appears = of(person("NURSE"), How::Appear, Side::Left);
    assert_eq!((appears.appears, appears.when), (true, [48, 80]));
    let pokemon = |which| Subject::Pokemon { id: "SPECIES_TORCHIC".into(), which };
    if crate::drawings::open(&host, &root, &pokemon(Which::Battle)).is_ok() {
        assert_eq!(of(pokemon(Which::Battle), How::Stay, Side::Left).width, 64);
    }
    // The squares are the ones of the drawing.
    let tiles = still.tiles();
    let at = |x: usize, y: usize| tiles[(y / 8 * 2 + x / 8) * 32 + y % 8 * 4 + x % 8 / 2] >> (x % 2 * 4) & 15;
    assert!((0..512).all(|i| at(i % 16, i / 16) == still.poses[0][i]));
    let _ = std::fs::remove_dir_all(&dir);
}
