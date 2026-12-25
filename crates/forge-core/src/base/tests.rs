use super::*;
use std::path::{Path, PathBuf};

const HOST: Host = Host::Native;

/// A copy of the parts of the real engine this module reads and writes, for a project of one of the two games.
/// `FORGE_TEST_DECOMP=/path/to/pokeemerald-expansion` (the checkout itself is only read).
fn engine(game: Game) -> Option<(String, PathBuf)> {
    let from = PathBuf::from(std::env::var("FORGE_TEST_DECOMP").ok()?);
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let to = std::env::temp_dir().join(format!("forge-base-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&to);
    fn copy(from: &Path, to: &Path) {
        if from.is_dir() {
            std::fs::create_dir_all(to).unwrap();
            for e in std::fs::read_dir(from).unwrap() {
                let e = e.unwrap();
                copy(&e.path(), &to.join(e.file_name()));
            }
        } else {
            std::fs::create_dir_all(to.parent().unwrap()).unwrap();
            std::fs::copy(from, to).unwrap();
        }
    }
    for rel in [
        "charmap.txt",
        "data/event_scripts.s",
        "data/layouts",
        "data/maps",
        "data/scripts",
        "data/text",
        "include",
        "src/battle_main.c",
        "src/battle_setup.c",
        "src/data",
        "src/event_data.c",
        "src/event_object_movement.c",
        "src/fonts.c",
    ] {
        copy(&from.join(rel), &to.join(rel));
    }
    std::fs::create_dir_all(to.join("forge")).unwrap();
    let game = if game == Game::Firered { "firered" } else { "emerald" };
    // What it is called says which language the engine is in.
    let repo = if from.ends_with("pokeemerald-expansion-castellano") { crate::project::SPANISH_REPO } else { "" };
    let manifest = serde_json::json!({ "format": 1, "name": "P", "game": game, "engine": { "repo": repo, "tag": "" } });
    std::fs::write(to.join("forge/proyecto.json"), manifest.to_string()).unwrap();
    Some((to.to_string_lossy().to_string(), to))
}

/// Everything there is, but what is Forge's own.
/// Every file of the project but the copies of other moments, that are of another part.
fn everything(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut out = BTreeMap::new();
    let mut next = vec![dir.to_path_buf()];
    while let Some(at) = next.pop() {
        for e in std::fs::read_dir(at).unwrap() {
            let path = e.unwrap().path();
            let rel = path.strip_prefix(dir).unwrap().to_path_buf();
            if path.is_dir() {
                next.extend((rel != Path::new("forge/copias")).then_some(path));
            } else {
                out.insert(rel, std::fs::read(&path).unwrap());
            }
        }
    }
    out
}

fn differs(dir: &Path, was: &BTreeMap<PathBuf, Vec<u8>>) -> Vec<String> {
    let now = everything(dir);
    let mut out: Vec<String> = Vec::new();
    for rel in was.keys().chain(now.keys()).collect::<BTreeSet<_>>() {
        if was.get(rel) != now.get(rel) {
            out.push(rel.to_string_lossy().to_string());
        }
    }
    out
}

/// Every text of the real game that somebody says somewhere can be shown, and written again without losing any of
/// what it had inside.
#[test]
fn reads_what_the_real_game_says() {
    let Ok(root) = std::env::var("FORGE_TEST_DECOMP") else { return };
    let scripts = Scripts::load(&HOST, &root).unwrap();
    let named = scripts.named();
    let font = Font::load(&HOST, &root).unwrap();
    let (mut said, mut odd, mut kinds) = (BTreeSet::new(), Vec::new(), BTreeMap::new());
    let (mut pieces, mut moved) = (0, 0);
    for file in std::fs::read_dir(format!("{root}/data/maps")).unwrap() {
        let map = file.unwrap().file_name().to_string_lossy().to_string();
        let Ok(text) = std::fs::read_to_string(format!("{root}/{}", map_file(&map))) else { continue };
        let lists = Lists::read(&text);
        let of_map = [&lists.people, &lists.signs, &lists.steps].into_iter().flatten();
        let labels = of_map.map(|raw| word(&json(raw), "script").to_string());
        for label in labels.chain(scripts.arrivals(&map).into_iter().map(|a| a.label)) {
            said.extend(scripts.follow(&label).said.into_iter().map(|s| s.label));
        }
    }
    assert!(said.len() > 6000, "{}", said.len());
    for label in &said {
        let Some(words) = words_of(&scripts, &named, &Changes::default(), label) else {
            pieces += 1;
            continue;
        };
        for tag in &words.tags {
            *kinds.entry(tag.kind).or_insert(0) += 1;
        }
        let typed = words.typed(&font);
        assert!(!typed.contains(['\\', '$']), "{label}: {typed}");
        // An empty text is one a script fills by itself.
        if typed.is_empty() {
            continue;
        }
        let made = match words.made(&font, &typed) {
            Ok(made) => made,
            Err(e) => {
                odd.push(format!("{label}: {} {}", e.code, e.detail));
                continue;
            }
        };
        let codes = |s: &str| s.matches('{').count() - s.matches("{KUN}").count();
        if codes(&made) != codes(&words.body) {
            odd.push(format!("{label}: {} / {made}", words.body));
        }
        // Whatever lines it is put in, it is typed the same.
        let again = Words { body: made.clone(), tags: words.tags.clone(), word: words.word }.typed(&font);
        let plain = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
        if plain(&again) != plain(&typed) {
            odd.push(format!("{label}: {typed:?} / {again:?}"));
        }
        moved += (again != typed) as usize;
    }
    // Those with something only known while playing may be put in lines of another length, and a few are put together
    // from pieces.
    assert!(pieces < 5 && moved < 40, "{pieces} {moved}");
    assert!(kinds.len() > 12, "{kinds:?}");
    assert!(odd.is_empty(), "{} of {}:\n{}", odd.len(), said.len(), odd.join("\n"));
}

/// The lists of every map of the real engine can be emptied and come back letter by letter.
#[test]
fn every_real_map_comes_back() {
    let Ok(root) = std::env::var("FORGE_TEST_DECOMP") else { return };
    let mut count = 0;
    for file in std::fs::read_dir(format!("{root}/data/maps")).unwrap() {
        let map = file.unwrap().file_name().to_string_lossy().to_string();
        let Ok(text) = std::fs::read_to_string(format!("{root}/{}", map_file(&map))) else { continue };
        let mut place = Place::default();
        let lists = place.settle(&text);
        assert_eq!(place.applied(&text, &lists, None), text, "{map}");
        for (n, raw) in lists.people.iter().enumerate() {
            let at = Tile { x: 0, y: 0 };
            let change = Change { gone: n % 2 == 0, at: Some(at), way: Some(Way::Wander), ..Default::default() };
            place.set(&lists, n, change).unwrap();
            assert!(json(raw)["script"].is_string() || json(raw)["type"] == "clone", "{map} {raw}");
        }
        let all = |list: &[String]| -> Vec<people::Taken> {
            list.iter().enumerate().map(|(n, was)| people::Taken { n, was: was.clone() }).collect()
        };
        (place.signs, place.steps) = (all(&lists.signs), all(&lists.steps));
        let empty = place.applied(&text, &lists, None);
        let v: Value = serde_json::from_str(&empty).unwrap();
        let left = |key: &str| v[key].as_array().map_or(0, Vec::len);
        assert_eq!((left("object_events"), left("bg_events"), left("coord_events")), (lists.people.len(), 0, 0));
        // Written again by a program that puts it its own way, it is still the same people.
        let other = serde_json::to_string_pretty(&v).unwrap() + "\n";
        for text_now in [&empty, &other] {
            let mut back = place.clone();
            let found = back.settle(text_now);
            assert_eq!(found, lists, "{map}");
            assert_eq!(back.people.len(), place.people.len(), "{map}");
            back = Place::default();
            if *text_now == empty {
                assert_eq!(back.applied(text_now, &found, None), text, "{map}");
            }
        }
        let Ok(scripts) = std::fs::read_to_string(format!("{root}/{}", scripts_file(&map))) else { continue };
        let there: Vec<String> = people::arrivals(&scripts).into_iter().map(|a| a.label).collect();
        let without = people::without_arrivals(&scripts, &there);
        assert!(people::arrivals(&without).iter().all(|a| a.off), "{map}");
        assert_eq!(without == scripts, there.is_empty(), "{map}");
        assert_eq!(people::without_arrivals(&without, &[]), scripts, "{map}");
        count += there.len();
    }
    assert!(count > 150, "{count}");
}

/// Every trainer of the real game is read whole, and a change in one touches nothing else of theirs.
#[test]
fn reads_the_real_trainers() {
    let Ok(root) = std::env::var("FORGE_TEST_DECOMP") else { return };
    let shop = Shop::open(&HOST, &root).unwrap();
    let names = second_names(&files(&HOST, &root)).unwrap();
    assert_eq!(names["SPECIES_CASTFORM"], "SPECIES_CASTFORM_NORMAL");
    assert_eq!(names["MOVE_FAINT_ATTACK"], "MOVE_FEINT_ATTACK");
    let mut called = 0;
    for game in [Game::Emerald, Game::Firered] {
        let data = crate::gamedata::load_as(&HOST, &root, game, crate::project::Base::Ingles).unwrap();
        let known = shop.known(&data);
        let party = std::fs::read_to_string(format!("{root}/{}", trainers::party_file(game))).unwrap();
        let all = fighters::blocks(&party);
        assert!(all.len() > 600, "{}", all.len());
        for (id, at) in all.into_iter().filter(|(id, _)| id != "TRAINER_NONE") {
            let was = &party[at];
            let t = fighters::parse(was);
            assert!(!t.team.is_empty() && !t.class.is_empty() && !t.pic.is_empty(), "{id} {t:?}");
            let species = |s: &String| data.species.iter().any(|c| c.id == *s);
            // Some things are called by a second name: the person sees the one there is to choose from.
            let seen = fighters::known_by(t.clone(), &names);
            assert_eq!(fighters::as_called(seen.clone(), was, &names), t, "{id}");
            called += (seen != t) as usize;
            assert!(seen.team.iter().all(|m| species(&m.species) && (1..=100).contains(&m.level)), "{id} {t:?}");
            assert!(seen.team.iter().flat_map(|m| &m.moves).all(|m| known.moves.contains(m.as_str())), "{id} {t:?}");
            let items = || seen.items.iter().chain(seen.team.iter().filter_map(|m| m.item.as_ref()));
            assert!(items().all(|i| data.items.iter().any(|c| c.id == *i)), "{id} {t:?}");
            let double = fighters::is_double(was);
            assert_eq!(fighters::problems(&t, &t, double, &known).unwrap(), [], "{id}");
            assert_eq!(fighters::made(was, &t, known.kit), was, "{id}");
            // One level more in the last one is one line that changes.
            let mut other = t.clone();
            other.team.last_mut().unwrap().level = 77;
            let made = fighters::made(was, &other, known.kit);
            assert_eq!(fighters::parse(&made), other, "{id}");
            let (a, b): (Vec<_>, Vec<_>) = (was.lines().collect(), made.lines().collect());
            assert_eq!(a.len(), b.len(), "{id}\n{made}");
            assert_eq!(a.iter().zip(&b).filter(|(a, b)| a != b).count(), 1, "{id}\n{made}");
        }
    }
    assert!(called > 1, "{called}");
}

fn first<'a>(view: &'a View, of: impl Fn(&Person) -> bool) -> &'a Person {
    view.people.iter().find(|p| of(p)).unwrap()
}

/// Everything that can be done with what the game brings, on a real place of each game, and then undone: the engine's
/// files end up as they were, letter by letter.
fn there_and_back(game: Game, map: &str, fights: &str) {
    let Some((root, dir)) = engine(game) else { return };
    let (h, root) = (HOST, root.as_str());
    let was = everything(&dir);
    let view = place(&h, root, map).unwrap();
    // Looking changes nothing.
    assert_eq!(differs(&dir, &was), Vec::<String>::new());
    assert!(!view.signs.is_empty() && view.people.len() > 1, "{view:?}");
    let who = first(&view, |p| p.kind == Kind::Person && p.says.iter().any(|l| l.text.is_some()));
    let line = who.says.iter().find(|l| l.text.is_some()).unwrap();
    let text = line.text.as_ref().unwrap();
    assert!(!text.changed && text.now == text.original && line.here >= 1, "{line:?}");

    // What they say.
    let new = format!("Hola, {{JUGADOR}}. {}", text.original);
    let shown = show_text(&h, root, &line.id, &new).unwrap();
    assert_eq!(shown.problem, None);
    assert!(shown.boxes[0][0].starts_with("Hola, {JUGADOR}."), "{shown:?}");
    save_text(&h, root, &line.id, Some(&new)).unwrap();
    let again = place(&h, root, map).unwrap();
    let now = again.people.iter().find(|p| p.n == who.n).unwrap().says.iter().find(|l| l.id == line.id).unwrap();
    let now = now.text.clone().unwrap();
    assert_eq!((now.now, now.original, now.changed), (new.clone(), text.original.clone(), true));
    assert_eq!(differs(&dir, &was).len(), 2, "{:?}", differs(&dir, &was));
    for (bad, code) in [("{NADA}", "base_text_tag"), ("ж", "base_text_char"), (" ", "base_text_empty")] {
        assert_eq!(save_text(&h, root, &line.id, Some(bad)).unwrap_err().code, code);
    }
    save_text(&h, root, &line.id, Some("Otra cosa.")).unwrap();
    save_text(&h, root, &line.id, Some(&text.original)).unwrap();
    assert_eq!(differs(&dir, &was), Vec::<String>::new());
    save_text(&h, root, &line.id, Some(&new)).unwrap();

    // Who they are and where.
    let sprite = "OBJ_EVENT_GFX_ITEM_BALL".to_string();
    let facing = if who.original.facing == Dir::Left { Dir::Right } else { Dir::Left };
    let change = Change {
        sprite: Some(sprite.clone()),
        facing: Some(facing),
        way: Some(Way::Still),
        at: Some(Tile { x: 1, y: 1 }),
        ..Default::default()
    };
    save_person(&h, root, map, who.n, Some(change.clone())).unwrap();
    let again = place(&h, root, map).unwrap();
    let p = again.people.iter().find(|p| p.n == who.n).unwrap();
    assert_eq!((p.sprite.as_str(), p.x, p.y, p.way, p.facing), (sprite.as_str(), 1, 1, Some(Way::Still), facing));
    assert_eq!((&p.original, &p.change), (&who.original, &change));
    let far = Change { at: Some(Tile { x: 9999, y: 1 }), ..Default::default() };
    assert_eq!(save_person(&h, root, map, who.n, Some(far)).unwrap_err().code, "base_tile");
    let odd = Change { sprite: Some("OBJ_EVENT_GFX_NADIE".into()), ..Default::default() };
    assert_eq!(save_person(&h, root, map, who.n, Some(odd)).unwrap_err().code, "base_sprite");
    // Told to be as they are, they are not changed.
    let o = &who.original;
    let same = Change {
        sprite: Some(o.sprite.clone()),
        way: o.way,
        facing: Some(o.facing),
        at: Some(Tile { x: o.x, y: o.y }),
        ..Default::default()
    };
    save_person(&h, root, map, who.n, Some(same)).unwrap();
    assert_eq!(place(&h, root, map).unwrap().people.iter().find(|p| p.n == who.n).unwrap().change, Change::default());
    save_person(&h, root, map, who.n, Some(change)).unwrap();

    // A person of Forge in their place, who says what the other one was saying.
    let npc = take(&h, root, map, who.n, "Abuela Rosa").unwrap();
    assert_eq!((npc.id.as_str(), npc.x, npc.y, npc.sprite.as_str()), ("abuela_rosa", 1, 1, sprite.as_str()));
    assert_eq!(npc.does, Some(scene::Does::Say { texts: vec![new.clone()] }));
    assert_eq!(scene::load_map(&h, root, map).unwrap().npcs, [npc]);
    let p = place(&h, root, map).unwrap().people.into_iter().find(|p| p.n == who.n).unwrap();
    assert!(p.change.gone && p.instead.as_deref() == Some("Abuela Rosa"), "{p:?}");
    assert_eq!(take(&h, root, map, who.n, "Otra").unwrap_err().code, "base_person_taken");
    assert!(sync(&h, root).unwrap());

    // The whole place empty: nobody of the game is there, and nothing starts by itself.
    empty(&h, root, map, true).unwrap();
    let left = place(&h, root, map).unwrap();
    assert!(left.people.iter().all(|p| p.change.gone), "{left:?}");
    assert!(left.signs.iter().all(|s| s.gone) && left.scenes.iter().all(|s| s.gone), "{left:?}");
    assert_eq!((left.signs.len(), left.scenes.len()), (view.signs.len(), view.scenes.len()));
    // Doing it again before a build writes nothing.
    let before = everything(&dir);
    assert!(sync(&h, root).unwrap());
    assert_eq!(differs(&dir, &before), Vec::<String>::new());
    // And the way back is to what there was before emptying it: the one of Forge stays.
    restore(&h, root, map).unwrap();
    let left = place(&h, root, map).unwrap();
    assert_eq!(left.people.iter().filter(|p| p.change.gone).map(|p| p.n).collect::<Vec<_>>(), [who.n]);
    give_back(&h, root, map, who.n).unwrap();
    assert!(scene::load_map(&h, root, map).unwrap().npcs.is_empty());
    save_person(&h, root, map, who.n, None).unwrap();
    save_text(&h, root, &line.id, None).unwrap();
    let mut left = differs(&dir, &was);
    // The file with the people of Forge of that map is of another part, that leaves it there without anybody.
    left.retain(|f| f != &format!("forge/mapas/{map}.json"));
    assert_eq!(left, Vec::<String>::new());

    // The trainers.
    let list = trainers_list(&h, root).unwrap();
    assert!(list.len() > 600 && list.iter().filter(|e| e.maps.is_empty()).count() < 230, "{}", list.len());
    let entry = list.iter().find(|e| e.maps.iter().any(|m| m == fights)).unwrap();
    let there = place(&h, root, fights).unwrap();
    assert!(there.people.iter().any(|p| p.fights.iter().any(|f| f.trainer == entry.id)), "{entry:?}");
    let was = everything(&dir);
    let shape = trainer(&h, root, &entry.id).unwrap();
    assert!(!shape.changed && shape.now == shape.original && shape.named, "{shape:?}");
    let mut other = shape.original.clone();
    other.name = "Rosa".into();
    other.skill = Some(trainers::Skill::Hard);
    other.items = vec!["ITEM_POTION".into()];
    other.team = vec![
        Mon {
            species: "SPECIES_PIKACHU".into(),
            level: 9,
            item: Some("ITEM_ORAN_BERRY".into()),
            moves: vec!["MOVE_THUNDER_SHOCK".into(), "MOVE_TACKLE".into()],
        },
        Mon { species: "SPECIES_EEVEE".into(), level: 8, item: None, moves: Vec::new() },
    ];
    save_trainer(&h, root, &entry.id, Some(other.clone())).unwrap();
    let shape = trainer(&h, root, &entry.id).unwrap();
    assert!(shape.changed && shape.now == other, "{shape:?}");
    assert_eq!(differs(&dir, &was).len(), 2);
    let list = trainers_list(&h, root).unwrap();
    let rosa = list.iter().find(|e| e.name.ends_with("Rosa") && e.changed).unwrap();
    // Whoever looks for them by their old name finds them.
    assert_eq!(rosa.was.as_ref(), Some(&shape.original.name));
    // A picture of the person's own that one of them has is known to be in use.
    let found = pictured(&h, root, std::slice::from_ref(&other.pic)).unwrap();
    assert!(found.contains(&(fights.to_string(), other.pic.clone())), "{found:?}");
    assert_eq!(pictured(&h, root, &["TRAINER_PIC_FRONT_FORGE_ANA".into()]).unwrap(), []);
    let new = other.team.iter().map(|m| m.species.clone());
    let new: Vec<String> = new.filter(|s| !shape.original.team.iter().any(|m| m.species == *s)).collect();
    assert_eq!(in_teams(&h, root).unwrap(), BTreeMap::from([(entry.id.clone(), new)]));
    let data = crate::gamedata::load(&h, root).unwrap();
    assert_eq!(check(&h, root, &data).unwrap(), []);
    // A Pokémon that is no more stops the game from being made.
    let gone = GameData { species: Vec::new(), ..data };
    assert!(check(&h, root, &gone).unwrap().iter().any(|i| i.code == "species_unknown" && i.trainer == entry.id));
    let mut bad = other.clone();
    bad.team.clear();
    assert_eq!(save_trainer(&h, root, &entry.id, Some(bad)).unwrap_err().code, "base_trainer");
    assert_eq!(trainer(&h, root, &entry.id).unwrap().now, other);
    save_trainer(&h, root, &entry.id, None).unwrap();
    assert_eq!(differs(&dir, &was), Vec::<String>::new());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_place_of_emerald_changes_and_comes_back() {
    there_and_back(Game::Emerald, "OldaleTown", "Route102");
}

#[test]
fn a_place_of_firered_changes_and_comes_back() {
    there_and_back(Game::Firered, "PalletTown_Frlg", "Route3_Frlg");
}

/// What another program writes in the same files stays, and what was chosen in Forge goes on being there wherever the
/// other one has not touched it.
#[test]
fn what_others_change_stays() {
    let Some((root, dir)) = engine(Game::Emerald) else { return };
    let (h, root, map) = (HOST, root.as_str(), "OldaleTown");
    let read = |rel: &str| std::fs::read_to_string(dir.join(rel)).unwrap();
    let write = |rel: &str, text: &str| std::fs::write(dir.join(rel), text).unwrap();
    let view = place(&h, root, map).unwrap();
    let (one, two) = (&view.people[0], &view.people[1]);
    let sprite = "OBJ_EVENT_GFX_ITEM_BALL".to_string();
    let change = Change { sprite: Some(sprite.clone()), at: Some(Tile { x: 1, y: 1 }), ..Default::default() };
    save_person(&h, root, map, one.n, Some(change)).unwrap();
    save_person(&h, root, map, two.n, Some(Change { gone: true, ..Default::default() })).unwrap();
    set_gone(&h, root, map, &view.signs[0].id, true).unwrap();
    let said: Vec<&Line> = view.people.iter().flat_map(|p| &p.says).filter(|l| l.text.is_some()).collect();
    let (ours, theirs) = (&said[0].id, &said[1].id);
    save_text(&h, root, ours, Some("Esto lo digo yo.")).unwrap();
    save_text(&h, root, theirs, Some("Esto también.")).unwrap();
    let all = trainers_list(&h, root).unwrap();
    let stronger = |id: &str| {
        let mut t = trainer(&h, root, id).unwrap().original;
        t.team[0].level = 99;
        save_trainer(&h, root, id, Some(t)).unwrap();
    };
    all[..2].iter().for_each(|t| stronger(&t.id));

    // Somebody else moves the first one, changes how the one who is gone looks, and adds a new one, in a file that
    // is written its own way.
    let file = map_file(map);
    let mut v: Value = serde_json::from_str(&read(&file)).unwrap();
    let mut new = v["object_events"][2].clone();
    (new["x"], new["local_id"]) = (7.into(), "LOCALID_NUEVO".into());
    (v["object_events"][0]["x"], v["object_events"][1]["graphics_id"]) = (5.into(), "OBJ_EVENT_GFX_BOY_1".into());
    v["object_events"].as_array_mut().unwrap().push(new.clone());
    write(&file, &serde_json::to_string(&v).unwrap());
    // And says something else in one of the texts, and makes one of the trainers weaker.
    let source = json_of(&dir, "texts")[theirs]["file"].as_str().unwrap().to_string();
    let text = read(&source);
    assert!(text.contains("Esto también."));
    write(&source, &text.replace("Esto también.", "Dicho por otro."));
    let party = trainers::party_file(Game::Emerald);
    let at = fighters::blocks(&read(party)).into_iter().find(|(id, _)| *id == all[1].id).unwrap().1;
    let mut text = read(party);
    let weaker = text[at.clone()].replace("Level: 99", "Level: 2");
    text.replace_range(at, &weaker);
    write(party, &text);

    assert!(sync(&h, root).unwrap());
    let now = place(&h, root, map).unwrap();
    assert_eq!(now.people.len(), view.people.len() + 1);
    let p = &now.people[0];
    assert_eq!((p.x, p.original.x, p.sprite == sprite, p.change.at.is_none()), (5, 5, true, true), "{p:?}");
    assert!(now.people[1].change.gone && now.people[1].original.sprite == "OBJ_EVENT_GFX_BOY_1", "{:?}", now.people[1]);
    assert!(now.signs[0].gone && now.signs.len() == view.signs.len());
    let text_of = |id: &str| {
        let l = now.people.iter().flat_map(|p| &p.says).find(|l| l.id == *id).unwrap();
        l.text.clone().unwrap()
    };
    assert!(text_of(ours).changed);
    assert_eq!((text_of(theirs).original.as_str(), text_of(theirs).changed), ("Dicho por otro.", false));
    let list = trainers_list(&h, root).unwrap();
    assert_eq!((list[0].changed, list[1].changed), (true, false));
    assert_eq!(trainer(&h, root, &all[1].id).unwrap().original.team[0].level, 2);

    // The way back leaves what the other one wrote, and nothing of Forge.
    restore(&h, root, map).unwrap();
    save_text(&h, root, ours, None).unwrap();
    save_trainer(&h, root, &all[0].id, None).unwrap();
    assert!(!dir.join(FILE).exists());
    let back: Value = serde_json::from_str(&read(&file)).unwrap();
    let mut wanted: Value = serde_json::from_str(&std::fs::read_to_string(from().join(&file)).unwrap()).unwrap();
    wanted["object_events"][0]["x"] = 5.into();
    wanted["object_events"][1]["graphics_id"] = "OBJ_EVENT_GFX_BOY_1".into();
    wanted["object_events"].as_array_mut().unwrap().push(new);
    assert_eq!(back, wanted);

    // One from a newer Forge is not touched, and is not taken for an empty one.
    write(FILE, r#"{"format": 99, "places": {}}"#);
    assert_eq!(place(&h, root, map).unwrap_err().code, "base_file");
    assert_eq!(save_text(&h, root, ours, Some("Hola.")).unwrap_err().code, "base_file");
    write(FILE, "{");
    assert_eq!(sync(&h, root).unwrap_err().code, "base_file");
    let _ = std::fs::remove_dir_all(dir);
}

fn from() -> PathBuf {
    PathBuf::from(std::env::var("FORGE_TEST_DECOMP").unwrap())
}

/// One part of what Forge has noted down.
fn json_of(dir: &Path, key: &str) -> Value {
    let v: Value = serde_json::from_str(&std::fs::read_to_string(dir.join(FILE)).unwrap()).unwrap();
    v[key].clone()
}

/// Everybody of the place as they are in the map's file, with the ones who are taken away.
fn people_of(root: &str, map: &str) -> Vec<Person> {
    place(&HOST, root, map).unwrap().people
}

/// Takes somebody of Forge out of a place the way the screens do: the scenes are saved without them.
fn delete(root: &str, map: &str, id: &str) {
    let mut scenes = scene::load_map(&HOST, root, map).unwrap();
    scenes.npcs.retain(|p| p.id != id);
    scene::save_map(&HOST, root, map, &scenes).unwrap();
}

/// The person of the game's place is free again when the one of Forge who had it is taken away like anybody else.
#[test]
fn who_took_a_place_and_is_deleted_leaves_it_free() {
    let Some((root, dir)) = engine(Game::Firered) else { return };
    let (h, root, map, n) = (HOST, root.as_str(), "PalletTown_Frlg", 1);
    let was = everything(&dir);
    let gone = Change { gone: true, ..Default::default() };
    let back = || {
        let mut left = differs(&dir, &was);
        left.retain(|f| f != &format!("forge/mapas/{map}.json"));
        assert_eq!(left, Vec::<String>::new());
    };
    take(&h, root, map, n, "Ana").unwrap();
    delete(root, map, "ana");
    let p = &people_of(root, map)[n];
    assert_eq!((&p.change, &p.instead), (&gone, &None));
    // They can come back, or somebody else can take their place.
    save_person(&h, root, map, n, None).unwrap();
    back();
    take(&h, root, map, n, "Ana").unwrap();
    delete(root, map, "ana");
    take(&h, root, map, n, "Eva").unwrap();
    assert_eq!(people_of(root, map)[n].instead.as_deref(), Some("Eva"));
    // Whoever is still there keeps the place when something else is saved.
    let scenes = scene::load_map(&h, root, map).unwrap();
    scene::save_map(&h, root, map, &scenes).unwrap();
    assert_eq!(save_person(&h, root, map, n, None).unwrap_err().code, "base_person_taken");
    delete(root, map, "eva");
    restore(&h, root, map).unwrap();
    back();

    // Another one with the same name is somebody else, who stays when the one of the game comes back.
    let ana = take(&h, root, map, n, "Ana").unwrap();
    delete(root, map, "ana");
    let new = Npc { x: 5, y: 12, ..ana };
    scene::save_map(&h, root, map, &scene::MapScenes { npcs: vec![new.clone()], ..Default::default() }).unwrap();
    assert_eq!(people_of(root, map)[n].instead, None);
    give_back(&h, root, map, n).unwrap();
    assert_eq!(scene::load_map(&h, root, map).unwrap().npcs, [new]);
    back();

    // A project where that was left by an older Forge is put right by itself.
    take(&h, root, map, n, "Rosa").unwrap();
    let kept = std::fs::read(dir.join(FILE)).unwrap();
    delete(root, map, "rosa");
    std::fs::write(dir.join(FILE), &kept).unwrap();
    assert!(sync(&h, root).unwrap());
    assert!(!std::fs::read_to_string(dir.join(FILE)).unwrap().contains("instead"));
    std::fs::write(dir.join(FILE), &kept).unwrap();
    restore(&h, root, map).unwrap();
    back();
    // What cannot be read here is no reason to lose the scenes that are being saved.
    std::fs::write(dir.join(FILE), "{").unwrap();
    delete(root, map, "ana");
    assert!(scene::load_map(&h, root, map).unwrap().npcs.is_empty());
    assert_eq!(std::fs::read_to_string(dir.join(FILE)).unwrap(), "{");
    let _ = std::fs::remove_dir_all(dir);
}

/// Somebody whose look the story decides, or whom nobody sees, has none to begin with: the person of Forge gets one
/// there is.
#[test]
fn taking_the_place_of_somebody_without_a_look_of_their_own_leaves_a_game_that_can_be_made() {
    let places = [
        (Game::Emerald, "OldaleTown", Use::Look, "OBJ_EVENT_GFX_VAR_0"),
        (Game::Firered, "ViridianCity_Frlg", Use::Look, "OBJ_EVENT_GFX_VAR_0"),
        (Game::Firered, "CeruleanCity_PokemonCenter_1F_Frlg", Use::Unseen, "0"),
    ];
    for (game, map, why, look) in places {
        let Some((root, dir)) = engine(game) else { return };
        let (h, root) = (HOST, root.as_str());
        let view = place(&h, root, map).unwrap();
        let n = first(&view, |p| p.uses.contains(&why) && p.sprite == look).n;
        let npc = take(&h, root, map, n, "Bruno").unwrap();
        let data = crate::gamedata::load(&h, root).unwrap();
        let codes = || scene::check(&h, root, &data).unwrap().into_iter().map(|i| i.code).collect::<Vec<_>>();
        assert!(data.sprites.iter().any(|c| c.id == npc.sprite), "{npc:?}");
        assert_eq!(codes(), Vec::<&str>::new());
        // One an older Forge left without a look gets one too.
        let file = dir.join(format!("forge/mapas/{map}.json"));
        let text = std::fs::read_to_string(&file).unwrap().replace(&npc.sprite, look);
        std::fs::write(&file, text).unwrap();
        assert_eq!(codes(), Vec::<&str>::new());
        assert_eq!(scene::load_map(&h, root, map).unwrap().npcs, [npc]);
        let _ = std::fs::remove_dir_all(dir);
    }
}

/// A place whose people are gone, or have been moved, can be made smaller, and whoever comes back later comes back to
/// a tile the map still has.
#[test]
fn nobody_comes_back_outside_a_map_that_was_cut() {
    use crate::mapedit::{resize, resize_plan, Resize};
    let cut = Resize { right: -10, ..Default::default() };
    let map = "OldaleTown";
    let on = |p: &Person| (p.x, p.y);
    let all_inside = |root: &str| {
        let people = people_of(root, map);
        let walk = crate::map::walk_info(&HOST, root, map).unwrap();
        let tiles: BTreeSet<_> = people.iter().map(on).collect();
        assert_eq!((people.len(), tiles.len()), (4, 4), "{people:?}");
        for &(x, y) in &tiles {
            assert!((0..10).contains(&x) && (0..20).contains(&y), "{people:?}");
            assert_eq!(walk[(y * 10 + x) as usize] >> 4, 0, "{people:?}");
        }
        people
    };

    // Emptied, and then cut.
    let Some((root, dir)) = engine(Game::Emerald) else { return };
    let (h, root) = (HOST, root.as_str());
    let people = |plan: crate::mapedit::ResizePlan| (plan.blocked, plan.people.len());
    assert_eq!(people(resize_plan(&h, root, map, &cut).unwrap()), (Some("people"), 3));
    empty(&h, root, map, true).unwrap();
    assert_eq!(people(resize_plan(&h, root, map, &cut).unwrap()), (None, 0));
    resize(&h, root, map, &cut).unwrap();
    assert!(people_of(root, map).iter().all(|p| p.change.gone));
    // Before a build there is nothing left to write.
    let now = everything(&dir);
    assert!(sync(&h, root).unwrap());
    assert_eq!(differs(&dir, &now), Vec::<String>::new());
    restore(&h, root, map).unwrap();
    let back = all_inside(root);
    assert_eq!(on(&back[2]), (8, 9), "one who was not on the part that is cut has not moved");
    assert!(!dir.join(FILE).exists());
    let _ = std::fs::remove_dir_all(dir);

    // Moved to the part that stays, and then cut; and one who had been moved to the part that goes, and taken away.
    let (root, dir) = engine(Game::Emerald).unwrap();
    let root = root.as_str();
    for (n, x) in [(0, 1), (1, 2), (3, 3)] {
        let change = Change { at: Some(Tile { x, y: 11 }), ..Default::default() };
        save_person(&h, root, map, n, Some(change)).unwrap();
    }
    save_person(&h, root, map, 2, Some(Change { at: Some(Tile { x: 12, y: 11 }), gone: true, ..Default::default() }))
        .unwrap();
    // An older Forge left them to go back where they were: its project is put right by itself.
    let older = std::fs::read(dir.join(FILE)).unwrap();
    resize(&h, root, map, &cut).unwrap();
    let cut = everything(&dir);
    for left in [None, Some(older)] {
        cut.iter().for_each(|(rel, bytes)| std::fs::write(dir.join(rel), bytes).unwrap());
        if let Some(older) = left {
            std::fs::write(dir.join(FILE), older).unwrap();
        }
        save_person(&h, root, map, 1, None).unwrap();
        restore(&h, root, map).unwrap();
        assert_eq!(all_inside(root).iter().map(on).collect::<Vec<_>>(), [(1, 11), (2, 11), (8, 9), (3, 11)]);
        assert!(!dir.join(FILE).exists());
    }
    let _ = std::fs::remove_dir_all(dir);
}

/// Two people of the person's own who give the same badge are only told of: the game is made with them.
#[test]
fn the_same_badge_twice_does_not_stop_the_game() {
    let Some((root, dir)) = engine(Game::Firered) else { return };
    let (h, root, map) = (HOST, root.as_str(), "PalletTown_Frlg");
    let pic = trainers::kit(&h, root, Game::Firered).unwrap().pics.remove(0);
    let leader = |id: &str, x: i64| -> Npc {
        let does = serde_json::json!({
            "kind": "battle", "sight": 0, "intro": "Hola.", "defeat": "Vaya.", "after": "Hasta luego.",
            "fighter": {
                "name": "Rosa", "pic": pic.id, "class": pic.class,
                "team": [{ "species": "SPECIES_PIKACHU", "level": 9 }],
            },
            "prize": { "badge": 1, "got": "Te llevas la medalla.", "words": "Es tuya." },
        });
        let npc = serde_json::json!({ "id": id, "sprite": "OBJ_EVENT_GFX_BOY_1", "x": x, "y": 12, "does": does });
        serde_json::from_value(npc).unwrap()
    };
    let mut scenes = scene::MapScenes { npcs: vec![leader("ana", 5), leader("eva", 7)], ..Default::default() };
    scene::save_map(&h, root, map, &scenes).unwrap();
    let data = crate::gamedata::load(&h, root).unwrap();
    let report = scene::sync(&h, root, &data).unwrap();
    assert_eq!(report.issues.iter().map(|i| (i.code, i.stops)).collect::<Vec<_>>(), [("badge_twice", false)]);
    assert!(report.ok);
    let written = std::fs::read_to_string(dir.join(map_file(map))).unwrap();
    assert_eq!(written.matches("LOCALID_FORGE_").count(), 2);
    // With something that does stop it, nothing is written.
    scenes.npcs[1].sprite = "OBJ_EVENT_GFX_NADIE".into();
    scene::save_map(&h, root, map, &scenes).unwrap();
    let before = everything(&dir);
    assert!(!scene::sync(&h, root, &data).unwrap().ok);
    assert_eq!(differs(&dir, &before), Vec::<String>::new());
    let _ = std::fs::remove_dir_all(dir);
}

/// Of somebody whose height the game does not say all that is known is that they are not in the sea: they come back
/// to the nearest ground, and not to the nearest of the few tiles that have none either, which are its doors.
#[test]
fn somebody_without_a_height_comes_back_to_the_nearest_ground() {
    use crate::mapedit::{resize, Resize};
    let Some((root, dir)) = engine(Game::Firered) else { return };
    let (h, root, map) = (HOST, root.as_str(), "VermilionCity_Frlg");
    let view = place(&h, root, map).unwrap();
    let n = first(&view, |p| (p.x, p.y) == (36, 10)).n;
    empty(&h, root, map, true).unwrap();
    resize(&h, root, map, &Resize { right: -24, ..Default::default() }).unwrap();
    restore(&h, root, map).unwrap();
    let view = place(&h, root, map).unwrap();
    let back = first(&view, |p| p.n == n);
    assert_eq!((back.x, back.y), (23, 10));
    let _ = std::fs::remove_dir_all(dir);
}

/// Somebody of the game who is also seen from the map beside is seen from there where they come back to.
#[test]
fn who_is_seen_from_the_map_beside_comes_back_in_both() {
    use crate::mapedit::{resize, Resize};
    let Some((root, dir)) = engine(Game::Firered) else { return };
    let (h, root, map) = (HOST, root.as_str(), "PalletTown_Frlg");
    // The route below has them as far above its edge as they are from the one of the town.
    let both = |tall: i64| {
        let on = |map: &str, key: &str| {
            let people = json(&std::fs::read_to_string(dir.join(map_file(map))).unwrap())["object_events"].clone();
            tile_of(people.as_array().unwrap().iter().find(|e| e[key] == "LOCALID_PALLET_FAT_MAN").unwrap())
        };
        let (is, seen) = (on(map, "local_id"), on("Route21_North_Frlg", "target_local_id"));
        assert_eq!((seen.x, seen.y), (is.x, is.y - tall));
        assert!((0..tall).contains(&is.y), "{is:?}");
        is
    };
    assert_eq!(both(20), Tile { x: 13, y: 17 });
    empty(&h, root, map, true).unwrap();
    resize(&h, root, map, &Resize { down: -6, ..Default::default() }).unwrap();
    let gone = both(14);
    restore(&h, root, map).unwrap();
    assert_eq!(both(14), gone);
    let _ = std::fs::remove_dir_all(dir);
}

/// How big each real drawing is, is found without reading the whole list of them.
#[test]
fn the_size_of_every_real_drawing_is_found() {
    let Ok(root) = std::env::var("FORGE_TEST_DECOMP") else { return };
    let f = files(&HOST, &root);
    let list = json(&f.text("data/layouts/layouts.json").unwrap());
    let ours = list["layouts"].as_array().unwrap().iter().filter(|l| l["id"].is_string());
    let sizes: Vec<_> =
        ours.map(|l| (word(l, "id"), (l["width"].as_i64().unwrap(), l["height"].as_i64().unwrap()))).collect();
    assert!(sizes.len() > 700, "{}", sizes.len());
    for (id, size) in sizes {
        assert_eq!(size_of(&f, id), Some(size), "{id}");
    }
    assert_eq!(size_of(&f, "LAYOUT_NO_HAY"), None);
}

/// Whatever the moment the files stop answering, what goes together is written whole or not at all.
#[test]
fn a_cut_while_saving_leaves_no_place_half_way() {
    let Some((root, dir)) = engine(Game::Emerald) else { return };
    let map = "OldaleTown";
    let times = std::cell::Cell::new(0);
    // Only what these changes read, to have a copy for every moment.
    let small = |root: &str| {
        times.set(times.get() + 1);
        let to = format!("{root}-corte-{}", times.get());
        let parts = [map, "Route101", "forge", "layouts.json", "map_groups.json", "heal_locations"];
        for (rel, bytes) in everything(Path::new(root)) {
            let name = rel.to_string_lossy();
            if parts.iter().any(|p| name.split('/').any(|part| part.starts_with(p))) {
                std::fs::create_dir_all(Path::new(&to).join(&rel).parent().unwrap()).unwrap();
                std::fs::write(Path::new(&to).join(&rel), bytes).unwrap();
            }
        }
        to
    };
    // Taking away whoever was in the place of somebody: the note, the scenes, what is kept, and the note again.
    take(&HOST, &root, map, 1, "Ana").unwrap();
    let writes = fs::cuts::everywhere(
        || small(&root),
        |root| {
            let mut scenes = scene::load_map(&HOST, root, map)?;
            scenes.npcs.clear();
            scene::save_map(&HOST, root, map, &scenes)
        },
    );
    assert_eq!(writes, 4);
    // Cutting the part of the map some would come back to.
    give_back(&HOST, &root, map, 1).unwrap();
    empty(&HOST, &root, map, true).unwrap();
    let cut = crate::mapedit::Resize { right: -10, ..Default::default() };
    let writes = fs::cuts::everywhere(|| small(&root), |root| crate::mapedit::resize(&HOST, root, map, &cut).map(drop));
    assert!(writes >= 6, "{writes}");
    let _ = std::fs::remove_dir_all(dir);
}
