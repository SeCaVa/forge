//! Whole phase-0 flow without the interface, for testing on a real machine:
//! create → build → boot check → export.
//!
//! cargo run --release -p forge-core --example flujo -- <projects dir> <base ROM> [--any-base]

use forge_core::{boot, build, env, host::Host, project, rom};
use std::path::Path;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (dir, base) = (&args[1], &args[2]);
    let any_base = args.iter().any(|a| a == "--any-base");
    let host = Host::detect(None);

    let report = env::check(&host);
    for c in &report.checks {
        println!("[entorno] {:<8} {}", c.id, if c.ok { "ok" } else { "FALTA" });
    }
    assert!(report.ready, "el entorno no está listo");

    let t = std::time::Instant::now();
    let language = project::Base::default();
    let p = project::create(&host, dir, "Prueba de Forge", project::Game::Emerald, language, |_| {}).expect("crear");
    println!("[crear] {} ({:.0} s)", p.root, t.elapsed().as_secs_f32());

    let t = std::time::Instant::now();
    let jobs = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
    let r = build::build(&host, &p, jobs, build::Kind::Normal, |_| {}).expect("compilar");
    println!("[compilar] ok={} {:?} ({:.0} s)", r.ok, r.diagnosis, t.elapsed().as_secs_f32());
    assert!(r.ok);

    let b = boot::check(&host, &p.rom_path()).expect("probar");
    println!("[probar] ok={} problema={:?} muestras={} captura={:?}", b.ok, b.problem, b.samples.len(), b.screenshot);

    let out = Path::new(dir).join("prueba.bps");
    let t = std::time::Instant::now();
    let r = build::build(&host, &p, jobs, build::Kind::Release, |_| {}).expect("compilar release");
    assert!(r.ok, "{:?}", r.diagnosis);
    let base = rom::read_base(Path::new(base), p.manifest.game, any_base).expect("ROM original");
    let e = rom::export_bps(&host, &p, &base, &out).expect("exportar");
    println!(
        "[exportar] {} base={} rom={} sha256={} tamaño={} ({:.1} s)",
        e.patch_path,
        e.base_crc32,
        e.rom_crc32,
        e.patch_sha256,
        e.patch_size,
        t.elapsed().as_secs_f32()
    );
}
