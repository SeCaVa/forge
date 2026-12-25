use super::engine::Companion;
use super::*;
use crate::gamedata::Choice;
use serde_json::json;

fn scenes(v: serde_json::Value) -> BTreeMap<String, MapScenes> {
    serde_json::from_value(v).unwrap()
}

fn person(id: &str, more: serde_json::Value) -> serde_json::Value {
    let mut v = json!({ "id": id, "sprite": "OBJ_EVENT_GFX_BOY_1", "x": 1, "y": 1 });
    v.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    v
}

fn give(item: &str) -> serde_json::Value {
    json!({ "type": "give_item", "item": item, "amount": 1 })
}

fn flag(name: &str, set: bool, then: serde_json::Value, otherwise: serde_json::Value) -> serde_json::Value {
    json!({ "type": "if", "cond": { "type": "flag", "flag": name, "set": set }, "then": then, "otherwise": otherwise })
}

/// Two towns and a third nobody has put in the story.
fn world() -> BTreeMap<String, MapScenes> {
    let fighter = json!({ "name": "Ana", "class": "TRAINER_CLASS_LASS", "pic": "TRAINER_PIC_LASS",
        "skill": "normal", "team": [{ "species": "SPECIES_ZIGZAGOON", "level": 5 }] });
    scenes(json!({
        "Uno": {
            "npcs": [
                // Only has something to give once the mayor of the next town has spoken.
                person("abuela", json!({ "scene": [flag(" alcalde ", true, json!([give("ITEM_NUGGET")]), json!([]))] })),
                person("profe", json!({ "does": { "kind": "pokemon", "species": "SPECIES_TREECKO", "level": 5, "before": "a", "after": "b" } })),
                person("tendero", json!({ "scene": [
                    flag("regalo", false, json!([give("ITEM_POTION"), { "type": "set_flag", "flag": "regalo", "value": true }]), json!([])),
                    { "type": "ask", "text": "?", "yes": [{ "type": "set_var", "var": "favores", "op": "add", "value": 2 }], "no": [give("ITEM_ANTIDOTE")] },
                ] })),
                person("vigilante", json!({ "scene": [{ "type": "hide", "npc": "vigilante" }, { "type": "end" }, give("ITEM_ANTIDOTE")] })),
            ],
            "autos": [
                { "id": "llegada", "when": { "kind": "arrive" }, "scene": [{ "type": "warp", "map": "Dos", "x": 1, "y": 1 }, give("ITEM_ANTIDOTE")] },
                { "id": "aviso", "when": { "kind": "tiles", "tiles": [{ "x": 1, "y": 1 }] }, "once": false, "scene": [{ "type": "say", "text": "x" }] },
            ],
        },
        "Dos": {
            "npcs": [
                person("alcalde", json!({ "scene": [{ "type": "set_flag", "flag": "alcalde", "value": true }] })),
                person("rival", json!({ "does": { "kind": "battle", "fighter": fighter, "sight": 3, "intro": "a", "defeat": "b", "after": "c" } })),
                person("jefe", json!({ "scene": [
                    { "type": "if", "cond": { "type": "defeated", "trainer": "TRAINER_ROXANNE_1" }, "then": [give("ITEM_ESCAPE_ROPE")],
                      "otherwise": [{ "type": "trainer_battle", "trainer": "TRAINER_ROXANNE_1", "defeat_text": "x" }] },
                ] })),
            ],
        },
        "Tres": { "npcs": [person("nadie", json!({ "scene": [give("ITEM_ANTIDOTE")] }))] },
    }))
}

#[test]
fn the_chapters_leave_what_playing_them_would() {
    let all = world();
    let (one, two) = (["Uno".to_string()], ["Dos".to_string(), "No".to_string()]);
    let [first, second] = <[Played; 2]>::try_from(played::each(&all, &[&one, &two])).unwrap();
    // The mark is put the first time and the second talk goes another way; the counter only counts what is new.
    assert_eq!(first.flags, BTreeMap::from([("regalo".to_string(), true)]));
    assert_eq!(first.vars, BTreeMap::from([("favores".to_string(), 4)]));
    assert_eq!(first.items, BTreeMap::from([("ITEM_POTION".to_string(), 1)]));
    assert_eq!(first.mons, [played::Gift { species: "SPECIES_TREECKO".into(), level: 5 }]);
    let marks = ["@dado:Uno/profe", "@oculto:Uno/vigilante", "@visto:Uno/llegada"];
    assert_eq!(first.marks.iter().map(|(m, on)| (m.as_str(), *on)).collect::<Vec<_>>(), marks.map(|m| (m, true)));
    assert!(first.beaten.is_empty());
    // The mayor has spoken: the grandmother of the town before gives hers. And who has lost says something else.
    assert_eq!(second.items.keys().collect::<Vec<_>>(), ["ITEM_ESCAPE_ROPE", "ITEM_NUGGET", "ITEM_POTION"]);
    assert_eq!(second.beaten.iter().collect::<Vec<_>>(), ["TRAINER_FORGE_DOS_RIVAL", "TRAINER_ROXANNE_1"]);
    assert_eq!(second.flags["alcalde"], true);
    assert_eq!(second.mons.len(), 1);
    assert_eq!(names(&all), (vec!["alcalde".into(), "regalo".into()], vec!["favores".into()]));
}

#[test]
fn a_story_that_goes_in_circles_ends() {
    let deep = (0..14).fold(json!([{ "type": "set_var", "var": "v", "op": "add", "value": 1 }]), |inner, bit| {
        let cond = json!({ "type": "var", "var": "v", "cmp": "gt", "value": 1 << bit });
        json!([{ "type": "if", "cond": cond, "then": inner, "otherwise": inner }])
    });
    let all = scenes(json!({ "Uno": { "npcs": [person("a", json!({ "scene": deep }))] } }));
    let place = ["Uno".to_string()];
    let chapters: Vec<&[String]> = vec![&place];
    assert_eq!(played::each(&all, &chapters).len(), 1);
}

#[test]
fn what_is_won_paid_and_picked_up_is_left_too() {
    let fighter = json!({ "name": "Ana", "class": "TRAINER_CLASS_LASS", "pic": "TRAINER_PIC_LASS",
        "skill": "normal", "team": [{ "species": "SPECIES_ZIGZAGOON", "level": 5 }] });
    let guard = |needs: serde_json::Value| json!({ "does": { "kind": "guard", "needs": needs, "take": true, "before": "a", "after": "b" } });
    let all = scenes(json!({ "Uno": {
        "npcs": [
            // Both let the player by once there is a badge and a card, which are given later.
            person("portero", guard(json!({ "type": "has_item", "item": "ITEM_CARD_KEY", "amount": 1 }))),
            person("taquilla", guard(json!({ "type": "money", "amount": 500 }))),
            person("nunca", guard(json!({ "type": "badges", "count": 2 }))),
            person("lider", json!({ "does": { "kind": "battle", "fighter": fighter, "sight": 0, "intro": "a", "defeat": "b", "after": "c",
                "prize": { "badge": 3, "got": "x", "item": "ITEM_TM39", "amount": 1, "words": "y" } } })),
            person("premio", json!({ "scene": [{ "type": "if", "cond": { "type": "badge", "badge": 3 }, "then": [
                flag("pagado", false, json!([{ "type": "money", "op": "give", "amount": 800 }, { "type": "set_flag", "flag": "pagado", "value": true }]), json!([])),
            ] }] })),
        ],
        "things": [
            { "id": "bola", "x": 1, "y": 2, "does": { "kind": "item", "item": "ITEM_POTION", "amount": 2 } },
            { "id": "tesoro", "x": 1, "y": 3, "does": { "kind": "item", "item": "ITEM_NUGGET", "hidden": true } },
            { "id": "caja", "x": 1, "y": 4, "scene": [flag("abierta", false,
                json!([give("ITEM_CARD_KEY"), { "type": "set_flag", "flag": "abierta", "value": true }]), json!([]))] },
        ],
    } }));
    let place = ["Uno".to_string()];
    let end = played::each(&all, &[&place]).remove(0);
    assert_eq!(end.badges, std::collections::BTreeSet::from([3]));
    assert_eq!(end.items, BTreeMap::from([("ITEM_POTION".to_string(), 2), ("ITEM_TM39".to_string(), 1)]));
    assert_eq!(end.money, 300);
    let marks = ["@cogido:Uno/bola", "@dado:Uno/lider", "@oculto:Uno/portero", "@oculto:Uno/taquilla"];
    assert_eq!(end.marks.iter().map(|(m, on)| (m.as_str(), *on)).collect::<Vec<_>>(), marks.map(|m| (m, true)));
}

struct Temp(std::path::PathBuf);

impl Temp {
    fn new(name: &str) -> (Temp, String) {
        let dir = std::env::temp_dir().join(format!("forge-moment-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("forge/mapas")).unwrap();
        let root = dir.to_string_lossy().to_string();
        (Temp(dir), root)
    }

    fn write(&self, rel: &str, contents: serde_json::Value) {
        std::fs::write(self.0.join(rel), contents.to_string()).unwrap();
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn data() -> GameData {
    let list = |ids: &[&str]| {
        ids.iter()
            .map(|id| Choice { id: id.to_string(), name: id.to_string(), ..Default::default() })
            .collect::<Vec<_>>()
    };
    GameData {
        items: list(&["ITEM_POTION", "ITEM_NUGGET", "ITEM_ESCAPE_ROPE"]),
        species: list(&["SPECIES_TREECKO", "SPECIES_MUDKIP"]),
        ..Default::default()
    }
}

/// A project with [`world`], a story of two chapters and the marks a build gave to its names.
fn project(name: &str) -> (Temp, String) {
    let (dir, root) = Temp::new(name);
    for (map, scenes) in world() {
        dir.write(&format!("forge/mapas/{map}.json"), serde_json::to_value(scenes).unwrap());
    }
    dir.write(
        "forge/historia.json",
        json!({ "format": 1, "chapters": [{ "id": "c1", "name": "Uno", "places": ["Uno"] }, { "id": "c7", "name": "Dos", "places": ["Dos"] }] }),
    );
    dir.write(
        "forge/nombres.json",
        json!({ "flags": { "regalo": "FLAG_UNUSED_0x020", "alcalde": "FLAG_UNUSED_0x021", "@dado:Uno/profe": "FLAG_UNUSED_0x022" },
            "vars": { "favores": "VAR_UNUSED_0x40FF" } }),
    );
    (dir, root)
}

#[test]
fn a_moment_becomes_marks_of_the_engine() {
    let (_dir, root) = project("motor");
    let (h, data) = (Host::Native, data());
    let of = |v: serde_json::Value| situation(&h, &root, &data, 3000, &serde_json::from_value(v).unwrap());
    // As the game is: nothing to put.
    let plain = of(json!({})).unwrap();
    assert!(plain.is_nothing() && !plain.no_first_mon);
    let none = of(json!({ "team": { "kind": "none" } })).unwrap();
    assert!(none.is_nothing() && none.no_first_mon);

    let first = of(json!({ "until": "c1" })).unwrap();
    assert_eq!(first.mons, [Companion { species: "SPECIES_TREECKO".into(), level: 5, moves: vec![] }]);
    assert_eq!(first.on, ["FLAG_SYS_POKEMON_GET", "FLAG_UNUSED_0x022", "FLAG_UNUSED_0x020"]);
    assert_eq!((first.money, first.no_first_mon), (None, false));

    let by_hand = of(json!({
        "team": { "kind": "own", "mons": [{ "species": "SPECIES_MUDKIP", "level": 30 }] },
        "badges": 2, "money": 0, "until": "c7",
        "items": [{ "item": "ITEM_POTION", "amount": 5 }, { "item": "ITEM_NUGGET", "amount": 999 }],
        "flags": { "alcalde": false, "de antes": true }, "vars": { "favores": 9 },
    }))
    .unwrap();
    // What is put by hand goes over what the chapters leave, and a name no scene has any more is nothing.
    let badges = ["FLAG_BADGE01_GET", "FLAG_BADGE02_GET", "FLAG_SYS_POKEMON_GET"];
    assert_eq!(by_hand.on, [&badges[..], &["FLAG_UNUSED_0x022", "FLAG_UNUSED_0x020"]].concat());
    assert_eq!(by_hand.off, ["FLAG_UNUSED_0x021"]);
    assert_eq!(by_hand.vars, [("VAR_UNUSED_0x40FF".to_string(), 9)]);
    assert_eq!((by_hand.money, by_hand.no_first_mon, by_hand.mons[0].level), (Some(0), true, 30));
    assert_eq!(by_hand.beaten, ["TRAINER_FORGE_DOS_RIVAL", "TRAINER_ROXANNE_1"]);
    let bag = [("ITEM_ESCAPE_ROPE", 1), ("ITEM_NUGGET", 999), ("ITEM_POTION", 6)];
    assert_eq!(by_hand.items, bag.map(|(id, n)| (id.to_string(), n)));

    let code = |v| of(v).unwrap_err().code;
    assert_eq!(code(json!({ "until": "c9" })), "moment_chapter");
    assert_eq!(code(json!({ "items": [{ "item": "ITEM_X", "amount": 1 }] })), "moment_gone");
    assert_eq!(
        code(json!({ "team": { "kind": "own", "mons": [{ "species": "SPECIES_X", "level": 5 }] } })),
        "moment_gone"
    );
    for bad in [
        json!({ "badges": 9 }),
        json!({ "money": 1_000_000 }),
        json!({ "items": [{ "item": "ITEM_POTION", "amount": 0 }] }),
        json!({ "team": { "kind": "own", "mons": [] } }),
        json!({ "team": { "kind": "own", "mons": [{ "species": "SPECIES_MUDKIP", "level": 101 }] } }),
    ] {
        assert_eq!(code(bad.clone()), "moment_bad", "{bad}");
    }
}

#[test]
fn the_file_of_the_engine_says_it_all_and_refuses_what_is_not_a_name() {
    let mut s = Situation {
        mons: vec![
            Companion { species: "SPECIES_MUDKIP".into(), level: 30, moves: vec!["MOVE_SURF".into()] },
            Companion { species: "SPECIES_TREECKO".into(), level: 5, moves: vec![] },
        ],
        money: Some(500),
        items: vec![("ITEM_POTION".into(), 5)],
        beaten: vec!["TRAINER_ROXANNE_1".into()],
        on: vec!["FLAG_UNUSED_0x020".into()],
        vars: vec![("VAR_UNUSED_0x40FF".into(), 9)],
        ..Default::default()
    };
    s.check().unwrap();
    let code = s.code();
    for line in [
        "    {SPECIES_MUDKIP, 30, {MOVE_SURF, MOVE_NONE, MOVE_NONE, MOVE_NONE}},\n    {SPECIES_TREECKO, 5, {MOVE_NONE, MOVE_NONE, MOVE_NONE, MOVE_NONE}},\n    {SPECIES_NONE}\n};",
        "    SetMoney(&gSaveBlock1Ptr->money, 500);\n",
        "gForgeSituacionBolsa[] =\n{\n    {ITEM_POTION, 5},\n    {ITEM_NONE}\n};",
        "gForgeSituacionVencidos[] =\n{\n    TRAINER_ROXANNE_1,\n    TRAINER_NONE\n};",
        "gForgeSituacionMarcasPuestas[] =\n{\n    FLAG_UNUSED_0x020,\n    0\n};",
        "gForgeSituacionMarcasQuitadas[] =\n{\n    0\n};",
        "gForgeSituacionContadores[] =\n{\n    {VAR_UNUSED_0x40FF, 9},\n    {0}\n};",
    ] {
        assert!(code.contains(line), "{line}\n----\n{code}");
    }
    assert!(!code.contains("DINERO") && !Situation::default().code().contains("SetMoney"));
    s.on.push("0; }".into());
    assert_eq!(s.check().unwrap_err().code, "moment_bad");
}

#[test]
fn situations_are_kept_with_a_name() {
    let (dir, root) = project("guardar");
    let h = Host::Native;
    let named = |id: &str, name: &str, badges: u8| Named {
        id: id.into(),
        name: name.into(),
        moment: Moment { badges: Some(badges), ..Default::default() },
    };
    let ids =
        |all: &[Named]| all.iter().map(|n| format!("{} {} {:?}", n.id, n.name, n.moment.badges)).collect::<Vec<_>>();
    // Playing it as it is leaves no file behind.
    remember(&h, &root, &Moment::default()).unwrap();
    assert!(!dir.0.join(FILE).exists());
    save(&h, &root, &named("", "  Antes   del gimnasio ", 1)).unwrap();
    let all = save(&h, &root, &named("", "El final", 8)).unwrap();
    assert_eq!(ids(&all), ["s1 Antes del gimnasio Some(1)", "s2 El final Some(8)"]);
    // The same name is the same one, and one renamed keeps its place.
    let all = save(&h, &root, &named("", "antes del GIMNASIO", 2)).unwrap();
    assert_eq!(ids(&all), ["s1 antes del GIMNASIO Some(2)", "s2 El final Some(8)"]);
    let all = save(&h, &root, &named("s1", "El principio", 0)).unwrap();
    assert_eq!(ids(&all), ["s1 El principio Some(0)", "s2 El final Some(8)"]);
    assert_eq!(save(&h, &root, &named("", " ", 1)).unwrap_err().code, "moment_name");
    assert_eq!(save(&h, &root, &named("", "Otra", 9)).unwrap_err().code, "moment_bad");

    let last = Moment { until: Some("c1".into()), ..Default::default() };
    remember(&h, &root, &last).unwrap();
    assert_eq!(load(&h, &root).unwrap().last, Some(last));
    remember(&h, &root, &Moment::default()).unwrap();
    assert_eq!(load(&h, &root).unwrap().last, None);

    // A file that cannot be read is not a project without situations: saving from that would lose them.
    let whole = std::fs::read(dir.0.join(FILE)).unwrap();
    for broken in [&b"{ \"saved\": [ {"[..], br#"{ "format": 99, "saved": [] }"#] {
        std::fs::write(dir.0.join(FILE), broken).unwrap();
        save(&h, &root, &named("", "Otra", 1)).unwrap_err();
        assert_eq!(std::fs::read(dir.0.join(FILE)).unwrap(), broken);
    }
    std::fs::write(dir.0.join(FILE), whole).unwrap();
    remove(&h, &root, "s1").unwrap();
    assert!(remove(&h, &root, "s2").unwrap().is_empty());
    assert!(!dir.0.join(FILE).exists());
}
