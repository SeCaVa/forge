//! Draws a project's title screen the way Forge previews it, to compare it
//! with the real game:
//!
//!     cargo run -p forge-core --example portada -- <project> <out.png> [--logo a.png] [--fondo b.png]
//!         [--tono degrees] [--texto words] [--sin-version]
//!
//! What is not said is the game's. Nothing in the project is changed.

use forge_core::cover::{self, Back, Cover, Images};
use forge_core::host::Host;
use forge_core::project;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (Some(root), Some(out)) = (args.first(), args.get(1)) else {
        eprintln!("uso: portada <proyecto> <salida.png> [--logo a.png] [--fondo b.png] [--tono grados] [--texto palabras] [--sin-version]");
        std::process::exit(2);
    };
    let said = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    let image = |name: &str| said(name).map(|path| std::fs::read(path).expect("imagen"));
    let (logo, picture) = (image("--logo"), image("--fondo"));
    let tint = said("--tono").map(|t| t.parse().expect("tono"));
    let back = match (&picture, tint) {
        (Some(_), _) => Back::Mine,
        (None, Some(_)) => Back::Tint,
        _ => Back::Game,
    };
    let cover = Cover {
        own_logo: logo.is_some(),
        hide_version: args.iter().any(|a| a == "--sin-version"),
        back,
        tint: tint.unwrap_or_default(),
        start: said("--texto"),
        ..Default::default()
    };
    let host = Host::Native;
    let project = project::open(&host, root).expect("proyecto");
    match cover::preview(&host, &project, &cover, Images { logo: logo.as_deref(), picture: picture.as_deref() }) {
        Ok(p) => {
            std::fs::write(out, p.png).expect("salida");
            println!("{:?} {:?}", p.fit, p.filled);
        }
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    }
}
