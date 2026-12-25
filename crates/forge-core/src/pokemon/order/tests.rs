use super::super::tests::{engine, own};
use super::*;
use serde_json::json;
use std::path::Path;

/// What the engine's file is like, with few of them.
const NEW: &str = "enum NationalDexOrder\n{\n    NATIONAL_DEX_NONE,\n    NATIONAL_DEX_ONE,\n};\n\n#define NATIONAL_DEX_COUNT NATIONAL_DEX_ONE\n#define POKEMON_SLOTS_NUMBER (NATIONAL_DEX_COUNT + 1)\n\n#define FOREACH_SPECIES_IN_HOENN_DEX_ORDER(F) \\\n    F(ONE) \\\n    HOENN_DEX_IF(P_GEN_4_CROSS_EVOS, F(TWO)) /* since then */ \\\n    F(THREE)\n\nenum HoennDexOrder\n{\n    HOENN_DEX_NONE,\n    HOENN_DEX_COUNT\n};\n\n#define FOREACH_SPECIES_IN_KANTO_DEX_ORDER(F) \\\n    F(FOUR) \\\n    F(ONE)\n";

/// The older ones count them by the last one.
fn old() -> String {
    format!("{NEW}\n#define KANTO_DEX_COUNT (KANTO_DEX_ONE + 1)\n#define HOENN_DEX_COUNT (HOENN_DEX_THREE + 1)\n")
}

/// The list of a region the way the compiler reads it: the last one there is, with what it is made of. `off`: the
/// settings that are not on.
fn dex(text: &str, region: &str, off: &[&str]) -> Vec<String> {
    let text = text.replace("\r\n", "\n").replace("\\\n", " ");
    let macros: HashMap<&str, &str> = text
        .lines()
        .filter_map(|l| l.strip_prefix("#define ")?.split_once("(F)"))
        .map(|(name, what)| (name, what.trim()))
        .collect();
    let mut out = Vec::new();
    let mut left = macros[list_name(region).as_str()].to_string();
    while let Some(open) = left.find('(') {
        let name = left[..open].trim().to_string();
        let inside = if name == "F" { left[open + 1..].split_once(')').unwrap() } else { ("", &left[open + 1..]) };
        left = match name.as_str() {
            "F" => {
                out.push(inside.0.to_string());
                inside.1.to_string()
            }
            "FORGE_POKEMON_DEX" => format!("{} {}", macros["FORGE_POKEMON_DEX"], inside.1.strip_prefix("F)").unwrap()),
            _ => {
                assert_eq!(name, format!("{region}_DEX_IF"));
                let (needs, more) = inside.1.split_once(',').unwrap();
                let end = more.find("))").unwrap();
                let one = if off.contains(&needs.trim()) { "" } else { &more[..=end] };
                format!("{one} {}", &more[end + 2..])
            }
        };
    }
    out
}

fn listed(first: &[&str], rest: bool) -> Listed {
    Listed { region: "HOENN", first: first.iter().map(|n| n.to_string()).collect(), rest }
}

#[test]
fn the_list_of_the_engine_is_read() {
    let found = listings("F(ONE) HOENN_DEX_IF(P_X, F(TWO))  F(THREE) ").unwrap();
    let one = |needs: Option<&str>, name: &str| (needs.map(String::from), name.to_string());
    assert_eq!(found, [one(None, "ONE"), one(Some("P_X"), "TWO"), one(None, "THREE")]);
    // What Forge does not know is not guessed.
    for text in ["F(ONE) G(TWO)", "F(ONE", "F(ONE, TWO)", "ONE", "F()"] {
        assert_eq!(listings(text), None, "{text}");
    }
}

#[test]
fn the_ones_of_the_list_go_first() {
    let (a, b) = (own("A", 0, ""), own("B", 1, ""));
    for text in [NEW.to_string(), old(), NEW.replace('\n', "\r\n"), old().replace('\n', "\r\n")] {
        let write = |own: &[&Monster], order: &Listed| {
            let now = in_pokedex(&text, own, Some(order)).unwrap();
            assert_eq!(pristine(&now), text, "se va sin dejar nada");
            assert_eq!(in_pokedex(&pristine(&now), own, Some(order)).unwrap(), now);
            now
        };
        // One of the game's goes first and is not said again; the ones that need a setting go on needing it.
        let now = write(&[&a, &b], &listed(&["FORGE_B", "THREE", "FORGE_A"], true));
        assert_eq!(dex(&now, "HOENN", &[]), ["FORGE_B", "THREE", "FORGE_A", "ONE", "TWO"]);
        assert_eq!(dex(&now, "HOENN", &["P_GEN_4_CROSS_EVOS"]), ["FORGE_B", "THREE", "FORGE_A", "ONE"]);
        assert_eq!(dex(&now, "KANTO", &[]), ["FOUR", "ONE", "FORGE_A", "FORGE_B"], "la otra región, como siempre");
        // One the person puts is there whatever the settings say.
        let now = write(&[&a, &b], &listed(&["TWO", "FORGE_A"], false));
        assert_eq!(dex(&now, "HOENN", &["P_GEN_4_CROSS_EVOS"]), ["TWO", "FORGE_A"]);
        // The numbers of all of them, that the saved games go by, are the ones there are without an order.
        let usual = in_pokedex(&text, &[&a, &b], None).unwrap();
        let head = |now: &str| now[..now.find("#define FOREACH_SPECIES_IN_HOENN").unwrap()].to_string();
        assert_eq!(head(&now), head(&usual));

        // With nobody of the person's.
        let now = write(&[], &listed(&["THREE"], true));
        assert_eq!(dex(&now, "HOENN", &[]), ["THREE", "ONE", "TWO"]);
        assert_eq!(dex(&now, "KANTO", &[]), ["FOUR", "ONE"]);
        assert_eq!(head(&now), head(&text));
        // The older ones have to count them another way: the last one may be any other.
        let counted = "#define HOENN_DEX_COUNT (1 FOREACH_SPECIES_IN_HOENN_DEX_ORDER(FORGE_UNO_MAS))";
        assert_eq!(now.contains(counted), text.contains("#define HOENN_DEX_COUNT"));
        assert!(!now.contains("#define KANTO_DEX_COUNT (1 "));
    }
}

#[test]
fn what_the_professor_says_of_a_short_one() {
    let text = "    x = 1;\n    return sBirchDexRatingTexts[(count * 20) / maxDex];\n}\n\n    if (count > 0 && GetSetPokedexFlag(NATIONAL_DEX_MEW, FLAG_GET_CAUGHT))\n        count--;\n";
    assert_eq!(in_rating(text, None).unwrap(), text);
    for (game, says, before) in [
        (Game::Emerald, "if (maxDex == 0)", "return sBirchDexRatingTexts["),
        (Game::Firered, "if (HasAllKantoMons())", "if (count > 0"),
    ] {
        let now = in_rating(text, Some(game)).unwrap();
        assert!(now.find(says).unwrap() < now.find(before).unwrap(), "{now}");
        assert_eq!(without(&now, START), text);
    }
    assert_eq!(in_rating("nada\n", Some(Game::Emerald)).unwrap_err().code, "pokemon_engine");
    // The one that asks for them by who they are is made to ask by their number.
    let old = format!("            if (GetSetPokedexFlag(j, FLAG_GET_CAUGHT))\n                count--;\n{text}");
    let now = in_rating(&old, Some(Game::Emerald)).unwrap();
    assert!(
        now.find("j = gSpeciesInfo[j].natDexNum;").unwrap() < now.find("if (GetSetPokedexFlag(j,").unwrap(),
        "{now}"
    );
    assert_eq!(without(&now, START), old);
}

/// Who is who in a game of a few: `id number type → what it turns into`.
fn who(lines: &[&str]) -> Who {
    let mut out = Who {
        numbers: HashMap::new(),
        first: HashMap::new(),
        choices: Vec::new(),
        turns: HashMap::new(),
        types: HashMap::new(),
    };
    for line in lines {
        let words: Vec<String> = line.split(' ').map(String::from).collect();
        out.first.entry(words[1].clone()).or_insert(words[0].clone());
        out.numbers.insert(words[0].clone(), words[1].clone());
        out.types.insert(words[0].clone(), vec![format!("TYPE_{}", words[2])]);
        out.turns.insert(words[0].clone(), words[3..].to_vec());
    }
    out
}

fn ids(text: &str) -> Vec<String> {
    text.split_whitespace().map(String::from).collect()
}

#[test]
fn a_pokedex_in_the_order_of_the_adventure() {
    let who = who(&[
        "SPECIES_FUEGO F FIRE SPECIES_FUEGO_2",
        "SPECIES_FUEGO_2 F2 FIRE",
        "SPECIES_FORGE_AGUA FORGE_AGUA WATER SPECIES_FORGE_AGUA_2",
        "SPECIES_FORGE_AGUA_2 FORGE_AGUA_2 WATER",
        "SPECIES_PLANTA P GRASS SPECIES_PLANTA_2",
        "SPECIES_PLANTA_2 P2 GRASS SPECIES_PLANTA_3 SPECIES_PLANTA_3B",
        "SPECIES_PLANTA_3 P3 GRASS",
        "SPECIES_PLANTA_3B P3 GRASS",
        "SPECIES_RATA R NORMAL SPECIES_RATA_2",
        "SPECIES_RATA_2 R2 NORMAL",
        "SPECIES_FORGE_BEBE FORGE_BEBE NORMAL SPECIES_RATA",
        "SPECIES_PAJARO B FLYING",
        "SPECIES_FORGE_SOLO FORGE_SOLO ROCK",
        // They turn into each other: it ends all the same.
        "SPECIES_NOCHE N DARK SPECIES_DIA",
        "SPECIES_DIA D DARK SPECIES_NOCHE",
        "SPECIES_ASCUA A FIRE SPECIES_FUEGO_2",
        "SPECIES_FORGE_CHISPA FORGE_CHISPA FIRE SPECIES_FUEGO_2",
    ]);
    let mine = [own("SOLO", 0, ""), own("AGUA_2", 1, ""), own("AGUA", 2, ""), own("BEBE", 3, "")];
    let met = Met {
        starters: ids("SPECIES_PAJARO SPECIES_FUEGO SPECIES_FORGE_AGUA SPECIES_PLANTA"),
        // The one that is met grown up goes with the one it comes from only if that one is in the game too.
        wild: ids("SPECIES_RATA_2 SPECIES_PLANTA_3B SPECIES_NADIE SPECIES_RATA SPECIES_DIA"),
        others: ids("SPECIES_FUEGO_2"),
    };
    let grass = "SPECIES_PLANTA SPECIES_PLANTA_2 SPECIES_PLANTA_3";
    let water = "SPECIES_FORGE_AGUA SPECIES_FORGE_AGUA_2";
    let rest = "SPECIES_FUEGO SPECIES_FUEGO_2 SPECIES_PAJARO SPECIES_FORGE_BEBE SPECIES_RATA SPECIES_RATA_2 SPECIES_NOCHE SPECIES_DIA";
    let all = adventure(&met, &mine, &who);
    let expected = ids(&format!("{grass} {water} {rest} SPECIES_FORGE_SOLO"));
    let at = |list: &[String], id: &str| list.iter().position(|one| one == id).unwrap();
    // Of two that turn into each other either can go first.
    assert_eq!(all[..at(&all, "SPECIES_RATA_2") + 1], expected[..at(&expected, "SPECIES_RATA_2") + 1]);
    assert_eq!((all.len(), all.last()), (expected.len(), expected.last()));
    let grown = Met { wild: ids("SPECIES_FUEGO_2"), ..Default::default() };
    assert_eq!(adventure(&grown, &[], &who), ids("SPECIES_FUEGO_2"));
    // The one in between is not met by itself, and the family goes together all the same.
    let baby = Met { wild: ids("SPECIES_PLANTA_3"), others: ids("SPECIES_PLANTA"), ..Default::default() };
    assert_eq!(adventure(&baby, &[], &who), ids(grass));
    // Of several that turn into it, it goes with the one that is in the game.
    let mine = [own("CHISPA", 0, "")];
    assert_eq!(adventure(&grown, &mine, &who), ids("SPECIES_FORGE_CHISPA SPECIES_FUEGO_2"));
}

fn write(dir: &Path, rel: &str, text: &str) {
    std::fs::create_dir_all(dir.join(rel).parent().unwrap()).unwrap();
    std::fs::write(dir.join(rel), text).unwrap();
}

/// The real engine as a project of each of the games.
fn projects() -> Vec<(Game, String, std::path::PathBuf)> {
    let one = |game: Game| {
        let (root, dir) = engine()?;
        let trainers = "src/data/trainers_frlg.party";
        let from = std::path::PathBuf::from(std::env::var("FORGE_TEST_DECOMP").ok()?);
        std::fs::copy(from.join(trainers), dir.join(trainers)).unwrap();
        let manifest = json!({ "format": 1, "name": "Prueba", "game": game, "engine": { "repo": "", "tag": "" } });
        write(&dir, "forge/proyecto.json", &manifest.to_string());
        Some((game, root, dir))
    };
    [Game::Emerald, Game::Firered].into_iter().filter_map(one).collect()
}

fn order(kind: Kind, list: &str) -> Order {
    Order { format: 0, kind, list: ids(list) }
}

/// With `FORGE_TEST_DECOMP`: each of the orders in the real engine, in the two games, that comes back as it was.
#[test]
fn orders_the_real_pokedex() {
    let host = Host::Native;
    for (game, root, dir) in projects() {
        let read = |rel: &str| String::from_utf8(std::fs::read(dir.join(rel)).unwrap()).unwrap();
        // The lines of a checkout made in Windows can end another way: in one of the two is enough.
        for crlf in [false, true].into_iter().filter(|crlf| !crlf || game == Game::Emerald) {
            if crlf {
                for rel in [POKEDEX, RATING] {
                    write(&dir, rel, &read(rel).replace('\n', "\r\n"));
                }
            }
            let before = [POKEDEX, RATING, SPECIES, INFO, ORDERS].map(read);
            let (here, other) = if game == Game::Emerald { ("HOENN", "KANTO") } else { ("KANTO", "HOENN") };
            let theirs = [here, other].map(|region| dex(&before[0], region, &[]));
            assert!(theirs[0].len() >= if game == Game::Emerald { 202 } else { 151 });
            let now = || {
                sync(&host, &root).unwrap();
                let made = [POKEDEX, RATING].map(read);
                sync(&host, &root).unwrap();
                assert_eq!([POKEDEX, RATING].map(read), made, "otra vez no cambia nada");
                [here, other].map(|region| dex(&made[0], region, &[]))
            };
            let without_ours = |list: &[String], ours: &[&str]| {
                list.iter().filter(|n| !ours.contains(&n.as_str())).cloned().collect::<Vec<_>>()
            };

            // Nobody of the person's. The other shapes of one go by its number, and nobody is there twice.
            let list = "SPECIES_ROTOM_HEAT SPECIES_PIKACHU SPECIES_ROTOM SPECIES_MEW SPECIES_PIKACHU_COSPLAY";
            let kept = save(&host, &root, order(Kind::MineFirst, list)).unwrap();
            assert_eq!(kept.list, ids("SPECIES_ROTOM SPECIES_PIKACHU SPECIES_MEW"));
            let [first, rest] = now();
            assert_eq!(first[..3], ids("ROTOM PIKACHU MEW"));
            assert_eq!(first[3..], without_ours(&theirs[0], &["PIKACHU", "MEW"]));
            assert_eq!(rest, theirs[1]);
            assert_eq!(read(RATING), before[1], "con los demás detrás el profesor dice lo de siempre");
            save(&host, &root, order(Kind::Only, "SPECIES_MEW")).unwrap();
            assert_eq!(now(), [ids("MEW"), theirs[1].clone()]);
            assert_ne!(read(RATING), before[1]);
            assert_eq!([SPECIES, INFO, ORDERS].map(read), [&before[2], &before[3], &before[4]].map(String::clone));

            // Some of the person's, that are not in the list yet: they go after it.
            for (name, base) in [("Uno", "SPECIES_TREECKO"), ("Dos", "SPECIES_TORCHIC"), ("Tres", "SPECIES_TREECKO")] {
                let one = Monster { name: name.into(), ..own("", 0, base) };
                super::super::save(&host, &root, one, None, None).unwrap();
            }
            assert_eq!(now()[0], ids("MEW FORGE_UNO FORGE_DOS FORGE_TRES"));
            assert_eq!(view(&host, &root).unwrap().order.list.len(), 4);
            save(&host, &root, order(Kind::MineFirst, "SPECIES_FORGE_TRES SPECIES_ABRA SPECIES_FORGE_UNO")).unwrap();
            let [first, rest] = now();
            assert_eq!(first[..4], ids("FORGE_TRES ABRA FORGE_UNO FORGE_DOS"));
            assert_eq!(first[4..], without_ours(&theirs[0], &["ABRA"]));
            let ours = ids("FORGE_UNO FORGE_DOS FORGE_TRES");
            assert_eq!(rest, [theirs[1].clone(), ours.clone()].concat());

            // One that is taken away is nowhere, and the order goes on.
            super::super::remove(&host, &root, "TRES").unwrap();
            assert_eq!(load(&host, &root).unwrap().list, ids("SPECIES_ABRA SPECIES_FORGE_UNO"));
            assert_eq!(now()[0][..3], ids("ABRA FORGE_UNO FORGE_DOS"));

            // Without an order they go where they always have.
            save(&host, &root, order(Kind::Game, "SPECIES_ABRA")).unwrap();
            assert!(!dir.join(FILE).exists());
            let usual = now();
            assert_eq!(usual, theirs.clone().map(|list| [list, ours[..2].to_vec()].concat()));

            // The last of a list of nobody else takes the order away with it.
            save(&host, &root, order(Kind::Only, "")).unwrap();
            assert_eq!(now()[0], ours[..2]);
            for id in ["UNO", "DOS"] {
                super::super::remove(&host, &root, id).unwrap();
            }
            assert!(!dir.join(FILE).exists());
            now();
            assert_eq!([POKEDEX, RATING, SPECIES, INFO, ORDERS].map(read), before, "y todo vuelve a ser del motor");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

/// With `FORGE_TEST_DECOMP`: an order that cannot be is not kept.
#[test]
fn an_order_that_cannot_be() {
    let host = Host::Native;
    for (_, root, dir) in projects() {
        for (kind, list, code) in [
            (Kind::Only, "", "pokemon_order_empty"),
            (Kind::Only, "SPECIES_NADIE", "pokemon_order_unknown"),
            (Kind::MineFirst, "SPECIES_FORGE_NADIE", "pokemon_order_unknown"),
            (Kind::MineFirst, "SPECIES_NONE", "pokemon_order_unknown"),
        ] {
            assert_eq!(save(&host, &root, order(kind, list)).unwrap_err().code, code);
        }
        // Nobody of the person's yet: it is as the game until there is somebody.
        let before = std::fs::read(dir.join(POKEDEX)).unwrap();
        save(&host, &root, order(Kind::MineFirst, "")).unwrap();
        sync(&host, &root).unwrap();
        assert_eq!(std::fs::read(dir.join(POKEDEX)).unwrap(), before);
        assert!(!dir.join(FILE).with_extension("tmp").exists());

        write(&dir, FILE, r#"{ "format": 9, "kind": "only", "list": [] }"#);
        assert_eq!(load(&host, &root).unwrap_err().code, "project_too_new");
        // An engine whose list is written another way is left alone, and says so.
        write(&dir, FILE, r#"{ "format": 1, "kind": "only", "list": ["SPECIES_MEW"] }"#);
        let odd = String::from_utf8(before).unwrap().replace("    F(TORCHIC) \\", "    G(TORCHIC) \\");
        write(&dir, POKEDEX, &odd.replace("    F(IVYSAUR) \\", "    G(IVYSAUR) \\"));
        assert!(!view(&host, &root).unwrap().available);
        assert_eq!(sync(&host, &root).unwrap_err().code, "pokemon_engine");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

/// With `FORGE_TEST_DECOMP`: what is proposed follows the person's game, place by place.
#[test]
fn proposes_the_order_of_the_real_adventure() {
    let host = Host::Native;
    for (game, root, dir) in projects() {
        let emerald = game == Game::Emerald;
        // Nothing of the person's: the three of the beginning, that is the game's own.
        let seen = view(&host, &root).unwrap();
        let three = if emerald {
            "SPECIES_TREECKO SPECIES_GROVYLE SPECIES_SCEPTILE SPECIES_MUDKIP SPECIES_MARSHTOMP SPECIES_SWAMPERT SPECIES_TORCHIC SPECIES_COMBUSKEN SPECIES_BLAZIKEN"
        } else {
            "SPECIES_BULBASAUR SPECIES_IVYSAUR SPECIES_VENUSAUR SPECIES_SQUIRTLE SPECIES_WARTORTLE SPECIES_BLASTOISE SPECIES_CHARMANDER SPECIES_CHARMELEON SPECIES_CHARIZARD"
        };
        assert!(seen.available);
        assert_eq!(seen.order, Order::default());
        assert_eq!(seen.proposed, Proposed { mine_first: Vec::new(), only: ids(three) });
        assert_eq!(seen.met.len(), 3);
        assert_eq!(seen.asked.is_empty(), emerald);
        // Everybody once, and the region's as its list says.
        let all: HashSet<&String> = seen.choices.iter().collect();
        assert_eq!(all.len(), seen.choices.len());
        assert_eq!(all.len(), 1025, "uno por cada número");
        assert!(seen.game.len() >= if emerald { 202 } else { 151 } && seen.game.iter().all(|id| all.contains(id)));
        assert_eq!(seen.game[0], ids(three)[0]);

        // A game of the person's from beginning to end.
        for (name, base) in [("Hoja", "SPECIES_TREECKO"), ("Brasa", "SPECIES_TORCHIC"), ("Nadie", "SPECIES_TREECKO")] {
            super::super::save(&host, &root, Monster { name: name.into(), ..own("", 0, base) }, None, None).unwrap();
        }
        let mut grown = Monster { name: "Hojarasca".into(), ..own("", 0, "SPECIES_TREECKO") };
        grown.from = Some(Evolution { species: "SPECIES_FORGE_HOJA".into(), how: How::Level { level: 16 } });
        super::super::save(&host, &root, grown, None, None).unwrap();
        let start = json!({ "format": 1, "start": { "map": "Casa", "x": 1, "y": 1 } });
        write(&dir, "forge/juego.json", &start.to_string());
        let chapters = json!([{ "id": "a", "name": "Uno", "places": ["Casa", "Monte"] }, { "id": "b", "name": "Dos", "places": ["Lago"] }]);
        write(&dir, "forge/historia.json", &json!({ "format": 1, "chapters": chapters }).to_string());
        let groups = json!({ "group_order": ["g"], "g": ["Antes", "Lago", "Monte", "Casa"] });
        write(&dir, "data/maps/map_groups.json", &groups.to_string());
        let give = |species: &str| json!({ "type": "give_pokemon", "species": species, "level": 5 });
        let fight = json!({ "type": "trainer_battle", "trainer": "TRAINER_ANA", "defeat_text": "" });
        let person = |does: serde_json::Value, scene: serde_json::Value| {
            let sprite = "OBJ_EVENT_GFX_BOY_1";
            json!({ "id": "p", "sprite": sprite, "x": 1, "y": 1, "does": does, "scene": scene })
        };
        // The three to choose from are inside the answers of a question.
        let options: Vec<_> = ["SPECIES_FORGE_BRASA", "SPECIES_MUDKIP", "SPECIES_FORGE_HOJA"]
            .iter()
            .map(|s| json!({ "label": "Este", "steps": [give(s)] }))
            .collect();
        let choose = json!([{ "type": "choose", "text": "¿Cuál?", "options": options }, fight]);
        let npcs = json!({ "format": 1, "npcs": [person(json!(null), choose)] });
        write(&dir, "forge/mapas/Monte.json", &npcs.to_string());
        let team = json!([{ "species": "SPECIES_ONIX", "level": 9 }]);
        let fighter = json!({ "name": "Ana", "pic": "", "class": "", "team": team });
        let battle =
            json!({ "kind": "battle", "fighter": fighter, "sight": 0, "intro": "", "defeat": "", "after": "" });
        // Of someone who does one of the usual things, the blocks are not played.
        let npcs = json!({ "format": 1, "npcs": [person(battle, json!([give("SPECIES_MEWTWO")]))] });
        write(&dir, "forge/mapas/Lago.json", &npcs.to_string());
        let gift = json!({ "kind": "pokemon", "species": "SPECIES_EEVEE", "level": 5, "before": "", "after": "" });
        let npcs = json!({ "format": 1, "npcs": [person(gift, json!([]))] });
        write(&dir, "forge/mapas/Antes.json", &npcs.to_string());
        let row = |species: &str, common: u8| json!({ "species": species, "min": 2, "max": 3, "common": common });
        let land = |rows: Vec<serde_json::Value>| json!({ "land": { "rate": 20, "lists": [rows] } });
        let places = json!({
            "Lago": land(vec![row("SPECIES_RATTATA_ALOLA", 5)]),
            "Monte": land(vec![row("SPECIES_ABRA", 1), row("SPECIES_ZUBAT", 4)]),
        });
        write(&dir, "forge/salvajes.json", &json!({ "format": 1, "maps": places }).to_string());
        // The ones the person has put in the teams of the game's trainers, next to the one that was there. It is only
        // known where the trainer is that has a fight in a scene.
        let fought = |species: &str| {
            let team = json!([{ "species": "SPECIES_GEODUDE", "level": 9 }, { "species": species, "level": 9 }]);
            let was = "=== TRAINER_ROSA ===\nName: ROSA\n\nGeodude\nLevel: 9\n";
            json!({ "was": was, "now": "", "trainer": { "name": "Rosa", "pic": "", "class": "", "team": team } })
        };
        let trainers = json!({ "TRAINER_AVA": fought("SPECIES_DITTO"), "TRAINER_ANA": fought("SPECIES_LAPRAS") });
        write(&dir, "forge/base.json", &json!({ "format": 1, "trainers": trainers }).to_string());

        let seen = view(&host, &root).unwrap();
        let only = &seen.proposed.only;
        let expected = "SPECIES_FORGE_HOJA SPECIES_FORGE_HOJARASCA SPECIES_MUDKIP SPECIES_MARSHTOMP SPECIES_SWAMPERT SPECIES_FORGE_BRASA SPECIES_ZUBAT SPECIES_GOLBAT SPECIES_CROBAT SPECIES_ABRA SPECIES_KADABRA SPECIES_ALAKAZAM SPECIES_RATTATA SPECIES_RATICATE SPECIES_LAPRAS SPECIES_ONIX SPECIES_STEELIX SPECIES_EEVEE";
        let expected = ids(expected);
        assert_eq!(only[..expected.len()], expected);
        assert_eq!(only[only.len() - 2..], ids("SPECIES_DITTO SPECIES_FORGE_NADIE"));
        assert!(!only.contains(&"SPECIES_MEWTWO".to_string()));
        let mine = "SPECIES_FORGE_HOJA SPECIES_FORGE_HOJARASCA SPECIES_FORGE_BRASA SPECIES_FORGE_NADIE";
        assert_eq!(seen.proposed.mine_first, ids(mine));
        assert_eq!(
            seen.met,
            ids("SPECIES_MUDKIP SPECIES_ZUBAT SPECIES_ABRA SPECIES_RATTATA SPECIES_LAPRAS SPECIES_ONIX SPECIES_EEVEE SPECIES_DITTO")
        );
        // The place it begins in goes before the ones of the story when the story does not say it: what is given in it
        // is what the player begins with.
        let start = json!({ "format": 1, "start": { "map": "Antes", "x": 1, "y": 1 } });
        write(&dir, "forge/juego.json", &start.to_string());
        assert_eq!(view(&host, &root).unwrap().proposed.only[0], "SPECIES_EEVEE");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
