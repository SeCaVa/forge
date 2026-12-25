//! "Probar" first checks, without a window, that the ROM boots and does not
//! hang. Uses `tools/arranque` (libmgba), compiled inside the host on first use.

use crate::error::{ForgeError, Result};
use crate::host::Host;
use serde::Serialize;
use std::io::Write;
use std::process::Stdio;

const SOURCE: &str = include_str!("../../../tools/arranque/arranque.c");
const TOOL_DIR: &str = "$HOME/.local/share/secava-forge";
/// Frames to emulate: 60 s of game time, about 2 s of real time.
const FRAMES: u32 = 3600;
const EVERY: u32 = 300;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Sample {
    pub frame: u32,
    pub pc: u32,
    pub hash: u64,
    pub colors: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct BootReport {
    pub ok: bool,
    /// Translation key under `boot.*` when `ok` is false.
    pub problem: Option<&'static str>,
    pub samples: Vec<Sample>,
    /// Last frame as PNG (path inside the host), to show what the player would see.
    pub screenshot: Option<String>,
}

/// Presses START on the title screen, then A every so often: enough to reach
/// the intro speech of a new game.
fn key_script() -> String {
    let mut s = vec!["600-606:START".to_string()];
    let mut f = 900;
    while f < FRAMES {
        s.push(format!("{f}-{}:A", f + 6));
        f += 150;
    }
    s.join(",")
}

fn parse(out: &str) -> Vec<Sample> {
    out.lines()
        .filter_map(|l| {
            let mut frame = None;
            let mut pc = None;
            let mut hash = None;
            let mut colors = None;
            for part in l.split_whitespace() {
                let (k, v) = part.split_once('=')?;
                match k {
                    "f" => frame = v.parse().ok(),
                    "pc" => pc = u32::from_str_radix(v, 16).ok(),
                    "hash" => hash = u64::from_str_radix(v, 16).ok(),
                    "colors" => colors = v.parse().ok(),
                    _ => {}
                }
            }
            Some(Sample { frame: frame?, pc: pc?, hash: hash?, colors: colors? })
        })
        .collect()
}

fn valid_pc(pc: u32) -> bool {
    matches!(pc,
        0x0000_0000..=0x0000_3FFF   // BIOS (waiting for VBlank)
        | 0x0200_0000..=0x0203_FFFF // EWRAM
        | 0x0300_0000..=0x0300_7FFF // IWRAM
        | 0x0800_0000..=0x09FF_FFFF) // ROM
}

/// Decides whether the samples show a working game.
pub fn judge(samples: &[Sample]) -> Option<&'static str> {
    if samples.is_empty() {
        return Some("no_start");
    }
    if samples.iter().any(|s| !valid_pc(s.pc)) {
        return Some("invalid_jump");
    }
    let tail = &samples[samples.len().saturating_sub(4)..];
    let still = tail.len() == 4 && tail.windows(2).all(|w| w[0].hash == w[1].hash);
    if still && tail.iter().all(|s| s.colors <= 1) {
        return Some("black_screen");
    }
    // Same picture and same instruction for 20 s while buttons are pressed.
    if still && tail.windows(2).all(|w| w[0].pc == w[1].pc) && tail[0].pc >= 0x0200_0000 {
        return Some("frozen");
    }
    None
}

/// Compiles the boot checker inside the host if it is not there yet, or if what is there does not run any more:
/// after an update of Linux the library it was made with may be gone.
fn ensure_tool(host: &Host, dir: &str) -> Result<()> {
    // Without arguments it says how to use it and ends with 2: whatever else it does, it cannot check a game.
    // Its code only counts as the one in use once there is a program made from it.
    let script = format!(
        "D={dir}; mkdir -p \"$D\" && cat > \"$D/nuevo.c\" || exit 1; \
         runs() {{ \"$D/arranque\" > /dev/null; [ $? -eq 2 ]; }}; \
         if cmp -s \"$D/nuevo.c\" \"$D/arranque.c\" && runs 2> /dev/null; then rm \"$D/nuevo.c\"; else \
           gcc -O2 -DM_CORE_GBA \"$D/nuevo.c\" -lmgba -o \"$D/arranque\" && runs && \
           mv \"$D/nuevo.c\" \"$D/arranque.c\"; fi"
    );
    let mut child =
        host.shell(&script, None).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn()?;
    child.stdin.take().expect("piped").write_all(SOURCE.as_bytes())?;
    let out = child.wait_with_output()?;
    if !out.status.success() {
        return Err(ForgeError::new("boot_tool_build", String::from_utf8_lossy(&out.stderr).into_owned()));
    }
    Ok(())
}

/// Runs the ROM headless and judges the result.
pub fn check(host: &Host, rom: &str) -> Result<BootReport> {
    // Outside the project, so the decomp folder stays clean.
    check_with(host, rom, TOOL_DIR, "/tmp/secava-forge-arranque.ppm")
}

/// What is on the screen after that many frames when nobody touches the buttons: a PNG (path inside the host).
pub fn untouched(host: &Host, rom: &str, frames: u32) -> Result<String> {
    untouched_with(host, rom, frames, TOOL_DIR, "/tmp/secava-forge-quieto.ppm")
}

fn untouched_with(host: &Host, rom: &str, frames: u32, dir: &str, shot: &str) -> Result<String> {
    ensure_tool(host, dir)?;
    run(host, rom, frames, "", dir, shot)?;
    ppm_to_png(host, shot)
}

fn check_with(host: &Host, rom: &str, dir: &str, shot: &str) -> Result<BootReport> {
    ensure_tool(host, dir)?;
    let out = run(host, rom, FRAMES, &key_script(), dir, shot)?;
    let samples = parse(&String::from_utf8_lossy(&out.stdout));
    let problem = if out.status.success() { judge(&samples) } else { Some("no_start") };
    let screenshot = ppm_to_png(host, shot).ok();
    Ok(BootReport { ok: problem.is_none(), problem, samples, screenshot })
}

fn run(host: &Host, rom: &str, frames: u32, keys: &str, dir: &str, shot: &str) -> Result<std::process::Output> {
    // The picture of the game before would pass for this one's if this one did not get to make its own.
    let script = format!("rm -f \"$1\"; ARRANQUE_CAPTURA=\"$1\" exec {dir}/arranque \"$2\" {frames} {EVERY} \"$3\"");
    Ok(host.command("sh", &["-c", &script, "sh", shot, rom, keys], None).output()?)
}

fn ppm_to_png(host: &Host, ppm: &str) -> Result<String> {
    let data = crate::fsx::read(host.host_path(ppm))?;
    let bad = || ForgeError::new("boot_screenshot", ppm.to_string());
    // "P6\n240 160\n255\n" + RGB
    let mut fields = Vec::new();
    let mut i = 0;
    while fields.len() < 4 {
        while i < data.len() && data[i].is_ascii_whitespace() {
            i += 1;
        }
        let start = i;
        while i < data.len() && !data[i].is_ascii_whitespace() {
            i += 1;
        }
        fields.push(String::from_utf8_lossy(data.get(start..i).ok_or_else(bad)?).into_owned());
    }
    let (w, h): (u32, u32) = (fields[1].parse().map_err(|_| bad())?, fields[2].parse().map_err(|_| bad())?);
    let pixels = data.get(i + 1..i + 1 + (w * h * 3) as usize).ok_or_else(bad)?;
    let png_path = ppm.trim_end_matches(".ppm").to_string() + ".png";
    let file = crate::fsx::create(host.host_path(&png_path))?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), w, h);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    let mut wr = enc.write_header().map_err(|e| ForgeError::new("boot_screenshot", e.to_string()))?;
    wr.write_image_data(pixels).map_err(|e| ForgeError::new("boot_screenshot", e.to_string()))?;
    Ok(png_path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(frame: u32, pc: u32, hash: u64, colors: u32) -> Sample {
        Sample { frame, pc, hash, colors }
    }

    #[test]
    fn parses_tool_output() {
        let v = parse("f=300 pc=000001F8 hash=E3E17A4ADE24BE63 colors=8\nbasura\n");
        assert_eq!(v, [s(300, 0x1F8, 0xE3E1_7A4A_DE24_BE63, 8)]);
    }

    #[test]
    fn healthy_game_passes() {
        let v: Vec<_> = (1..=12).map(|i| s(i * 300, 0x1F8, i as u64, 8)).collect();
        assert_eq!(judge(&v), None);
    }

    #[test]
    fn detects_invalid_jump() {
        let v = [s(300, 0x1F8, 1, 8), s(600, 0x0E00_1234, 2, 8)];
        assert_eq!(judge(&v), Some("invalid_jump"));
    }

    #[test]
    fn detects_black_screen() {
        let v: Vec<_> = (1..=6).map(|i| s(i * 300, 0x1F8, 42, 1)).collect();
        assert_eq!(judge(&v), Some("black_screen"));
    }

    #[test]
    fn detects_frozen_loop() {
        let v: Vec<_> = (1..=6).map(|i| s(i * 300, 0x0800_1234, 42, 8)).collect();
        assert_eq!(judge(&v), Some("frozen"));
    }

    #[test]
    fn a_checker_that_does_not_run_is_made_again_and_each_game_has_its_own_picture() {
        if !std::path::Path::new("/usr/include/mgba").exists() {
            eprintln!("sin libmgba: no se comprueba el arranque de verdad");
            return;
        }
        let dir = std::env::temp_dir().join(format!("forge-arranque-{}", std::process::id()));
        let path = |name: &str| dir.join(name).to_string_lossy().into_owned();
        // A game that does nothing: it jumps over its header and stays there.
        let mut rom = vec![0u8; 0x1000];
        rom[..8].copy_from_slice(&[0x2E, 0, 0, 0xEA, 0x24, 0xFF, 0xAE, 0x51]);
        rom[0xB2] = 0x96;
        rom[0xC0..0xC4].copy_from_slice(&[0xFE, 0xFF, 0xFF, 0xEA]);
        std::fs::create_dir_all(dir.join("la partida d'Ana")).unwrap();
        let game = path("la partida d'Ana/$HOME.gba");
        std::fs::write(&game, &rom).unwrap();
        let check = |rom: &str| check_with(&Host::Native, rom, &path("programa"), &path("captura.ppm")).unwrap();

        let first = check(&game);
        assert_eq!((first.problem, first.samples.len()), (Some("black_screen"), 12));
        assert_eq!(first.screenshot, Some(path("captura.png")));
        // The same without touching anything, for as long as it is asked for.
        let still = |rom: &str| untouched_with(&Host::Native, rom, 30, &path("programa"), &path("quieto.ppm"));
        assert_eq!(still(&game).unwrap(), path("quieto.png"));
        // The library it needs is not there any more.
        std::fs::write(path("programa/arranque"), "#!/bin/sh\nexit 127\n").unwrap();
        assert_eq!(check(&game).problem, Some("black_screen"));
        // This one has no picture, and does not borrow the one of the game before.
        std::fs::write(path("roto.gba"), "no es un juego").unwrap();
        let broken = check(&path("roto.gba"));
        assert_eq!((broken.problem, broken.screenshot), (Some("no_start"), None));
        assert!(still(&path("roto.gba")).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn script_presses_start_then_a() {
        let k = key_script();
        assert!(k.starts_with("600-606:START,900-906:A"));
    }
}
