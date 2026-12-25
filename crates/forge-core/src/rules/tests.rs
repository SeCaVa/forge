use super::*;
use crate::hooks::{Hooks, HEADER, RULES_FILE};
use std::path::Path;

/// Every rule there is.
pub(crate) const EVERY: Rules = Rules {
    format: FORMAT,
    rivals: Rivals { wits: Some(Wits::Expert), no_items: true, level: 25 },
    cap: Some(Cap { levels: [12, 18, 24, 29, 31, 33, 42, 46, 60], little: false }),
    share: Some(Share::Item),
    share_flag: None,
    no_bag: true,
    free_hms: true,
    forget_hms: true,
    lasting_machines: true,
    poison: Some(Poison::Faint),
    shiny: Some(512),
    walk_indoors: true,
    same_light: true,
    speed: Some(Speed::Fastest),
    follow: None,
};

#[test]
fn what_cannot_be_is_said() {
    assert_eq!(EVERY.problem(), None);
    assert_eq!(Rules::default().problem(), None);
    let with = |change: fn(&mut Rules)| {
        let mut r = EVERY.clone();
        change(&mut r);
        r.problem()
    };
    assert_eq!(with(|r| r.rivals.level = 101), Some("level"));
    assert_eq!(with(|r| r.rivals.level = -51), Some("level"));
    assert_eq!(with(|r| r.cap.as_mut().unwrap().levels[8] = 101), Some("cap_level"));
    assert_eq!(with(|r| r.cap.as_mut().unwrap().levels[0] = 1), Some("cap_level"));
    assert_eq!(with(|r| r.cap.as_mut().unwrap().levels[3] = 20), Some("cap_order"));
    assert_eq!(with(|r| r.shiny = Some(500)), Some("shiny"));
}

#[test]
fn a_setting_is_the_one_with_its_whole_name() {
    assert!(is_setting("#define I_EXP_SHARE_ITEM        GEN_5  // Text", "I_EXP_SHARE_ITEM"));
    assert!(!is_setting("#define I_EXP_SHARE_ITEMS 1", "I_EXP_SHARE_ITEM"));
    assert!(!is_setting("// #define I_EXP_SHARE_ITEM 1", "I_EXP_SHARE_ITEM"));
}

#[test]
fn a_file_of_settings_goes_back_to_what_it_was() {
    let engine = "#ifndef A\n#define OTHER 1 // One\n#define OW_RUNNING_INDOORS      GEN_LATEST  // Text\n#endif\n";
    let on = Rules { walk_indoors: true, ..Default::default() }.settings();
    let changed = in_settings(WORLD, engine, &on).unwrap();
    assert!(changed.contains("\n#define OW_RUNNING_INDOORS GEN_3\n"), "{changed}");
    assert!(changed.lines().any(|l| l.starts_with("// ") && l.contains("GEN_LATEST")));
    assert_eq!(in_settings(WORLD, &changed, &on).unwrap(), changed);
    assert_eq!(in_settings(WORLD, &changed, &[]).unwrap(), engine);
    // An engine without the setting is said, not left as if it had been changed.
    assert_eq!(in_settings(WORLD, "#endif\n", &on).unwrap_err().code, "rules_engine");
}

#[test]
fn the_header_says_the_same_as_the_engine_until_something_is_chosen() {
    let plain = Rules::default().header();
    for line in [
        "FORGE_CONTRARIOS_PIENSAN(suyas) (suyas)",
        "FORGE_CONTRARIOS_OBJETOS TRUE",
        "FORGE_CONTRARIOS_NIVEL(nivel) (nivel)",
        "FORGE_TOPE 0",
        "FORGE_EXP_EQUIPO FALSE",
        "FORGE_VARIOCOLOR_INTENTOS 0",
        "FORGE_MOCHILA(regla) (regla)",
        "FORGE_SABE_MO(mon, movimiento) MonKnowsMove(mon, movimiento)",
        "FORGE_ANADE_MO(mon, acciones, cuantas, primera)",
    ] {
        assert!(plain.contains(&format!("#define {line}\n")), "{line}");
    }
    assert!(!plain.contains("ForgeSabeMO") && !plain.contains("FORGE_TOPE_NIVELES"));
    let every = EVERY.header();
    for line in [
        "FORGE_CONTRARIOS_PIENSAN(suyas) ((suyas) | AI_FLAG_SMART_TRAINER | AI_FLAG_PREDICTION)",
        "FORGE_CONTRARIOS_OBJETOS FALSE",
        "FORGE_CONTRARIOS_NIVEL(nivel) min(max(((nivel) * 125 + 50) / 100, 1), MAX_LEVEL)",
        "FORGE_TOPE 1",
        "FORGE_TOPE_NIVELES {12, 18, 24, 29, 31, 33, 42, 46, 60}",
        // With the item it is the engine who does it.
        "FORGE_EXP_EQUIPO FALSE",
        "FORGE_VARIOCOLOR_INTENTOS 15",
        "FORGE_MOCHILA(regla) ((void)(regla), NO_BAG_AGAINST_TRAINER)",
        "FORGE_SABE_MO(mon, movimiento) ForgeSabeMO(mon, movimiento)",
    ] {
        assert!(every.contains(&format!("#define {line}\n")), "{line}");
    }
    let team = Rules { share: Some(Share::Team), ..Default::default() };
    assert!(team.header().contains("#define FORGE_EXP_EQUIPO TRUE\n") && team.settings().is_empty());
    // What the header promises is what Forge's file has.
    for said in every.lines().filter(|l| l.ends_with(");") && !l.starts_with('#')) {
        assert!(CODE.contains(&format!("{}\n{{", said.trim_end_matches(';'))), "{said}");
    }
}

/// The engine of `FORGE_TEST_DECOMP`, copied: what the rules read and touch.
fn engine() -> Option<(std::path::PathBuf, String)> {
    let decomp = std::env::var("FORGE_TEST_DECOMP").ok()?;
    let dir =
        std::env::temp_dir().join(format!("forge-rules-{}-{:?}", std::process::id(), std::thread::current().id()));
    let _ = std::fs::remove_dir_all(&dir);
    let from = Path::new(&decomp);
    for list in ["include/config", "include/constants"] {
        std::fs::create_dir_all(dir.join(list)).unwrap();
        for entry in std::fs::read_dir(from.join(list)).unwrap().flatten().filter(|e| e.path().is_file()) {
            std::fs::copy(entry.path(), dir.join(list).join(entry.file_name())).unwrap();
        }
    }
    for rel in crate::hooks::patched_files() {
        std::fs::create_dir_all(dir.join(rel).parent().unwrap()).unwrap();
        std::fs::copy(from.join(rel), dir.join(rel)).unwrap();
    }
    Some((dir, decomp))
}

/// What there is outside of Forge's own folder.
fn all(dir: &Path) -> std::collections::BTreeMap<String, Vec<u8>> {
    fn walk(dir: &Path, at: &str, out: &mut std::collections::BTreeMap<String, Vec<u8>>) {
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let name = format!("{at}{}", entry.file_name().to_string_lossy());
            if entry.path().is_dir() {
                if name != "forge" {
                    walk(&entry.path(), &format!("{name}/"), out);
                }
            } else {
                out.insert(name, std::fs::read(entry.path()).unwrap());
            }
        }
    }
    let mut out = Default::default();
    walk(dir, "", &mut out);
    out
}

#[test]
fn the_real_engine_takes_them_and_is_left_as_it_was() {
    let Some((dir, decomp)) = engine() else { return };
    let (host, root) = (Host::Native, dir.to_string_lossy().into_owned());
    let before = all(&dir);
    for game in [Game::Emerald, Game::Firered] {
        let seen = view(&host, &root, game).unwrap();
        assert_eq!(seen.available, ASKED.to_vec(), "{decomp}");
        assert_eq!((seen.rules, seen.leaders.len()), (Rules::default(), 9));
        // Looking and leaving everything as it is writes nothing in the engine.
        save(&host, &root, game, Rules::default()).unwrap();
        assert_eq!(sync(&host, &root).unwrap(), Rules { format: FORMAT, ..Default::default() });
        assert_eq!(all(&dir), before);

        let kept = save(&host, &root, game, EVERY.clone()).unwrap();
        let flag = kept.share_flag.clone().unwrap();
        assert_eq!(kept, Rules { share_flag: Some(flag.clone()), ..EVERY.clone() });
        assert_eq!(all(&dir), before, "keeping them is not making the game");
        // Nobody else gets that mark: not the next one who asks for it, nor the story.
        assert_ne!(scene::spare_flag(&host, &root, game).unwrap().unwrap(), flag);
        let rules = sync(&host, &root).unwrap();
        for (rel, name, value) in kept.settings() {
            let text = std::fs::read_to_string(dir.join(rel)).unwrap();
            let said: Vec<&str> = text.lines().filter(|l| is_setting(l, name)).collect();
            assert_eq!(said, [format!("#define {name} {value}")], "{rel}");
        }
        crate::hooks::prepare(&host, &root, &Hooks { rules: rules.clone(), ..Default::default() }).unwrap();
        let text = |rel: &str| std::fs::read_to_string(dir.join(rel)).unwrap();
        assert_eq!(text(RULES_FILE), CODE);
        assert!(text("src/caps.c").contains("u32 GetCurrentLevelCap(void)\n{\n#if FORGE_TOPE\n"));
        // The same rules again keep the mark, also after a while without them.
        let without_item = save(&host, &root, game, Rules { share: None, ..kept.clone() }).unwrap();
        assert_eq!(without_item.share_flag.as_deref(), Some(flag.as_str()));
        let again = save(&host, &root, game, Rules { share_flag: None, ..kept.clone() }).unwrap();
        assert_eq!(again, kept);
        // Taken off, only the changes switched off by the header are left.
        save(&host, &root, game, Rules::default()).unwrap();
        let rules = sync(&host, &root).unwrap();
        assert!(rules.nothing() || rules.share_flag.is_some());
        crate::hooks::prepare(&host, &root, &Hooks { rules, ..Default::default() }).unwrap();
        assert!(text(HEADER).contains(&Rules::default().header()));
        assert!(!dir.join(RULES_FILE).exists());
        for rel in TOUCHED {
            assert_eq!(text(rel).as_bytes(), before[rel], "{rel}");
        }
        for rel in crate::hooks::patched_files() {
            std::fs::write(dir.join(rel), &before[rel]).unwrap();
        }
        std::fs::remove_file(dir.join(HEADER)).unwrap();
        std::fs::remove_dir_all(dir.join("forge")).unwrap();
        assert_eq!(all(&dir), before);
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// How the engine uses each setting: what the person is told is true only while this is so.
#[test]
fn the_real_engine_uses_them_as_it_is_told() {
    let Ok(decomp) = std::env::var("FORGE_TEST_DECOMP") else { return };
    let text = |rel: &str| std::fs::read_to_string(Path::new(&decomp).join(rel)).unwrap();
    for (rel, says) in [
        // The level nobody goes past: nothing at all over it, or less and less.
        ("src/caps.c", "    else if (B_EXP_CAP_TYPE == EXP_CAP_HARD)\n    {\n        return 0;\n    }"),
        ("src/party_menu.c", "    if (!(B_RARE_CANDY_CAP && sInitialLevel >= GetCurrentLevelCap()))"),
        ("src/battle_script_commands.c", "                    if (B_EXP_CAP_TYPE == EXP_CAP_HARD && "),
        ("src/post_battle_event_funcs.c", "        FlagSet(FLAG_SYS_GAME_CLEAR);"),
        // The Exp. Share is switched on and off from the bag.
        ("src/item_use.c", "    FlagToggle(I_EXP_SHARE_FLAG);"),
        ("src/battle_util.c", "    return FlagGet(I_EXP_SHARE_FLAG);"),
        ("src/battle_util.c", "    case NO_BAG_AGAINST_TRAINER:"),
        ("src/battle_main.c", "IsAllowedToUseBag()"),
        // A mark for each badge, one after another, in the two games.
        ("include/constants/flags.h", "#define NUM_BADGES "),
        ("include/constants/flags_frlg.h", "#define NUM_BADGES "),
        // The trainers' marks of how they think.
        ("include/constants/battle_ai.h", "#define AI_FLAG_SMART_TRAINER "),
        ("include/constants/battle_ai.h", "#define AI_FLAG_PREDICTION "),
        ("include/constants/battle_ai.h", "#define AI_FLAG_CHECK_BAD_MOVE "),
        // The hidden moves.
        ("include/start_menu.h", "void AppendToList(u8 *list, u8 *pos, u8 newEntry);"),
        ("include/party_menu.h", "bool8 MonKnowsMove(struct Pokemon *mon, enum Move move);"),
        ("include/item.h", "static inline enum Item GetTMHMItemIdFromMoveId(enum Move move)\n"),
        ("src/party_menu.c", "    u8 actions[8];\n    u8 numActions;"),
        ("src/pokemon.c", "    while (GET_SHINY_VALUE(value, personality) >= SHINY_ODDS && totalRerolls > 0)"),
        ("include/constants/pokemon.h", "#define SHINY_ODDS 8"),
    ] {
        assert!(text(rel).contains(says), "{rel}: {says}");
    }
    let machines = text("include/constants/items.h");
    let at = |name: &str| machines.lines().position(|l| l.trim_start().starts_with(name));
    assert!(at("ITEM_HM01") < at("ITEM_HM08") && at("ITEM_HM01").is_some());
}

/// With the real compiler and a toy of the engine's headers: Forge's file and the header are good C.
#[test]
fn it_is_good_c() {
    let dir = std::env::temp_dir().join(format!("forge-rules-c-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("constants")).unwrap();
    let toy = "#pragma once\ntypedef unsigned char u8, bool8; typedef unsigned int u32; typedef unsigned short u16; typedef unsigned long long u64;\n#define TRUE 1\n#define FALSE 0\n#define ARRAY_COUNT(a) (sizeof(a) / sizeof((a)[0]))\n#define min(a, b) ((a) < (b) ? (a) : (b))\n#define max(a, b) ((a) >= (b) ? (a) : (b))\n#define MAX_LEVEL 100\n#define NO_BAG_AGAINST_TRAINER 1\n#define AI_FLAG_SMART_TRAINER (1ull << 40)\n#define AI_FLAG_PREDICTION 6\n#define AI_FLAG_CHECK_BAD_MOVE 1\nstruct Pokemon { u32 a; };\nenum { FIELD_MOVE_FLY, FIELD_MOVE_FLASH, ITEM_HM01 = 682, ITEM_HM08 = 689, MON_DATA_IS_EGG };\nbool8 MonKnowsMove(struct Pokemon *mon, u32 move); u32 GetMonData(struct Pokemon *mon, u32 what); u32 GetTMHMItemIdFromMoveId(u32 move); bool8 CheckBagHasItem(u32 item, u32 n); u32 FieldMove_GetMoveId(u32 f); u32 FieldMove_IsVisible(u32 f); void AppendToList(u8 *list, u8 *pos, u8 entry);\n";
    std::fs::write(dir.join("global.h"), toy).unwrap();
    for name in ["field_move.h", "item.h", "party_menu.h", "pokemon.h", "start_menu.h"] {
        std::fs::write(dir.join(name), "").unwrap();
    }
    for name in ["items.h", "moves.h", "pokemon.h"] {
        std::fs::write(dir.join("constants").join(name), "").unwrap();
    }
    std::fs::write(dir.join("reglas.c"), CODE).unwrap();
    // The lines of the engine, as they are left.
    let uses = "#include \"global.h\"\n#include \"forge.h\"\nu64 piensa(u64 a) { return FORGE_CONTRARIOS_PIENSAN(a); }\nu32 nivel(u8 n) { return FORGE_CONTRARIOS_NIVEL(n); }\nu32 bolsa(u32 n) { return FORGE_MOCHILA(n); }\nbool8 sabe(struct Pokemon *m) { return FORGE_SABE_MO(m, 3) == TRUE; }\nvoid pon(struct Pokemon *m, u8 *a, u8 *n) { FORGE_ANADE_MO(m, a, n, 20); if (*n) *a = 1; }\nu32 tope(u32 medallas) {\n#if FORGE_TOPE\n    static const u8 sForgeTopes[] = FORGE_TOPE_NIVELES;\n    return sForgeTopes[medallas];\n#endif\n    return MAX_LEVEL + FORGE_VARIOCOLOR_INTENTOS + FORGE_EXP_EQUIPO + FORGE_CONTRARIOS_OBJETOS; }\n";
    std::fs::write(dir.join("usos.c"), uses).unwrap();
    for rules in [
        Rules::default(),
        EVERY,
        Rules { rivals: Rivals { wits: Some(Wits::Simple), no_items: false, level: -30 }, ..EVERY },
    ] {
        std::fs::write(dir.join("forge.h"), format!("#pragma once\n{}", rules.header())).unwrap();
        let files = if rules.free_hms { vec!["usos.c", "reglas.c"] } else { vec!["usos.c"] };
        for file in files {
            let Ok(out) = std::process::Command::new("gcc")
                .args(["-std=gnu17", "-Wall", "-Werror", "-fsyntax-only", "-I", "."])
                .arg(file)
                .current_dir(&dir)
                .output()
            else {
                return;
            };
            assert!(out.status.success(), "{file}: {}", String::from_utf8_lossy(&out.stderr));
        }
    }
    std::fs::remove_dir_all(&dir).unwrap();
}
