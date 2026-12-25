//! Tests of the words of the options screen and of the battles, and of the colours of the game's own screens.

use super::tests::fixture;
use super::wording::{At, WORDS};
use super::*;
use crate::kept::KEPT;
use std::path::{Path, PathBuf};

const HOST: Host = Host::Native;

fn with(words: &[(&str, &str)]) -> Menus {
    let words = words.iter().map(|(id, word)| (id.to_string(), word.to_string())).collect();
    Menus { words, ..Default::default() }
}

fn tinted(rooms: &[Room], colour: &str) -> Menus {
    Menus { tints: rooms.iter().map(|r| (*r, colour.to_string())).collect(), ..Default::default() }
}

fn as_game(p: &Project, game: Game) -> Project {
    let mut p = p.clone();
    p.manifest.game = game;
    p
}

fn picture(bytes: &[u8]) -> cover::Picture {
    let pic = cover::read_picture(bytes).unwrap();
    assert_eq!((pic.w, pic.h), (SCREEN_WIDTH, SCREEN_HEIGHT));
    pic
}

/// How many points of a part of the screen are of a colour.
fn count(pic: &cover::Picture, x: Range<usize>, y: Range<usize>, c: Rgb) -> usize {
    y.flat_map(|y| x.clone().map(move |x| (x, y))).filter(|(x, y)| pic.px[y * SCREEN_WIDTH + x][..3] == c).count()
}

#[test]
fn finds_each_word_where_the_code_writes_it() {
    let code = "extern const u8 gText_One[];\nstatic const u8 gText_One[]      = _(\"{COLOR GREEN}{SHADOW LIGHT_GREEN}Uno\");\n\
                [ITEM_A]   = COMPOUND_STRING(\"Dos \\\"y\\\" tres\"),\n\
                const u8 gText_Four[] = _(\"{PALETTE 5}A{CLEAR_TO 56}{POKEBLOCK}\\nC{CLEAR_TO 56}D\");\n\
                const u8 gText_Three[] = _(\"A{CLEAR_TO 56}B\\nC\");\nconst u8 gText_Play[] = _(\"{PLAYER} va\");\n";
    let said = |at| find(code, at).map(|(range, body)| (code[range] == body).then_some(body).unwrap());
    assert_eq!(said(At::Text("gText_One")).as_deref(), Some("Uno"));
    assert_eq!(said(At::Item("ITEM_A")).as_deref(), Some("Dos \\\"y\\\" tres"));
    let four: Vec<_> = (0..4).map(|n| said(At::Piece("gText_Four", n)).unwrap()).collect();
    assert_eq!(four, ["A", "{POKEBLOCK}", "C", "D"]);
    // An order that says something is part of the word; a menu with another shape is not touched.
    assert_eq!(said(At::Text("gText_Play")).as_deref(), Some("{PLAYER} va"));
    assert_eq!(said(At::Piece("gText_Three", 0)), None);
    assert_eq!((said(At::Text("gText_On")), said(At::Item("ITEM_B"))), (None, None));
}

#[test]
fn the_options_screen_and_the_battles_take_the_persons_words() {
    let (dir, p) = fixture("more-words");
    let now = |rel: &str| std::fs::read_to_string(dir.join(rel)).unwrap();
    let (options, battle) = (now(OPTIONS_FILE), now(BATTLE_FILE));
    let v = view(&HOST, &p).unwrap();
    let word = |v: &View, id: &str| v.words.iter().find(|w| w.id == id).cloned();
    let slow = word(&v, "opt_slow").unwrap();
    assert_eq!((slow.game.as_str(), slow.group, slow.max_letters), ("SLOW", "answers", Some(9)));
    assert_eq!(word(&v, "opt_speed").unwrap().game, "SPEED");
    // What the game writes with an order of its own is shown by its name.
    assert_eq!(word(&v, "safari_block").unwrap().game, "{POKEBLOCK}".replace("{POKEBLOCK}", "Pokéblock"));
    // Each game has its own menu of the Safari Zone, and is asked only about it.
    let red = view(&HOST, &as_game(&p, Game::Firered)).unwrap();
    assert_eq!((word(&v, "safari_bait"), word(&red, "safari_block")), (None, None));
    assert_eq!(word(&red, "safari_rock").unwrap().game, "PEBBLE");

    let mine = with(&[
        ("opt_title", "AJUSTES"),
        ("opt_speed", "TEXTO"),
        ("opt_scene_on", "Sí"),
        ("battle_bag", "Zurrón"),
        ("battle_run", "Correr"),
        ("safari_block", "Dulce"),
        ("battle_fight", "HIT"),
    ]);
    let mine = save(&HOST, &p, &mine).unwrap();
    assert!(!mine.words.contains_key("battle_fight"));
    sync(&HOST, &p, &mine).unwrap();
    let (o, b) = (now(OPTIONS_FILE), now(BATTLE_FILE));
    for line in [
        "static const u8 gText_Option[]             = _(\"AJUSTES\");\n",
        "    [MENUITEM_TEXTSPEED]   = COMPOUND_STRING(\"TEXTO\"),\n",
        "gText_BattleSceneOn[]   = _(\"{COLOR GREEN}{SHADOW LIGHT_GREEN}Sí\");\n",
    ] {
        assert!(o.contains(line), "{line}");
    }
    assert_eq!(o.lines().zip(options.lines()).filter(|(a, b)| a != b).count(), 3);
    assert!(b.starts_with("const u8 gText_BattleMenu[] = _(\"HIT{CLEAR_TO 56}Zurrón\\nPETS{CLEAR_TO 56}Correr\");\n"));
    assert!(b.contains("_(\"SPHERE{CLEAR_TO 56}Dulce\\nCREEP{CLEAR_TO 56}LEAVE\");\n"));
    assert_eq!(b.lines().last(), battle.lines().last());
    // The game's own are still the ones shown next to the person's.
    assert_eq!(view(&HOST, &p).unwrap().words, v.words);

    sync(&HOST, &p, &save(&HOST, &p, &Menus::default()).unwrap()).unwrap();
    assert_eq!((now(OPTIONS_FILE), now(BATTLE_FILE)), (options.clone(), battle));

    // A menu made another way is left out whole, and the others stay.
    std::fs::write(dir.join(OPTIONS_FILE), options.replace("gText_SoundMono", "gText_Else")).unwrap();
    let v = view(&HOST, &p).unwrap();
    assert!(v.available && word(&v, "battle_bag").is_some());
    assert!(!v.words.iter().any(|w| ["lines", "answers"].contains(&w.group)));
    assert_eq!(save(&HOST, &p, &with(&[("opt_title", "HOLA")])).unwrap_err().code, "menus_missing");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn words_that_run_into_each_other_are_refused() {
    let (dir, p) = fixture("tight");
    // Every letter is six pixels wide here: a line of three has room for fourteen, and one of two for as many.
    let code = |words: &[(&str, &str)]| save(&HOST, &p, &with(words)).err().map(|e| (e.code, e.detail));
    let three = |mid: &str| code(&[("opt_slow", "Despa"), ("opt_mid", mid), ("opt_fast", "Prisa")]);
    assert_eq!(three("Pase"), None);
    assert_eq!(three("Paseo").unwrap(), ("menus_line_tight", "opt_slow: 90/84".to_string()));
    // Against the game's own word too, but not where the person has said nothing.
    assert_eq!(code(&[("opt_stereo", "Estéreos")]), None);
    assert_eq!(code(&[("opt_stereo", "Estéreos"), ("opt_mono", "Mónooo")]), None);
    assert_eq!(code(&[("opt_stereo", "Estéreos"), ("opt_mono", "Mónoooo")]).unwrap().0, "menus_line_tight");
    // The code makes room for nine letters.
    assert_eq!(code(&[("opt_set", "Quédateaq")]), None);
    assert_eq!(code(&[("opt_set", "Quédateaqu")]).unwrap(), ("menus_word_letters", "opt_set: 10/9".to_string()));
    assert_eq!(code(&[("battle_bag", "Mochil")]), None);
    assert_eq!(code(&[("battle_bag", "Mochila")]).unwrap().0, "menus_word_wide");
    assert_eq!(code(&[("battle_fight", "Mochilas")]), None);
    assert_eq!(code(&[("opt_frame", "MARCODEVENTANAS")]), None);
    assert_eq!(code(&[("opt_frame", "MARCODEVENTANASS")]).unwrap().0, "menus_word_wide");
    // The interface is told of all of them at once, with the words each is about.
    let all = check(&HOST, &p, &with(&[("opt_mono", "Mónoooo"), ("opt_stereo", "Estéreos"), ("bag", "A{")])).unwrap();
    let said: Vec<_> = all.iter().map(|i| (i.code, i.words.clone(), i.sign)).collect();
    assert_eq!(
        said,
        [("menus_word_bad", vec!["bag"], Some('{')), ("menus_line_tight", vec!["opt_mono", "opt_stereo"], None)]
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn what_nobody_rewrites_follows_the_words_of_the_world() {
    let (dir, p) = fixture("world");
    std::fs::write(dir.join(words::LIST), "# sentido\nSACK\tPOUCH\nBAG\tPOUCH\n{POKEBLOCK}\tCANDY\n").unwrap();
    let v = view(&HOST, &p).unwrap();
    let said = |id: &str| v.words.iter().find(|w| w.id == id).unwrap().said.clone();
    assert_eq!((said("battle_bag").as_deref(), said("bag").as_deref()), (Some("POUCH"), Some("POUCH")));
    assert_eq!((said("safari_block").as_deref(), said("battle_run")), (Some("CANDY"), None));
    // And the preview shows it: «POUCH» has a letter more than «SACK», and only the «A» is drawn in this sheet.
    let drawn = |menus: &Menus| picture(&preview(&HOST, &p, menus, Which::Pause).unwrap());
    let ink = |pic: &cover::Picture| count(pic, 184..232, 0..160, [98, 98, 98]);
    let (told, typed) = (ink(&drawn(&Menus::default())), ink(&drawn(&with(&[("bag", "AAAA")]))));
    assert_eq!(typed, told + 4);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_picture_changes_its_colours_and_nothing_else() {
    let mut png = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut png, 8, 8);
        enc.set_color(png::ColorType::Indexed);
        enc.set_depth(png::BitDepth::Four);
        enc.set_palette((0..48).collect::<Vec<u8>>());
        enc.write_header().unwrap().write_image_data(&[0x12; 32]).unwrap();
    }
    let mut list = tones::read(&png, "a.png").unwrap();
    assert_eq!((list.len(), list[1]), (16, [3, 4, 5]));
    assert_eq!(tones::written(&png, "a.png", &list).unwrap(), png);
    list[2] = [200, 100, 0];
    let other = tones::written(&png, "a.png", &list).unwrap();
    let (was, is) = (cover::read_indexed(&png, "a").unwrap(), cover::read_indexed(&other, "a").unwrap());
    assert_eq!((is.px == was.px, is.colours == list, other.len()), (true, true, png.len()));
    assert_eq!(tones::written(&png, "a.png", &list[1..]).unwrap_err().code, "menus_file");
    assert_eq!(tones::read(b"\x89PNG\r\n\x1a\n\xff\xff\xff\xffPLTE", "a.png").unwrap_err().code, "menus_file");
}

#[test]
fn a_colour_turns_without_getting_lighter_or_darker() {
    let blue = [115, 197, 255];
    for picked in ["#c53129", "#5aac6a", "#deb431", "#6a4a94"] {
        let picked = listed(colour(picked).unwrap());
        let turn = tones::Turn::towards(picked, blue);
        let (was, is) = (tones::seen(blue), tones::seen(turn.of(blue)));
        assert!((was.0 - is.0).abs() < 0.03, "{picked:?}: {was:?} {is:?}");
        let apart = (is.2 - tones::seen(picked).2 + 180.0).rem_euclid(360.0) - 180.0;
        assert!(apart.abs() < 12.0, "{picked:?}: {apart}");
        // Greys, black and white stay.
        for grey in [[0, 0, 0], [255, 255, 255], [98, 98, 98]] {
            assert_eq!(turn.of(grey), grey);
        }
    }
    // A grey makes greys.
    let grey = tones::Turn::towards(listed(colour("#313131").unwrap()), blue).of(blue);
    assert!(tones::seen(grey).1 < 0.02, "{grey:?}");
}

#[test]
fn the_options_screen_takes_the_colour_picked() {
    let (dir, p) = fixture("tint");
    let now = |rel: &str| std::fs::read(dir.join(rel)).unwrap();
    let (code, list) = (now(OPTIONS_FILE), now(tones::OPTIONS_TEXT));
    let v = view(&HOST, &p).unwrap();
    // This made-up engine has no more screens than this one.
    assert_eq!(v.rooms, [Tinted { id: Room::Options, colour: "#8b94ff".into() }]);
    assert_eq!(save(&HOST, &p, &tinted(&[Room::Options], "#8b94ff")).unwrap(), Menus::default());
    assert_eq!(save(&HOST, &p, &tinted(&[Room::Bag], "#c53129")).unwrap_err().code, "menus_missing");
    assert_eq!(save(&HOST, &p, &tinted(&[Room::Options], "rojo")).unwrap_err().code, "menus_bad");

    let mine = save(&HOST, &p, &tinted(&[Room::Options], "#c63029")).unwrap();
    assert_eq!(mine.tints[&Room::Options], "#c53129");
    assert!(std::fs::read_to_string(dir.join(FILE)).unwrap().contains("\"options\": \"#c53129\""));
    sync(&HOST, &p, &mine).unwrap();
    assert!(String::from_utf8(now(OPTIONS_FILE)).unwrap().contains("sOptionMenuBg_Pal[] = {RGB(24, 6, 5)};"));
    let (was, is) = (tones::read(&list, "").unwrap(), tones::read(&now(tones::OPTIONS_TEXT), "").unwrap());
    let changed: Vec<usize> = (0..16).filter(|&i| was[i] != is[i]).collect();
    // The letters of the names; the answers, chosen or not, keep theirs.
    assert_eq!(changed, [2, 3]);
    let pic = picture(&preview(&HOST, &p, &mine, Which::Options).unwrap());
    assert_eq!(pic.px[SCREEN_WIDTH * 159], [197, 49, 41, 255]);
    assert_eq!(view(&HOST, &p).unwrap().rooms, v.rooms);

    // Another colour starts from the game's own, not from the last one.
    let green = save(&HOST, &p, &tinted(&[Room::Options], "#5aac6a")).unwrap();
    sync(&HOST, &p, &green).unwrap();
    let after = now(tones::OPTIONS_TEXT);
    sync(&HOST, &p, &Menus::default()).unwrap();
    assert_eq!((now(OPTIONS_FILE), now(tones::OPTIONS_TEXT)), (code, list));
    sync(&HOST, &p, &green).unwrap();
    assert_eq!(now(tones::OPTIONS_TEXT), after);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// What is saved for a menu that cannot be seen today is not lost with what is saved for the others.
#[test]
fn the_words_of_a_menu_that_is_not_there_stay() {
    let (dir, p) = fixture("not-there");
    let mine = [("battle_bag", "Zurrón"), ("safari_block", "Cubo"), ("opt_title", "AJUSTES")];
    sync(&HOST, &p, &save(&HOST, &p, &with(&mine)).unwrap()).unwrap();
    let path = dir.join(BATTLE_FILE);
    let game = std::fs::read_to_string(&path).unwrap();
    let kept = || std::fs::read(dir.join(FILE)).unwrap();
    let before = kept();

    // A file that cannot be read is said, and nothing is saved meanwhile: `ó` as other programs write it.
    std::fs::write(&path, [game.as_bytes(), b"// \xF3\n"].concat()).unwrap();
    assert_eq!(view(&HOST, &p).unwrap_err().code, "menus_file");
    assert_eq!(save(&HOST, &p, &with(&[("opt_title", "HOLA")])).unwrap_err().code, "menus_file");
    assert_eq!(kept(), before);

    // One made another way has no menu to ask about, and the game is made all the same.
    std::fs::write(&path, game.replace("{CLEAR_TO 56}", "{CLEAR_TO 48}")).unwrap();
    std::fs::remove_file(dir.join(ORIGINALS)).unwrap();
    assert!(!view(&HOST, &p).unwrap().words.iter().any(|w| ["battle", "safari"].contains(&w.group)));
    let mine = [("battle_bag", "Zurrón"), ("safari_block", "Cubo"), ("opt_title", "HOLA")];
    let saved = save(&HOST, &p, &with(&mine)).unwrap();
    assert_eq!(saved, with(&mine));
    sync(&HOST, &p, &saved).unwrap();
    // Something new cannot be said where there is no place for it.
    assert_eq!(save(&HOST, &p, &with(&[("battle_bag", "Bolsa")])).unwrap_err().code, "menus_missing");
    std::fs::remove_dir_all(&dir).unwrap();
}

// ---------------------------------------------------------------- with a real engine

struct Trial {
    decomp: PathBuf,
    dir: PathBuf,
    p: Project,
    rels: Vec<String>,
}

impl Trial {
    fn new(tag: &str, game: &str) -> Option<Trial> {
        let decomp = PathBuf::from(std::env::var("FORGE_TEST_DECOMP").ok()?);
        let dir = std::env::temp_dir().join(format!("forge-menus-{tag}-{game}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let fixed = [MAIN_FILE, PAUSE_FILE, OPTIONS_FILE, BATTLE_FILE, BACKDROP, FRAMES_COUNT, SPEEDS, LETTERS];
        let rest = [WINDOW_COLOURS, "charmap.txt", "src/fonts.c", "include/config/pokedex_plus_hgss.h"];
        let mut rels: Vec<String> = fixed
            .into_iter()
            .chain(rest)
            .chain(rooms::BATTLE_ART)
            .chain(ROOMS.into_iter().flat_map(|r| rooms::art(r).iter().copied()))
            .chain(tones::rels(&ROOMS))
            .map(Into::into)
            .collect();
        rels.extend((1..=20).map(|n| format!("{FRAMES}/{n}.png")));
        for rel in &rels {
            std::fs::create_dir_all(dir.join(rel).parent().unwrap()).unwrap();
            std::fs::copy(decomp.join(rel), dir.join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"));
        }
        std::fs::create_dir_all(dir.join("forge")).unwrap();
        // Some names come with the language the project started from, and the manifest is what tells it.
        let spanish = text(&dir, OPTIONS_FILE).contains("Lento");
        let repo = if spanish { crate::project::SPANISH_REPO } else { "" };
        let engine = format!("{{\"repo\":\"{repo}\",\"tag\":\"\"}}");
        let manifest = format!("{{\"format\":1,\"name\":\"Prueba\",\"game\":\"{game}\",\"engine\":{engine}}}");
        std::fs::write(dir.join(crate::project::MANIFEST), manifest).unwrap();
        let p = crate::project::open(&HOST, &dir.to_string_lossy()).unwrap();
        Some(Trial { decomp, dir, p, rels })
    }

    fn now(&self, rel: &str) -> Vec<u8> {
        std::fs::read(self.dir.join(rel)).unwrap()
    }

    fn before(&self, rel: &str) -> Vec<u8> {
        std::fs::read(self.decomp.join(rel)).unwrap()
    }

    fn changed(&self) -> Vec<&str> {
        self.rels.iter().filter(|rel| self.now(rel) != self.before(rel)).map(|r| r.as_str()).collect()
    }

    fn done(self) {
        std::fs::remove_dir_all(&self.dir).unwrap();
    }
}

/// The same picture with a square drawn over, as a drawing program leaves it: written again whole.
fn redrawn(png: &[u8]) -> Vec<u8> {
    let was = cover::read_indexed(png, "").unwrap();
    let mut px = was.px.clone();
    (0..8).flat_map(|y| (0..8).map(move |x| y * was.w + x)).for_each(|i| px[i] ^= 1);
    let mut out = Vec::new();
    let mut enc = png::Encoder::new(&mut out, was.w as u32, (px.len() / was.w) as u32);
    enc.set_color(png::ColorType::Indexed);
    enc.set_depth(png::BitDepth::Eight);
    enc.set_palette(was.colours.concat());
    enc.write_header().unwrap().write_image_data(&px).unwrap();
    out
}

fn text(root: &Path, rel: &str) -> String {
    std::fs::read_to_string(root.join(rel)).unwrap()
}

/// With `FORGE_TEST_DECOMP`: the words of the options screen and of the battles, in both games.
#[test]
fn real_words_of_the_options_and_the_battles() {
    for game in ["emerald", "firered"] {
        let Some(t) = Trial::new("words", game) else { return };
        let v = view(&HOST, &t.p).unwrap();
        let of_game = wording::of(t.p.manifest.game).count();
        assert_eq!(v.words.len(), of_game);
        // The places and the limits are the ones of the engine's code.
        let code = text(&t.decomp, OPTIONS_FILE);
        for line in [
            "        .tilemapLeft = 2,\n        .tilemapTop = 1,\n        .width = 26,\n        .height = 2,",
            "        .tilemapLeft = 2,\n        .tilemapTop = 5,\n        .width = 26,\n        .height = 14,",
            "        SetGpuReg(REG_OFFSET_BLDY, 4);",
            "    SetGpuReg(REG_OFFSET_WIN0V, WIN_RANGE(index * 16 + 40, index * 16 + 56));",
            "    u8 dst[16];\n    u16 i;\n\n    for (i = 0; *text != EOS && i < ARRAY_COUNT(dst) - 1; i++)",
            "    DrawOptionMenuChoice(gText_TextSpeedSlow, 104, YPOS_TEXTSPEED, styles[0]);",
            "    xMid = (widthSlow - widthMid - widthFast) / 2 + 104;",
            "    DrawOptionMenuChoice(gText_TextSpeedFast, GetStringRightAlignXOffset(FONT_NORMAL, gText_TextSpeedFast, 198), YPOS_TEXTSPEED, styles[2]);",
            "    DrawOptionMenuChoice(gText_FrameType, 104, YPOS_FRAMETYPE, 0);\n    DrawOptionMenuChoice(text, 128, YPOS_FRAMETYPE, 1);",
            "        AddTextPrinterParameterized(WIN_OPTIONS, FONT_NORMAL, sOptionMenuItemsNames[i], 8, (i * 16) + 1, TEXT_SKIP_DRAW, NULL);",
        ] {
            assert!(code.contains(line), "{line}");
        }
        let message = text(&t.decomp, BATTLE_FILE);
        let window = "    [B_WIN_ACTION_MENU] = {\n        .fillValue = PIXEL_FILL(0xE),\n        .fontId = FONT_NORMAL,\n        .x = 0,\n        .y = 1,";
        assert!(message.contains(window));
        // Everything the game says fits by itself; its own lines may not, and that is not the person's to mend.
        let font = Font::load(&HOST, &t.p.root).unwrap();
        for w in &v.words {
            let d = wording::of(t.p.manifest.game).find(|d| d.id == w.id).unwrap();
            // The name of the sweets is written with narrower signs than its letters: see further down.
            assert!(font.measure(&w.game) <= d.width || w.id == "safari_block", "{}: {}", w.id, w.game);
        }
        // What is offered instead of what reads badly fits, all together and one by one.
        let better: Vec<(&str, &str)> = v.words.iter().filter_map(|w| w.better.map(|b| (w.id, b))).collect();
        let spanish = v.words.iter().any(|w| w.game == "Lento");
        assert_eq!(
            better.len(),
            if !spanish {
                0
            } else if game == "emerald" {
                8
            } else {
                9
            }
        );
        assert_eq!(check(&HOST, &t.p, &with(&better)).unwrap(), []);
        if spanish {
            // The game's own speeds touch each other, so one of them cannot be changed for another as long.
            let long = save(&HOST, &t.p, &with(&[("opt_fast", "Rápido")])).unwrap_err();
            assert_eq!((long.code, long.detail.as_str()), ("menus_line_tight", "opt_slow: 92/84"));
        }

        let near = if game == "emerald" { "safari_near" } else { "safari_rock" };
        let mine = [
            ("opt_title", "Ajustes"),
            ("opt_speed", "Texto"),
            ("opt_exit", "Volver"),
            ("opt_slow", "Baja"),
            ("opt_mid", "Media"),
            ("opt_fast", "Alta"),
            ("opt_scene_on", "Sí"),
            ("opt_scene_off", "No"),
            ("battle_bag", "Zurrón"),
            ("battle_run", "Correr"),
            (near, "Sigilo"),
        ];
        let kept = save(&HOST, &t.p, &with(&mine)).unwrap();
        assert_eq!(kept.words.len(), mine.len());
        sync(&HOST, &t.p, &kept).unwrap();
        let mut changed = t.changed();
        changed.sort();
        assert_eq!(changed, [BATTLE_FILE, OPTIONS_FILE]);
        let (o, b) = (text(&t.dir, OPTIONS_FILE), text(&t.dir, BATTLE_FILE));
        assert_eq!(o.lines().zip(code.lines()).filter(|(a, b)| a != b).count(), 8);
        assert_eq!(b.lines().zip(message.lines()).filter(|(a, b)| a != b).count(), 2);
        assert!(o.contains("static const u8 gText_BattleSceneOn[]      = _(\"{COLOR GREEN}{SHADOW LIGHT_GREEN}Sí\");"));
        assert!(b.contains("{CLEAR_TO 56}Zurrón\\nPokémon{CLEAR_TO 56}Correr\");"));

        // The game's own word for the sweets is drawn whole, with the five signs the game has for it.
        if game == "emerald" {
            assert!(text(&t.dir, "charmap.txt").contains("\nPOKEBLOCK   = 55 56 57 58 59\n"));
            let letters = Letters::load(&files(&HOST, &t.p.root)).unwrap();
            let wide = letters.width(wording::SIGNS);
            assert!((30..=40).contains(&wide), "{wide}");
            let pic = picture(&preview(&HOST, &t.p, &Menus::default(), Which::Safari).unwrap());
            let last = (0..40).rev().find(|x| pic.px[SCREEN_WIDTH * 130 + 192 + x] != pic.px[SCREEN_WIDTH * 122 + 231]);
            assert!(last.is_some_and(|x| x < wide), "{last:?} {wide}");
        }

        // The previews: «Baja», «Media» and «Alta» where the code puts them, the middle one chosen.
        let list = tones::lists(|rel| files(&HOST, &t.p.root).original(rel), Room::Options, None).unwrap();
        let list = &list[tones::OPTIONS_TEXT];
        let pic = picture(&preview(&HOST, &t.p, &kept, Which::Options).unwrap());
        assert_eq!(pic.px[0], [139, 148, 255, 255]);
        let row = 41..56;
        assert!(count(&pic, 16 + 104..16 + 130, row.clone(), list[6]) > 20);
        assert!(count(&pic, 16 + 131..16 + 170, row.clone(), list[4]) > 20);
        assert!(count(&pic, 16 + 170..16 + 198, row.clone(), list[6]) > 15);
        assert_eq!(count(&pic, 16 + 199..16 + 208, row, list[1]), 9 * 15);
        // The other lines are darker.
        assert!(count(&pic, 16..224, 56..150, list[1]) == 0);
        let orders = |menus: &Menus, which| picture(&preview(&HOST, &t.p, menus, which).unwrap());
        for which in [Which::Battle, Which::Safari] {
            let (mine, own) = (orders(&kept, which), orders(&Menus::default(), which));
            assert_eq!((mine.px[0][3], mine.px[SCREEN_WIDTH * 159 + 5][3]), (0, 255));
            assert!(mine.px != own.px, "{which:?}");
            // The first line of the first column says the same in both.
            let same =
                (120..136).flat_map(|y| (136..184).map(move |x| y * SCREEN_WIDTH + x)).all(|i| mine.px[i] == own.px[i]);
            assert!(same, "{which:?}");
        }

        sync(&HOST, &t.p, &save(&HOST, &t.p, &Menus::default()).unwrap()).unwrap();
        assert_eq!(t.changed(), Vec::<&str>::new());
        t.done();
    }
}

/// With `FORGE_TEST_DECOMP`: every screen takes a colour, only in its lists, and gives the game's back.
#[test]
fn real_screens_change_their_colours() {
    for game in ["emerald", "firered"] {
        let Some(t) = Trial::new("tones", game) else { return };
        let v = view(&HOST, &t.p).unwrap();
        assert_eq!(v.rooms.iter().map(|r| r.id).collect::<Vec<_>>(), ROOMS);
        assert_eq!(v.rooms[0].colour, "#8b94ff");
        let own = screens(&HOST, &t.p, &Menus::default(), None).unwrap();
        assert_eq!(own.iter().map(|s| s.pictures.len()).collect::<Vec<_>>(), [1, 1, 3, 2, 1, 3, 1, 1]);

        for one in ROOMS {
            let mine = save(&HOST, &t.p, &tinted(&[one], "#c53129")).unwrap();
            sync(&HOST, &t.p, &mine).unwrap();
            // Only the lists of that screen, and the code of the options'.
            let mut mine_only = tones::rels(&[one]);
            mine_only.extend((one == Room::Options).then_some(OPTIONS_FILE));
            let changed = t.changed();
            assert!(changed.len() == mine_only.len() && changed.iter().all(|r| mine_only.contains(r)), "{changed:?}");
            // Its pictures change and the others' do not.
            let now = screens(&HOST, &t.p, &mine, None).unwrap();
            for (a, b) in own.iter().zip(&now) {
                assert_eq!(a.pictures.iter().zip(&b.pictures).any(|(a, b)| a == b), a.id != one, "{:?}", a.id);
            }
            assert_eq!(screens(&HOST, &t.p, &mine, Some(&[one])).unwrap().len(), 1);
            // What is drawn before saving is what is drawn after it.
            for rel in tones::rels(&[one]) {
                let (was, is) = (t.before(rel), t.now(rel));
                let lists = (tones::read(&was, rel).unwrap(), tones::read(&is, rel).unwrap());
                assert_eq!(lists.0.len(), lists.1.len());
                assert!(lists.0 != lists.1, "{rel}");
                // As light as it was, so what was read is still read.
                for (a, b) in lists.0.iter().zip(&lists.1) {
                    let light = tones::seen(*a).0 - tones::seen(*b).0;
                    assert!(light.abs() < 0.05, "{rel}: {a:?} {b:?}");
                }
                if rel.ends_with(".png") {
                    let (was, is) = (cover::read_tiles(&was, rel).unwrap(), cover::read_tiles(&is, rel).unwrap());
                    assert!(was.px == is.px, "{rel}");
                }
            }
            sync(&HOST, &t.p, &save(&HOST, &t.p, &Menus::default()).unwrap()).unwrap();
            assert_eq!(t.changed(), Vec::<&str>::new());
        }

        // All at once, with what means something as it was.
        let mine = save(&HOST, &t.p, &tinted(&ROOMS, "#5aac6a")).unwrap();
        sync(&HOST, &t.p, &mine).unwrap();
        let same = |rel: &str, rows: Range<usize>, places: &[usize]| {
            let (was, is) = (tones::read(&t.before(rel), rel).unwrap(), tones::read(&t.now(rel), rel).unwrap());
            rows.flat_map(|r| places.iter().map(move |p| r * 16 + p)).all(|i| was[i] == is[i])
        };
        // Health, sexes and letters of the team; the shiny ones and the letters of a Pokémon's pages.
        assert!(same(tones::PARTY, 3..11, &[2, 3, 9, 10, 11, 12, 14, 15]));
        assert!(same(tones::SUMMARY, 5..8, &(0..16).collect::<Vec<_>>()));
        // The word for the money.
        assert!(same(tones::SHOP, 0..1, &[6, 12, 13, 14]));
        // The keys of the board and the page behind them are one colour, in every page.
        let of = |rel: &str| tones::read(&t.now(rel), rel).unwrap();
        for (page, key) in [(tones::NAMING_UPPER, 13), (tones::NAMING_LOWER, 14), (tones::NAMING_OTHERS, 15)] {
            assert_eq!(of(page)[13], of("graphics/naming_screen/keyboard.pal")[key], "{page}");
        }
        // The two rows of the bag share a colour.
        for bag in [tones::BAG_BOY, tones::BAG_GIRL] {
            let (was, is) = (tones::read(&t.before(bag), bag).unwrap(), of(bag));
            for (a, b) in (0..16).flat_map(|a| (16..32).map(move |b| (a, b))).filter(|&(a, b)| was[a] == was[b]) {
                assert!(is[a] == is[b] || ![10, 12, 13].contains(&(b - 16)), "{bag} {a} {b}");
            }
        }
        // The two shades of a fainted one's box go the same way, though their orange is the opposite of the blue of the
        // others.
        let team = of(tones::PARTY);
        let tint = |place: usize| tones::seen(team[5 * 16 + place]).2;
        assert!(tones::around(tint(5), tint(4)).abs() < 40.0, "{} {}", tint(5), tint(4));
        for rel in tones::rels(&ROOMS) {
            assert_eq!(std::fs::read(t.dir.join(KEPT).join(rel)).unwrap(), t.before(rel));
        }
        sync(&HOST, &t.p, &save(&HOST, &t.p, &Menus::default()).unwrap()).unwrap();
        assert_eq!(t.changed(), Vec::<&str>::new());

        // What the person draws on one of the pictures with another program is there with any colour, and stays when
        // the game's own colours come back.
        let red = save(&HOST, &t.p, &tinted(&[Room::Party, Room::Shop], "#c53129")).unwrap();
        sync(&HOST, &t.p, &red).unwrap();
        let drawn = redrawn(&t.now(tones::PARTY));
        std::fs::write(t.dir.join(tones::PARTY), &drawn).unwrap();
        let points = |png: &[u8]| cover::read_indexed(png, "").unwrap().px;
        assert!(points(&drawn) != points(&t.before(tones::PARTY)));
        sync(&HOST, &t.p, &red).unwrap();
        assert_eq!(t.now(tones::PARTY), drawn);
        sync(&HOST, &t.p, &save(&HOST, &t.p, &tinted(&[Room::Party], "#5aac6a")).unwrap()).unwrap();
        assert!(points(&t.now(tones::PARTY)) == points(&drawn) && t.now(tones::PARTY) != drawn);
        sync(&HOST, &t.p, &save(&HOST, &t.p, &Menus::default()).unwrap()).unwrap();
        assert_eq!(t.changed(), [tones::PARTY]);
        let lists = [t.now(tones::PARTY), t.before(tones::PARTY)].map(|b| tones::read(&b, tones::PARTY).unwrap());
        assert!(points(&t.now(tones::PARTY)) == points(&drawn) && lists[0] == lists[1]);
        std::fs::write(t.dir.join(tones::PARTY), t.before(tones::PARTY)).unwrap();

        // Also when that program keeps another number of colours: all there can be, or up to the last one used. A
        // colour of the person's in a place that is not the screen's stays.
        for (rel, room) in [(tones::PARTY, Room::Party), (tones::SUMMARY, Room::Summary), (tones::SHOP, Room::Shop)] {
            let own = tones::read(&t.before(rel), rel).unwrap();
            for wanted in [256, own.len() - 1] {
                sync(&HOST, &t.p, &save(&HOST, &t.p, &tinted(&[room], "#c53129")).unwrap()).unwrap();
                let drawn = redrawn(&t.now(rel));
                let mut list = tones::read(&drawn, rel).unwrap();
                let free = own.len() - 2;
                list.resize(wanted, [8, 16, 24]);
                if rel == tones::SUMMARY {
                    list[free] = [0, 255, 0];
                }
                let most = 1 << drawn[24];
                list.truncate(most);
                let drawn = tones::listed_as(&drawn, tones::inner_list(&drawn).unwrap(), &list);
                std::fs::write(t.dir.join(rel), &drawn).unwrap();
                sync(&HOST, &t.p, &save(&HOST, &t.p, &tinted(&[room], "#5aac6a")).unwrap()).unwrap();
                let green = tones::read(&t.now(rel), rel).unwrap();
                assert!(points(&t.now(rel)) == points(&drawn) && green[..own.len()] != own[..], "{rel} {wanted}");
                sync(&HOST, &t.p, &save(&HOST, &t.p, &Menus::default()).unwrap()).unwrap();
                assert_eq!(t.changed(), [rel]);
                let mut back = tones::read(&t.now(rel), rel).unwrap();
                assert_eq!(back.len(), wanted.min(most).max(own.len()));
                if rel == tones::SUMMARY {
                    assert_eq!(std::mem::replace(&mut back[free], own[free]), [0, 255, 0]);
                }
                assert!(points(&t.now(rel)) == points(&drawn) && back[..own.len()] == own[..], "{rel} {wanted}");
                std::fs::write(t.dir.join(rel), t.before(rel)).unwrap();
            }
        }
        // One with no list has no colours to change: it is there as it was drawn, and the rest of the menus go on.
        let red = save(&HOST, &t.p, &tinted(&[Room::Party, Room::Shop], "#c53129")).unwrap();
        sync(&HOST, &t.p, &red).unwrap();
        let mut plain = t.now(tones::PARTY);
        plain[25] = 2;
        std::fs::write(t.dir.join(tones::PARTY), &plain).unwrap();
        for _ in 0..2 {
            sync(&HOST, &t.p, &red).unwrap();
            assert!(t.now(tones::PARTY) == plain && t.now(tones::SHOP) != t.before(tones::SHOP));
        }
        sync(&HOST, &t.p, &save(&HOST, &t.p, &Menus::default()).unwrap()).unwrap();
        assert!(t.now(tones::PARTY) == plain && t.changed() == [tones::PARTY]);
        // With no colour picked it is the person's file, also when it has a list again: whatever its colours are.
        plain[25] = 3;
        std::fs::write(t.dir.join(tones::PARTY), &plain).unwrap();
        sync(&HOST, &t.p, &Menus::default()).unwrap();
        assert!(t.now(tones::PARTY) == plain && t.changed() == [tones::PARTY]);
        std::fs::write(t.dir.join(tones::PARTY), t.before(tones::PARTY)).unwrap();

        // One that is empty, or cut in the middle, is made again.
        for cut in [0, 300] {
            sync(&HOST, &t.p, &save(&HOST, &t.p, &red).unwrap()).unwrap();
            let there = t.now(tones::PARTY);
            std::fs::write(t.dir.join(tones::PARTY), &there[..cut]).unwrap();
            sync(&HOST, &t.p, &red).unwrap();
            assert!(t.now(tones::PARTY) == there, "{cut}");
            sync(&HOST, &t.p, &save(&HOST, &t.p, &Menus::default()).unwrap()).unwrap();
            assert_eq!(t.changed(), Vec::<&str>::new());
        }

        // A white and a free black of the ones Forge never changes are the person's to change too.
        sync(&HOST, &t.p, &save(&HOST, &t.p, &tinted(&[Room::Summary], "#c53129")).unwrap()).unwrap();
        let theirs = [(2, [255, 240, 190]), (74, [255, 140, 0])];
        let mut list = tones::read(&t.now(tones::SUMMARY), tones::SUMMARY).unwrap();
        let own = tones::read(&t.before(tones::SUMMARY), tones::SUMMARY).unwrap();
        for (at, colour) in theirs {
            assert_eq!(list[at], own[at]);
            list[at] = colour;
        }
        let drawn = tones::written(&t.now(tones::SUMMARY), tones::SUMMARY, &list).unwrap();
        std::fs::write(t.dir.join(tones::SUMMARY), &drawn).unwrap();
        for tints in [tinted(&[Room::Summary], "#c53129"), tinted(&[Room::Summary], "#5aac6a"), Menus::default()] {
            sync(&HOST, &t.p, &save(&HOST, &t.p, &tints).unwrap()).unwrap();
            let now = tones::read(&t.now(tones::SUMMARY), tones::SUMMARY).unwrap();
            assert!(theirs.iter().all(|(at, colour)| now[*at] == *colour));
            let same = (0..own.len()).filter(|at| now[*at] == own[*at]).count();
            assert_eq!(same == own.len() - theirs.len(), tints == Menus::default());
        }
        std::fs::write(t.dir.join(tones::SUMMARY), t.before(tones::SUMMARY)).unwrap();

        // With the other Pokédex of the engine, there is nothing to say about this one's colours. The one it had stays
        // aside, and the rest of the menus can be saved.
        let all = save(&HOST, &t.p, &tinted(&ROOMS, "#5aac6a")).unwrap();
        sync(&HOST, &t.p, &all).unwrap();
        let other = "#define POKEDEX_PLUS_HGSS                   TRUE\n";
        std::fs::write(t.dir.join("include/config/pokedex_plus_hgss.h"), other).unwrap();
        assert!(!view(&HOST, &t.p).unwrap().rooms.iter().any(|r| r.id == Room::Pokedex));
        let more = Menus { words: with(&[("exit", "Fuera")]).words, ..all.clone() };
        assert_eq!(save(&HOST, &t.p, &more).unwrap().tints, all.tints);
        sync(&HOST, &t.p, &more).unwrap();
        assert_eq!((t.now(tones::DEX), t.now(tones::DEX_WHOLE)), (t.before(tones::DEX), t.before(tones::DEX_WHOLE)));
        let other = Menus { tints: tinted(&[Room::Pokedex], "#c53129").tints, ..Default::default() };
        assert_eq!(save(&HOST, &t.p, &other).unwrap_err().code, "menus_missing");
        t.done();
    }
}

#[test]
fn every_word_has_its_place() {
    // No two words of a game share an id, and each group is one the interface knows.
    for game in [Game::Emerald, Game::Firered] {
        let mut ids: Vec<&str> = wording::of(game).map(|d| d.id).collect();
        let all = ids.len();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), all);
    }
    let groups = ["main", "saved", "pause", "lines", "answers", "battle", "safari"];
    assert!(WORDS.iter().all(|d| groups.contains(&d.group) && !d.at.is_empty()));
}
