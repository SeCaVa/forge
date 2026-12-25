use super::*;
use crate::drawings::tests::everything;
use std::path::PathBuf;
use std::process::Command;

const NAMES: &str = "#include \"global.h\"\n\nconst struct TrainerClass gTrainerClasses[TRAINER_CLASS_COUNT] =\n{\n    [TRAINER_CLASS_WALKER] = { _(\"WALKER\"), 10 },\n    [TRAINER_CLASS_LEADER] = { _(\"LEADER\") },\n};\n\n\
    static void HandleEndTurn_BattleWon(void);\n\nstatic void HandleEndTurn_BattleWon(void)\n{\n    if (gBattleMode)\n    {\n        switch (GetTrainerClassFromId(TRAINER_BATTLE_PARAM.opponentA))\n        {\n        case TRAINER_CLASS_LEADER:\n            PlayBGM(2);\n            break;\n        default:\n            PlayBGM(1);\n        }\n    }\n}\n";
const TUNES: &str = "#include \"global.h\"\n\nextern int gWho;\n\nu16 GetBattleBGM(void)\n{\n    if (gBattleMode)\n    {\n        enum TrainerClassID trainerClass;\n\n        trainerClass = GetTrainerClassFromId(TRAINER_BATTLE_PARAM.opponentA);\n\n        switch (trainerClass)\n        {\n        case TRAINER_CLASS_LEADER:\n            return 20;\n        default:\n            return 10;\n        }\n    }\n    return 0;\n}\n";
const KINDS: &str =
    "enum TrainerClassID\n{\n    TRAINER_CLASS_WALKER,\n    TRAINER_CLASS_LEADER,\n\n    TRAINER_CLASS_COUNT,\n};\n";

fn project(tag: &str) -> (PathBuf, String) {
    let dir = std::env::temp_dir().join(format!("forge-clases-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let letters: String = ('a'..='z')
        .chain('A'..='Z')
        .chain("áéíóúñ ".chars())
        .enumerate()
        .fold(String::new(), |s, (n, c)| s + &format!("'{c}' = {n:02X}\n"));
    let widths = format!("gFontNormalLatinGlyphWidths[] = {{{}}};", vec!["6"; 100].join(","));
    for (rel, text) in [
        (CLASSES, NAMES),
        (MUSIC, TUNES),
        (LIST, KINDS),
        ("charmap.txt", letters.as_str()),
        ("src/fonts.c", widths.as_str()),
        ("data/maps/Bosque/map.json", "{\"id\": \"MAP_BOSQUE\"}"),
        ("data/maps/map_groups.json", "{\"group_order\": [\"g\"], \"g\": [\"Bosque\"]}"),
    ] {
        std::fs::create_dir_all(dir.join(rel).parent().unwrap()).unwrap();
        std::fs::write(dir.join(rel), text).unwrap();
    }
    let root = dir.to_string_lossy().into_owned();
    (dir, root)
}

fn new(name: &str, money: Money, like: Option<&str>) -> Class {
    Class { name: name.into(), money, like: like.map(str::to_string), ..Class::default() }
}

#[test]
fn they_come_and_go() {
    let (dir, root) = project("vuelta");
    let host = Host::Native;
    let before = everything(&dir);
    let refused = |c: Class| save(&host, &root, c).unwrap_err().code;
    assert_eq!(refused(new("  ", Money::Little, None)), "class_name_empty");
    assert_eq!(refused(new("Farolero Mayor", Money::Little, None)), "class_name_long");
    assert_eq!(refused(new("Faro♥", Money::Little, None)), "class_letter");
    assert_eq!(refused(new("Farolero", Money::Little, Some("TRAINER_CLASS_NOBODY"))), "class_like");
    assert_eq!(refused(Class { id: format!("{PREFIX}X"), ..new("Farolero", Money::Little, None) }), "class_file");
    assert_eq!(everything(&dir), before);

    let one = save(&host, &root, new(" Farolero ", Money::Much, None)).unwrap();
    assert_eq!((one.id.as_str(), one.name.as_str()), ("TRAINER_CLASS_FORGE_FAROLERO", "Farolero"));
    let read = |rel: &str| std::fs::read_to_string(dir.join(rel)).unwrap();
    assert!(read(CLASSES).contains("    [TRAINER_CLASS_FORGE_FAROLERO] = { _(\"Farolero\"), 25 },\n"));
    // With the music of anybody, nothing else changes.
    assert!(!dir.join(CODE).exists() && read(MUSIC) == TUNES);
    let two = save(&host, &root, new("Farolero", Money::Little, Some("TRAINER_CLASS_LEADER"))).unwrap();
    assert_eq!(two.id, "TRAINER_CLASS_FORGE_FAROLERO_2");
    let kept = everything(&dir);
    sync(&host, &root).unwrap();
    assert_eq!(everything(&dir), kept, "preparar otra vez no cambia nada");
    let v = view(&host, &root).unwrap();
    assert!(v.available && v.room == ROOM - 2 && v.classes[1].class == two);

    save(&host, &root, Class { like: None, ..two.clone() }).unwrap();
    assert!(!dir.join(CODE).exists() && read(MUSIC) == TUNES);
    // The one somebody is of stays.
    let map = "{\"id\": \"MAP_BOSQUE\", \"object_events\": [{\"nota\": \"TRAINER_CLASS_FORGE_FAROLERO\"}]}";
    std::fs::write(dir.join("data/maps/Bosque/map.json"), map).unwrap();
    assert_eq!(remove(&host, &root, &one.id).unwrap_err().code, "class_used");
    std::fs::write(dir.join("data/maps/Bosque/map.json"), "{\"id\": \"MAP_BOSQUE\"}").unwrap();
    remove(&host, &root, &one.id).unwrap();
    remove(&host, &root, &two.id).unwrap();
    assert_eq!(everything(&dir), before);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// With the real compiler and a toy of the engine: each one has the name, the money and the music it was given.
#[test]
fn the_code_gives_the_music_of_the_other_one() {
    let (dir, root) = project("c");
    let host = Host::Native;
    save(&host, &root, new("Farolero", Money::Normal, Some("TRAINER_CLASS_LEADER"))).unwrap();
    save(&host, &root, new("Barquera", Money::Little, None)).unwrap();
    let global = "#ifndef G\n#define G\n#include <stdio.h>\ntypedef unsigned short u16; typedef unsigned char u8;\n#include \"include/constants/trainers.h\"\n#define _(x) x\n\
        struct TrainerClass { u8 name[13]; u8 money; u16 ball; };\nextern int gBattleMode, gWho, gPlayed;\nstruct P { int opponentA; }; extern struct P TRAINER_BATTLE_PARAM;\n\
        #define GetTrainerClassFromId(x) ((enum TrainerClassID)(x))\n#define PlayBGM(n) (gPlayed = (n))\nu16 GetBattleBGM(void);\n#endif\n";
    std::fs::write(dir.join("global.h"), global).unwrap();
    std::fs::create_dir_all(dir.join("constants")).unwrap();
    std::fs::write(dir.join("constants/trainers.h"), "").unwrap();
    let main = "#include \"src/battle_main.c\"\nint gBattleMode = 1, gPlayed; struct P TRAINER_BATTLE_PARAM;\nint main(void)\n{\n    int c;\n    for (c = 0; c < TRAINER_CLASS_COUNT; c++)\n    {\n\
        TRAINER_BATTLE_PARAM.opponentA = c;\n        HandleEndTurn_BattleWon();\n        printf(\"%s %d %d %d\\n\", gTrainerClasses[c].name, gTrainerClasses[c].money, GetBattleBGM(), gPlayed);\n    }\n    return 0;\n}\n";
    std::fs::write(dir.join("main.c"), main).unwrap();
    let mut gcc = Command::new("gcc");
    gcc.args(["-std=gnu17", "-Wall", "-Werror", "-I"]).arg(&dir).arg(dir.join("main.c"));
    let said = gcc.arg(dir.join(MUSIC)).arg(dir.join(CODE)).arg("-o").arg(dir.join("clases")).output().unwrap();
    assert!(said.status.success(), "{}", String::from_utf8_lossy(&said.stderr));
    let out = Command::new(dir.join("clases")).output().unwrap();
    let lines = "WALKER 10 10 1\nLEADER 0 20 2\nFarolero 10 20 2\nBarquera 4 10 1\n";
    assert_eq!(String::from_utf8(out.stdout).unwrap(), lines);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// With `FORGE_TEST_DECOMP`: what is put in the real engine goes where it has to, comes out, and the lists of Forge have
/// it first.
#[test]
fn the_real_engine_has_where_to_put_them() {
    let Ok(engine) = std::env::var("FORGE_TEST_DECOMP") else { return };
    let host = Host::Native;
    let f = files(&host, &engine);
    let all = [
        Class { id: format!("{PREFIX}FAROLERO"), ..new("Farolero", Money::Much, Some("TRAINER_CLASS_LEADER")) },
        Class { id: format!("{PREFIX}BARQUERA"), ..new("Barquera", Money::Little, None) },
    ];
    type Put = fn(&str, &[Class]) -> Result<String>;
    for (rel, put, blocks) in [(LIST, in_list as Put, 1), (CLASSES, in_names, 3), (MUSIC, in_music, 2)] {
        let text = f.text(rel).unwrap();
        let new = put(&text, &all).unwrap();
        assert_eq!(new.matches(START).count(), blocks, "{rel}");
        assert_eq!(page::without(&new, START), text, "{rel}");
    }
    // The number of the kind of a trainer is a byte, and the name has the letters Forge says.
    assert!(f.text("include/data.h").unwrap().contains("    u8 name[13];\n    u8 money;"));
    let kinds = f.text(LIST).unwrap().lines().filter(|l| l.trim().starts_with(KIND)).count();
    assert!(kinds + ROOM < 256, "{kinds}");

    // Whoever makes a trainer finds it the first one, and the trainer has its name and its music.
    let dir = std::env::temp_dir().join(format!("forge-clases-motor-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (party, header) = ("src/data/trainers.party", "include/constants/opponents.h");
    let kept = [LIST, CLASSES, MUSIC, party, header, "src/data/graphics/trainers.h", "charmap.txt", "src/fonts.c"];
    for rel in kept {
        std::fs::create_dir_all(dir.join(rel).parent().unwrap()).unwrap();
        std::fs::copy(std::path::Path::new(&engine).join(rel), dir.join(rel)).unwrap();
    }
    let root = dir.to_string_lossy().into_owned();
    let own = save(&host, &root, new("Farolero", Money::Much, Some("TRAINER_CLASS_TEAM_AQUA"))).unwrap();
    let kit = crate::trainers::kit(&host, &root, crate::project::Game::Emerald).unwrap();
    assert_eq!((kit.classes[0].id.as_str(), kit.classes[0].name.as_str()), (own.id.as_str(), "Farolero"));
    let somebody = serde_json::json!({ "npcs": [{ "id": "leo", "name": "Leo", "sprite": "X", "x": 1, "y": 1, "does": {
        "kind": "battle", "sight": 3, "intro": "", "defeat": "", "after": "",
        "fighter": { "name": "LEO", "pic": "TRAINER_PIC_YOUNGSTER", "class": own.id, "team": [{ "species": "SPECIES_RALTS", "level": 5 }] }
    } }] });
    let all = [("Bosque".to_string(), serde_json::from_value(somebody).unwrap())].into();
    crate::trainers::sync(&host, &root, crate::project::Game::Emerald, &all).unwrap();
    let text = std::fs::read_to_string(dir.join(party)).unwrap();
    assert!(text
        .contains(&format!("Name: LEO\nClass: {}\nPic: TRAINER_PIC_YOUNGSTER\nGender: Male\nMusic: Aqua\n", own.id)));
    std::fs::remove_dir_all(&dir).unwrap();

    // What tells the kinds apart by their constant is one of the ones that are asked for the other one, or does not
    // sound: the backdrop, the colours of the curtain and how fond of each other they grow.
    let battle = f.text(CLASSES).unwrap();
    assert_eq!(battle.matches("GetTrainerClassFromId(").count(), 1);
}
