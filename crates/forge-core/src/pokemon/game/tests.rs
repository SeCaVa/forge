use super::super::tests::engine;
use super::*;

const H: Host = Host::Native;

/// With `FORGE_TEST_DECOMP`: every Pokémon that can be changed is read whole, and said again as it is it is the same.
#[test]
fn every_pokemon_of_the_real_game() {
    let Ok(root) = std::env::var("FORGE_TEST_DECOMP") else { return };
    let mut r = Reader::unchanged(&H, &root).unwrap();
    let bases = r.bases().unwrap();
    assert!(bases.len() > 900, "{}", bases.len());
    let (mut asked, mut turns) = (0, 0);
    for id in &bases {
        let w = r.whole(id).unwrap_or_else(|e| panic!("{id}: {e:?}"));
        assert!(!w.name.is_empty() && w.catch <= MAX_CATCH && w.exp <= MAX_EXP, "{id} {w:?}");
        assert!(w.turns.iter().all(|t| w.model.evolves.contains(&t.species)), "{id}");
        assert!(!w.turns.is_empty() || w.model.evolves.iter().all(|e| e.ends_with("_TOTEM")), "{id} {w:?}");
        turns += w.turns.len();
        asked += w.turns.iter().filter(|t| t.how.is_some()).count();
    }
    // Nearly all of the ways are ones there is a question for.
    assert!(turns > 400 && asked * 3 > turns * 2, "{asked} of {turns}");
    let of = |id: &str| original(&H, &root, id).unwrap();
    let how = |id: &str| of(id).turns.into_iter().map(|t| t.how).collect::<Vec<_>>();
    assert_eq!(how("SPECIES_TREECKO"), [Some(How::Level { level: 16 })]);
    assert_eq!(how("SPECIES_GOLBAT"), [Some(How::Friendship)]);
    assert_eq!(how("SPECIES_MACHOKE").first(), Some(&Some(How::Trade)));
    assert_eq!(how("SPECIES_STARYU"), [Some(How::Item { item: "ITEM_WATER_STONE".into() })]);
    assert!(how("SPECIES_EEVEE").contains(&None) && how("SPECIES_SCEPTILE").is_empty());
    let tree = of("SPECIES_TREECKO");
    assert_eq!((tree.name.as_str(), tree.catch, tree.exp), ("Treecko", 45, 62));
}

fn learned(level: u32, id: &str) -> Learned {
    Learned { level, id: id.into() }
}

/// With `FORGE_TEST_DECOMP`: what the person changes reaches the engine and everybody who asks for that Pokémon and,
/// given back, nothing is left.
#[test]
fn the_real_engine_takes_them_and_is_left_as_it_was() {
    let Some((root, dir)) = engine() else { return };
    let before = crate::drawings::tests::everything(&dir);
    let read = |rel: &str| std::fs::read_to_string(dir.join(rel)).unwrap_or_default();
    let was = original(&H, &root, "SPECIES_POLIWHIRL").unwrap();
    let mut turns = was.turns.clone();
    assert!(turns[0].how.is_some() && turns.iter().any(|t| t.how.is_none()), "{turns:?}");
    // The first one another way, a new one, and the rest as they were.
    turns[0].how = Some(How::Level { level: 30 });
    turns.insert(1, Turn { species: "SPECIES_TORCHIC".into(), how: Some(How::Friendship) });
    let asked = Change {
        name: Some("Chispita".into()),
        types: Some(vec!["TYPE_ICE".into(), "TYPE_ICE".into()]),
        stats: Some([90, 91, 92, 93, 94, 95]),
        abilities: Some(["ABILITY_TORRENT".into(), "ABILITY_NONE".into(), "ABILITY_NONE".into()]),
        moves: Some(vec![learned(9, "MOVE_SURF"), learned(1, "MOVE_POUND")]),
        dex: Some(Dex { category: "Gota".into(), height: 199, weight: 9000, text: "Vive en los charcos.".into() }),
        evolves: Some(turns),
        catch: Some(3),
        exp: Some(300),
        motion: Default::default(),
        forms: Vec::new(),
    };
    let kept = change(&H, &root, "SPECIES_POLIWHIRL", asked.clone()).unwrap();
    assert_eq!(kept.types, Some(vec!["TYPE_ICE".to_string()]));
    assert!(kept.forms.is_empty());
    let renamed = Change { name: Some("Rayito".into()), ..Default::default() };
    let forms = change(&H, &root, "SPECIES_PIKACHU", renamed).unwrap().forms;
    assert!(forms.contains(&"SPECIES_PIKACHU_COSPLAY".to_string()), "{forms:?}");
    sync(&H, &root).unwrap();

    let table = read(TABLE);
    for line in [
        "[SPECIES_POLIWHIRL].speciesName = _(\"Chispita\"),",
        "[SPECIES_PIKACHU_COSPLAY].speciesName = _(\"Rayito\"),",
        "[SPECIES_POLIWHIRL].types = MON_TYPES(TYPE_ICE),",
        "[SPECIES_POLIWHIRL].baseHP = 90,",
        "[SPECIES_POLIWHIRL].baseSpeed = 95,",
        "[SPECIES_POLIWHIRL].abilities = { ABILITY_TORRENT, ABILITY_NONE, ABILITY_NONE },",
        "[SPECIES_POLIWHIRL].levelUpLearnset = sForge_juego_moves_POLIWHIRL,",
        "[SPECIES_POLIWHIRL].categoryName = _(\"Gota\"),",
        "[SPECIES_POLIWHIRL].catchRate = 3,",
        "[SPECIES_POLIWHIRL].expYield = 300,",
    ] {
        assert!(table.contains(&format!("    {line}\n")), "{line}\n{table}");
    }
    let said = table.split_once("[SPECIES_POLIWHIRL].evolutions = EVOLUTION(").unwrap().1.lines().next().unwrap();
    let friend = "{EVO_LEVEL, 0, SPECIES_TORCHIC, CONDITIONS({IF_MIN_FRIENDSHIP, FRIENDSHIP_EVO_THRESHOLD})}";
    assert!(said.starts_with(&format!("{{EVO_LEVEL, 30, {}}}, {friend}, ", was.turns[0].species)), "{said}");
    // Politoed has two ways of the game's own, and both stay.
    assert_eq!(turns_of(&format!("EVOLUTION({}", said.trim_end_matches(','))).len(), 4);
    assert_eq!((was.turns.len(), said.matches("SPECIES_POLITOED").count()), (2, 2), "{said}");
    let list = "static const struct LevelUpMove sForge_juego_moves_POLIWHIRL[] = {\n    LEVEL_UP_MOVE(1, MOVE_POUND),\n    LEVEL_UP_MOVE(9, MOVE_SURF),\n    LEVEL_UP_END\n};\n";
    assert!(read(CODE).contains(list), "{}", read(CODE));
    // In the lists of the Pokédex it goes where its new name, height and weight say.
    let orders = read(ORDERS);
    let place = |list: &str, who: &str| {
        let list = orders.split_once(&format!("gPokedexOrder_{list}[]")).unwrap().1;
        let line = format!("    NATIONAL_DEX_{who},");
        list.lines().take_while(|l| *l != "};").position(|l| l.starts_with(&line)).unwrap()
    };
    assert!(place("Alphabetical", "CHIMCHAR") < place("Alphabetical", "POLIWHIRL"));
    assert!(place("Alphabetical", "POLIWHIRL") < place("Alphabetical", "CLEFFA"));
    assert!(place("Weight", "STEELIX") < place("Weight", "POLIWHIRL"));
    assert_eq!(orders.matches("\n    NATIONAL_DEX_POLIWHIRL,").count(), 3);

    // Whoever asks for it gets it so, and one of the person's that is like it takes all of that but who it is.
    let m = model(&H, &root, "SPECIES_POLIWHIRL").unwrap();
    assert_eq!((m.stats, &m.types), ([90, 91, 92, 93, 94, 95], &vec!["TYPE_ICE".to_string()]));
    assert_eq!(m.moves, asked.moves.clone().unwrap());
    assert_eq!(original(&H, &root, "SPECIES_POLIWHIRL").unwrap(), was);
    let name = |id: &str| {
        let data = crate::gamedata::load(&H, &root).unwrap();
        data.species.into_iter().find(|c| c.id == id).unwrap().name
    };
    assert_eq!(name("SPECIES_POLIWHIRL"), "Chispita");
    assert!(name("SPECIES_PIKACHU").starts_with("Rayito") && name("SPECIES_PIKACHU_COSPLAY").starts_with("Rayito ("));
    let own = super::super::tests::own("", 0, "SPECIES_POLIWHIRL");
    let own = save(
        &H,
        &root,
        Monster { from: Some(Evolution { species: "SPECIES_POLIWHIRL".into(), how: How::Trade }), ..own },
        None,
        None,
    )
    .unwrap();
    sync(&H, &root).unwrap();
    let table = read(TABLE);
    let entry = body_of(&table, &constant(&own.id)).unwrap();
    assert!(entry.contains(".baseHP = 90,") && entry.contains(".catchRate = 3,"), "{entry}");
    // It is the last thing said that counts, and it has everything it turns into.
    let last = table.rsplit_once("[SPECIES_POLIWHIRL].evolutions = EVOLUTION(").unwrap().1;
    assert!(last.starts_with(&format!("{{EVO_TRADE, 0, {}}}, {{EVO_LEVEL, 30, ", constant(&own.id))), "{last}");
    assert!(last.contains("SPECIES_TORCHIC"));

    // A Pokémon of the person's it turns into, and the move it learns, may be taken away.
    let mine = Turn { species: constant(&own.id), how: Some(How::Trade) };
    change(&H, &root, "SPECIES_TREECKO", Change { evolves: Some(vec![mine]), ..Default::default() }).unwrap();
    remove(&H, &root, &own.id).unwrap();
    assert_eq!(load(&H, &root).unwrap()["SPECIES_TREECKO"].evolves, Some(Vec::new()));
    sync(&H, &root).unwrap();
    assert!(read(TABLE).contains("    [SPECIES_TREECKO].evolutions = NULL,\n"));
    forget_move(&H, &root, "MOVE_POUND").unwrap();
    assert_eq!(load(&H, &root).unwrap()["SPECIES_POLIWHIRL"].moves, Some(vec![learned(9, "MOVE_SURF")]));
    let issues = view(&H, &root).unwrap().issues;
    assert_eq!(
        issues.iter().map(|i| (i.id.as_str(), i.code)).collect::<Vec<_>>(),
        [("SPECIES_POLIWHIRL", "moves_first")]
    );

    for id in ["SPECIES_POLIWHIRL", "SPECIES_TREECKO", "SPECIES_PIKACHU"] {
        assert!(change(&H, &root, id, Change::default()).unwrap().nothing());
    }
    sync(&H, &root).unwrap();
    assert!(crate::drawings::tests::everything(&dir) == before);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// With `FORGE_TEST_DECOMP`: what cannot be is told before it is kept, and what is the same is not kept.
#[test]
fn what_is_wrong_with_a_change() {
    let Some((root, dir)) = engine() else { return };
    let code = |c: Change| {
        let e = change(&H, &root, "SPECIES_TREECKO", c).unwrap_err();
        assert_eq!(e.code, "pokemon_invalid");
        e.detail.split(' ').next().unwrap().to_string()
    };
    let none = Change::default;
    assert_eq!(code(Change { name: Some("Nombre larguísimo".into()), ..none() }), "name_long");
    assert_eq!(code(Change { catch: Some(0), ..none() }), "catch");
    assert_eq!(code(Change { exp: Some(1000), ..none() }), "exp");
    let itself = Turn { species: "SPECIES_TREECKO".into(), how: Some(How::Trade) };
    assert_eq!(code(Change { evolves: Some(vec![itself]), ..none() }), "evolves_itself");
    let was = original(&H, &root, "SPECIES_TREECKO").unwrap();
    let same = Change {
        name: Some(was.name),
        types: Some(was.model.types),
        stats: Some(was.model.stats),
        moves: Some(was.model.moves),
        dex: Some(was.model.dex),
        evolves: Some(was.turns),
        catch: Some(was.catch),
        ..none()
    };
    assert!(change(&H, &root, "SPECIES_TREECKO", same).unwrap().nothing());
    std::fs::remove_dir_all(&dir).unwrap();
}

/// With `FORGE_TEST_DECOMP`: what the Pokédex says of each one is known, and to change something of it nothing else has
/// to be made up: not the text, nor a height or a weight that nobody could ask for.
#[test]
fn a_touch_to_the_pokedex_of_every_pokemon() {
    let Ok(root) = std::env::var("FORGE_TEST_DECOMP") else { return };
    let known = Known::load(&H, &root, &[], None).unwrap();
    let mut r = Reader::unchanged(&H, &root).unwrap();
    let mut wrong = Vec::new();
    for id in r.bases().unwrap() {
        let was = r.whole(&id).unwrap().model.dex;
        if was.text.is_empty() {
            wrong.push(format!("{id} no text"));
        }
        let touched = [
            Dex { category: "Gota".into(), ..was.clone() },
            Dex { text: "Vive en los charcos.".into(), ..was.clone() },
            Dex { height: 7, ..was.clone() },
        ];
        for dex in touched {
            let problems = Change { dex: Some(dex), ..Default::default() }.problems(&id, &known, || Some(was.clone()));
            wrong.extend(problems.into_iter().map(|(code, detail)| format!("{id} {code} {detail}")));
        }
    }
    assert!(wrong.is_empty(), "{}\n{}", wrong.len(), wrong.join("\n"));
    let dex = |id: &str| original(&H, &root, id).unwrap().model.dex;
    let (pikachu, eevee) = (dex("SPECIES_PIKACHU").text, dex("SPECIES_EEVEE").text);
    assert!(pikachu.len() > 40 && eevee.len() > 40 && pikachu != eevee, "{pikachu} {eevee}");
    assert_eq!(dex("SPECIES_ETERNATUS_ETERNAMAX").height, 1000);
    // Somebody else's size or text is still out of the question.
    let codes = |id: &str, dex: Dex| -> Vec<&str> {
        let change = Change { dex: Some(dex), ..Default::default() };
        change.problems(id, &known, || came(&H, &root, id)).into_iter().map(|p| p.0).collect()
    };
    let tree = dex("SPECIES_TREECKO");
    assert_eq!(codes("SPECIES_TREECKO", Dex { height: 1000, weight: 1, ..tree.clone() }), ["size"]);
    assert_eq!(codes("SPECIES_TREECKO", Dex { text: "palabra ".repeat(60), ..tree }), ["text_long"]);
    assert_eq!(codes("SPECIES_VENUSAUR_GMAX", Dex { weight: 10000, ..dex("SPECIES_VENUSAUR_GMAX") }), ["size"]);
}

/// With `FORGE_TEST_DECOMP`: a giant one and one with a text of several can be touched, by themselves and as the ones
/// the person's own are like, and what is not touched is as the engine writes it.
#[test]
fn what_is_not_touched_of_the_pokedex_stays() {
    let Some((root, dir)) = engine() else { return };
    let dex = |id: &str| original(&H, &root, id).unwrap().model.dex;
    let giant = Dex { category: "Gota".into(), ..dex("SPECIES_VENUSAUR_GMAX") };
    assert_eq!(giant.weight, 0);
    let touched = |dex: &Dex| Change { dex: Some(dex.clone()), ..Default::default() };
    change(&H, &root, "SPECIES_VENUSAUR_GMAX", touched(&giant)).unwrap();
    let was = dex("SPECIES_EEVEE");
    let tall = Dex { height: was.height + 1, ..was.clone() };
    change(&H, &root, "SPECIES_EEVEE", touched(&tall)).unwrap();
    let own = |id: &str, dex: &Dex| {
        let own = Monster { dex: Some(dex.clone()), ..super::super::tests::own("", 0, id) };
        save(&H, &root, own, None, None).unwrap().id
    };
    let mine = [own("SPECIES_VENUSAUR_GMAX", &giant), own("SPECIES_EEVEE", &tall)];
    assert!(check(&H, &root, &crate::gamedata::load(&H, &root).unwrap()).unwrap().is_empty());
    sync(&H, &root).unwrap();
    let table = std::fs::read_to_string(dir.join(TABLE)).unwrap();
    assert!(!table.contains("].description = "), "{table}");
    assert!(table.contains("    [SPECIES_VENUSAUR_GMAX].categoryName = _(\"Gota\"),\n"));
    for (id, text) in mine.iter().zip(["COMPOUND_STRING(", "gEeveePokedexText"]) {
        let entry = body_of(&table, &constant(id)).unwrap();
        assert!(entry.contains(&format!(".description = {text}")), "{entry}");
    }
    assert_eq!(model(&H, &root, "SPECIES_EEVEE").unwrap().dex, tall);
    // With another text, that one.
    let told = Dex { text: "Vive en los charcos.".into(), ..tall };
    change(&H, &root, "SPECIES_EEVEE", touched(&told)).unwrap();
    sync(&H, &root).unwrap();
    let table = std::fs::read_to_string(dir.join(TABLE)).unwrap();
    assert!(table.contains("    [SPECIES_EEVEE].description = COMPOUND_STRING("), "{table}");
    assert_eq!(model(&H, &root, "SPECIES_EEVEE").unwrap().dex, told);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Where each one is in one of the lists of the Pokédex, not counting what is not one of them.
fn place(orders: &str, list: &str, who: &str) -> usize {
    let list = orders.split_once(&format!("gPokedexOrder_{list}[]")).unwrap().1;
    let line = format!("    NATIONAL_DEX_{who},");
    let mut all = list.lines().take_while(|l| *l != "};").filter(|l| l.starts_with("    NATIONAL_DEX_"));
    all.position(|l| l.starts_with(&line)).unwrap_or_else(|| panic!("{who}"))
}

/// With `FORGE_TEST_DECOMP`: all the shapes of a Pokémon have the last name given to any of them, also the ones with
/// something else changed.
#[test]
fn a_name_is_for_all_the_shapes() {
    let Some((root, dir)) = engine() else { return };
    let read = |rel: &str| std::fs::read_to_string(dir.join(rel)).unwrap();
    let name = |id: &str, name: &str| {
        let kept = change(&H, &root, id, Change { name: Some(name.into()), ..Default::default() }).unwrap();
        sync(&H, &root).unwrap();
        kept.name
    };
    // What everybody is offered and what the game will say, of each shape.
    let named = || {
        let data = crate::gamedata::load(&H, &root).unwrap();
        let table = read(TABLE);
        let of = |id: &str| {
            let shown = data.species.iter().find(|c| c.id == id).unwrap().name.clone();
            let line = format!("[{id}].speciesName = _(\"");
            let said: Vec<&str> = table.split(&line).skip(1).map(|t| t.split_once('"').unwrap().0).collect();
            assert!(said.len() < 2, "{table}");
            (shown.split(" (").next().unwrap().to_string(), said.concat())
        };
        ["SPECIES_RAICHU", "SPECIES_RAICHU_ALOLA", "SPECIES_RAICHU_MEGA_X"].map(of)
    };
    let all = |name: &str| std::array::from_fn(|_| (name.to_string(), name.to_string()));

    let quick = Change { stats: Some([1, 2, 3, 4, 5, 200]), ..Default::default() };
    change(&H, &root, "SPECIES_RAICHU_ALOLA", quick.clone()).unwrap();
    name("SPECIES_RAICHU", "Rayito");
    assert_eq!(named(), all("Rayito"));
    assert!(read(TABLE).contains("    [SPECIES_RAICHU_ALOLA].baseSpeed = 200,\n"));
    // It is sorted by its name whoever it was given to.
    let sorted = |before: &str, after: &str| {
        let orders = read(ORDERS);
        let at = |who: &str| place(&orders, "Alphabetical", who);
        assert!(at(before) < at("RAICHU") && at("RAICHU") < at(after));
    };
    sorted("RATTATA", "RAYQUAZA");
    // From another shape, and from the first one again.
    let kept = Change { name: Some("Surfero".into()), ..quick.clone() };
    change(&H, &root, "SPECIES_RAICHU_ALOLA", kept).unwrap();
    sync(&H, &root).unwrap();
    assert_eq!(named(), all("Surfero"));
    sorted("SUNKERN", "SURSKIT");
    name("SPECIES_RAICHU", "Rayito");
    assert_eq!(named(), all("Rayito"));
    assert_eq!(load(&H, &root).unwrap()["SPECIES_RAICHU_ALOLA"], quick);

    // A project from before, with two names: the same one is told and written.
    let mut two = load(&H, &root).unwrap();
    let forms = ["SPECIES_RAICHU", "SPECIES_RAICHU_MEGA_X"].map(String::from).to_vec();
    two.insert("SPECIES_RAICHU_ALOLA".into(), Change { name: Some("Surfero".into()), forms, ..quick.clone() });
    store(&files(&H, &root), two).unwrap();
    sync(&H, &root).unwrap();
    assert!(named().iter().all(|(shown, said)| shown == said), "{:?}", named());

    // The name of the game, given to any of them, is the one they all have.
    assert_eq!(name("SPECIES_RAICHU_MEGA_X", "Raichu"), None);
    assert_eq!(named(), std::array::from_fn(|_| ("Raichu".to_string(), String::new())));
    assert_eq!(load(&H, &root).unwrap().into_iter().collect::<Vec<_>>(), [("SPECIES_RAICHU_ALOLA".into(), quick)]);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// With `FORGE_TEST_DECOMP`: the Pokédex sorts by their new name and size the ones whose first shape has a surname too.
#[test]
fn the_ones_with_a_surname_move_in_the_pokedex() {
    let Some((root, dir)) = engine() else { return };
    let read = || std::fs::read_to_string(dir.join(ORDERS)).unwrap();
    let before = read();
    let dex = original(&H, &root, "SPECIES_DEOXYS_NORMAL").unwrap().model.dex;
    let small =
        Change { name: Some("Zafiro".into()), dex: Some(Dex { height: 1, weight: 1, ..dex }), ..Default::default() };
    change(&H, &root, "SPECIES_DEOXYS_NORMAL", small).unwrap();
    // The size of the shape the Pokédex does not sort by changes nothing there.
    let dex = original(&H, &root, "SPECIES_GIRATINA_ORIGIN").unwrap().model.dex;
    let light = Change { dex: Some(Dex { height: 1, weight: 1, ..dex }), ..Default::default() };
    change(&H, &root, "SPECIES_GIRATINA_ORIGIN", light).unwrap();
    sync(&H, &root).unwrap();
    let now = read();
    let between = |list: &str, a: &str, who: &str, b: &str| {
        let at = |who: &str| place(&now, list, who);
        assert!(at(a) < at(who) && at(who) < at(b), "{list}: {a} {} {who} {} {b} {}", at(a), at(who), at(b));
    };
    between("Alphabetical", "ZACIAN", "DEOXYS", "ZAMAZENTA");
    for (list, tiny) in [("Weight", "GASTLY"), ("Height", "JOLTIK")] {
        between(list, tiny, "DEOXYS", "PIKACHU");
        assert_eq!(place(&now, list, "GIRATINA"), place(&before, list, "GIRATINA"));
    }
    // Nobody is lost nor twice.
    let count = |text: &str| text.matches("\n    NATIONAL_DEX_").count();
    assert_eq!((count(&now), now.matches("\n    NATIONAL_DEX_DEOXYS,").count()), (count(&before), 3));
    // One of the person's own goes by what it is called now, not by its first name.
    let own = super::super::tests::own("", 0, "SPECIES_TREECKO");
    let own = save(&H, &root, own, None, None).unwrap();
    save(&H, &root, Monster { name: "Zambra".into(), ..own.clone() }, None, None).unwrap();
    sync(&H, &root).unwrap();
    let orders = read();
    let at = |who: &str| place(&orders, "Alphabetical", who);
    let mine = format!("FORGE_{}", own.id);
    assert!(at("ZAMAZENTA") < at(&mine) && at(&mine) < at("ZANGOOSE"), "{}", at(&mine));
    remove(&H, &root, &own.id).unwrap();
    for id in ["SPECIES_DEOXYS_NORMAL", "SPECIES_GIRATINA_ORIGIN"] {
        change(&H, &root, id, Change::default()).unwrap();
    }
    sync(&H, &root).unwrap();
    assert!(read() == before);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// With `FORGE_TEST_DECOMP`: in a game in English, the Spanish name Forge shows is another one, and can be given.
#[test]
fn the_name_that_is_shown_can_be_given() {
    let Some((root, dir)) = engine() else { return };
    let tusk = original(&H, &root, "SPECIES_GREAT_TUSK").unwrap();
    let name = |name: &str| Change { name: Some(name.into()), ..Default::default() };
    let shown = change(&H, &root, "SPECIES_GREAT_TUSK", name(&tusk.name)).unwrap();
    assert_eq!(shown.name, tusk.english.is_some().then(|| tusk.name.clone()));
    let own = tusk.english.as_ref().unwrap_or(&tusk.name);
    assert!(change(&H, &root, "SPECIES_GREAT_TUSK", name(own)).unwrap().nothing());
    std::fs::remove_dir_all(&dir).unwrap();
}
