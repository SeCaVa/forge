//! «Probar aquí» without the interface: builds a ROM whose new game starts on a tile.
//!
//! cargo run --release -p forge-core --example prueba_aqui -- <project root> <MAP_CONSTANT> <x> <y> [moment]
//!
//! `moment` is the name of a situation kept in the project («Antes del gimnasio») or a file with one in JSON.

use forge_core::{build, hooks::Spot, host::Host, moment, project};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let host = Host::detect(None);
    let p = project::open(&host, &a[1]).unwrap();
    let start = Spot { map: a[2].clone(), x: a[3].parse().unwrap(), y: a[4].parse().unwrap() };
    let moment = a.get(5).map(|asked| {
        let kept = moment::view(&host, &p).unwrap().saved.into_iter().find(|n| n.name == *asked);
        kept.map(|n| n.moment).unwrap_or_else(|| serde_json::from_slice(&std::fs::read(asked).unwrap()).unwrap())
    });
    let kind = moment.as_ref().map_or(build::Kind::Test(&start), |m| build::Kind::TestAs(&start, m));
    let jobs = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
    let t = std::time::Instant::now();
    let mut log = Vec::new();
    let r = build::build(&host, &p, jobs, kind, |l| log.push(l.to_string())).unwrap();
    if !r.ok {
        for l in log.iter().rev().take(30).rev() {
            println!("{l}");
        }
    }
    println!("[compilar] ok={} {:?} ({:.0} s)", r.ok, r.diagnosis, t.elapsed().as_secs_f32());
}
