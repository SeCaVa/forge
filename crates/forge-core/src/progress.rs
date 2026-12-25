//! How far a long task has got, going by what the programs that do it say. What cannot be known is not made up: it
//! goes without a part, and the interface shows a bar that only moves.

use serde::Serialize;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

/// What is being done. A task goes through some of them, always in this order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Stage {
    /// Windows puts Ubuntu, in a window of its own that Forge does not see.
    Wsl,
    /// Whoever has what is going to be downloaded is asked for it.
    Ask,
    Fetch,
    /// What has been downloaded is put in its place.
    Place,
    Install,
    /// What is needed to make the game is got ready.
    Ready,
    /// The pieces of the game are made, one by one.
    Pieces,
    /// The pieces are put together.
    Join,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Progress {
    pub stage: Stage,
    /// How much of this stage is done, from 0 to 1. Nothing while it cannot be known.
    pub part: Option<f64>,
    /// What has been downloaded, in bytes, and what there is to download.
    pub bytes: Option<u64>,
    pub size: Option<u64>,
}

impl Progress {
    pub fn at(stage: Stage) -> Self {
        Progress { stage, part: None, bytes: None, size: None }
    }

    fn part(stage: Stage, part: f64) -> Self {
        Progress { part: Some(part.clamp(0.0, 1.0)), ..Self::at(stage) }
    }
}

// ---- Who looks ----

/// With less than this since the last one, only a new stage is worth telling.
const PACE: Duration = Duration::from_millis(250);

struct Watcher {
    tell: Box<dyn FnMut(Progress)>,
    last: Option<Progress>,
    /// The last one that was told, and when.
    told: Option<(Progress, Instant)>,
}

thread_local! {
    /// Who wants to know how what this thread is doing goes.
    static WATCHER: RefCell<Option<Watcher>> = const { RefCell::new(None) };
}

/// Does `work`, and tells how it goes as it goes: a few times a second at most, and never going back.
pub fn watch<T>(tell: impl FnMut(Progress) + 'static, work: impl FnOnce() -> T) -> T {
    /// Also when the work breaks: the thread is used again.
    struct Off;
    impl Drop for Off {
        fn drop(&mut self) {
            WATCHER.with_borrow_mut(|w| *w = None);
        }
    }
    WATCHER.with_borrow_mut(|w| *w = Some(Watcher { tell: Box::new(tell), last: None, told: None }));
    let _off = Off;
    work()
}

/// For whoever does the work: this is how it goes. Nobody may be looking.
pub(crate) fn tell(now: Option<Progress>) {
    let Some(now) = now else { return };
    WATCHER.with_borrow_mut(|w| {
        let Some(w) = w else { return };
        let now = onward(w.last.as_ref(), now);
        let due = w.told.as_ref().is_none_or(|(told, at)| {
            let new = told.stage != now.stage || told.part.is_some() != now.part.is_some();
            new || *told != now && at.elapsed() >= PACE
        });
        if due {
            w.told = Some((now.clone(), Instant::now()));
            (w.tell)(now.clone());
        }
        w.last = Some(now);
    });
}

/// `now`, that never goes back. An engine may be downloaded twice (see `copies::pack`): the second time there is no
/// saying how much of it all is done.
fn onward(last: Option<&Progress>, now: Progress) -> Progress {
    let Some(last) = last else { return now };
    if now.stage < last.stage {
        return Progress { stage: last.stage, part: None, ..now };
    }
    if now.stage > last.stage {
        return now;
    }
    Progress { part: now.part.map(|p| last.part.map_or(p, |l| l.max(p))), ..now }
}

// ---- Git ----

/// Hears a git that downloads something (`--progress`).
pub(crate) struct Git {
    /// What it all takes, if it is known. Git only says how many things there are, and there are a few that take as
    /// much as all of the others.
    size: Option<u64>,
}

impl Git {
    pub fn new(size: Option<u64>) -> Self {
        Git { size }
    }

    pub fn hear(&self, line: &str) -> Option<Progress> {
        let (what, rest) = line.split_once(':')?;
        let share = |rest: &str| Some(rest.split_once('%')?.0.trim().parse::<f64>().ok()? / 100.0);
        match what {
            // What the other side says as it gets it ready.
            "remote" => Some(Progress::at(Stage::Ask)),
            "Receiving objects" => {
                let things = share(rest)?;
                let bytes = rest.split_once("), ").and_then(|(_, how)| git_bytes(how));
                let part = match self.size {
                    Some(size) if things < 1.0 => (bytes.unwrap_or(0) as f64 / size as f64).min(0.99),
                    _ => things,
                };
                Some(Progress { bytes, size: self.size, ..Progress::part(Stage::Fetch, part) })
            }
            "Resolving deltas" => Some(Progress::part(Stage::Place, share(rest)? * 0.3)),
            "Updating files" => Some(Progress::part(Stage::Place, 0.3 + share(rest)? * 0.7)),
            _ => None,
        }
    }
}

/// `65.54 MiB | 43.30 MiB/s, done.`: what has come so far.
fn git_bytes(how: &str) -> Option<u64> {
    let (n, unit) = how.split(" | ").next()?.split_once(' ')?;
    let unit = match unit {
        "bytes" => 1.0,
        "KiB" => 1024.0,
        "MiB" => 1024.0 * 1024.0,
        "GiB" => 1024.0 * 1024.0 * 1024.0,
        _ => return None,
    };
    Some((n.parse::<f64>().ok()? * unit) as u64)
}

// ---- Apt ----

/// What makes apt say how it goes in lines of its own, between the ones it writes for people.
pub(crate) const APT_SAYS: &str = "-o APT::Status-Fd=1";

/// Hears an apt that brings its lists up to date and then installs something, both with [`APT_SAYS`].
#[derive(Default)]
pub(crate) struct Apt {
    /// The lists are there: what it downloads from now on is what is going to be installed.
    installing: bool,
    size: Option<u64>,
}

impl Apt {
    /// Whether apt says it to Forge and not to the person.
    pub fn ours(line: &str) -> bool {
        ["dlstatus:", "pmstatus:", "pmerror:", "pmconffile:"].iter().any(|kind| line.starts_with(kind))
    }

    pub fn hear(&mut self, line: &str) -> Option<Progress> {
        if line.starts_with("Building dependency tree") {
            self.installing = true;
        }
        // `Need to get 345 MB/854 MB of archives.`, when some of it was there already.
        if let Some(size) = line.strip_prefix("Need to get ").and_then(|l| l.split('/').next()) {
            self.size = apt_bytes(size);
        }
        let mut said = line.split(':');
        let kind = said.next()?;
        if kind != "dlstatus" && kind != "pmstatus" {
            return None;
        }
        // Between the two, the name of a package, that may have a `:` with its architecture.
        let part = said.skip(1).find_map(|s| s.parse::<f64>().ok())? / 100.0;
        Some(match kind {
            "pmstatus" => Progress::part(Stage::Install, part),
            _ if !self.installing => Progress::part(Stage::Ask, part),
            _ => {
                let bytes = self.size.map(|size| (size as f64 * part.clamp(0.0, 1.0)) as u64);
                Progress { bytes, size: self.size, ..Progress::part(Stage::Fetch, part) }
            }
        })
    }
}

/// `3899 kB of archives.`: what it has to download.
fn apt_bytes(said: &str) -> Option<u64> {
    let mut words = said.split(' ');
    let n: f64 = words.next()?.replace(',', "").parse().ok()?;
    let unit = match words.next()? {
        "B" => 1.0,
        "kB" => 1e3,
        "MB" => 1e6,
        "GB" => 1e9,
        _ => return None,
    };
    let bytes = (n * unit) as u64;
    (bytes > 0).then_some(bytes)
}

// ---- Make ----

/// What compiling a file takes, when turning a picture into what the game reads takes 1: going by when each thing was
/// ready in two games that were made whole, with this the bar goes along with the clock.
const CODE: u64 = 100;

/// What tells that everything there is to make has been said, and `make` comes next.
const COUNTED: &str = "== make";

/// Hears `make` as it makes the game. How far it has got is only known the first time, when nothing is made yet:
/// afterwards nobody can tell beforehand what it will find changed.
pub(crate) struct Make {
    /// Where it leaves the pieces of code: `build/emerald`.
    objects: String,
    elf: String,
    stage: Stage,
    /// While what there is to make is being said, all of it.
    counting: Option<Vec<String>>,
    /// What is not made yet, by what tells in a line that it is being made, with what it takes.
    missing: HashMap<String, u64>,
    /// The pieces of code that were there already, from a time it was left halfway. One that is made again all the same
    /// makes both what there was to do and what is done grow.
    there: HashSet<String>,
    total: u64,
    done: u64,
}

impl Make {
    /// `rom`: the name of the ROM that is going to be made.
    pub fn new(rom: &str) -> Self {
        let name = rom.trim_end_matches(".gba");
        Make {
            objects: format!("build/{}", name.trim_start_matches("poke")),
            elf: format!("{name}.elf"),
            stage: Stage::Ready,
            counting: Some(Vec::new()),
            missing: HashMap::new(),
            there: HashSet::new(),
            total: 0,
            done: 0,
        }
    }

    /// Says what there is to make and what there is made, if the game has never been whole. It goes in the same trip as
    /// `make`, right before, and every line of it is for [`Make::hear`].
    pub fn count(&self) -> String {
        let Make { objects, elf, .. } = self;
        format!(
            "[ -e {elf} ] || {{ find src asm data sound {objects} build/assets -type f \\( -name '*.[cso]' \
             -o -name '*.mid' -o -name '*.wav' -o -name '*.bin' -o -name map.json -o -name events.inc \
             -o -path 'build/assets/*' \\); grep -rhoE --include='*.[ch]' 'INCGFX_[A-Z0-9]+\\([^)]*' src; }} 2> /dev/null; \
             echo '{COUNTED}'"
        )
    }

    /// Whether what is heard is still what [`Make::count`] says, that is not for the person.
    pub fn counting(&self) -> bool {
        self.counting.is_some()
    }

    /// What was heard instead of the count, if `make` never came: whatever went wrong is there.
    pub fn uncounted(self) -> Vec<String> {
        self.counting.unwrap_or_default()
    }

    pub fn hear(&mut self, line: &str) -> Option<Progress> {
        if let Some(said) = &mut self.counting {
            if line == COUNTED {
                self.missing = missing(said, &self.objects);
                self.total = self.missing.values().sum();
                self.there =
                    said.iter().filter(|l| l.starts_with(&self.objects) && l.ends_with(".o")).cloned().collect();
                self.counting = None;
            } else {
                said.push(line.to_string());
            }
            return None;
        }
        let before = self.done;
        for word in line.split_ascii_whitespace() {
            self.done += self.missing.remove(word).unwrap_or(0);
            if self.there.remove(word) {
                self.total += CODE;
                self.done += CODE;
            }
            // The people of the maps are shrunk in one way or another, as the engine is set.
            if let Some(name) = word.strip_suffix(".smol") {
                self.done += self.missing.remove(&format!("{name}.rlfast")).unwrap_or(0);
            }
        }
        if line.starts_with("Memory region") || line.starts_with("cd build/") && line.contains(".elf") {
            self.stage = Stage::Join;
        } else if self.stage == Stage::Ready && (self.done > before || line.contains(&self.objects)) {
            self.stage = Stage::Pieces;
        }
        Some(match self.stage {
            Stage::Pieces if self.total > 0 => Progress::part(Stage::Pieces, self.done as f64 / self.total as f64),
            stage => Progress::at(stage),
        })
    }
}

/// What the engine makes out of its files (`said`) that is not among them.
fn missing(said: &[String], objects: &str) -> HashMap<String, u64> {
    let there: HashSet<&str> = said.iter().map(String::as_str).collect();
    let mut out = HashMap::new();
    let mut want = |file: String, takes: u64| {
        if !there.contains(file.as_str()) {
            out.insert(file, takes);
        }
    };
    let mut maps = Vec::new();
    for line in said {
        if let Some((kind, args)) = line.strip_prefix("INCGFX_").and_then(|l| l.split_once('(')) {
            // The picture, what it is turned into, and how: `"a.png", ".4bpp.smol", "-mwidth 2"`.
            let words: Vec<&str> = args.split('"').skip(1).step_by(2).collect();
            let [from, into, how @ ..] = words.as_slice() else { continue };
            let how = how.first().map_or(String::new(), |how| how.replace(|c: char| !c.is_ascii_alphanumeric(), "_"));
            let mut name = format!("build/assets/{from}{how}");
            for end in into.split('.').skip(1).chain((kind == "COMP").then_some("rlfast")) {
                name = format!("{name}.{end}");
                want(name.clone(), 1);
            }
            continue;
        }
        let Some((name, end)) = line.rsplit_once('.') else { continue };
        let (top, deep) = (line.split('/').next().unwrap_or_default(), line.matches('/').count());
        match (top, end) {
            // As deep as the engine looks, and without what is only part of another file.
            ("src", "c" | "s") if deep <= 3 && !name.ends_with(".inc") => want(format!("{objects}/{name}.o"), CODE),
            ("asm" | "data", "s") if deep == 1 => want(format!("{objects}/{name}.o"), CODE),
            ("sound", "mid") => {
                want(format!("{name}.s"), 1);
                want(format!("{objects}/{name}.o"), 1);
            }
            ("sound", "wav") => want(format!("{name}.bin"), 1),
            ("data", "json") => maps.push(line),
            _ => {}
        }
    }
    // Of a map, `make` says the file it reads, and only the folder of the ones it writes.
    maps.retain(|map| !there.contains(map.replace("map.json", "events.inc").as_str()));
    out.extend(maps.into_iter().map(|map| (map.clone(), 1)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::rc::Rc;

    const MB: f64 = 1024.0 * 1024.0;

    fn near(got: Option<f64>, want: f64) -> bool {
        got.is_some_and(|got| (got - want).abs() < 0.001)
    }

    /// Lines of a git 2.43 that brings an engine and what it leaves out in the open.
    #[test]
    fn a_download_is_measured_by_what_has_come_and_not_by_the_things_there_are() {
        let git = Git::new(Some(68_700_000));
        assert_eq!(git.hear("Cloning into 'mi-juego.descarga-de-forge'..."), None);
        assert_eq!(git.hear("remote: Compressing objects:  45% (1834/4075)        "), Some(Progress::at(Stage::Ask)));
        let first = git.hear("Receiving objects:   5% (1567/31324)").unwrap();
        assert_eq!((first.stage, first.part, first.bytes), (Stage::Fetch, Some(0.0), None));
        // A third of the things, and not even half of what they take.
        let some = git.hear("Receiving objects:  29% (9084/31324), 25.98 MiB | 52.05 MiB/s").unwrap();
        assert_eq!(some.bytes, Some((25.98 * MB) as u64));
        assert!(near(some.part, 25.98 * MB / 68_700_000.0), "{some:?}");
        // It is not all there until git says so, although more has come than there was going to be.
        assert!(near(git.hear("Receiving objects:  99% (31010/31324), 70.10 MiB | 3.40 MiB/s").unwrap().part, 0.99));
        let all = git.hear("Receiving objects: 100% (31324/31324), 65.54 MiB | 43.30 MiB/s, done.").unwrap();
        assert_eq!((all.part, all.size), (Some(1.0), Some(68_700_000)));
        assert!(near(git.hear("Resolving deltas:  50% (1342/2683)").unwrap().part, 0.15));
        assert!(near(git.hear("Updating files:  94% (28588/30412)").unwrap().part, 0.958));
        assert_eq!(git.hear("Updating files: 100% (30412/30412), done.").unwrap().part, Some(1.0));
        for other in ["Note: switching to '777489f9e09c8d0dd6b12f9d90de6376330577a2'.", "fatal: early EOF", ""] {
            assert_eq!(git.hear(other), None, "{other}");
        }
    }

    #[test]
    fn a_download_nobody_knows_the_size_of_goes_by_its_things() {
        let some = Git::new(None).hear("Receiving objects:  43% (1997/4644), 850.00 KiB | 1.10 MiB/s").unwrap();
        assert_eq!((some.part, some.bytes, some.size), (Some(0.43), Some(850 * 1024), None));
    }

    /// Lines of an apt 2.8 with `APT::Status-Fd=1`.
    #[test]
    fn apt_says_when_it_asks_when_it_downloads_and_when_it_installs() {
        let mut apt = Apt::default();
        let mut hear = |line: &str| {
            let said = apt.hear(line);
            assert_eq!(said.is_some(), Apt::ours(line), "{line}");
            said.map(|p| (p.stage, p.part.unwrap(), p.bytes))
        };
        assert_eq!(hear("Get:1 http://archive.ubuntu.com/ubuntu noble InRelease [256 kB]"), None);
        assert_eq!(hear("dlstatus:1:0.0000:Retrieving file 1 of 5"), Some((Stage::Ask, 0.0, None)));
        assert_eq!(hear("dlstatus:27:60.3116:Retrieving file 27 of 39").unwrap().0, Stage::Ask);
        assert_eq!(hear("Fetched 35.2 MB in 8s (4450 kB/s)"), None);
        assert_eq!(hear("Building dependency tree..."), None);
        // Before saying what it has to download.
        assert_eq!(hear("dlstatus:1:0.0000:Retrieving file 1 of 7"), Some((Stage::Fetch, 0.0, None)));
        assert_eq!(hear("Need to get 3899 kB of archives."), None);
        assert_eq!(hear("dlstatus:5:50.0000:Retrieving file 5 of 7"), Some((Stage::Fetch, 0.5, Some(1_949_500))));
        assert_eq!(hear("(Reading database ... 5%"), None);
        assert_eq!(hear("pmstatus:dpkg-exec:0.0000:Running dpkg"), Some((Stage::Install, 0.0, None)));
        assert_eq!(hear("Unpacking geany ..."), None);
        let half = hear("pmstatus:geany:20.6897:Installing geany (amd64)").unwrap();
        assert!(half.0 == Stage::Install && near(Some(half.1), 0.2069));
        assert_eq!(hear("pmstatus:libc6:amd64:25.0000:Configuring libc6").unwrap().1, 0.25);
        assert_eq!(hear("E: Unable to locate package mgba"), None);
    }

    #[test]
    fn apt_says_how_much_is_left_to_download() {
        for (said, bytes) in [
            ("74.0 MB of archives.", Some(74_000_000)),
            ("1455 kB/3700 kB of archives.", Some(1_455_000)),
            ("1,234 MB of archives.", Some(1_234_000_000)),
            ("0 B/3899 kB of archives.", None),
        ] {
            let mut apt = Apt::default();
            apt.hear(&format!("Need to get {said}"));
            assert_eq!(apt.size, bytes, "{said}");
        }
    }

    /// A game with one thing of each kind that there is to make, and what a real `make` says of them.
    #[test]
    fn the_game_is_measured_the_first_time_it_is_made() {
        let dir = std::env::temp_dir().join(format!("forge-lo-que-falta-{}", std::process::id()));
        let put = |file: &str, text: &str| {
            let path = dir.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        put("src/roulette.c", "INCGFX_U32(\"graphics/roulette/ball.png\", \".4bpp.smol\", \"-mwidth 2\");");
        put(
            "src/data/graphics/icons.h",
            "a = INCGFX_COMP(\"graphics/abra/icon.png\", \".4bpp\"), INCGFX_U16(\"graphics/abra/a.pal\", \".gbapal\")",
        );
        put("src/data/part.inc.c", "");
        put("data/event_scripts.s", "");
        put("data/maps/Pueblo/map.json", "{}");
        put("data/maps/Ruta/map.json", "{}");
        put("data/maps/Ruta/events.inc", "made");
        put("sound/songs/midi/mus_surf.mid", "");
        put("sound/direct_sound_samples/bicycle_bell.wav", "");
        put("build/assets/graphics/abra/a.pal.gbapal", "made");
        let counted = |make: &mut Make| {
            let at = Some(dir.to_str().unwrap());
            let out = crate::host::Host::Native.shell(&make.count(), at).output().unwrap();
            for line in String::from_utf8(out.stdout).unwrap().lines() {
                assert!(make.counting() && make.hear(line).is_none(), "{line}");
            }
            assert!(!make.counting());
        };
        let mut make = Make::new("pokeemerald.gba");
        counted(&mut make);
        // Two of code, and of the rest: four of pictures, two of a song, a noise and a map.
        assert_eq!((make.total, make.missing.len()), (2 * CODE + 8, 10), "{:?}", make.missing);

        assert_eq!(make.hear("cc gbafix.c -o gbafix "), Some(Progress::at(Stage::Ready)));
        let scan = "tools/scaninc/scaninc -M build/emerald/src/roulette.d -g build/assets -I include src/roulette.c";
        assert_eq!(make.hear(scan), Some(Progress::part(Stage::Pieces, 0.0)));
        for line in [
            "tools/gbagfx/gbagfx graphics/roulette/ball.png build/assets/graphics/roulette/ball.png_mwidth_2.4bpp -mwidth 2",
            "tools/compresSmol/compresSmol -w build/assets/graphics/roulette/ball.png_mwidth_2.4bpp build/assets/graphics/roulette/ball.png_mwidth_2.4bpp.smol",
            "libpng warning: iCCP: known incorrect sRGB profile",
            "tools/gbagfx/gbagfx graphics/abra/icon.png build/assets/graphics/abra/icon.png.4bpp ",
            "tools/rl_compress/rl_compress build/assets/graphics/abra/icon.png.4bpp build/assets/graphics/abra/icon.png.4bpp.rlfast",
            "tools/mapjson/mapjson map emerald data/maps/Pueblo/map.json data/layouts/layouts.json data/maps/Pueblo",
            "tools/wav2agb/wav2agb -b sound/direct_sound_samples/bicycle_bell.wav sound/direct_sound_samples/bicycle_bell.bin",
            "tools/mid2agb/mid2agb sound/songs/midi/mus_surf.mid sound/songs/midi/mus_surf.s -E -R50 -G_surf -V080",
            "arm-none-eabi-as -mcpu=arm7tdmi -I sound -o build/emerald/sound/songs/midi/mus_surf.o sound/songs/midi/mus_surf.s",
        ] {
            make.hear(line);
        }
        assert_eq!(make.done, 8, "{:?}", make.missing);
        let code =
            "/usr/lib/gcc/arm-none-eabi/13.2.1/cc1 -quiet <flags> -o build/emerald/src/roulette.o src/roulette.c";
        assert_eq!(make.hear(code), Some(Progress::part(Stage::Pieces, 108.0 / 208.0)));
        // Said again, it does not count twice.
        assert_eq!(make.hear(code), Some(Progress::part(Stage::Pieces, 108.0 / 208.0)));
        make.hear("tools/preproc/preproc data/event_scripts.s charmap.txt | arm-none-eabi-as -o build/emerald/data/event_scripts.o");
        assert!(make.missing.is_empty(), "{:?}", make.missing);
        assert_eq!(
            make.hear("Memory region         Used Size  Region Size  %age Used"),
            Some(Progress::at(Stage::Join))
        );
        assert_eq!(make.hear("tools/gbafix/gbafix pokeemerald.gba -p --silent"), Some(Progress::at(Stage::Join)));

        // One that was left halfway, and what there was has to be made again.
        put("build/emerald/src/roulette.o", "made");
        let mut half = Make::new("pokeemerald.gba");
        counted(&mut half);
        assert_eq!(half.total, CODE + 8);
        for _ in 0..2 {
            assert_eq!(half.hear(code), Some(Progress::part(Stage::Pieces, 100.0 / 208.0)));
        }

        // Once it has been whole nobody knows what is going to be made again: it only says where it is.
        put("pokeemerald.elf", "");
        let mut again = Make::new("pokeemerald.gba");
        counted(&mut again);
        assert_eq!(again.hear(code), Some(Progress::at(Stage::Pieces)));
        // The one to publish has its own pieces of code, and the same pictures.
        let mut release = Make::new("pokeemerald-release.gba");
        counted(&mut release);
        assert!(release.missing.contains_key("build/emerald-release/src/roulette.o"), "{:?}", release.missing);
        let linked = "cd build/emerald-release && arm-none-eabi-gcc -T ../../ld_script_modern.ld -o ../../pokeemerald-release.elf <objs> <libs>";
        assert_eq!(release.hear(linked), Some(Progress::at(Stage::Join)));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn what_goes_wrong_before_making_anything_is_not_lost() {
        let mut make = Make::new("pokefirered.gba");
        assert_eq!(make.hear("There is no distribution with the supplied name."), None);
        assert_eq!(make.uncounted(), ["There is no distribution with the supplied name."]);
    }

    #[test]
    fn whoever_looks_is_told_and_nothing_goes_back() {
        let seen = Rc::new(RefCell::new(Vec::new()));
        let to = seen.clone();
        let part = |stage, part| tell(Some(Progress::part(stage, part)));
        let out = watch(
            move |p| to.borrow_mut().push((p.stage, p.part)),
            || {
                tell(Some(Progress::at(Stage::Ask)));
                part(Stage::Fetch, 0.5);
                // Too soon after the other to tell it. It is told when the time comes, and not what is less.
                part(Stage::Fetch, 0.6);
                part(Stage::Fetch, 0.2);
                std::thread::sleep(PACE);
                tell(None);
                part(Stage::Fetch, 0.55);
                part(Stage::Place, 0.1);
                // The same all over again.
                part(Stage::Fetch, 0.3);
                7
            },
        );
        assert_eq!(out, 7);
        let told = [
            (Stage::Ask, None),
            (Stage::Fetch, Some(0.5)),
            (Stage::Fetch, Some(0.6)),
            (Stage::Place, Some(0.1)),
            (Stage::Place, None),
        ];
        assert_eq!(*seen.borrow(), told);
        // Nobody is looking any more.
        part(Stage::Install, 1.0);
        assert_eq!(seen.borrow().len(), told.len());
    }
}
