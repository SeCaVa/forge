//! Builds the ROM with the engine's own Makefile and explains failures.

use crate::error::Result;
use crate::host::Host;
use crate::progress::{self, Make, Progress, Stage};
use crate::project::Project;
use serde::Serialize;
use std::io::Read;
use std::process::{Command, ExitStatus, Stdio};

/// Feeds `on_line` every line of `r`. Splits on `\n` and `\r` (git and make
/// redraw progress lines with `\r`).
pub fn stream_lines(mut r: impl Read, on_line: &mut impl FnMut(&str)) {
    let mut buf = [0u8; 8192];
    let mut pending: Vec<u8> = Vec::new();
    loop {
        let n = match r.read(&mut buf) {
            Ok(0) | Err(_) => break,
            Ok(n) => n,
        };
        for &b in &buf[..n] {
            if b == b'\n' || b == b'\r' {
                if !pending.is_empty() {
                    on_line(&String::from_utf8_lossy(&pending));
                    pending.clear();
                }
            } else if b != 0 {
                // An old `wsl.exe` always speaks in UTF-16.
                pending.push(b);
            }
        }
    }
    if !pending.is_empty() {
        on_line(&String::from_utf8_lossy(&pending));
    }
}

/// Runs a program to its end and feeds `on_line` everything it says, its errors too.
pub fn follow(mut program: Command, on_line: &mut impl FnMut(&str)) -> std::io::Result<ExitStatus> {
    // One pipe for all of it: with two, the one nobody is reading fills up and the program waits for ever.
    let (hears, says) = std::io::pipe()?;
    program.stdin(Stdio::null()).stdout(says.try_clone()?).stderr(says);
    let mut child = program.spawn()?;
    // It still has the end that is written to: with it open, what is heard would never end.
    drop(program);
    stream_lines(hears, on_line);
    child.wait()
}

/// A failure explained in terms a beginner can act on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Diagnosis {
    /// Translation key under `build.diagnosis.*`.
    pub code: &'static str,
    pub file: Option<String>,
    pub line: Option<u32>,
    /// The original compiler message, untranslated.
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct BuildResult {
    pub ok: bool,
    pub rom_path: Option<String>,
    pub diagnosis: Option<Diagnosis>,
    /// Scene problems that stopped the build before it started.
    pub issues: Vec<crate::scene::Issue>,
    /// Doors and connections that lead nowhere. Some stop the build before it starts; the others are worth a
    /// look, and the game is made all the same.
    pub maps: Vec<crate::mapedit::MapIssue>,
    /// What stops the game from being made with the person's own Pokémon.
    pub pokemon: Vec<crate::pokemon::Issue>,
    /// What stops it with the wild Pokémon they have chosen.
    pub wild: Vec<crate::wild::Issue>,
    /// What stops it with the trainers of the game they have changed.
    pub base: Vec<crate::base::Issue>,
}

/// Parses `path:line:col: error: message` (gcc/as style).
fn compiler_error(line: &str) -> Option<Diagnosis> {
    let (loc, msg) = [": error: ", ": Error: ", ": fatal error: "].iter().find_map(|mark| line.split_once(mark))?;
    let msg = msg.trim().to_string();
    let mut parts = loc.split(':');
    let file = parts.next().map(str::to_string);
    let line_no = parts.next().and_then(|n| n.trim().parse().ok());
    Some(Diagnosis { code: "compile_error", file, line: line_no, message: msg })
}

/// Picks the most useful explanation out of a failed build log.
pub fn diagnose(log: &[String]) -> Diagnosis {
    let generic = |code, message: &str| Diagnosis { code, file: None, line: None, message: message.to_string() };
    for l in log {
        if l.contains("arm-none-eabi-gcc: not found") || l.contains("arm-none-eabi-gcc: command not found") {
            return generic("tools_missing", l);
        }
        if l.contains("overflowed by") {
            return generic(if l.contains("ROM") { "rom_full" } else { "memory_full" }, l);
        }
        if l.contains("No space left on device") {
            return generic("disk_full", l);
        }
        if ["Killed signal terminated", "virtual memory exhausted", "Cannot allocate memory"]
            .iter()
            .any(|w| l.contains(w))
        {
            return generic("pc_memory", l);
        }
        if l.contains("No rule to make target") {
            return generic("missing_file", l);
        }
    }
    if let Some(d) = log.iter().find_map(|l| compiler_error(l)) {
        return d;
    }
    if let Some(l) = log.iter().find(|l| l.contains("undefined reference to") || l.contains("multiple definition of")) {
        return generic("compile_error", l);
    }
    // The last thing that was said, and not that `make` stops there.
    let said = || log.iter().rev().filter(|l| !l.trim().is_empty());
    let last = said().find(|l| !l.starts_with("make")).or(said().next()).cloned().unwrap_or_default();
    generic("unknown", &last)
}

/// What a build is for.
#[derive(Debug, Clone, Copy)]
pub enum Kind<'a> {
    /// Everyday build, with the engine's debug menus.
    Normal,
    /// «Probar aquí»: a new game starts on this tile, without the intro (see [`crate::hooks`]).
    Test(&'a crate::hooks::Spot),
    /// The same from another moment of the game (see [`crate::moment`]).
    TestAs(&'a crate::hooks::Spot, &'a crate::moment::Moment),
    /// For export: `make RELEASE=1`, no debug menus. Kept in its own build folder.
    Release,
}

/// What has to be fixed before the game can be made (a key under `build.diagnosis.*`), if anything.
fn stopped_by(
    scenes: &crate::scene::SyncReport,
    maps: &[crate::mapedit::MapIssue],
    pokemon: &[crate::pokemon::Issue],
    wild: &[crate::wild::Issue],
    first_mon_gone: bool,
) -> Option<&'static str> {
    if !pokemon.is_empty() {
        return Some("pokemon_invalid");
    }
    if !scenes.ok {
        return Some("scenes_invalid");
    }
    if maps.iter().any(|i| i.stops) {
        return Some("maps_invalid");
    }
    if !wild.is_empty() {
        return Some("wild_invalid");
    }
    first_mon_gone.then_some("first_mon_gone")
}

/// Turns what the person made in Forge into the engine's files: the scenes, the scripts of new maps, the Pokémon of
/// their own, the wild ones of each place, the new game, the title screen, the menus. The answer is `ok` when the game can be compiled; if not, it says what of theirs
/// has to be fixed first.
pub fn prepare(host: &Host, project: &Project, kind: Kind) -> Result<BuildResult> {
    crate::fsx::together(host, &project.root, || {
        let data = crate::gamedata::load(host, &project.root)?;
        crate::owntiles::settled(host, &project.root)?;
        crate::mapedit::sync_scripts(host, &project.root)?;
        let maps = crate::mapedit::check(host, &project.root)?;
        let pokemon = crate::pokemon::check(host, &project.root, &data)?;
        let wild = crate::wild::check(host, &project.root, &data)?;
        let base = crate::base::check(host, &project.root, &data)?;
        // Before the scenes: they put the person's own people after the ones the game has.
        let people_gone = crate::base::sync(host, &project.root)?;
        // The person's own kinds of trainer first: whoever is in a scene may be one of them.
        crate::classes::sync(host, &project.root)?;
        let report = crate::scene::sync(host, &project.root, &data)?;
        let game = crate::newgame::load(host, &project.root)?;
        // The one a new game starts with may be one of the person's own, taken away since.
        let gone = game.first_mon.as_ref().is_some_and(|m| !data.species.iter().any(|c| c.id == m.species));
        let code = stopped_by(&report, &maps, &pokemon, &wild, gone).or((!base.is_empty()).then_some("base_invalid"));
        let diagnosis = code.map(|code| Diagnosis { code, file: None, line: None, message: String::new() });
        let answer = BuildResult {
            ok: code.is_none(),
            rom_path: None,
            diagnosis,
            issues: report.issues,
            maps,
            pokemon,
            wild,
            base,
        };
        if !answer.ok {
            return Ok(answer);
        }
        crate::words::lift_signs(host, &project.root)?;
        // The moves and the items first: the drawings have the icons of the new ones, and the Pokémon learn them.
        crate::moves::sync(host, &project.root)?;
        crate::items::sync(host, &project.root)?;
        let rules = crate::rules::sync(host, &project.root)?;
        crate::drawings::backdrops::sync(host, &project.root)?;
        // Before the person's own Pokémon: some are drawn from the ones of the game.
        crate::drawings::sync(host, &project.root)?;
        crate::pokemon::sync(host, &project.root)?;
        crate::wild::sync(host, &project.root, project.manifest.game)?;
        crate::sound::sync(host, &project.root)?;
        crate::newgame::sync(host, project, &game)?;
        // After the names of the person's own, and after all that somebody says: with the words of the world, they have to
        // fit where the game has them.
        let words = crate::words::sync(host, project)?;
        let cover = crate::cover::load(host, &project.root)?;
        crate::cover::sync(host, project, &cover)?;
        let mut hooks = crate::newgame::hooks(host, project, &game)?;
        hooks.title = crate::cover::hooks(project, &cover);
        // After the drawings: who is in front of a scene is painted the way they are now.
        crate::movie::sync(host, project, &crate::movie::Needed { intro: cover.own_intro, scenes: report.movies })?;
        let menus = crate::menus::load(host, &project.root)?;
        crate::menus::sync(host, project, &menus)?;
        // After everything that is drawn: the signs of the engine, with the words of the world.
        crate::words::draw_signs(host, project)?;
        hooks.menu = crate::menus::hooks(&menus);
        hooks.scenes = report.asks;
        hooks.rules = rules;
        hooks.people_gone = people_gone;
        hooks.words = words;
        hooks.quiet = crate::pokemon::motion::quiet(host, &project.root)?;
        hooks.seams = crate::mapedit::seams(host, &project.root)?;
        hooks.maps = crate::mapedit::guards_saves(host, &project.root)?;
        if let Kind::Test(spot) | Kind::TestAs(spot, _) = kind {
            hooks.test = true;
            hooks.start = Some(spot.clone());
        }
        if let Kind::TestAs(_, moment) = kind {
            crate::moment::put(host, &project.root, &data, moment, &mut hooks)?;
        }
        crate::hooks::prepare(host, &project.root, &hooks)?;
        Ok(answer)
    })
}

/// Takes away what the compiler was writing when the PC went off. It is left empty and with a new date, so `make`
/// believes it is made: the game would never be finished again, with errors about pieces nobody has touched. The
/// compiler never leaves an empty file on purpose.
const CUT_SHORT: &str = "[ ! -d build ] || find build -type f -size 0 -delete";

/// Runs `make` for the project. Every output line goes to `on_line`.
pub fn build(
    host: &Host,
    project: &Project,
    jobs: usize,
    kind: Kind,
    mut on_line: impl FnMut(&str),
) -> Result<BuildResult> {
    progress::tell(Some(Progress::at(Stage::Ready)));
    let ready = prepare(host, project, kind)?;
    if !ready.ok {
        return Ok(ready);
    }
    let game = project.manifest.game;
    let goal = game.make_goal().unwrap_or("");
    let (release, name) = match kind {
        Kind::Release => (" RELEASE=1", game.release_rom_name()),
        _ => ("", game.rom_name()),
    };
    let mut make = Make::new(name);
    // The texts are made again when the words of the world are others.
    let words = crate::words::stale(host, &project.root)?.map(|run| run + "; ").unwrap_or_default();
    let script = format!("{CUT_SHORT}; {}; {words}make {goal}{release} -j{} 2>&1", make.count(), jobs.max(1));
    let mut child = host.shell(&script, Some(&project.root)).stdin(Stdio::null()).stdout(Stdio::piped()).spawn()?;
    let stdout = child.stdout.take().expect("piped");
    // Keep only the tail: a full engine build prints tens of thousands of lines.
    let mut tail: std::collections::VecDeque<String> = std::collections::VecDeque::new();
    let mut said = |l: &str| {
        on_line(l);
        if tail.len() == 400 {
            tail.pop_front();
        }
        tail.push_back(l.to_string());
    };
    stream_lines(stdout, &mut |l| {
        let counting = make.counting();
        progress::tell(make.hear(l));
        if !counting {
            said(l);
        }
    });
    make.uncounted().iter().for_each(|l| said(l));
    let ok = child.wait()?.success();
    if ok {
        // Only to say how much room is left: the game is made all the same.
        let _ = crate::sound::measured(host, &project.root, tail.iter());
    }
    let rom = if matches!(kind, Kind::Release) { project.release_rom_path() } else { project.rom_path() };
    if ok && crate::fsx::exists(host.host_path(&rom)) {
        Ok(BuildResult { rom_path: Some(rom), ..ready })
    } else {
        let log: Vec<String> = tail.into_iter().collect();
        Ok(BuildResult { ok: false, diagnosis: Some(diagnose(&log)), ..ready })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(s: &[&str]) -> Vec<String> {
        s.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn finds_compiler_error() {
        let d = diagnose(&lines(&[
            "tools/preproc/preproc data/maps.s",
            "src/field_player.c:120:5: error: 'foo' undeclared (first use in this function)",
            "make: *** [Makefile:400: build/modern/src/field_player.o] Error 1",
        ]));
        assert_eq!(d.code, "compile_error");
        assert_eq!(d.file.as_deref(), Some("src/field_player.c"));
        assert_eq!(d.line, Some(120));
        assert!(d.message.starts_with("'foo' undeclared"));
    }

    #[test]
    fn what_was_cut_short_is_made_again() {
        let dir = std::env::temp_dir().join(format!("forge-a-medias-{}", std::process::id()));
        let root = dir.to_str().unwrap();
        std::fs::create_dir_all(dir.join("build/src")).unwrap();
        std::fs::write(dir.join("build/src/cut.o"), "").unwrap();
        std::fs::write(dir.join("build/src/whole.o"), "made").unwrap();
        std::fs::write(dir.join("empty.c"), "").unwrap();
        let clean = |at: &str| Host::Native.shell(CUT_SHORT, Some(at)).status().unwrap().success();
        assert!(clean(root));
        assert!(!dir.join("build/src/cut.o").exists());
        assert!(dir.join("build/src/whole.o").exists());
        assert!(dir.join("empty.c").exists(), "only what the compiler makes");
        // And a project that was never compiled has nothing to clean.
        std::fs::remove_dir_all(dir.join("build")).unwrap();
        assert!(clean(root));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn missing_toolchain() {
        let d = diagnose(&lines(&["sh: 1: arm-none-eabi-gcc: not found"]));
        assert_eq!(d.code, "tools_missing");
    }

    #[test]
    fn rom_full() {
        let d = diagnose(&lines(&["arm-none-eabi-ld: region `ROM' overflowed by 1024 bytes"]));
        assert_eq!(d.code, "rom_full");
    }

    #[test]
    fn tells_what_else_can_stop_a_build() {
        let of = |line: &str| {
            let d = diagnose(&lines(&[line, "make: *** [Makefile:400: build/x.o] Error 1"]));
            assert!(line.ends_with(&d.message), "{}", d.message);
            (d.code, d.file, d.line)
        };
        assert_eq!(
            of("src/a.c:3:10: fatal error: foo.h: No such file or directory"),
            ("compile_error", Some("src/a.c".into()), Some(3))
        );
        for (line, code) in [
            ("src/a.c:9:1: fatal error: error writing to /tmp/cc.s: No space left on device", "disk_full"),
            ("arm-none-eabi-gcc: fatal error: Killed signal terminated program cc1", "pc_memory"),
            ("arm-none-eabi-ld: region `EWRAM' overflowed by 1024 bytes", "memory_full"),
            ("arm-none-eabi-ld: a.o: in function `A': undefined reference to `B'", "compile_error"),
            ("Traceback: no such move", "unknown"),
        ] {
            assert_eq!(of(line), (code, None, None), "{line}");
        }
    }

    #[test]
    fn a_broken_way_between_maps_stops_the_game_and_an_odd_one_does_not() {
        let scenes = |ok| crate::scene::SyncReport { ok, ..Default::default() };
        let way = |stops| crate::mapedit::MapIssue { stops, ..Default::default() };
        let by = |ok, maps: &[_]| stopped_by(&scenes(ok), maps, &[], &[], false);
        assert_eq!(by(true, &[]), None);
        assert_eq!(by(true, &[way(false)]), None);
        assert_eq!(by(true, &[way(false), way(true)]), Some("maps_invalid"));
        assert_eq!(by(false, &[way(true)]), Some("scenes_invalid"));
        // A Pokémon of the person's own goes first: the scenes it is in are fine once it is.
        let odd = crate::pokemon::Issue {
            id: "A".into(),
            name: "A".into(),
            name_en: None,
            code: "name_long",
            detail: String::new(),
        };
        assert_eq!(stopped_by(&scenes(false), &[], &[odd], &[], true), Some("pokemon_invalid"));
        assert_eq!(stopped_by(&scenes(true), &[], &[], &[], true), Some("first_mon_gone"));
    }

    #[test]
    fn follows_a_program_that_says_a_lot_and_fails() {
        let mut said = Vec::new();
        let mut sh = Command::new("sh");
        sh.args(["-c", "head -c 300000 /dev/zero | tr '\\0' x >&2; echo; echo out; echo 'E: no lock' >&2; exit 3"]);
        let ended = follow(sh, &mut |l| said.push(l.to_string())).unwrap();
        assert_eq!(ended.code(), Some(3));
        assert_eq!((said[0].len(), &said[1..]), (300_000, &["out".to_string(), "E: no lock".to_string()][..]));
    }

    #[test]
    fn splits_carriage_returns() {
        let mut got = Vec::new();
        stream_lines(&b"Receiving 10%\rReceiving 50%\rdone\n"[..], &mut |l| got.push(l.to_string()));
        assert_eq!(got, ["Receiving 10%", "Receiving 50%", "done"]);
    }
}
