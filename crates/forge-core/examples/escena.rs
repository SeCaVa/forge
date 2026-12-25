//! Puts a scene that uses every block in a project and builds it.
//!
//! cargo run --release -p forge-core --example escena -- <project root>

use forge_core::{build, host::Host, project, scene};

fn main() {
    let root = std::env::args().nth(1).expect("ruta del proyecto");
    let host = Host::detect(None);
    let scenes: scene::MapScenes = serde_json::from_value(serde_json::json!({
        "npcs": [
            { "id": "ana", "sprite": "OBJ_EVENT_GFX_TWIN", "x": 10, "y": 10, "movement": "still", "facing": "down", "scene": [
                { "type": "say", "speaker": "Ana", "text": "¡Hola, {JUGADOR}! Bienvenido a Villa Raíz. Este texto es largo a propósito para comprobar que se parte bien en líneas.\n\nY esto va en otra caja." },
                { "type": "say", "text": "Sin nombre encima." },
                { "type": "ask", "text": "¿Quieres una poción?", "yes": [ { "type": "give_item", "item": "ITEM_POTION", "amount": 2 } ], "no": [ { "type": "say", "text": "Vaya." } ] },
                { "type": "choose", "text": "¿Qué prefieres?", "options": [
                    { "label": "Agua", "steps": [ { "type": "give_pokemon", "species": "SPECIES_MUDKIP", "level": 5 } ] },
                    { "label": "Fuego", "steps": [ { "type": "wild_battle", "species": "SPECIES_TORCHIC", "level": 5 } ] },
                    { "label": "Nada", "steps": [] } ] },
                { "type": "emote", "who": "self", "emote": "exclamation" },
                { "type": "move", "who": "self", "path": [ { "kind": "walk", "dir": "left", "times": 2 }, { "kind": "jump", "dir": "up" }, { "kind": "face", "dir": "down" } ] },
                { "type": "move", "who": "player", "path": [ { "kind": "in_place", "dir": "up" } ] },
                { "type": "wait", "seconds": 0.5 },
                { "type": "music", "song": "MUS_ENCOUNTER_TWINS" },
                { "type": "if", "cond": { "type": "defeated", "trainer": "TRAINER_ROXANNE_1" },
                  "then": [ { "type": "say", "text": "Ya ganaste a Petra." } ],
                  "otherwise": [ { "type": "trainer_battle", "trainer": "TRAINER_ROXANNE_1", "defeat_text": "¡Qué fuerte eres!" } ] },
                { "type": "music" },
                { "type": "heal" },
                { "type": "sound", "sound": "SE_PIN" },
                { "type": "shake", "strength": 2 },
                { "type": "set_var", "var": "visitas", "op": "add", "value": 1 },
                { "type": "if", "cond": { "type": "var", "var": "visitas", "cmp": "ge", "value": 3 }, "then": [ { "type": "say", "text": "¡Vienes mucho!" } ] },
                { "type": "if", "cond": { "type": "flag", "flag": "habló con Ana", "set": true }, "then": [ { "type": "hide", "npc": "beto" } ], "otherwise": [ { "type": "show", "npc": "beto" } ] },
                { "type": "set_flag", "flag": "habló con Ana", "value": true },
                { "type": "fade", "fade": "to_black" },
                { "type": "fade", "fade": "from_black" }
            ] },
            { "id": "beto", "sprite": "OBJ_EVENT_GFX_BOY_1", "x": 12, "y": 10, "movement": "wander", "scene": [
                { "type": "say", "text": "Te llevo al laboratorio." },
                { "type": "warp", "map": "LittlerootTown_ProfessorBirchsLab", "x": 6, "y": 12, "transition": "door" }
            ] }
        ]
    }))
    .unwrap();
    scene::save_map(&host, &root, "LittlerootTown", &scenes).unwrap();
    let p = project::open(&host, &root).unwrap();
    let t = std::time::Instant::now();
    let jobs = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
    let mut log = Vec::new();
    let r = build::build(&host, &p, jobs, build::Kind::Normal, |l| log.push(l.to_string())).unwrap();
    for i in &r.issues {
        println!("[problema] {i:?}");
    }
    if !r.ok {
        for l in log.iter().rev().take(30).rev() {
            println!("{l}");
        }
    }
    println!("[compilar] ok={} {:?} ({:.0} s)", r.ok, r.diagnosis, t.elapsed().as_secs_f32());
}
