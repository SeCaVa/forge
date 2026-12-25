use super::*;
use crate::pokemon::{self, tests::engine};

const H: Host = Host::Native;

fn says(name: &str) -> Said {
    Said { name: Some(name.into()), ..Default::default() }
}

/// With `FORGE_TEST_DECOMP`: every move of the game is read, with everything the person can change of it.
#[test]
fn every_move_of_the_real_game() {
    let Ok(root) = std::env::var("FORGE_TEST_DECOMP") else { return };
    let v = view(&H, &root).unwrap();
    assert!(v.available && v.own.is_empty() && v.changed.is_empty());
    let numbers = std::fs::read_to_string(format!("{root}/{NUMBERS}")).unwrap();
    let mut real = real_moves(&numbers);
    // Some have an older name too.
    real.retain(|m| !numbers.contains(&format!("    {m} = MOVE_")));
    for m in &v.moves {
        assert!(real.remove(&m.id), "{}", m.id);
        assert!(v.types.iter().any(|t| t.id == m.kind), "{m:?}");
        assert!(!m.text.is_empty() && !m.text.contains("BINDING") && (1..=64).contains(&m.pp), "{m:?}");
        assert!(m.accuracy <= 100 && m.power <= MAX_POWER, "{m:?}");
        assert_eq!(m.powered, m.power > 1, "{m:?}");
    }
    assert!(real.is_empty(), "{real:?}");
    let of = |id: &str| v.moves.iter().find(|m| m.id == id).unwrap();
    let flame = of("MOVE_FLAMETHROWER");
    assert_eq!((flame.kind.as_str(), flame.power, flame.accuracy, flame.pp), ("TYPE_FIRE", 90, 100, 15));
    assert_eq!((flame.category, of("MOVE_POUND").category), (Category::Special, Category::Physical));
    assert_eq!((of("MOVE_GROWL").category, of("MOVE_GROWL").powered), (Category::Status, false));
    // Some of them do not fit in what the engine itself allows: only what the person writes has to.
    let font = Font::load(&H, &root).unwrap();
    let wide = v.moves.iter().filter(|m| shown(&font, &m.text).lines.len() > LINES).count();
    assert!(wide * 20 < v.moves.len(), "{wide}");
}

/// With `FORGE_TEST_DECOMP`: what the person changes and adds reaches the engine and, taken away, nothing is left.
#[test]
fn the_real_engine_takes_them_and_is_left_as_it_was() {
    let Some((root, dir)) = engine() else { return };
    let read = |rel: &str| std::fs::read_to_string(dir.join(rel)).unwrap_or_default();
    let before = [read(NUMBERS), read(INFO)];
    let kit = pokemon::kit(&H, &root).unwrap();

    let fire = Said {
        kind: Some("TYPE_WATER".into()),
        power: Some(95),
        accuracy: Some(0),
        pp: Some(12),
        category: Some(Category::Physical),
        text: Some("Un chorro que da de lleno al rival.".into()),
        ..says("Chorro Fuerte")
    };
    assert_eq!(change(&H, &root, "MOVE_FLAMETHROWER", fire.clone()).unwrap(), fire);
    let new =
        Own { base: "MOVE_POUND".into(), says: Said { power: Some(55), ..says("Golpe Ñoño") }, ..Default::default() };
    let new = save(&H, &root, new).unwrap();
    assert_eq!((new.id.as_str(), new.slot), ("GOLPE_NONO", 0));
    let status =
        Own { base: "MOVE_GROWL".into(), says: Said { power: Some(40), ..says("Mueca") }, ..Default::default() };
    // A move that does no harm has no power to change.
    assert_eq!(save(&H, &root, status).unwrap().says, says("Mueca"));

    sync(&H, &root).unwrap();
    let table = read(TABLE);
    for line in [
        "    [MOVE_FLAMETHROWER].name = COMPOUND_STRING(\"Chorro Fuerte\"),\n",
        "    [MOVE_FLAMETHROWER].type = TYPE_WATER,\n",
        "    [MOVE_FLAMETHROWER].accuracy = 0,\n",
        "    [MOVE_FLAMETHROWER].category = DAMAGE_CATEGORY_PHYSICAL,\n",
        "    [MOVE_FORGE_GOLPE_NONO] =\n    {\n        .name = COMPOUND_STRING(\"Golpe Ñoño\"),\n        .power = 55,\n",
        "        .battleAnimScript = gBattleAnimMove_Pound,\n",
    ] {
        assert!(table.contains(line), "{line}\n{table}");
    }
    let numbers = read(NUMBERS);
    assert!(numbers
        .contains("    MOVE_FORGE_GOLPE_NONO,\n    MOVE_FORGE_MUECA,\n// SeCaVa Forge <<<\n    MOVES_COUNT_GEN9,"));
    let info = read(INFO);
    let include = info.find("#include \"forge_moves_info.h\"").unwrap();
    assert!(info[include..].starts_with(&format!("#include \"forge_moves_info.h\"\n{}\n}};\n", crate::page::END)));

    // What is read is still the game's, and whoever offers moves has the person's.
    let v = view(&H, &root).unwrap();
    assert_eq!(v.moves.iter().find(|m| m.id == "MOVE_FLAMETHROWER").unwrap().power, 90);
    let now = pokemon::kit(&H, &root).unwrap();
    assert_eq!(now.moves.len(), kit.moves.len() + 2);
    assert_eq!((now.moves[0].id.as_str(), now.moves[0].power), ("MOVE_FORGE_GOLPE_NONO", 55));
    let flame = now.moves.iter().find(|m| m.id == "MOVE_FLAMETHROWER").unwrap();
    assert_eq!((flame.name.as_str(), flame.power, flame.category), ("Chorro Fuerte", 95, "physical"));
    assert!(flame.english.is_some());

    // One of the person's own Pokémon learns it, and forgets it with the move.
    let mut mon = pokemon::tests::own("", 0, "SPECIES_TREECKO");
    let learned = |id: &str| pokemon::Learned { level: 1, id: id.into() };
    mon.moves = Some(vec![learned("MOVE_FORGE_GOLPE_NONO"), learned("MOVE_POUND")]);
    pokemon::save(&H, &root, mon, None, None).unwrap();
    remove(&H, &root, "GOLPE_NONO").unwrap();
    assert_eq!(pokemon::load(&H, &root).unwrap()[0].moves, Some(vec![learned("MOVE_POUND")]));
    sync(&H, &root).unwrap();
    // The one after it keeps its number.
    assert!(read(NUMBERS).contains("    MOVE_FORGE__LIBRE_0,\n    MOVE_FORGE_MUECA,\n"));
    assert!(read(TABLE).contains("    [MOVE_FORGE__LIBRE_0] =\n    {\n        .name = COMPOUND_STRING(\"-\"),\n"));

    assert!(change(&H, &root, "MOVE_FLAMETHROWER", Said::default()).unwrap().nothing());
    remove(&H, &root, "MUECA").unwrap();
    sync(&H, &root).unwrap();
    assert_eq!([read(NUMBERS), read(INFO)], before);
    assert!(!dir.join(TABLE).exists());
    std::fs::remove_dir_all(&dir).unwrap();
}

/// With `FORGE_TEST_DECOMP`: what cannot be is told before it is kept.
#[test]
fn what_is_wrong_with_a_move() {
    let Some((root, dir)) = engine() else { return };
    let code = |s: Said| {
        let e = change(&H, &root, "MOVE_POUND", s).unwrap_err();
        assert_eq!(e.code, "move_invalid");
        e.detail.split(' ').next().unwrap().to_string()
    };
    assert_eq!(code(says(" ")), "name_empty");
    assert_eq!(code(says("Nombre larguísimo")), "name_long");
    assert_eq!(code(says("Golpe {A}")), "char");
    assert_eq!(code(Said { text: Some("palabra ".repeat(20)), ..Default::default() }), "text_long");
    assert_eq!(code(Said { kind: Some("TYPE_NOPE".into()), ..Default::default() }), "type");
    assert_eq!(code(Said { power: Some(251), ..Default::default() }), "power");
    assert_eq!(code(Said { accuracy: Some(101), ..Default::default() }), "accuracy");
    assert_eq!(code(Said { pp: Some(0), ..Default::default() }), "pp");
    assert_eq!(code(Said { category: Some(Category::Status), ..Default::default() }), "category");
    assert!(change(&H, &root, "MOVE_NOPE", says("A")).is_err());
    // The same as in the game is nothing changed.
    let same = view(&H, &root).unwrap().moves.into_iter().find(|m| m.id == "MOVE_POUND").unwrap();
    let name = same.english.unwrap_or(same.name);
    let kept = Said { name: Some(name), power: Some(same.power), text: Some(same.text), ..Default::default() };
    assert!(change(&H, &root, "MOVE_POUND", kept).unwrap().nothing());
    std::fs::remove_dir_all(&dir).unwrap();
}

/// With `FORGE_TEST_DECOMP`: in a game in English, the Spanish name Forge shows is another one, and can be given.
#[test]
fn the_name_that_is_shown_can_be_given() {
    let Some((root, dir)) = engine() else { return };
    let tackle = view(&H, &root).unwrap().moves.into_iter().find(|m| m.id == "MOVE_TACKLE").unwrap();
    let shown = change(&H, &root, "MOVE_TACKLE", says(&tackle.name)).unwrap();
    assert_eq!(shown.name, tackle.english.is_some().then(|| tackle.name.clone()));
    assert!(change(&H, &root, "MOVE_TACKLE", says(tackle.in_the_game())).unwrap().nothing());
    std::fs::remove_dir_all(&dir).unwrap();
}
