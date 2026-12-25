use super::*;

const H: Host = Host::Native;

/// A copy of the parts of the real engine this module reads and writes.
fn engine() -> Option<(String, std::path::PathBuf)> {
    let (root, dir) = crate::pokemon::tests::engine()?;
    let from = std::path::PathBuf::from(std::env::var("FORGE_TEST_DECOMP").ok()?);
    for rel in ["graphics/items/icons", "graphics/items/icon_palettes"] {
        std::fs::create_dir_all(dir.join(rel)).unwrap();
        for e in std::fs::read_dir(from.join(rel)).unwrap().map(|e| e.unwrap()).filter(|e| e.path().is_file()) {
            std::fs::copy(e.path(), dir.join(rel).join(e.file_name())).unwrap();
        }
    }
    Some((root, dir))
}

fn says(name: &str) -> Said {
    Said { name: Some(name.into()), ..Default::default() }
}

#[test]
fn several_of_them() {
    for (one, many) in [
        ("Gran Lucerna", "Grandes Lucernas"),
        ("Buen Pan", "Buenos Panes"),
        ("Gran Pan de Ajo", "Grandes Panes de Ajo"),
        ("Poción", "Pociones"),
        ("Poción de Oro", "Pociones de Oro"),
        ("Poción Grande", "Pociones Grandes"),
        ("Super Ball", "Super Balls"),
        ("Piedra Sol Negro", "Piedras Sol Negro"),
        ("Caramelo Raro", "Caramelos Raros"),
        ("Carta para Ana", "Cartas para Ana"),
        ("Luz", "Luces"),
        ("Llave del Faro", "Llaves del Faro"),
        ("Compás", "Compases"),
        ("Rubí", "Rubíes"),
        ("Papel", "Papeles"),
        ("Ataque X", "Ataques X"),
        // More words do not fit, but the first one does.
        ("Emperador Magnífico", "Emperadores Magnífico"),
        ("", ""),
    ] {
        assert_eq!(plural(one, Base::Castellano), many);
    }
    // A game in English says it in English.
    assert_eq!(plural("Super Berry", Base::Ingles), "Super Berries");
    assert_eq!(with_number("Cura 20 PS, no 200.", 20, 35), "Cura 35 PS, no 200.");
    assert_eq!(with_number("Dura 20", 20, 35), "Dura 35");
}

/// With `FORGE_TEST_DECOMP`: every item of the game is read, with everything the person can change of it.
#[test]
fn every_item_of_the_real_game() {
    let Ok(root) = std::env::var("FORGE_TEST_DECOMP") else { return };
    let v = view(&H, &root).unwrap();
    assert!(v.available && v.own.is_empty() && v.changed.is_empty());
    let data = crate::gamedata::load(&H, &root).unwrap();
    let ids = |list: Vec<&str>| list.into_iter().map(str::to_string).collect::<std::collections::BTreeSet<_>>();
    let (mine, theirs) =
        (ids(v.items.iter().map(|i| &*i.id).collect()), ids(data.items.iter().map(|i| &*i.id).collect()));
    assert_eq!(mine.symmetric_difference(&theirs).collect::<Vec<_>>(), Vec::<&String>::new());
    let of = |id: &str| v.items.iter().find(|m| m.id == id).unwrap();
    for i in &v.items {
        assert!(!i.text.is_empty() && !i.plural.is_empty() && i.price <= MAX_PRICE, "{i:?}");
        assert_eq!(i.name, data.items.iter().find(|c| c.id == i.id).unwrap().name);
    }
    let heal = |n| Some(Amount { unit: Unit::Heal, n });
    let potion = of("ITEM_POTION");
    assert_eq!((potion.kind, potion.amount, potion.copies), (Kind::Medicine, heal(20), true));
    assert_eq!(
        (of("ITEM_MAX_POTION").amount, of("ITEM_REVIVE").amount, of("ITEM_ANTIDOTE").amount),
        (None, None, None)
    );
    assert_eq!(of("ITEM_HYPER_POTION").amount, heal(120));
    assert_eq!(of("ITEM_REPEL").amount, Some(Amount { unit: Unit::Steps, n: 100 }));
    assert_eq!((of("ITEM_POKE_BALL").kind, of("ITEM_POKE_BALL").price), (Kind::Ball, 200));
    let berry = of("ITEM_ORAN_BERRY");
    assert_eq!((berry.kind, berry.copies, berry.named, berry.amount), (Kind::Berry, false, false, heal(10)));
    let letter = of("ITEM_LETTER");
    assert_eq!((letter.kind, letter.priced, letter.copies), (Kind::Key, false, false));
    for kind in [Kind::Battle, Kind::Held, Kind::Train, Kind::Stone, Kind::Field, Kind::Treasure, Kind::Machine] {
        assert!(v.items.iter().any(|i| i.kind == kind), "{kind:?}");
    }
    // The stones, and what is carried for that: a new one like them makes nobody turn into another by itself.
    let turning = |kind| v.items.iter().filter(|i| i.kind == kind && i.evolves).map(|i| &*i.id).collect::<Vec<_>>();
    assert_eq!(turning(Kind::Stone).len(), v.items.iter().filter(|i| i.kind == Kind::Stone).count());
    assert!(turning(Kind::Held).contains(&"ITEM_METAL_COAT") && turning(Kind::Medicine).is_empty());
    assert!(!of("ITEM_LEFTOVERS").evolves);
    // Some of them do not fit in what the engine itself allows: only what the person writes has to.
    let font = Font::load(&H, &root).unwrap();
    let wide = v.items.iter().filter(|m| lines_of(&font, &m.text, WIDTH).len() > LINES).count();
    assert!(wide * 10 < v.items.len(), "{wide} of {}", v.items.len());
    let drawn = |id: &str| drawings::things::items(&files(&H, &root)).unwrap().iter().any(|(i, ..)| i == id);
    assert!(drawn(LETTER) && drawn("ITEM_POTION"));
}

/// With `FORGE_TEST_DECOMP`: what the person changes and adds reaches the engine and, taken away, nothing is left.
#[test]
fn the_real_engine_takes_them_and_is_left_as_it_was() {
    let Some((root, dir)) = engine() else { return };
    let before = drawings::tests::everything(&dir);
    let read = |rel: &str| std::fs::read_to_string(dir.join(rel)).unwrap_or_default();
    let text_of = |id: &str| view(&H, &root).unwrap().items.into_iter().find(|i| i.id == id).unwrap().text;
    let potion = text_of("ITEM_POTION");
    assert!(potion.contains("20"), "{potion}");

    let better = Said { price: Some(150), amount: Some(35), ..says("Zumo Rico") };
    assert_eq!(change(&H, &root, "ITEM_POTION", better.clone()).unwrap(), better);
    let long =
        Said { amount: Some(200), text: Some("Aleja a los salvajes un buen rato.".into()), ..Default::default() };
    change(&H, &root, "ITEM_REPEL", long).unwrap();
    // The name of a berry and the price of what is not sold stay.
    let berry = Said { price: Some(30), ..says("Aranjita") };
    assert_eq!(change(&H, &root, "ITEM_ORAN_BERRY", berry).unwrap(), Said { price: Some(30), ..Default::default() });
    assert!(change(&H, &root, "ITEM_LETTER", Said { price: Some(30), ..Default::default() }).unwrap().nothing());

    let tea = Said { amount: Some(45), price: Some(90), ..says("Té de Ñu") };
    let tea = save(&H, &root, Own { base: Some("ITEM_POTION".into()), says: tea, ..Default::default() }).unwrap();
    assert_eq!((tea.id.as_str(), tea.slot), ("TE_DE_NU", 0));
    let note = Said { text: Some("Es para la señora del faro.".into()), price: Some(5), ..says("Carta Rota") };
    let note = save(&H, &root, Own { says: note, ..Default::default() }).unwrap();
    assert_eq!((note.id.as_str(), note.says.price), ("CARTA_ROTA", None));
    let gem = Own {
        base: Some("ITEM_FIRE_STONE".into()),
        look: Some("ITEM_NUGGET".into()),
        says: says("Piedra Sol Negro"),
        ..Default::default()
    };
    save(&H, &root, gem).unwrap();

    sync(&H, &root).unwrap();
    let (table, parts) = (read(TABLE), read(PARTS));
    // Nobody has said the language of this copy: several of them are said as in a game in English.
    for line in [
        "    [ITEM_POTION].name = COMPOUND_STRING(\"Zumo Rico\"),\n",
        "    [ITEM_POTION].pluralName = COMPOUND_STRING(\"Zumo Ricos\"),\n",
        "    [ITEM_POTION].price = 150,\n",
        "    [ITEM_POTION].holdEffectParam = 35,\n",
        "    [ITEM_POTION].effect = sForgeEfecto_POTION,\n",
        "    [ITEM_REPEL].holdEffectParam = 200,\n",
        "    [ITEM_ORAN_BERRY].price = 30,\n",
        "    [ITEM_FORGE_TE_DE_NU] =\n    {\n        .name = COMPOUND_STRING(\"Té de Ñu\"),\n        .pluralName = COMPOUND_STRING(\"Té de Ñus\"),\n",
        "        .fieldUseFunc = ItemUseOutOfBattle_Medicine,\n",
        "        .iconPic = sForgeIcono_TE_DE_NU,\n",
        "        .pocket = POCKET_KEY_ITEMS,\n",
        "        .fieldUseFunc = ItemUseOutOfBattle_EvolutionStone,\n",
    ] {
        assert!(table.contains(line), "{line}\n{table}");
    }
    let said = said_in(&table, "[ITEM_POTION].description");
    assert!(said.contains("35") && !said.contains("20"), "{said}");
    assert!(
        parts.contains(
            "static const u8 sForgeEfecto_FORGE_TE_DE_NU[10] =\n{\n    [4] = ITEM4_HEAL_HP,\n    [6] = 45,\n};\n"
        ),
        "{parts}"
    );
    assert!(parts.contains("INCGFX_U32(\"graphics/items/forge/te_de_nu.png\", \".4bpp.smol\")"));
    let engine_way = read("src/data/graphics/items.h");
    for way in ["INCGFX_U32(\"graphics/items/icons/potion.png\", \".4bpp.smol\")", "potion.pal\", \".gbapal\")"] {
        assert!(engine_way.contains(way), "{way}");
    }
    let numbers = read(NUMBERS);
    let mine = "    ITEM_FORGE_TE_DE_NU,\n    ITEM_FORGE_CARTA_ROTA,\n    ITEM_FORGE_PIEDRA_SOL_NEGRO,\n";
    assert!(numbers.contains(&format!("{mine}// SeCaVa Forge <<<\n    ITEMS_COUNT,")));
    let info = read(INFO);
    let at = |what: &str| info.find(what).unwrap_or_else(|| panic!("{what}"));
    assert!(at("#include \"forge_items.h\"") < at(FIRST) && at(FIRST) < at("#include \"forge_items_info.h\""));

    // What is read is still the game's, and whoever offers items has the person's.
    let v = view(&H, &root).unwrap();
    assert_eq!(v.items.iter().find(|m| m.id == "ITEM_POTION").unwrap().price != 150, true);
    let data = crate::gamedata::load(&H, &root).unwrap();
    assert_eq!((data.items[0].id.as_str(), data.items[0].name.as_str()), ("ITEM_FORGE_TE_DE_NU", "Té de Ñu"));
    let named = data.items.iter().find(|c| c.id == "ITEM_POTION").unwrap();
    assert!(named.name == "Zumo Rico" && named.english.is_some());
    let kit = crate::pokemon::kit(&H, &root).unwrap();
    assert!(kit.stones.contains(&"ITEM_FORGE_PIEDRA_SOL_NEGRO".to_string()));

    // Its picture is one more to draw, and what it is drawn like stays when something else of it changes.
    let subject = Subject::Item { id: constant("TE_DE_NU") };
    let mut sheet = drawings::open(&H, &root, &subject).unwrap().sheet;
    let first = sheet.poses[0].clone();
    sheet.poses[0] = first.chars().rev().collect();
    drawings::save(&H, &root, &subject, &sheet, false).unwrap();
    let dearer = Own { says: Said { price: Some(95), ..tea.says.clone() }, ..tea.clone() };
    save(&H, &root, dearer.clone()).unwrap();
    assert_eq!(drawings::open(&H, &root, &subject).unwrap().sheet.poses[0], sheet.poses[0]);
    assert_eq!(drawings::view_changed(&H, &root).into_iter().collect::<Vec<_>>(), [subject.clone()]);
    save(&H, &root, Own { look: Some("ITEM_NUGGET".into()), ..dearer }).unwrap();
    assert_ne!(drawings::open(&H, &root, &subject).unwrap().sheet.poses[0], sheet.poses[0]);

    remove(&H, &root, "TE_DE_NU").unwrap();
    sync(&H, &root).unwrap();
    // The one after it keeps its number.
    assert!(read(NUMBERS).contains("    ITEM_FORGE__LIBRE_0,\n    ITEM_FORGE_CARTA_ROTA,\n"));
    assert!(read(TABLE).contains("    [ITEM_FORGE__LIBRE_0] =\n    {\n        .name = gQuestionMarksItemName,\n"));
    assert!(!dir.join("graphics/items/forge/te_de_nu.png").exists());

    for id in ["ITEM_POTION", "ITEM_REPEL", "ITEM_ORAN_BERRY"] {
        assert!(change(&H, &root, id, Said::default()).unwrap().nothing());
    }
    remove(&H, &root, "CARTA_ROTA").unwrap();
    remove(&H, &root, "PIEDRA_SOL_NEGRO").unwrap();
    sync(&H, &root).unwrap();
    assert!(drawings::tests::everything(&dir) == before);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// What a line of the table says, as far as the end of the entry.
fn said_in(table: &str, what: &str) -> String {
    let at = table.find(what).unwrap();
    table[at..].split_once("),\n").unwrap().0.to_string()
}

/// With `FORGE_TEST_DECOMP`: what cannot be is told before it is kept.
#[test]
fn what_is_wrong_with_an_item() {
    let Some((root, dir)) = engine() else { return };
    let code = |s: Said| {
        let e = change(&H, &root, "ITEM_POTION", s).unwrap_err();
        assert_eq!(e.code, "item_invalid");
        e.detail.split(' ').next().unwrap().to_string()
    };
    assert_eq!(code(says(" ")), "name_empty");
    assert_eq!(code(says("Nombre larguísimo ya")), "name_long");
    assert_eq!(code(says("Zumo {A}")), "char");
    assert_eq!(code(Said { plural: Some("Muchísimas pocioncitas".into()), ..says("Zumo") }), "plural_long");
    assert_eq!(code(Said { text: Some("palabra ".repeat(20)), ..Default::default() }), "text_long");
    assert_eq!(code(Said { price: Some(MAX_PRICE + 1), ..Default::default() }), "price");
    assert_eq!(code(Said { amount: Some(251), ..Default::default() }), "amount");
    assert!(change(&H, &root, "ITEM_NOPE", says("A")).is_err());
    let own = |base: Option<&str>, look: Option<&str>, says: Said| {
        let some = |s: Option<&str>| s.map(str::to_string);
        save(&H, &root, Own { base: some(base), look: some(look), says, ..Default::default() }).unwrap_err().detail
    };
    // One that does nothing has to say what it is.
    assert_eq!(own(None, None, says("Carta")), "text_empty ");
    assert_eq!(own(Some("ITEM_TM_TOXIC"), None, says("Copia")), "base ITEM_TM_TOXIC");
    assert_eq!(own(Some("ITEM_POTION"), Some("ITEM_NOPE"), says("Copia")), "look ITEM_NOPE");
    assert!(view(&H, &root).unwrap().own.is_empty());
    // The same as in the game is nothing changed.
    let same = view(&H, &root).unwrap().items.into_iter().find(|m| m.id == "ITEM_POTION").unwrap();
    let kept = Said {
        plural: Some(same.plural),
        price: Some(same.price),
        text: Some(same.text),
        amount: Some(20),
        ..says(same.english.as_ref().unwrap_or(&same.name))
    };
    assert!(change(&H, &root, "ITEM_POTION", kept).unwrap().nothing());
    std::fs::remove_dir_all(&dir).unwrap();
}

/// With `FORGE_TEST_DECOMP`: a new item is the same each time the game is made, whatever the rules say of the one it is
/// like, and it can still be changed.
#[test]
fn the_rules_do_not_change_what_a_new_one_is() {
    let Some((root, dir)) = engine() else { return };
    let base = "ITEM_EXP_SHARE";
    let mine =
        save(&H, &root, Own { base: Some(base.into()), says: says("Reparto Mío"), ..Default::default() }).unwrap();
    let rules = r#"{"format":1,"share":"item","share_flag":"FLAG_UNUSED_0x020"}"#;
    std::fs::write(dir.join(crate::rules::FILE), rules).unwrap();
    // As the game is made: the items first and then the rules.
    let made = || {
        sync(&H, &root).unwrap();
        crate::rules::sync(&H, &root).unwrap();
        std::fs::read_to_string(dir.join(TABLE)).unwrap()
    };
    let first = made();
    let item = std::fs::read_to_string(dir.join("include/config/item.h")).unwrap();
    assert!(item.contains("#define I_EXP_SHARE_ITEM GEN_6"), "{item}");
    assert_eq!(made(), first);
    let entry = first.split_once("[ITEM_FORGE_REPARTO_MIO] =").unwrap().1;
    assert!(entry.contains(".pocket = POCKET_ITEMS,") && !entry.contains(".importance"), "{entry}");
    let of = view(&H, &root).unwrap().items.into_iter().find(|i| i.id == base).unwrap();
    assert!(of.copies && of.price > 0, "{of:?}");
    save(&H, &root, Own { says: says("Reparto Tuyo"), ..mine }).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
}

/// With `FORGE_TEST_DECOMP`: in a game in English, the Spanish name Forge shows is another one, and can be given.
#[test]
fn the_name_that_is_shown_can_be_given() {
    let Some((root, dir)) = engine() else { return };
    let potion = view(&H, &root).unwrap().items.into_iter().find(|i| i.id == "ITEM_POTION").unwrap();
    let shown = change(&H, &root, "ITEM_POTION", says(&potion.name)).unwrap();
    assert_eq!(shown.name, potion.english.is_some().then(|| potion.name.clone()));
    assert!(change(&H, &root, "ITEM_POTION", says(potion.in_the_game())).unwrap().nothing());
    std::fs::remove_dir_all(&dir).unwrap();
}
