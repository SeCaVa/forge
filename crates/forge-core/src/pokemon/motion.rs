//! How a Pokémon moves when it comes out: how long each of its two poses is seen, the movement the engine makes with
//! its drawing, and the one it makes from behind.
//!
//! The engine has all of that in the entry of each Pokémon. What the person chooses is kept with the rest of what is
//! theirs: in [`Monster`] for their own, in [`game::Change`] for the ones of the game.

use super::*;
use crate::drawings::mons::{frames, BEATS};

/// Where the engine lists the movements it knows.
const MOVEMENTS: &str = "include/pokemon_animation.h";
/// The ones that are not to move. The engine has no word for it: Forge gives it one (see [`crate::hooks`]).
pub const QUIET: &str = "FORGE_QUIETO";

/// The only one the engine never shows the second pose of, though its picture has it.
pub(crate) const ONE_POSE: &str = "SPECIES_UNOWN";
/// How long a pose can be seen in one go, in sixtieths of a second. The engine keeps less: it is said several times.
pub const LONGEST: u32 = 180;
const AT_ONCE: u32 = 60;
/// Poses one after another, and how long all of them can take.
pub const MOST: usize = 40;
const WHOLE: u32 = 900;
/// The engine waits this much at most before it starts to move.
pub const LATEST: u32 = 180;

/// A pose for a while.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Beat {
    /// 0 or 1.
    pub pose: u32,
    /// Sixtieths of a second.
    pub ticks: u32,
}

/// What the person has chosen. What is `None` is as in the game, or as in the one it is like.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Motion {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub beats: Option<Vec<Beat>>,
    /// `ANIM_*`, or [`QUIET`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub front: Option<String>,
    /// How much it waits before that movement, in sixtieths of a second.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wait: Option<u32>,
    /// `BACK_ANIM_*`, or [`QUIET`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub back: Option<String>,
}

/// How one moves, all of it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Moves {
    /// Empty if it only has a pose.
    pub beats: Vec<Beat>,
    pub front: String,
    pub wait: u32,
    pub back: String,
}

/// What the screen shows of how a Pokémon moves.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Moving {
    pub now: Moves,
    /// As in the game, or as in the one it is like.
    pub first: Moves,
    /// Whether it has a second pose, and whether it can be given one.
    pub two: bool,
    pub can: bool,
    /// The movements this engine knows, from the front and from behind.
    pub fronts: Vec<String>,
    pub backs: Vec<String>,
}

/// The names of the movements of the engine, from the front and from behind.
#[derive(Debug, Clone, Default)]
struct Names {
    fronts: Vec<String>,
    backs: Vec<String>,
}

impl Names {
    fn read(r: &Reader) -> Result<Names> {
        let text = r.files.maybe(MOVEMENTS)?.map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
        let of = |head: &str, prefix: &str| {
            let body = text.split_once(head).and_then(|(_, after)| Some(after.split_once('{')?.1.split_once('}')?.0));
            let words = body.unwrap_or_default().split(|c| !is_word(c)).filter(|w| w.starts_with(prefix));
            words.map(str::to_string).collect::<Vec<_>>()
        };
        let mut out = Names { fronts: of("enum AnimFunctionIDs", "ANIM_"), backs: of("enum BackAnim", "BACK_ANIM_") };
        out.fronts.retain(|w| w != "ANIM_COUNT");
        out.backs.retain(|w| w != "BACK_ANIM_NONE");
        Ok(out)
    }
}

impl Motion {
    pub fn nothing(&self) -> bool {
        *self == Motion::default()
    }

    /// Whether it needs the engine to know how to be quiet.
    fn quiet(&self) -> bool {
        [&self.front, &self.back].iter().any(|m| m.as_deref() == Some(QUIET))
    }

    /// What it says of an entry. `two`: the Pokémon has a second pose.
    fn parts(&self, names: &Names, two: bool) -> Vec<Part> {
        let mut out = Vec::new();
        if let Some(beats) = self.beats.as_ref().filter(|_| two) {
            out.push(Part::field(BEATS, said(beats)));
        }
        if let Some(front) = &self.front {
            if front == QUIET {
                out.push(Part::field("frontAnimId", "ANIM_COUNT"));
            } else if names.fronts.contains(front) {
                out.push(Part::field("frontAnimId", front));
            }
        }
        if let Some(wait) = self.wait {
            out.push(Part::field("frontAnimDelay", wait));
        }
        if let Some(back) = &self.back {
            if back == QUIET {
                // The one after the last.
                out.extend(names.backs.last().map(|last| Part::field("backAnimId", format!("{last} + 1"))));
            } else if names.backs.contains(back) {
                out.push(Part::field("backAnimId", back));
            }
        }
        out
    }

    /// Without what is the same as it was.
    fn tidied(mut self, first: &Moves) -> Motion {
        self.beats = self.beats.filter(|b| *b != first.beats);
        self.front = self.front.filter(|f| *f != first.front);
        self.wait = self.wait.filter(|w| *w != first.wait);
        self.back = self.back.filter(|b| *b != first.back);
        self
    }

    fn over(&self, first: &Moves, two: bool) -> Moves {
        let beats = if two { self.beats.as_ref() } else { None };
        Moves {
            beats: beats.unwrap_or(&first.beats).clone(),
            front: self.front.as_ref().unwrap_or(&first.front).clone(),
            wait: self.wait.unwrap_or(first.wait),
            back: self.back.as_ref().unwrap_or(&first.back).clone(),
        }
    }

    fn check(&self, names: &Names) -> Result<()> {
        let bad = |what: String| Err(ForgeError::new("motion_bad", what));
        if let Some(beats) = &self.beats {
            let each = beats.iter().all(|b| b.pose < 2 && (1..=LONGEST).contains(&b.ticks));
            if beats.is_empty() || beats.len() > MOST || !each || beats.iter().map(|b| b.ticks).sum::<u32>() > WHOLE {
                return bad(format!("{beats:?}"));
            }
        }
        for (said, known) in [(&self.front, &names.fronts), (&self.back, &names.backs)] {
            if let Some(said) = said.as_ref().filter(|s| *s != QUIET && !known.contains(s)) {
                return bad(said.clone());
            }
        }
        match self.wait {
            Some(wait) if wait > LATEST => bad(wait.to_string()),
            _ => Ok(()),
        }
    }
}

/// How the engine says these beats. What is seen when they are over is the last one: it is always the first pose.
fn said(beats: &[Beat]) -> String {
    let mut out = String::from("ANIM_FRAMES(");
    let mut one = |pose: u32, ticks: u32| out.push_str(&format!("ANIMCMD_FRAME({pose}, {ticks}), "));
    for b in beats {
        let mut left = b.ticks;
        while left > 0 {
            let now = left.min(AT_ONCE);
            one(b.pose, now);
            left -= now;
        }
    }
    if beats.last().is_some_and(|b| b.pose != 0) {
        one(0, 1);
    }
    out.trim_end().to_string() + ")"
}

/// The same poses as whoever reads the entry finds them. A pose that is said several times in a row is only one, and
/// the last one is not counted when it is only there to stay.
fn beats_of(steps: Vec<(u32, u32)>) -> Vec<Beat> {
    let mut out: Vec<Beat> = Vec::new();
    for (pose, ticks) in steps {
        match out.last_mut() {
            Some(last) if last.pose == pose && last.ticks + ticks <= LONGEST => last.ticks += ticks,
            _ => out.push(Beat { pose, ticks: ticks.clamp(1, LONGEST) }),
        }
    }
    if out.len() > 1 && out.last().is_some_and(|b| b.pose == 0 && b.ticks <= 1) {
        out.pop();
    }
    out
}

impl Reader<'_> {
    /// What an entry says of how it moves. `two`: whether it has a second pose.
    fn moves(&self, entry: &[Part], two: bool) -> Result<Moves> {
        let steps = if two { frames(self, entry)? } else { None };
        let ticks = |ms: u32| (ms * 60 + 500) / 1000;
        let mut beats = beats_of(steps.iter().flatten().map(|s| (s.pose as u32, ticks(s.ms))).collect());
        if two && beats.is_empty() {
            beats = vec![Beat { pose: 0, ticks: 30 }, Beat { pose: 1, ticks: 30 }];
        }
        let said = |field: &str, or: &str| match entry.iter().find(|p| p.name == field) {
            Some(part) => self.defs.chosen(part.value()).to_string(),
            None => or.to_string(),
        };
        let quiet = |word: String| if word == "ANIM_COUNT" || word.contains('+') { QUIET.to_string() } else { word };
        // Without a word, the engine goes by the first ones it has.
        let back = Some(said("backAnimId", "")).filter(|b| !b.is_empty() && b != "BACK_ANIM_NONE");
        Ok(Moves {
            beats,
            front: quiet(said("frontAnimId", "ANIM_V_SQUISH_AND_BOUNCE")),
            wait: self.number(entry, "frontAnimDelay").unwrap_or(0),
            back: quiet(back.unwrap_or_else(|| "BACK_ANIM_H_VIBRATE".to_string())),
        })
    }

    /// The entry of one of the game's, even if it is made with a macro, with what the person has drawn of it and
    /// without how they have it move.
    fn drawn_entry(&mut self, species: &str) -> Result<Vec<Part>> {
        self.table()?;
        let plain = self.families.iter().find_map(|table| body_of(table, species)).map(parts);
        let entry = match plain.filter(|entry| entry.iter().any(|p| p.name == "frontAnimId")) {
            Some(entry) => entry,
            None => {
                let entry = self.everyone()?.into_iter().find(|(id, _)| id == species);
                entry.ok_or_else(|| ForgeError::new("pokemon_base", species))?.1
            }
        };
        Ok(match self.fits.get(species) {
            Some(fields) => said_again(entry, fields),
            None => entry,
        })
    }

    /// Puts what the person has chosen for the game's with the rest of what their entries say again.
    pub(super) fn moved(&mut self) -> Result<()> {
        let chosen = self.changed.motions();
        if chosen.is_empty() {
            return Ok(());
        }
        let names = Names::read(self)?;
        for (id, motion) in chosen {
            // One the engine no longer has: whoever checks the project says so.
            let Ok(entry) = self.drawn_entry(&id) else { continue };
            let two = self.poses(&id, &entry)?.0;
            let fields = motion.parts(&names, two).into_iter().map(|p| (p.name.clone(), p.value().to_string()));
            self.changed.fields.entry(id).or_default().extend(fields);
        }
        Ok(())
    }

    /// How long each pose of one of the game's is seen, if the person has chosen it.
    pub(crate) fn beats(&self, species: &str) -> Option<&String> {
        self.changed.fields.get(species)?.get(BEATS)
    }

    /// What the entry of one of the person's own says of how it moves.
    pub(super) fn own_motion(&self, m: &Monster, two: bool) -> Result<Vec<Part>> {
        if m.motion.nothing() {
            return Ok(Vec::new());
        }
        Ok(m.motion.parts(&Names::read(self)?, two))
    }

    /// Whether one of the person's own has two poses to show. `entry`: of the one it is like.
    pub(super) fn has_two(&mut self, m: &Monster, entry: &[Part]) -> Result<bool> {
        let drawn = m.hand.battle || matches!(m.look, Look::Own { .. });
        Ok((drawn || frames(self, entry)?.is_some()) && crate::drawings::mons::two(&self.last(m)?.front))
    }

    /// Whether one of the game's has two poses, and whether it can be given another.
    fn poses(&mut self, species: &str, entry: &[Part]) -> Result<(bool, bool)> {
        if species == ONE_POSE {
            return Ok((false, false));
        }
        let of = |field: &str| entry.iter().find(|p| p.name == field).map(|p| p.value().to_string());
        let (Some(front), back) = (of("frontPic"), of("backPic")) else { return Ok((false, false)) };
        let source = self.declared(&front)?.source;
        let img = read_indexed(&self.files.bytes(&source)?, &source)?;
        let moves = frames(self, entry)?.is_some();
        let high = img.h >= 2 * pokeart::SIDE;
        Ok((high && moves, Some(front) != back && (moves || !high)))
    }
}

/// How a Pokémon moves, of the game or of the person's own.
pub fn motion(host: &Host, root: &str, species: &str) -> Result<Moving> {
    let mut r = Reader::new(host, root)?;
    let names = Names::read(&r)?;
    let (first, chosen, two, can) = match species.strip_prefix(&constant("")) {
        Some(id) => {
            let all = load(host, root)?;
            let m = all.iter().find(|m| m.id == id).ok_or_else(|| ForgeError::new("pokemon_file", species))?;
            let entry = r.entry(&m.base)?;
            let two = r.has_two(m, &entry)?;
            (r.moves(&entry, two)?, m.motion.clone(), two, true)
        }
        None => {
            let entry = r.drawn_entry(species)?;
            let (two, can) = r.poses(species, &entry)?;
            let chosen = r.changed.motion(species).cloned().unwrap_or_default();
            (r.moves(&entry, two)?, chosen, two, can)
        }
    };
    Ok(Moving { now: chosen.over(&first, two), first, two, can, fronts: names.fronts, backs: names.backs })
}

/// Has a Pokémon move like that. What is not said is as in the game, or as in the one it is like.
pub fn set_motion(host: &Host, root: &str, species: &str, motion: Motion) -> Result<Moving> {
    fs::together(host, root, || {
        let was = self::motion(host, root, species)?;
        let names = Names { fronts: was.fronts, backs: was.backs };
        motion.check(&names)?;
        let motion = motion.tidied(&was.first);
        if motion.quiet() && !crate::hooks::fits(host, root, &[crate::hooks::Needs::Quiet])? {
            return Err(ForgeError::new("engine_hook", MOVEMENTS));
        }
        match species.strip_prefix(&constant("")) {
            Some(id) => {
                let mut all = load(host, root)?;
                all.iter_mut().filter(|m| m.id == id).for_each(|m| m.motion = motion.clone());
                store(&files(host, root), all)?;
            }
            None => game::set_motion(host, root, species, motion)?,
        }
        self::motion(host, root, species)
    })
}

/// If anybody is not to move, the last of the movements from behind: what they have goes after it.
pub(crate) fn quiet(host: &Host, root: &str) -> Result<Option<String>> {
    let (own, game) = (load(host, root)?, game::load(host, root)?);
    if !own.iter().map(|m| &m.motion).chain(game.values().map(|c| &c.motion)).any(Motion::quiet) {
        return Ok(None);
    }
    Ok(Names::read(&Reader::bare(host, root))?.backs.pop())
}

/// The header's words for those who do not move: what the engine's two tables have for them, or nothing.
pub(crate) fn header(quiet: Option<&str>) -> String {
    let (front, back) = match quiet {
        Some(last) => {
            (" [ANIM_COUNT] = WaitAnimEnd,".to_string(), format!(" [{last} * 3] = ANIM_COUNT, ANIM_COUNT, ANIM_COUNT,"))
        }
        None => Default::default(),
    };
    // What the engine's own screen for looking at them calls it.
    let name = |row: String| quiet.map_or(String::new(), |_| format!(" [{row}] = _(\"-\"),"));
    let (called, behind) = (name("ANIM_COUNT".into()), name(format!("{} + 1", quiet.unwrap_or_default())));
    format!(
        "#define FORGE_QUIETO_DELANTE{front}\n#define FORGE_QUIETO_DETRAS{back}\n\
         #define FORGE_QUIETO_DELANTE_NOMBRE{called}\n#define FORGE_QUIETO_DETRAS_NOMBRE{behind}\n"
    )
}

#[cfg(test)]
mod tests {
    use super::super::tests::{engine, own};
    use super::*;
    use crate::drawings::{self, Subject};

    const H: Host = Host::Native;

    fn beat(pose: u32, ticks: u32) -> Beat {
        Beat { pose, ticks }
    }

    #[test]
    fn what_is_said_is_what_is_read() {
        let of = |beats: &[Beat]| {
            let steps = crate::drawings::tables::steps(&Defs::default(), &said(beats));
            let ticks = |ms: u32| (ms * 60 + 500) / 1000;
            beats_of(steps.iter().map(|s| (s.pose as u32, ticks(s.ms))).collect())
        };
        for beats in [
            vec![beat(0, 7), beat(1, 13), beat(0, 60)],
            vec![beat(0, 150), beat(1, LONGEST)],
            vec![beat(1, 1), beat(0, 2), beat(1, 61)],
        ] {
            assert_eq!(of(&beats), beats, "{}", said(&beats));
        }
        // It ends with the first pose, and no time is more than what the engine keeps in six bits.
        assert_eq!(
            said(&[beat(1, 70)]),
            "ANIM_FRAMES(ANIMCMD_FRAME(1, 60), ANIMCMD_FRAME(1, 10), ANIMCMD_FRAME(0, 1),)"
        );
        assert_eq!(said(&[beat(1, 5), beat(0, 9)]), "ANIM_FRAMES(ANIMCMD_FRAME(1, 5), ANIMCMD_FRAME(0, 9),)");
    }

    #[test]
    fn only_what_the_engine_can_do() {
        let names = Names { fronts: vec!["ANIM_GROW".into()], backs: vec!["BACK_ANIM_GROW".into()] };
        let code = |m: Motion| m.check(&names).err().map(|e| e.code);
        assert_eq!(code(Motion::default()), None);
        let whole = Motion {
            beats: Some(vec![beat(0, 1), beat(1, LONGEST)]),
            front: Some("ANIM_GROW".into()),
            wait: Some(LATEST),
            back: Some(QUIET.into()),
        };
        assert_eq!(code(whole.clone()), None);
        for bad in [
            Motion { beats: Some(vec![]), ..Default::default() },
            Motion { beats: Some(vec![beat(2, 5)]), ..Default::default() },
            Motion { beats: Some(vec![beat(0, 0)]), ..Default::default() },
            Motion { beats: Some(vec![beat(0, LONGEST + 1)]), ..Default::default() },
            Motion { beats: Some(vec![beat(0, 5); MOST + 1]), ..Default::default() },
            Motion { beats: Some(vec![beat(0, LONGEST); 6]), ..Default::default() },
            Motion { front: Some("ANIM_OTHER".into()), ..Default::default() },
            Motion { back: Some("ANIM_GROW".into()), ..Default::default() },
            Motion { wait: Some(LATEST + 1), ..Default::default() },
        ] {
            assert_eq!(code(bad.clone()), Some("motion_bad"), "{bad:?}");
        }
        let lines: Vec<String> = whole.parts(&names, false).into_iter().map(|p| p.text).collect();
        assert_eq!(lines, [".frontAnimId = ANIM_GROW", ".frontAnimDelay = 180", ".backAnimId = BACK_ANIM_GROW + 1"]);
        assert!(header(None).lines().all(|l| l.split(' ').count() == 2));
        assert!(
            header(Some("BACK_ANIM_GROW")).contains(" [BACK_ANIM_GROW * 3] = ANIM_COUNT, ANIM_COUNT, ANIM_COUNT,\n")
        );
        assert!(header(Some("BACK_ANIM_GROW")).contains("DETRAS_NOMBRE [BACK_ANIM_GROW + 1] = _(\"-\"),\n"));
    }

    /// With `FORGE_TEST_DECOMP`: every Pokémon of the game says how it moves, and with words the engine knows.
    #[test]
    fn how_the_ones_of_the_game_move() {
        let Ok(root) = std::env::var("FORGE_TEST_DECOMP") else { return };
        let mut r = Reader::new(&H, &root).unwrap();
        let names = Names::read(&r).unwrap();
        assert!(names.fronts.len() > 150 && names.backs.len() == 25, "{} {}", names.fronts.len(), names.backs.len());
        let (mut two, mut one) = (0, 0);
        for (id, entry) in r.everyone().unwrap() {
            if !entry.iter().any(|p| p.name == "frontPic") {
                continue;
            }
            let (has, can) = r.poses(&id, &entry).unwrap();
            let m = r.moves(&entry, has).unwrap();
            assert!(names.fronts.contains(&m.front) && names.backs.contains(&m.back), "{id} {m:?}");
            assert!(m.beats.is_empty() != has && m.wait <= LATEST, "{id} {m:?}");
            let all = Motion { beats: has.then(|| m.beats.clone()), ..Default::default() };
            all.check(&names).unwrap_or_else(|e| panic!("{id} {e:?}"));
            two += has as usize;
            one += (can && !has) as usize;
        }
        assert!(two > 900 && one > 300, "{two} {one}");
    }

    /// With `FORGE_TEST_DECOMP`: the game's and the person's own move as they are told, and everything goes back.
    #[test]
    fn they_move_as_they_are_told() {
        let Some((root, dir)) = engine() else { return };
        let text = |rel: &str| std::fs::read_to_string(dir.join(rel)).unwrap_or_default();
        let first = text(INFO);
        let was = motion(&H, &root, "SPECIES_TREECKO").unwrap();
        assert!(was.two && was.can && was.now == was.first && was.first.beats.len() > 1);
        let asked = Motion {
            beats: Some(vec![beat(0, 5), beat(1, 90)]),
            front: Some("ANIM_ROTATE_TO_SIDES".into()),
            wait: Some(was.first.wait),
            back: Some(QUIET.into()),
        };
        let now = set_motion(&H, &root, "SPECIES_TREECKO", asked.clone()).unwrap();
        assert_eq!(
            (&now.now.beats, now.now.front.as_str(), now.now.back.as_str()),
            (&vec![beat(0, 5), beat(1, 90)], "ANIM_ROTATE_TO_SIDES", QUIET)
        );
        assert_eq!(now.first, was.first);
        sync(&H, &root).unwrap();
        for line in [
            "[SPECIES_TREECKO].frontAnimFrames = ANIM_FRAMES(ANIMCMD_FRAME(0, 5), ANIMCMD_FRAME(1, 60), ANIMCMD_FRAME(1, 30), ANIMCMD_FRAME(0, 1),),",
            "[SPECIES_TREECKO].frontAnimId = ANIM_ROTATE_TO_SIDES,",
            "[SPECIES_TREECKO].backAnimId = BACK_ANIM_SHAKE_GLOW_BLUE + 1,",
        ] {
            assert!(text(TABLE).contains(line), "{line}\n{}", text(TABLE));
        }
        assert!(!text(TABLE).contains("frontAnimDelay") && text(INFO).contains("forge_species_info.h"));
        assert_eq!(quiet(&H, &root).unwrap().as_deref(), Some("BACK_ANIM_SHAKE_GLOW_BLUE"));
        // The drawing is seen with those times while it is being changed.
        let battle = Subject::Pokemon { id: "SPECIES_TREECKO".into(), which: Which::Battle };
        let steps = drawings::open(&H, &root, &battle).unwrap().moves.remove(0).steps;
        assert_eq!(steps.iter().map(|s| s.pose).collect::<Vec<_>>(), [0, 1, 1, 0, 0]);

        // Whoever is like it moves the same way, until it is told otherwise.
        let mut like = own("", 0, "SPECIES_TREECKO");
        like.name = "Igual".into();
        save(&H, &root, like, None, None).unwrap();
        let own = "SPECIES_FORGE_IGUAL";
        assert_eq!(motion(&H, &root, own).unwrap().first, now.now);
        let other = Motion { front: Some("ANIM_GROW".into()), wait: Some(12), ..Default::default() };
        let mine = set_motion(&H, &root, own, other.clone()).unwrap();
        assert_eq!((mine.now.front.as_str(), mine.now.wait, &mine.now.beats), ("ANIM_GROW", 12, &now.now.beats));
        // Its card is saved again without knowing of it.
        let card = Monster { motion: Motion::default(), ..load(&H, &root).unwrap().remove(0) };
        assert_eq!(save(&H, &root, card, None, None).unwrap().motion, other);
        sync(&H, &root).unwrap();
        let entry = |id: &str| parts(body_of(&text(TABLE), id).unwrap());
        let said = |field: &str| {
            let all: Vec<String> = entry(own).into_iter().filter(|p| p.name == field).map(|p| p.text).collect();
            all.join("|")
        };
        assert_eq!(said("frontAnimId"), ".frontAnimId = ANIM_GROW");
        assert_eq!(said("frontAnimDelay"), ".frontAnimDelay = 12");
        assert_eq!(said("backAnimId"), ".backAnimId = BACK_ANIM_SHAKE_GLOW_BLUE + 1");
        remove(&H, &root, "IGUAL").unwrap();

        // A female the game only has from the front has her two poses, and one it never shows the second of has one.
        let engine = std::path::PathBuf::from(std::env::var("FORGE_TEST_DECOMP").unwrap());
        for who in ["garchomp", "unown", "unown/b", "egg"].map(|w| format!("graphics/pokemon/{w}")) {
            std::fs::create_dir_all(dir.join(&who)).unwrap();
            for e in std::fs::read_dir(engine.join(&who)).unwrap().map(|e| e.unwrap()).filter(|e| e.path().is_file()) {
                std::fs::copy(e.path(), dir.join(&who).join(e.file_name())).unwrap();
            }
        }
        let drawn = |id: &str, which: Which| {
            let open = drawings::open(&H, &root, &Subject::Pokemon { id: id.into(), which }).unwrap();
            (open.sheet.poses.len(), open.moves.len())
        };
        assert_eq!(drawn("SPECIES_GARCHOMP", Which::Female), (2, 1));
        assert_eq!(drawn("SPECIES_UNOWN", Which::Battle), (2, 0));
        assert_eq!(drawn("SPECIES_UNOWN_B", Which::Battle), (3, 1));
        assert_eq!(drawn("SPECIES_EGG", Which::Battle).1, 0);
        let one = motion(&H, &root, ONE_POSE).unwrap();
        assert!(!one.two && !one.can && one.now.beats.is_empty());

        // One that is made with a macro, and nothing else said of it: the game can be made.
        let macro_ = "SPECIES_UNOWN_B";
        set_motion(&H, &root, macro_, Motion { front: Some("ANIM_GROW".into()), ..Default::default() }).unwrap();
        let data = crate::gamedata::load(&H, &root).unwrap();
        assert_eq!(game::check(&H, &root, &data).unwrap(), []);
        for id in [macro_, "SPECIES_TREECKO"] {
            let back = set_motion(&H, &root, id, Motion::default()).unwrap();
            assert_eq!(back.now, back.first);
        }
        sync(&H, &root).unwrap();
        assert_eq!(text(INFO), first);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// With `FORGE_TEST_DECOMP`: one that only has a pose is given another one, both of its sexes at once, and goes
    /// back to having only one.
    #[test]
    fn a_second_pose_for_one_that_had_none() {
        let Some((root, dir)) = engine() else { return };
        let bytes = |rel: &str| std::fs::read(dir.join(rel)).unwrap();
        let text = |rel: &str| String::from_utf8(bytes(rel)).unwrap();
        let (his, hers) = ("graphics/pokemon/sneasel/hisui/front.png", "graphics/pokemon/sneasel/hisui/frontf.png");
        let first = (bytes(his), bytes(hers), text(INFO));
        let high = |rel: &str| read_indexed(&bytes(rel), rel).unwrap().h;
        assert_eq!((high(his), high(hers)), (64, 64));
        let id = "SPECIES_SNEASEL_HISUI";
        let was = motion(&H, &root, id).unwrap();
        assert!(!was.two && was.can && was.now.beats.is_empty());

        let of = |which| Subject::Pokemon { id: id.into(), which };
        let mut sheet = drawings::open(&H, &root, &of(Which::Female)).unwrap().sheet;
        assert_eq!(sheet.poses[0], sheet.poses[1]);
        // The same twice is as it was.
        assert!(!drawings::save(&H, &root, &of(Which::Female), &sheet, false).unwrap().changed);
        assert_eq!((bytes(his), bytes(hers)), (first.0.clone(), first.1.clone()));
        sheet.poses[1].replace_range(64 * 40..64 * 40 + 20, "11111111111111111111");
        let saved = drawings::save(&H, &root, &of(Which::Female), &sheet, false).unwrap();
        assert!(saved.changed && saved.sheet == sheet && saved.moves[0].steps.len() == 4, "{:?}", saved.moves);
        assert_eq!((high(his), high(hers)), (128, 128));
        assert!(!drawings::open(&H, &root, &of(Which::Battle)).unwrap().changed);
        sync(&H, &root).unwrap();
        let both = format!("[{id}].frontAnimFrames = sAnims_TwoFramePlaceHolder,");
        assert!(text(TABLE).contains(&both), "{}", text(TABLE));
        let now = motion(&H, &root, id).unwrap();
        assert!(now.two && now.first.beats == [beat(0, 30), beat(1, 30)], "{now:?}");
        // What the person says of its poses goes before.
        let beats = vec![beat(1, 10), beat(0, 10), beat(1, 10)];
        set_motion(&H, &root, id, Motion { beats: Some(beats.clone()), ..Default::default() }).unwrap();
        sync(&H, &root).unwrap();
        assert!(!text(TABLE).contains(&both) && text(TABLE).contains("ANIM_FRAMES(ANIMCMD_FRAME(1, 10), "));

        // Without the drawing there are no two poses to show, whatever was said of them.
        assert!(!drawings::give_back(&H, &root, &of(Which::Female)).unwrap().changed);
        assert_eq!((bytes(his), bytes(hers)), (first.0, first.1));
        sync(&H, &root).unwrap();
        assert!(!text(TABLE).contains("ANIM_FRAMES"), "{}", text(TABLE));
        assert!(motion(&H, &root, id).unwrap().now.beats.is_empty());
        set_motion(&H, &root, id, Motion::default()).unwrap();
        sync(&H, &root).unwrap();
        assert_eq!(text(INFO), first.2);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
