//! Compiles a project the way «Crear el juego» does, without the window, and says how it went.
//!
//! cargo run --release -p forge-core --example compila -- <project> [--version] [--trabajos <n>] [--solo-preparar]
//!
//! `--version` makes the one that is shared (no debug menus), as «Compartir» does before the patch.

use forge_core::{build, host::Host, project};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |flag: &str| args.iter().any(|a| a == flag);
    let after = |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1));
    let Some(root) = args.first() else {
        eprintln!("Uso: compila <proyecto> [--version] [--trabajos <n>] [--solo-preparar]");
        std::process::exit(2);
    };
    let host = Host::detect(None);
    let project = project::open(&host, root).expect("abrir");
    let kind = if has("--version") { build::Kind::Release } else { build::Kind::Normal };
    let jobs = after("--trabajos").and_then(|n| n.parse().ok()).unwrap_or(3);
    let started = std::time::Instant::now();
    let mut last = Vec::new();
    let made = if has("--solo-preparar") {
        build::prepare(&host, &project, kind)
    } else {
        build::build(&host, &project, jobs, kind, |line| last.push(line.to_string()))
    };
    let made = match made {
        Ok(made) => made,
        Err(e) => {
            println!("ERROR {}: {}", e.code, e.detail);
            std::process::exit(1);
        }
    };
    made.issues.iter().for_each(|i| println!("escena: {i:?}"));
    made.maps.iter().for_each(|i| println!("mapa: {i:?}"));
    made.pokemon.iter().for_each(|i| println!("pokémon: {i:?}"));
    made.wild.iter().for_each(|i| println!("salvajes: {i:?}"));
    if !made.ok {
        last.iter().rev().take(25).rev().for_each(|l| println!("  {l}"));
        println!("NO: {:?}", made.diagnosis);
        std::process::exit(1);
    }
    println!("bien en {:.0} s: {}", started.elapsed().as_secs_f32(), made.rom_path.unwrap_or_default());
}
