//! Movies made by the person: the opening of the game and the ones a scene plays, such as the ending.
//!
//! A movie is a few scenes, one after another: a picture (or a few that take turns, or a colour), some words, how it
//! comes and goes, how it moves and who is in front. What the person chose lives in `forge/peliculas.json` and their
//! pictures in `forge/peliculas/`. Before every build [`sync`] paints all of it the way the console shows it, words
//! included, and writes it in the engine as data, with a file of code that only puts it on the screen. So what
//! [`preview`] shows, that is made from the same data, is what the game has.
//!
//! The pictures are in [`paint`], the words in [`letters`], who is in front in [`front`] and the code in [`code`].

mod code;
mod front;
mod letters;
mod paint;

pub use front::Beat;
pub use paint::Took;

use crate::cover::{write_rgba, SCREEN};
use crate::drawings::Subject;
use crate::error::{ForgeError, Result};
use crate::fsx as fs;
use crate::host::Host;
use crate::kept::Files;
use crate::picture::data_url;
use crate::project::{Game, Project};
pub(crate) use code::native;
use front::Figure;
use letters::{Kit, Written};
use paint::{Margins, Painted};
use serde::{Deserialize, Serialize, Serializer};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

pub const FILE: &str = "forge/peliculas.json";
pub const FORMAT: u32 = 1;
/// The person's pictures, the way they gave them.
const PICTURES: &str = "forge/peliculas";
/// The opening of the game is the movie with this name.
pub const INTRO: &str = "intro";

pub const MOST_SCENES: usize = 12;
/// Pictures of one scene that take turns.
pub const MOST_PICTURES: usize = 3;
/// Points a picture can move, and how much it can shake.
pub const MOST_POINTS: u32 = 40;
pub const MOST_SHAKE: u32 = 4;
/// How long a scene lasts, and a picture of the ones that take turns, in seconds.
const SECONDS: std::ops::RangeInclusive<f32> = 0.5..=60.0;
const EVERY: std::ops::RangeInclusive<f32> = 0.1..=30.0;
/// Frames of the console in a second, near enough.
const FRAMES: f32 = 60.0;
/// Frames it takes to come and to go when it is not all at once.
const CROSSING: u32 = 32;
/// Letters of the name of a movie.
const NAME_LENGTH: usize = 40;

/// The names of the songs of the game.
const SONGS: &str = "include/constants/songs.h";

// ---------------------------------------------------------------- model

/// How a scene comes or goes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Crossing {
    /// All at once.
    Cut,
    /// From black, or to black.
    #[default]
    Black,
    White,
    /// Comes from the right, or goes to the left.
    Slide,
    /// Like the slats of a blind.
    Blinds,
}

/// How the picture moves while the scene lasts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Motion {
    #[default]
    Still,
    Left,
    Right,
    Up,
    Down,
    Shake,
}

/// Where the words go.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Place {
    Top,
    Middle,
    #[default]
    Bottom,
}

/// What the one in front does.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum How {
    /// Is there all the time.
    #[default]
    Stay,
    /// Comes little by little out of nowhere.
    Appear,
    /// From one side of the screen to the other.
    Cross,
    /// Comes from one side and stays.
    Arrive,
    /// Is there and goes away by one side.
    Leave,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    #[default]
    Left,
    Right,
}

/// Somebody in front of the picture.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Front {
    pub who: Subject,
    #[serde(default)]
    pub how: How,
    /// The side they come from, or go away by.
    #[serde(default)]
    pub from: Side,
    /// The point of the screen where their feet are.
    #[serde(default = "middle")]
    pub x: u8,
    #[serde(default = "floor")]
    pub y: u8,
}

fn middle() -> u8 {
    (SCREEN.0 / 2) as u8
}

fn floor() -> u8 {
    128
}

fn second() -> f32 {
    1.0
}

fn usual() -> f32 {
    4.0
}

fn format() -> u32 {
    FORMAT
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Scene {
    /// Names of the person's pictures. More than one take turns.
    #[serde(default)]
    pub pictures: Vec<String>,
    /// Seconds each one is seen, if there are several.
    #[serde(default = "second")]
    pub every: f32,
    /// The colour there is when there is no picture: `#rrggbb`. Black if it does not say.
    #[serde(default)]
    pub colour: Option<String>,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub place: Place,
    /// The words go in a box like the game's.
    #[serde(default, rename = "box")]
    pub boxed: bool,
    /// Dark letters, for a light picture.
    #[serde(default)]
    pub dark: bool,
    /// How long all of it lasts, coming and going too. If it waits, how long it moves.
    #[serde(default = "usual")]
    pub seconds: f32,
    /// It stays until A is pressed.
    #[serde(default)]
    pub wait: bool,
    #[serde(default)]
    pub enter: Crossing,
    #[serde(default)]
    pub leave: Crossing,
    #[serde(default)]
    pub motion: Motion,
    /// How many points it moves in all, or how much it shakes. 0: a little.
    #[serde(default)]
    pub points: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub front: Option<Front>,
}

/// What comes after a movie that a scene of the game plays.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum After {
    /// The game goes back to its beginning, as when it is switched on.
    #[default]
    Title,
    /// The player goes on where they were.
    Play,
    /// The credits of the original game, that go back to the title when they end.
    Credits,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Movie {
    /// Empty for a new one: Forge gives it one from its name.
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    /// Constant of its song. `None`: silence in the opening, and whatever was heard in the others.
    #[serde(default)]
    pub music: Option<String>,
    #[serde(default)]
    pub scenes: Vec<Scene>,
    /// Any button ends it. The opening always does.
    #[serde(default)]
    pub skip: bool,
    #[serde(default)]
    pub after: After,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Saved {
    #[serde(default = "format")]
    format: u32,
    #[serde(default)]
    movies: Vec<Movie>,
}

/// The pictures that come with what the interface sends, by the name the scenes give them.
#[derive(Debug, Default)]
pub struct Uploads(BTreeMap<String, Vec<u8>>);

impl Uploads {
    pub fn read(pictures: &BTreeMap<String, String>) -> Result<Uploads> {
        let one = |(name, text): (&String, &String)| {
            let bytes = crate::cover::upload(text).map_err(|e| ForgeError::new("movie_picture_bad", e.detail))?;
            Ok((name.clone(), bytes))
        };
        Ok(Uploads(pictures.iter().map(one).collect::<Result<_>>()?))
    }
}

// ---------------------------------------------------------------- the project

fn files<'a>(host: &'a Host, root: &'a str) -> Files<'a> {
    Files::new(host, root, "movie_file")
}

/// The movies of the project, the opening first.
pub fn load(host: &Host, root: &str) -> Result<Vec<Movie>> {
    let Some(bytes) = files(host, root).own_bytes(FILE)? else { return Ok(Vec::new()) };
    // Its number goes first: one of a newer Forge may have what this one does not know.
    #[derive(Deserialize)]
    struct Version {
        #[serde(default = "format")]
        format: u32,
    }
    if serde_json::from_slice::<Version>(&bytes)?.format > FORMAT {
        return Err(ForgeError::new("project_too_new", FILE));
    }
    Ok(serde_json::from_slice::<Saved>(&bytes)?.movies)
}

fn store(f: &Files, mut movies: Vec<Movie>) -> Result<()> {
    movies.sort_by_key(|m| (m.id != INTRO, m.name.to_lowercase()));
    let used: BTreeSet<String> =
        movies.iter().flat_map(|m| &m.scenes).flat_map(|s| &s.pictures).map(|p| kept_name(p)).collect();
    // The copies of pictures nobody uses any more.
    if fs::exists(f.path(PICTURES)) {
        for name in fs::names(f.path(PICTURES))? {
            let rel = kept_name(&name);
            if is_kept(&name) && !used.contains(&rel) {
                f.retire(&rel)?;
            }
        }
    }
    if movies.is_empty() {
        return f.retire(FILE);
    }
    f.write_json(FILE, &Saved { format: FORMAT, movies })
}

fn kept_name(name: &str) -> String {
    format!("{PICTURES}/{name}")
}

/// A name Forge gives to a picture: nothing else is ever read or taken away.
fn is_kept(name: &str) -> bool {
    name.strip_suffix(".png").is_some_and(|n| n.len() == 16 && n.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// An id is what the code calls the movie.
fn is_id(id: &str) -> bool {
    (1..=24).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
}

/// The name of the movie in letters the code can have, and that no other one has.
fn new_id(name: &str, there: &[Movie]) -> String {
    let plain = |c: char| match c {
        'á' => 'a',
        'é' => 'e',
        'í' => 'i',
        'ó' => 'o',
        'ú' | 'ü' => 'u',
        'ñ' => 'n',
        c => c,
    };
    let lower = name.to_lowercase();
    let letters = lower.chars().map(plain).filter(char::is_ascii_alphanumeric).take(20);
    let base = Some(letters.collect::<String>()).filter(|b| !b.is_empty()).unwrap_or_else(|| "pelicula".into());
    let free = |id: &String| id != INTRO && there.iter().all(|m| m.id != *id);
    std::iter::once(base.clone()).chain((2..).map(|n| format!("{base}{n}"))).find(free).unwrap_or(base)
}

/// What the interface needs to ask about the movies.
#[derive(Debug, Clone, Serialize)]
pub struct View {
    pub movies: Vec<Movie>,
    pub most_scenes: usize,
    pub most_pictures: usize,
    pub most_points: u32,
    pub most_shake: u32,
}

pub fn view(host: &Host, root: &str) -> Result<View> {
    Ok(View {
        movies: load(host, root)?,
        most_scenes: MOST_SCENES,
        most_pictures: MOST_PICTURES,
        most_points: MOST_POINTS,
        most_shake: MOST_SHAKE,
    })
}

/// Takes a song away from the movies that had it: they have none.
pub(crate) fn forget_song(host: &Host, root: &str, song: &str) -> Result<()> {
    let mut movies = load(host, root)?;
    let mut any = false;
    for movie in movies.iter_mut().filter(|m| m.music.as_deref() == Some(song)) {
        movie.music = None;
        any = true;
    }
    match any {
        true => store(&files(host, root), movies),
        false => Ok(()),
    }
}

/// There is an opening of the person's to play.
pub fn has_intro(host: &Host, root: &str) -> Result<bool> {
    Ok(load(host, root)?.iter().any(|m| m.id == INTRO && !m.scenes.is_empty()))
}

/// What was asked for, within what there can be.
fn tidy(mut movie: Movie) -> Result<Movie> {
    movie.name = movie.name.split_whitespace().collect::<Vec<_>>().join(" ");
    if movie.name.chars().count() > NAME_LENGTH {
        return Err(ForgeError::new("movie_name_long", format!("{NAME_LENGTH}")));
    }
    if movie.id == INTRO {
        (movie.skip, movie.after) = (true, After::Title);
        movie.name.clear();
    } else if movie.name.is_empty() {
        return Err(ForgeError::new("movie_name", ""));
    }
    if movie.music.as_ref().is_some_and(|m| !crate::hooks::constant(m, "MUS_")) {
        return Err(ForgeError::new("movie_music", movie.music.unwrap_or_default()));
    }
    if movie.scenes.is_empty() {
        return Err(ForgeError::new("movie_empty", ""));
    }
    if movie.scenes.len() > MOST_SCENES {
        return Err(ForgeError::new("movie_scenes", format!("{}/{MOST_SCENES}", movie.scenes.len())));
    }
    for scene in &mut movie.scenes {
        if scene.pictures.len() > MOST_PICTURES {
            return Err(ForgeError::new("movie_pictures", format!("{}/{MOST_PICTURES}", scene.pictures.len())));
        }
        let within = |v: f32, r: std::ops::RangeInclusive<f32>| {
            if v.is_finite() {
                v.clamp(*r.start(), *r.end())
            } else {
                *r.start()
            }
        };
        (scene.seconds, scene.every) = (within(scene.seconds, SECONDS), within(scene.every, EVERY));
        scene.points = scene.moved();
        scene.colour = scene.colour.take().filter(|_| scene.pictures.is_empty());
        scene.text = scene.text.trim().to_string();
        if let Some(front) = &mut scene.front {
            (front.x, front.y) = (front.x.min(SCREEN.0 as u8 - 1), front.y.min(SCREEN.1 as u8));
        }
    }
    Ok(movie)
}

impl Scene {
    /// How many points it moves, or how much it shakes.
    fn moved(&self) -> u32 {
        let (usual, most) = match self.motion {
            Motion::Still => return 0,
            Motion::Shake => (2, MOST_SHAKE),
            _ => (8, MOST_POINTS),
        };
        if self.points == 0 {
            usual
        } else {
            self.points.min(most)
        }
    }

    /// How much of the picture goes past the screen, and the point of it at the top left corner of the screen when it
    /// starts and when it ends.
    fn motion(&self) -> (Margins, [(i32, i32); 2]) {
        let n = self.moved() as usize;
        let to = n as i32;
        let none = Margins::default();
        match self.motion {
            Motion::Still => (none, [(0, 0); 2]),
            // What moves to the left shows what is to its right.
            Motion::Left => (Margins { right: n, ..none }, [(0, 0), (to, 0)]),
            Motion::Right => (Margins { left: n, ..none }, [(0, 0), (-to, 0)]),
            Motion::Up => (Margins { down: n, ..none }, [(0, 0), (0, to)]),
            Motion::Down => (Margins { up: n, ..none }, [(0, 0), (0, -to)]),
            Motion::Shake => (Margins { left: n, right: n, up: n, down: n }, [(0, 0); 2]),
        }
    }

    fn times(&self) -> Times {
        let of = |how: Crossing| if how == Crossing::Cut { 0 } else { CROSSING };
        let (enter, leave) = (of(self.enter), of(self.leave));
        let all = (self.seconds * FRAMES).round() as u32;
        Times { enter, stay: all.saturating_sub(enter + leave).max(1), leave }
    }

    fn colour(&self) -> Result<[u8; 3]> {
        let Some(text) = &self.colour else { return Ok([0; 3]) };
        let bad = || ForgeError::new("movie_colour", text);
        let digits = text.strip_prefix('#').filter(|d| d.len() == 6 && d.bytes().all(|b| b.is_ascii_hexdigit()));
        let n = u32::from_str_radix(digits.ok_or_else(bad)?, 16).map_err(|_| bad())?;
        Ok([(n >> 16) as u8, (n >> 8) as u8, n as u8])
    }
}

/// Frames of the console a scene takes to come, to be there and to go.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Times {
    pub enter: u32,
    pub stay: u32,
    pub leave: u32,
}

impl Times {
    pub(crate) fn total(&self) -> u32 {
        self.enter + self.stay + self.leave
    }
}

/// The bytes of the pictures of a movie: the ones that come with it, or the ones the project has.
fn pictures(f: &Files, movie: &Movie, new: &Uploads) -> Result<BTreeMap<String, Vec<u8>>> {
    let mut out = BTreeMap::new();
    for name in movie.scenes.iter().flat_map(|s| &s.pictures) {
        if out.contains_key(name) {
            continue;
        }
        let bytes = match new.0.get(name) {
            Some(bytes) => Some(bytes.clone()),
            None if is_kept(name) => f.maybe(&kept_name(name))?,
            None => None,
        };
        out.insert(name.clone(), bytes.ok_or_else(|| ForgeError::new("movie_picture_missing", name))?);
    }
    Ok(out)
}

/// Keeps a movie, once it is sure that the game can have it. Returns it as it is kept, with its id.
pub fn save(host: &Host, project: &Project, movie: &Movie, new: &Uploads) -> Result<Movie> {
    fs::together(host, &project.root, || {
        let f = files(host, &project.root);
        let mut all = load(host, &project.root)?;
        let mut movie = tidy(movie.clone())?;
        if movie.id.is_empty() {
            movie.id = new_id(&movie.name, &all);
        } else if !is_id(&movie.id) || (movie.id != INTRO && !all.iter().any(|m| m.id == movie.id)) {
            return Err(ForgeError::new("movie_missing", movie.id));
        }
        song_there(&f, &movie)?;
        let bytes = pictures(&f, &movie, new)?;
        // Made once whole: what the game cannot have says so here.
        roll(host, project, &movie, &bytes)?;
        for name in movie.scenes.iter_mut().flat_map(|s| &mut s.pictures) {
            let own = &bytes[&*name];
            let digest: String = Sha256::digest(own).iter().take(8).map(|b| format!("{b:02x}")).collect();
            *name = format!("{digest}.png");
            f.write(&kept_name(name), own)?;
        }
        all.retain(|m| m.id != movie.id);
        all.push(movie.clone());
        store(&f, all)?;
        Ok(movie)
    })
}

/// With the name of a song the game does not have, the game would not even compile. The person's own songs are written
/// among the game's when it is prepared, so here they may not be there yet.
fn song_there(f: &Files, movie: &Movie) -> Result<()> {
    let Some(song) = movie.music.as_deref().filter(|m| !m.starts_with("MUS_FORGE_")) else { return Ok(()) };
    if f.text(SONGS)?.lines().any(|l| l.split_whitespace().take(2).eq(["#define", song])) {
        return Ok(());
    }
    Err(ForgeError::new("movie_music", song))
}

/// The movies a scene of the game can play: all of them but the opening.
pub fn for_scenes(host: &Host, root: &str) -> Result<BTreeSet<String>> {
    Ok(load(host, root)?.into_iter().map(|m| m.id).filter(|id| id != INTRO).collect())
}

/// Takes a movie away.
pub fn remove(host: &Host, root: &str, id: &str) -> Result<()> {
    fs::together(host, root, || {
        if id == INTRO && crate::cover::load(host, root)?.own_intro {
            return Err(ForgeError::new("movie_used", id));
        }
        let mut all = load(host, root)?;
        let before = all.len();
        all.retain(|m| m.id != id);
        if all.len() == before {
            return Err(ForgeError::new("movie_missing", id));
        }
        store(&files(host, root), all)
    })
}

// ---------------------------------------------------------------- made for the console

/// A scene with everything the console needs of it.
struct Shot {
    times: Times,
    painted: Painted,
    /// The point of the picture at the corner of the screen when it starts and when it ends.
    way: [(i32, i32); 2],
    /// Frames each picture is seen.
    every: u32,
    words: Option<Written>,
    figure: Option<Figure>,
}

/// Says which scene has something wrong.
fn in_scene(n: usize) -> impl Fn(ForgeError) -> ForgeError {
    move |e| ForgeError::new(e.code, format!("{}: {}", n + 1, e.detail))
}

/// Makes every scene of a movie.
fn roll(host: &Host, project: &Project, movie: &Movie, bytes: &BTreeMap<String, Vec<u8>>) -> Result<Vec<Shot>> {
    let root = &project.root;
    let words = movie.scenes.iter().any(|s| !s.text.trim().is_empty());
    let kit = words.then(|| Kit::load(&files(host, root), &crate::menus::frame_file(host, root)?)).transpose()?;
    let mut out = Vec::with_capacity(movie.scenes.len());
    for (n, scene) in movie.scenes.iter().enumerate() {
        let shot = || -> Result<Shot> {
            let own: Vec<&[u8]> = scene.pictures.iter().map(|name| &bytes[name][..]).collect();
            let (margins, way) = scene.motion();
            let times = scene.times();
            Ok(Shot {
                times,
                painted: paint::paint(&own, scene.colour()?, margins)?,
                way,
                every: ((scene.every * FRAMES).round() as u32).max(1),
                words: kit.as_ref().map(|kit| letters::write(kit, scene)).transpose()?.flatten(),
                figure: scene.front.as_ref().map(|front| front::figure(host, root, front, &times)).transpose()?,
            })
        };
        out.push(shot().map_err(in_scene(n))?);
    }
    Ok(out)
}

/// A picture for the interface.
#[derive(Debug)]
pub struct Png(Vec<u8>);

impl Png {
    /// The file.
    pub fn bytes(&self) -> &[u8] {
        &self.0
    }
}

impl Serialize for Png {
    fn serialize<S: Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        s.serialize_str(&data_url(&self.0))
    }
}

fn png(px: &[u8], w: usize, h: usize) -> Result<Png> {
    write_rgba(px, w, h).map(Png).map_err(|e| ForgeError::new("movie_file", e.detail))
}

/// Somebody in front, to be drawn frame by frame.
#[derive(Debug, Serialize)]
pub struct ShownFigure {
    pub poses: Vec<Png>,
    pub width: usize,
    pub height: usize,
    pub walk: Vec<Beat>,
    pub still: Vec<Beat>,
    /// Left edge, before and after moving, and top edge.
    pub x: [i32; 2],
    pub top: i32,
    /// Between which frames they move, or appear.
    pub when: [u32; 2],
    pub appears: bool,
}

/// A scene as the game shows it: what the interface needs to draw each of its frames.
#[derive(Debug, Serialize)]
pub struct ShownScene {
    #[serde(flatten)]
    pub times: Times,
    pub wait: bool,
    pub enters: Crossing,
    pub leaves: Crossing,
    /// The pictures, with what goes past the screen on its left and above it.
    pub pictures: Vec<Png>,
    pub width: usize,
    pub height: usize,
    pub left: usize,
    pub above: usize,
    pub every: u32,
    /// The point of the picture at the corner of the screen when the scene starts and when it ends.
    pub way: [(i32, i32); 2],
    pub shake: u32,
    pub words: Option<Png>,
    pub arrow: Option<(usize, usize)>,
    pub figure: Option<ShownFigure>,
    /// What it takes in the game.
    pub bytes: usize,
    /// How each of the person's pictures ended up.
    pub took: Vec<Took>,
    pub fewer_colours: bool,
    /// The pictures that take turns have nothing in common: each one takes its own room.
    pub apart: bool,
    /// The letters are too much like what is behind them.
    pub hard_to_read: bool,
    /// Where the feet of whoever is in front go for the box of the words not to hide them.
    pub floor: usize,
    /// It hides most of them where they are now.
    pub covered: bool,
}

#[derive(Debug, Serialize)]
pub struct Preview {
    pub scenes: Vec<ShownScene>,
    pub bytes: usize,
    /// What it lasts. The scenes that wait count what they move.
    pub frames: u32,
    /// Any button ends it, going to white if it is the opening of Emerald: its title screen comes out of it.
    pub skip: bool,
    pub white: bool,
}

/// How light a colour looks, from 0 to 31.
fn light(c: [u8; 3]) -> f32 {
    0.3 * f32::from(c[0]) + 0.59 * f32::from(c[1]) + 0.11 * f32::from(c[2])
}

impl Shot {
    /// The letters are over something as light as they are, in any of the pictures.
    fn hard_to_read(&self) -> bool {
        let Some(words) = self.words.as_ref().filter(|w| !w.ink.is_empty()) else { return false };
        let ink = light(words.colours[1]);
        let m = self.painted.margins;
        (0..self.painted.views.len()).any(|view| {
            let px = self.painted.canvas(view);
            let behind = |i: &usize| {
                let at = (m.up + i / SCREEN.0) * m.width() + m.left + i % SCREEN.0;
                light(self.painted.colours[px[at] as usize])
            };
            let near = words.ink.iter().filter(|i| (behind(i) - ink).abs() < 9.0).count();
            near * 4 > words.ink.len()
        })
    }

    /// The box of the words hides most of whoever is in front, in the place where they stay.
    fn covered(&self) -> bool {
        let (Some(words), Some(f)) = (&self.words, &self.figure) else { return false };
        let (w, wide) = (f.width as i32, SCREEN.0 as i32);
        // Whoever only crosses stays nowhere: the middle is as good as any.
        let x = f.x.into_iter().find(|x| (0..=wide - w).contains(x)).unwrap_or((wide - w) / 2);
        let points = f.poses[0].iter().enumerate().filter(|(_, n)| **n != 0).map(|(i, _)| i as i32);
        let seen: Vec<i32> = points
            .map(|i| (f.top + i / w) * wide + x + i % w)
            .filter(|i| (0..words.px.len() as i32).contains(i))
            .collect();
        seen.iter().filter(|i| words.px[**i as usize] != 0).count() * 2 > seen.len()
    }

    fn shown(&self, scene: &Scene) -> Result<ShownScene> {
        let (painted, m) = (&self.painted, self.painted.margins);
        let (w, h) = (m.width(), m.height());
        let figure = self.figure.as_ref().map(|f| -> Result<ShownFigure> {
            Ok(ShownFigure {
                poses: (0..f.poses.len()).map(|n| png(&f.seen(n), f.width, f.height)).collect::<Result<_>>()?,
                width: f.width,
                height: f.height,
                walk: f.walk.clone(),
                still: f.still.clone(),
                x: f.x,
                top: f.top,
                when: f.when,
                appears: f.appears,
            })
        });
        let arrow = self.words.as_ref().map_or(NO_WORDS_ARROW, |w| w.arrow);
        Ok(ShownScene {
            times: self.times,
            wait: scene.wait,
            enters: scene.enter,
            leaves: scene.leave,
            pictures: (0..painted.views.len()).map(|n| png(&painted.seen(n), w, h)).collect::<Result<_>>()?,
            width: w,
            height: h,
            left: m.left,
            above: m.up,
            every: self.every,
            way: self.way,
            shake: if scene.motion == Motion::Shake { scene.moved() } else { 0 },
            words: self.words.as_ref().map(|w| png(&w.seen(), SCREEN.0, SCREEN.1)).transpose()?,
            arrow: scene.wait.then_some(arrow),
            figure: figure.transpose()?,
            bytes: self.data().len(),
            took: painted.took.clone(),
            fewer_colours: painted.fewer_colours,
            apart: painted.blocks.len() > 1,
            hard_to_read: self.hard_to_read(),
            floor: self.words.as_ref().map_or(floor().into(), |w| w.floor),
            covered: self.covered(),
        })
    }
}

/// Where the arrow of a scene that waits goes when it says nothing.
const NO_WORDS_ARROW: (usize, usize) = (224, 146);

/// How a movie will look, made from what the game would have. Nothing is kept.
pub fn preview(host: &Host, project: &Project, movie: &Movie, new: &Uploads) -> Result<Preview> {
    // A name is not needed to look at it.
    let name = if movie.name.trim().is_empty() { "?".to_string() } else { movie.name.clone() };
    let movie = tidy(Movie { name, ..movie.clone() })?;
    let bytes = pictures(&files(host, &project.root), &movie, new)?;
    let shots = roll(host, project, &movie, &bytes)?;
    let scenes =
        shots.iter().zip(&movie.scenes).map(|(shot, scene)| shot.shown(scene)).collect::<Result<Vec<ShownScene>>>()?;
    let frames = scenes.iter().map(|s| s.times.total()).sum();
    let white = movie.id == INTRO && project.manifest.game == Game::Emerald;
    Ok(Preview { bytes: scenes.iter().map(|s| s.bytes).sum(), frames, skip: movie.skip, white, scenes })
}

// ---------------------------------------------------------------- in the engine

/// The movies the game needs: the opening, if it is the person's, and the ones its scenes play.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Needed {
    pub intro: bool,
    pub scenes: BTreeSet<String>,
}

/// Leaves in the engine the movies that are needed and nothing else: without any, there are none of its files.
pub fn sync(host: &Host, project: &Project, needed: &Needed) -> Result<()> {
    let f = files(host, &project.root);
    let mut wanted: BTreeSet<String> = needed.scenes.clone();
    if needed.intro {
        wanted.insert(INTRO.to_string());
    }
    let all = if wanted.is_empty() { Vec::new() } else { load(host, &project.root)? };
    let mut movies = Vec::new();
    for id in &wanted {
        let movie = all.iter().find(|m| m.id == *id && is_id(id) && !m.scenes.is_empty());
        let movie = movie.ok_or_else(|| ForgeError::new("movie_missing", id))?;
        let bytes = pictures(&f, movie, &Uploads::default())?;
        let named = |e: ForgeError| ForgeError::new(e.code, format!("{}{}", title(movie), e.detail));
        movies.push((movie, roll(host, project, movie, &bytes).map_err(named)?));
    }
    fs::together(host, &project.root, || {
        let mut used = BTreeSet::new();
        for (movie, shots) in &movies {
            for (n, shot) in shots.iter().enumerate() {
                let rel = code::data_file(&movie.id, n);
                f.write(&rel, &shot.data())?;
                used.insert(rel);
            }
        }
        if fs::exists(f.path(code::DATA)) {
            for name in fs::names(f.path(code::DATA))? {
                let rel = format!("{}/{name}", code::DATA);
                if !used.contains(&rel) {
                    f.retire(&rel)?;
                }
            }
        }
        if !movies.is_empty() {
            f.write(CODE_FILE, code::file(project.manifest.game, &movies).as_bytes())
        } else if fs::exists(f.path(CODE_FILE)) {
            Ok(fs::retire(f.path(CODE_FILE), crate::hooks::NOT_NEEDED)?)
        } else {
            Ok(())
        }
    })
}

/// The code of the movies, that is only there when there are any.
pub(crate) const CODE_FILE: &str = "src/forge_pelicula.c";

/// The name of a movie in front of what is wrong with it. The opening has none.
fn title(movie: &Movie) -> String {
    if movie.id == INTRO {
        String::new()
    } else {
        format!("«{}», ", movie.name)
    }
}

#[cfg(test)]
mod tests;
