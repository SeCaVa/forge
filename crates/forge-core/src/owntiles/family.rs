//! The person's sets that share the same basic one, all that is drawn with them, and how they become what the engine
//! reads.
//!
//! What is kept of each set is its book (`forge/graficos/<set>.json`) and the images as they were given. The files of
//! the engine are made from them again on every change: the tiles, the lists of colours and the squares. Only the
//! number of a square is for good, because the maps have it. So nothing is ever patched in place, and what is not
//! used any more takes no room.
//!
//! A square is the ground and, over it, one thing. A thing with gaps (a tree) has under them the ground it was made
//! for; painted on another ground it needs a square of its own, a mix, which is made when it is first painted and goes
//! when no map has it.

use super::colours::{arranged, counted, forced, list_of, settled, Colour, Group, Lists, Points};
use super::does::{self, COVERED, DOOR, NORMAL, SPLIT};
use super::image::{self, quarters, Cut};
use super::moving::{self, Clip};
use super::sheet::{flipped, points, Known, Seat, Sheet};
use super::*;
use std::rc::Rc;

/// How a piece that several groups share is told from the one of a group with the same name.
const SHARED: &str = "comun:";

/// What is written down of each image, to offer it as a piece.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(super) struct Kept {
    pub name: String,
    pub width: usize,
    pub height: usize,
    /// Row by row: the block to paint, or -1 where the image has nothing.
    pub blocks: Vec<i32>,
    pub door: bool,
    /// The image as the person gave it.
    pub image: String,
    /// Whether the background of the image was taken away. Not known of the first pieces that were made.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub no_background: Option<bool>,
    /// The answers it was made with, square by square: how the player is on it, and what happens there.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub walk: Vec<u8>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub does: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub door_at: Option<usize>,
    /// Poses side by side in the image, and the frames each one is seen. One pose if it does not move.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub poses: usize,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub every: usize,
    /// The squares of the image are the ones it has, also the empty ones around it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub whole: bool,
    /// The block under its gaps, unless it is painted on another ground.
    #[serde(default)]
    pub floor: u16,
    /// The image in the colours there was room for, if they are not all its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shown: Option<String>,
    /// If it is a ground with edges: which square goes where.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub terrain: Option<Terrain>,
    /// The name another program knows it by.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
}

fn is_zero(n: &usize) -> bool {
    *n == 0
}

/// How the squares are put in the layers of the game. The 1: the reflections are only in the water.
pub(super) const DRAWN: usize = 1;

impl Kept {
    pub(super) fn walk_at(&self, cell: usize) -> u8 {
        self.walk.get(cell).copied().unwrap_or(0)
    }

    /// What happens on a square: one of [`does::all`], the door, or nothing.
    pub(super) fn does_at(&self, cell: usize) -> &str {
        if self.door_at == Some(cell) {
            return DOOR;
        }
        self.does.get(cell).map_or("", String::as_str)
    }

    pub(super) fn poses(&self) -> usize {
        self.poses.max(1)
    }

    fn cell_of(&self, number: u16) -> Option<usize> {
        self.blocks.iter().position(|&b| b >= 0 && (b & 0x3FF) as u16 == number)
    }
}

/// A thing on a ground that is not the one it was made for. The three are what the maps have: `square` and `over`
/// the number of a square, `under` a whole block.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Mix {
    pub square: u16,
    pub under: u16,
    pub over: u16,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(super) struct Book {
    pub format: u32,
    /// The name the person gave to the group.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// Its folder among the engine's sets.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dir: Option<String>,
    /// It is a basic set: other sets go with it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub basic: bool,
    /// The basic set it goes with.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub with: Option<String>,
    /// It is for a map of Rojo Fuego's kind.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub wide: bool,
    /// The block that is seen on its first square.
    #[serde(default)]
    pub floor: u16,
    pub pieces: Vec<Kept>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mixes: Vec<Mix>,
    /// Its colours as they were last put in order, so that they do not move without need.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lists: Lists,
    /// Its parts that move.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub clips: Vec<moving::Told>,
    /// The [`DRAWN`] its files were made with.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub drawn: usize,
}

pub(super) fn book_rel(tag: &str) -> String {
    format!("{KEPT}/{tag}.json")
}

pub(super) fn read_book(c: &Ctx, tag: &str) -> Result<Option<Book>> {
    let rel = book_rel(tag);
    if !fs::exists(c.path(&rel)) {
        return Ok(None);
    }
    let text = c.read(&rel)?;
    // What is left of one that was taken away while somebody had it open.
    if text.is_empty() {
        return Ok(None);
    }
    let book: Book = serde_json::from_slice(&text)?;
    if book.format > FORMAT {
        return Err(ForgeError::new("project_too_new", rel));
    }
    Ok(Some(book))
}

/// The books of all the sets of the person's, by their name.
pub(super) fn books(c: &Ctx) -> Result<Vec<(String, Book)>> {
    let names = match fs::names(c.path(KEPT)) {
        Err(e) if fs::absent(&e) => Vec::new(),
        names => names?,
    };
    let mut tags: Vec<&str> = names.iter().filter_map(|n| n.strip_suffix(".json")).collect();
    tags.sort_unstable();
    let rels: Vec<String> = tags.iter().map(|tag| book_rel(tag)).collect();
    let _kept = fs::warm(c.host, c.root, &rels);
    let mut out = Vec::new();
    for tag in tags {
        if let Some(book) = read_book(c, tag)? {
            out.push((tag.to_string(), book));
        }
    }
    Ok(out)
}

/// An image on its squares, as it is shown.
#[derive(Debug)]
pub(super) struct Art {
    pub cut: Cut,
    /// The squares where something of the ground is seen.
    gaps: Vec<bool>,
}

impl Art {
    pub(super) fn of(cut: Cut) -> Art {
        let gaps = (0..cut.width * cut.height).map(|i| cut.square(i).iter().flatten().any(Option::is_none)).collect();
        Art { cut, gaps }
    }

    pub(super) fn gap_at(&self, cell: usize) -> bool {
        self.gaps.get(cell) == Some(&true)
    }

    pub(super) fn has_gaps(&self) -> bool {
        self.gaps.contains(&true)
    }

    pub(super) fn is_empty_at(&self, cell: usize) -> bool {
        self.cut.square(cell).iter().flatten().all(Option::is_none)
    }
}

/// A set of the person's, in memory.
#[derive(Clone)]
pub(super) struct Set {
    pub names: Names,
    pub book: Book,
    pub art: Vec<Rc<Art>>,
    pub seat: Seat,
}

/// What a square of a set is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Is {
    /// Of a piece, and which of its squares.
    Piece(usize, usize),
    Mix(usize),
    /// The floor of the set, or a square that was of a piece that is gone.
    Floor,
}

impl Set {
    pub(super) fn is(&self, number: u16) -> Is {
        if let Some(m) = self.book.mixes.iter().position(|m| m.square == number) {
            return Is::Mix(m);
        }
        let of = |(p, k): (usize, &Kept)| k.cell_of(number).map(|cell| Is::Piece(p, cell));
        self.book.pieces.iter().enumerate().find_map(of).unwrap_or(Is::Floor)
    }

    fn numbers(&self) -> BTreeSet<u16> {
        let pieces = self.book.pieces.iter().flat_map(|k| &k.blocks).filter(|&&b| b >= 0).map(|b| (b & 0x3FF) as u16);
        pieces.chain(self.book.mixes.iter().map(|m| m.square)).collect()
    }
}

/// What is drawn with the person's sets: a map, or what goes around it.
#[derive(Debug, Clone)]
pub(super) struct Drawing {
    pub rel: String,
    pub width: usize,
    pub blocks: Vec<u16>,
    /// The layouts that have it. Empty for what goes around a map, where nobody walks.
    pub layouts: Vec<String>,
    /// The set of the place it is drawn with.
    pub set: usize,
    pub changed: bool,
}

/// What is under a thing.
enum Ground {
    Game([u16; 4]),
    Mine(Vec<Points>, usize),
    Nothing,
}

/// A tile of a square before it has a number.
enum Tile {
    Raw(u16),
    Mine(Vec<Points>, usize),
    /// One of the game's with a part taken away, and the bits of its list of colours.
    Cut([u8; 64], u16),
}

fn lay(tiles: &mut [Option<Tile>; 8], at: usize, ground: Ground) {
    match ground {
        Ground::Nothing => {}
        Ground::Game(quad) => (0..4).for_each(|q| tiles[at + q] = Some(Tile::Raw(quad[q]))),
        Ground::Mine(poses, every) => {
            let quads: Vec<[Points; 4]> = poses.iter().map(quarters).collect();
            for q in 0..4 {
                tiles[at + q] = Some(Tile::Mine(quads.iter().map(|quad| quad[q].clone()).collect(), every));
            }
        }
    }
}

/// A set as it goes to the engine.
pub(super) struct Made {
    pub sheet: Sheet,
    pub clips: Vec<Clip>,
    known: Known,
    /// Its lists have every colour it needs.
    exact: bool,
}

#[derive(Clone)]
pub(super) struct Family {
    /// The basic set they share.
    pub primary: String,
    pub limits: Limits,
    pub wide: bool,
    /// The basic set, if it is one of the game's.
    game: Option<Rc<Sets>>,
    told: Rc<HashMap<String, u16>>,
    /// The basic one goes first, if it is the person's.
    pub sets: Vec<Set>,
    pub drawings: Vec<Drawing>,
    /// The sets that are written down with an older format, or have changed.
    pub changed: BTreeSet<usize>,
    /// Files that go with what changed: images.
    pub pending: BTreeMap<String, Vec<u8>>,
    made: Vec<Option<Rc<Made>>>,
    /// There was no room for the edges of the grounds under other things: those go on what the edge was made for.
    pub plain: bool,
    /// The numbers the maps have, of each set, when it was read. Whatever is painted later has been given one.
    painted: Vec<BTreeSet<u16>>,
}

impl Family {
    /// The sets that go with `primary`, with their images read. `wide`: the kind of the maps, if no book says it.
    pub(super) fn load(c: &Ctx, idx: &TilesetIndex, primary: &str, wide: bool) -> Result<Family> {
        let limits = if wide { map::FRLG } else { map::EMERALD };
        let own = is_own(primary);
        let legacy = Names::of(idx, primary);
        let mut sets = Vec::new();
        for (tag, book) in books(c)? {
            let sym = format!("gTileset_{tag}");
            let mine = if book.basic { sym == primary } else { book.with.as_deref() == Some(primary) };
            if !mine && !(book.with.is_none() && !book.basic && !own && tag == legacy.tag) {
                continue;
            }
            let dir = book.dir.clone().unwrap_or_else(|| legacy.dir.clone());
            let seat = if book.basic { Seat::basic(limits) } else { Seat::place(limits, !own) };
            let names = Names { sym, tag, dir, basic: book.basic };
            sets.push(Set { names, book, art: Vec::new(), seat });
        }
        sets.sort_by_key(|s: &Set| !s.names.basic);
        let images: Vec<&str> = sets
            .iter()
            .flat_map(|s| &s.book.pieces)
            .flat_map(|k| [Some(k.image.as_str()), k.shown.as_deref()])
            .flatten()
            .collect();
        let _kept = fs::warm(c.host, c.root, &images);
        let text = c.read(BEHAVIOURS).unwrap_or_default();
        let told = Rc::new(map::parse_behaviors(&String::from_utf8_lossy(&text)));
        let game = if own {
            None
        } else {
            // Only its basic half is looked at: the other one is the person's.
            let both = json!({"primary_tileset": primary, "secondary_tileset": primary,
                "layout_version": if wide { "frlg" } else { "emerald" }});
            Some(Rc::new(Sets::load(c, &both)?))
        };
        let mut out = Family {
            primary: primary.to_string(),
            limits,
            wide,
            game,
            told,
            made: vec![None; sets.len()],
            plain: false,
            sets,
            drawings: Vec::new(),
            changed: BTreeSet::new(),
            pending: BTreeMap::new(),
            painted: Vec::new(),
        };
        out.read_drawings(c)?;
        out.painted = (0..out.sets.len()).map(|s| out.numbers_painted(s)).collect();
        for s in 0..out.sets.len() {
            out.read_art(c, s)?;
        }
        Ok(out)
    }

    /// All that is drawn with these sets.
    fn read_drawings(&mut self, c: &Ctx) -> Result<()> {
        let layouts = map::layouts(c)?;
        let of = |l: &Value| {
            let set = self.sets.iter().position(|s| !s.names.basic && l["secondary_tileset"] == s.names.sym.as_str());
            set.filter(|_| l["primary_tileset"] == self.primary.as_str())
        };
        let mine: Vec<(usize, &Value)> = layouts.iter().filter_map(|l| Some((of(l)?, l))).collect();
        const BOTH: [(&str, &str); 2] = [("blockdata_filepath", "width"), ("border_filepath", "border_width")];
        let rels: Vec<&str> =
            mine.iter().flat_map(|(_, l)| BOTH.iter().filter_map(|(key, _)| l[*key].as_str())).collect();
        let _kept = fs::warm(c.host, c.root, &rels);
        let mut out: Vec<Drawing> = Vec::new();
        for (set, l) in mine {
            for (key, width) in BOTH {
                let rel = l[key].as_str().unwrap_or_default();
                let id = (width == "width").then(|| l["id"].as_str().unwrap_or_default().to_string());
                if let Some(known) = out.iter_mut().find(|d| d.rel == rel) {
                    known.layouts.extend(id);
                    continue;
                }
                // A layout without its file stops the game from being made, not this.
                let Ok(bytes) = c.read(rel) else { continue };
                out.push(Drawing {
                    rel: rel.to_string(),
                    width: l[width].as_u64().unwrap_or(2).max(1) as usize,
                    blocks: bytes.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect(),
                    layouts: id.into_iter().collect(),
                    set,
                    changed: false,
                });
            }
        }
        self.drawings = out;
        Ok(())
    }

    fn read_art(&mut self, c: &Ctx, s: usize) -> Result<()> {
        if self.sets[s].book.format < FORMAT {
            self.upgrade(c, s)?;
        }
        let set = &self.sets[s];
        let mut art = Vec::with_capacity(set.book.pieces.len());
        for k in &set.book.pieces {
            let cut = match &k.shown {
                Some(rel) => {
                    let file = self.pending.get(rel).cloned().map_or_else(|| c.read(rel), Ok)?;
                    image::cut(&picture(&file)?, k.poses(), false, true)
                }
                None => {
                    let pic = picture(&c.read(&k.image)?)?;
                    image::cut(&pic, k.poses(), k.no_background.unwrap_or(false), k.whole)
                }
            }?;
            // An image somebody changed by hand to another size is not the piece the maps have.
            if (cut.width, cut.height) != (k.width, k.height) {
                return Err(ForgeError::new("tiles_image_changed", format!("{} ({})", k.name, k.image)));
            }
            art.push(Rc::new(Art::of(cut)));
        }
        self.sets[s].art = art;
        Ok(())
    }

    /// A set as the first versions of Forge wrote it down: how each square is walked on, its floor and the colours it
    /// was left with were only in the files of the engine.
    fn upgrade(&mut self, c: &Ctx, s: usize) -> Result<()> {
        let set = &self.sets[s];
        let (seat, first) = (set.seat, set.seat.square);
        let sheet = Sheet::read(c, &set.names.dir, self.limits).unwrap_or_default();
        let square =
            |b: i32| Some((b as usize & 0x3FF).checked_sub(first)?).filter(|&n| b >= 0 && n < sheet.squares.len());
        let door = does::behaviour(&self.told, DOOR);
        let mut book = set.book.clone();
        // The square that looks like that, to say it as a block.
        let mut seen: HashMap<u16, usize> = HashMap::new();
        for d in self.drawings.iter().filter(|d| d.set == s) {
            d.blocks.iter().filter(|&&b| (b >> 10) & 3 == 0).for_each(|&b| *seen.entry(b).or_default() += 1);
        }
        let mut used: Vec<(u16, usize)> = seen.into_iter().collect();
        used.sort_by_key(|&(b, n)| (std::cmp::Reverse(n), b));
        let game = self.game.clone();
        let look = |b: u16| -> [u16; 4] {
            let id = (b & 0x3FF) as usize;
            match (id.checked_sub(first).and_then(|n| sheet.squares.get(n)), &game) {
                (Some(sq), _) if sq[4..].iter().any(|&e| (e & 0x3FF) as usize != seat.tile) => {
                    [sq[4], sq[5], sq[6], sq[7]]
                }
                (Some(sq), _) => [sq[0], sq[1], sq[2], sq[3]],
                (None, Some(game)) => game.surface(id),
                (None, None) => [0; 4],
            }
        };
        let block_of = |quad: [u16; 4]| -> u16 {
            let games = (0..first as u16).map(|id| id | map::GROUND << 10);
            let own = book.pieces.iter().flat_map(|k| &k.blocks).filter(|&&b| b >= 0).map(|&b| b as u16);
            let mut all = used.iter().map(|&(b, _)| b).chain(own).chain(games);
            all.find(|&b| look(b) == quad).unwrap_or(1 | map::GROUND << 10)
        };
        let under = |n: usize| [0, 1, 2, 3].map(|q| sheet.squares[n][q]);
        let mut floors: HashMap<[u16; 4], u16> = HashMap::new();
        let mut floor = |n: usize| *floors.entry(under(n)).or_insert_with(|| block_of(under(n)));
        let mut pieces = book.pieces.clone();
        for k in &mut pieces {
            let ways: Vec<Option<(i32, usize)>> = k.blocks.iter().map(|&b| Some((b, square(b)?))).collect();
            let step = |way: &Option<(i32, usize)>| match *way {
                Some((_, n)) if sheet.ways.get(n).is_some_and(|w| w.1 == SPLIT) => 2,
                Some((b, _)) if (b >> 10) & 3 == 0 => 1,
                _ => 0,
            };
            k.walk = ways.iter().map(step).collect();
            let is_door =
                |way: &Option<(i32, usize)>| way.is_some_and(|(_, n)| sheet.ways.get(n).is_some_and(|w| w.0 == door));
            k.door_at = if k.door { ways.iter().position(is_door) } else { None };
            k.floor = ways.iter().flatten().next().map_or(1 | map::GROUND << 10, |&(_, n)| floor(n));
            // What one saw of it, which can be in other colours than the image's.
            let mut px = vec![None; k.width * k.height * 256];
            for (cell, (_, n)) in ways.iter().enumerate().filter_map(|(i, w)| Some((i, (*w)?))) {
                for (i, p) in points(&sheet, seat, &sheet.squares[n][4..]).into_iter().enumerate() {
                    px[(cell / k.width * 16 + i / 16) * k.width * 16 + cell % k.width * 16 + i % 16] = p;
                }
            }
            let shown = Cut { width: k.width, height: k.height, poses: vec![px], from: None };
            let file = c.read(&k.image).ok();
            if let Some(file) = &file {
                k.no_background = Some(change::without_background(k, file));
            }
            let drawn = file.and_then(|file| image::cut(&picture(&file).ok()?, 1, k.no_background?, false).ok());
            if drawn.is_none_or(|drawn| drawn.poses != shown.poses) && !sheet.squares.is_empty() {
                let rel = shown_rel(&k.image);
                self.pending.insert(rel.clone(), shown.png()?);
                k.shown = Some(rel);
            }
        }
        book.floor = if sheet.squares.is_empty() { 1 | map::GROUND << 10 } else { floor(0) };
        book.pieces = pieces;
        book.lists = sheet.colours.clone();
        book.format = FORMAT;
        book.dir = Some(set.names.dir.clone());
        book.with = Some(self.primary.clone());
        book.wide = self.wide;
        self.sets[s].book = book;
        self.changed.insert(s);
        Ok(())
    }

    /// The basic set, if it is one of the person's.
    pub(super) fn basic(&self) -> Option<usize> {
        self.sets.first().is_some_and(|s| s.names.basic).then_some(0)
    }

    pub(super) fn find(&self, sym: &str) -> Option<usize> {
        self.sets.iter().position(|s| s.names.sym == sym)
    }

    pub(super) fn touch(&mut self, s: usize) {
        self.changed.insert(s);
        // What is in the basic set is also under and in the squares of the others.
        if self.sets[s].names.basic {
            self.made.iter_mut().for_each(|m| *m = None);
            self.changed.extend(0..self.sets.len());
        }
        self.made[s] = None;
    }

    pub(super) fn add_set(&mut self, set: Set) -> usize {
        self.sets.push(set);
        self.made.push(None);
        self.painted.push(BTreeSet::new());
        self.changed.insert(self.sets.len() - 1);
        self.sets.len() - 1
    }

    /// The set of the person's a square of a map drawn with the set `s` is of. None if it is the game's.
    pub(super) fn owner(&self, s: usize, block: u16) -> Option<usize> {
        if ((block & 0x3FF) as usize) < self.limits.metatiles {
            self.basic()
        } else {
            Some(s)
        }
    }

    /// What a square is, if it is of the person's.
    pub(super) fn is(&self, s: usize, block: u16) -> Option<(usize, Is)> {
        let of = self.owner(s, block)?;
        Some((of, self.sets[of].is(block & 0x3FF)))
    }

    pub(super) fn has_gaps(&self, s: usize, p: usize, cell: usize) -> bool {
        self.sets[s].art[p].gaps[cell]
    }

    /// The thing a block shows, without its ground: the block itself, or the one a mix has over.
    pub(super) fn thing(&self, s: usize, block: u16) -> u16 {
        match self.is(s, block) {
            Some((of, Is::Mix(m))) => self.sets[of].book.mixes[m].over,
            _ => block & 0x3FF,
        }
    }

    /// The ground that is seen, or would be, under what a block shows: what goes under a thing painted there.
    pub(super) fn ground_under(&self, s: usize, block: u16) -> Option<u16> {
        match self.is(s, block) {
            None => {
                let does = self.behaviour_of(s, block);
                let wet = [does::behaviour(&self.told, "agua"), does::behaviour(&self.told, "mar")];
                ((block >> 10) & 3 == 0 || (does != 0 && wet.contains(&does))).then_some(block)
            }
            Some((of, Is::Mix(m))) => Some(self.sets[of].book.mixes[m].under),
            Some((of, Is::Piece(p, cell))) => {
                let k = &self.sets[of].book.pieces[p];
                if self.has_gaps(of, p, cell) {
                    return self.floor_of(of, p, block);
                }
                let ground = k.walk_at(cell) == 1 || does::is_water(k.does_at(cell));
                ground.then(|| k.blocks[cell] as u16)
            }
            Some((of, Is::Floor)) if (block & 0x3FF) as usize == self.sets[of].seat.square => Some(block),
            Some((_, Is::Floor)) => None,
        }
    }

    /// What stays under a thing painted on a block: what is seen there without other things, a wall of theirs or the
    /// edge of a ground too.
    pub(super) fn stays_under(&self, s: usize, block: u16) -> Option<u16> {
        match self.is(s, block) {
            Some((of, Is::Piece(p, cell)))
                if !self.has_gaps(of, p, cell) || (!self.plain && self.edge(s, (of, p), cell).is_some()) =>
            {
                Some(self.sets[of].book.pieces[p].blocks[cell] as u16)
            }
            _ => self.ground_under(s, block),
        }
    }

    /// The edge of a ground on what it was made for, as one drawing: its poses and how long each is seen. Only if a
    /// thing can go on it: the game has two layers, so these two have to be one, in the colours of one list.
    fn edge(&self, s: usize, (of, p): (usize, usize), cell: usize) -> Option<(Vec<Points>, usize)> {
        let k = &self.sets[of].book.pieces[p];
        if k.terrain.is_none() {
            return None;
        }
        let (over, (under, pace)) = (self.sets[of].art[p].cut.square(cell), self.alone(s, k.floor)?);
        if over.len() > 1 && under.len() > 1 && (over.len(), k.every) != (under.len(), pace) {
            return None;
        }
        let poses: Vec<Points> = (0..over.len().max(under.len()))
            .map(|n| {
                let (over, under) = (&over[n % over.len()], &under[n % under.len()]);
                over.iter().zip(under).map(|(over, under)| over.or(*under)).collect()
            })
            .collect();
        let quads: Vec<[Points; 4]> = poses.iter().map(quarters).collect();
        let fits = |q: usize| counted(quads.iter().flat_map(|quad| &quad[q])).len() <= colours::COLOURS;
        (0..4).all(fits).then_some((poses, if over.len() > 1 { k.every } else { pace }))
    }

    /// The drawing of a square of the person's with nothing to see under it.
    fn alone(&self, s: usize, block: u16) -> Option<(Vec<Points>, usize)> {
        let Some((of, Is::Piece(p, cell))) = self.is(s, block) else { return None };
        let every = self.sets[of].book.pieces[p].every;
        (!self.has_gaps(of, p, cell)).then(|| (self.sets[of].art[p].cut.square(cell), every))
    }

    /// Whether a block is ground to walk on, with nothing in it that does something to the player or covers them.
    pub(super) fn is_ground(&self, s: usize, block: u16) -> bool {
        match (self.is(s, block), &self.game) {
            (None, Some(game)) => game.is_ground(block),
            (None, None) => false,
            (Some((of, Is::Piece(p, cell))), _) => {
                let k = &self.sets[of].book.pieces[p];
                let plain = ["", "cueva", "arena"].contains(&k.does_at(cell));
                (block >> 10) & 3 == 0 && plain && k.walk_at(cell) == 1 && !self.has_gaps(of, p, cell)
            }
            (Some((of, Is::Floor)), _) => {
                (block & 0x3FF) as usize == self.sets[of].seat.square && (block >> 10) & 3 == 0
            }
            (Some((_, Is::Mix(_))), _) => false,
        }
    }

    /// The floor a piece was made for, unless it is the piece itself.
    fn floor_of(&self, s: usize, p: usize, block: u16) -> Option<u16> {
        let floor = self.sets[s].book.pieces[p].floor;
        (floor & 0x3FF != block & 0x3FF).then_some(floor)
    }

    /// What the game does on a square (`MB_*`).
    fn behaviour_of(&self, s: usize, block: u16) -> u16 {
        match self.is(s, block) {
            None => {
                self.game.as_ref().and_then(|g| g.primary.behaviors.get((block & 0x3FF) as usize)).copied().unwrap_or(0)
            }
            Some((of, Is::Piece(p, cell))) => does::behaviour(&self.told, self.sets[of].book.pieces[p].does_at(cell)),
            Some(_) => 0,
        }
    }

    fn ground(&self, s: usize, block: u16, deep: usize) -> Ground {
        match self.is(s, block) {
            None => match &self.game {
                Some(game) => Ground::Game(game.surface((block & 0x3FF) as usize)),
                None => Ground::Nothing,
            },
            Some((of, Is::Piece(p, cell))) => {
                let (art, k) = (&self.sets[of].art[p], &self.sets[of].book.pieces[p]);
                if !self.has_gaps(of, p, cell) {
                    return Ground::Mine(art.cut.square(cell), k.every);
                }
                match self.edge(s, (of, p), cell) {
                    Some((poses, every)) => Ground::Mine(poses, every),
                    // It could be one when it was painted, and what is under it is another thing now.
                    None if deep > 0 => self.ground(s, k.floor, deep - 1),
                    None => Ground::Nothing,
                }
            }
            Some((of, Is::Mix(m))) if deep > 0 => self.ground(s, self.sets[of].book.mixes[m].under, deep - 1),
            Some((of, Is::Floor)) if deep > 0 && self.sets[of].book.floor & 0x3FF != block & 0x3FF => {
                self.ground(s, self.sets[of].book.floor, deep - 1)
            }
            Some(_) => Ground::Nothing,
        }
    }

    /// The block of a thing on a ground: how the player is on it is said by the thing, or by the ground if they pass
    /// behind it.
    pub(super) fn block_on(&self, s: usize, over: u16, under: u16, number: u16) -> u16 {
        let Some((of, Is::Piece(p, cell))) = self.is(s, over) else { return number };
        let k = &self.sets[of].book.pieces[p];
        let own = does::bits(k.walk_at(cell), k.does_at(cell));
        let behind = k.walk_at(cell) == 2 && k.does_at(cell).is_empty() && self.has_gaps(of, p, cell);
        number | if behind { under >> 10 } else { own } << 10
    }

    /// Whether there is water or ice at the bottom of a square.
    fn is_low(&self, s: usize, block: u16, deep: usize) -> bool {
        match self.is(s, block) {
            None => does::is_low_there(&self.told, self.behaviour_of(s, block)),
            Some((of, Is::Piece(p, cell))) => {
                let k = &self.sets[of].book.pieces[p];
                does::is_low(k.does_at(cell))
                    || (deep > 0 && self.has_gaps(of, p, cell) && self.is_low(s, k.floor, deep - 1))
            }
            Some((of, Is::Mix(m))) if deep > 0 => {
                let mix = self.sets[of].book.mixes[m];
                self.is_low(s, mix.over, deep - 1) || self.is_low(s, mix.under, deep - 1)
            }
            Some((of, Is::Floor)) => {
                let floor = self.sets[of].book.floor;
                deep > 0 && floor & 0x3FF != block & 0x3FF && self.is_low(s, floor, deep - 1)
            }
            Some(_) => false,
        }
    }

    /// Whether nothing is seen through the first half of a square.
    fn is_whole(&self, tiles: &[Option<Tile>; 8]) -> bool {
        let raw = |e: u16| self.game.as_ref()?.primary.tiles.get((e & 0x3FF) as usize);
        tiles[..4].iter().all(|t| match t {
            Some(Tile::Mine(poses, _)) => poses.iter().flatten().all(Option::is_some),
            Some(Tile::Raw(e)) => raw(*e).is_some_and(|t| t.iter().all(|&ink| ink != 0)),
            _ => false,
        })
    }

    /// The part of a ground that is seen around a drawing, to go over it instead of under. None if it cannot be.
    fn around(&self, over: &[Points], every: usize, ground: &Ground) -> Option<[Option<Tile>; 4]> {
        let quads: Vec<[Points; 4]> = over.iter().map(quarters).collect();
        let mut out: [Option<Tile>; 4] = Default::default();
        for (q, out) in out.iter_mut().enumerate() {
            let over: Vec<&Points> = quads.iter().map(|quad| &quad[q]).collect();
            if over.iter().all(|px| px.iter().all(Option::is_some)) {
                continue;
            }
            let moves = over.iter().any(|px| px.iter().zip(over[0]).any(|(a, b)| a.is_some() != b.is_some()));
            *out = Some(match ground {
                Ground::Nothing => return None,
                Ground::Game(_) if moves => return None,
                Ground::Game(quad) => {
                    let e = quad[q];
                    let tile = self.game.as_ref()?.primary.tiles.get((e & 0x3FF) as usize)?;
                    let tile = flipped(tile, e & 0x400 != 0, e & 0x800 != 0);
                    Tile::Cut(std::array::from_fn(|i| if over[0][i].is_some() { 0 } else { tile[i] }), e & 0xF000)
                }
                Ground::Mine(poses, pace) => {
                    let (mine, theirs) = (if moves { over.len() } else { 1 }, poses.len());
                    if mine > 1 && theirs > 1 && (mine, every) != (theirs, *pace) {
                        return None;
                    }
                    let under: Vec<[Points; 4]> = poses.iter().map(quarters).collect();
                    let pose = |n: usize| -> Points {
                        let (over, under) = (over[n % over.len()], &under[n % theirs][q]);
                        over.iter().zip(under).map(|(over, under)| under.filter(|_| over.is_none())).collect()
                    };
                    Tile::Mine((0..mine.max(theirs)).map(pose).collect(), if mine > 1 { every } else { *pace })
                }
            });
        }
        Some(out)
    }

    /// What is not water in a square of water with nothing to see under it: the sand of a shore drawn in one with the
    /// sea. It is known by its colours, which are not those of the squares that have only water around. None if it has
    /// nothing else, or there is no such square to tell.
    fn bank(&self, (of, p): (usize, usize), cell: usize, art: &[Points]) -> Option<Vec<Points>> {
        let k = &self.sets[of].book.pieces[p];
        let water = |x: usize, y: usize| {
            let n = y * k.width + x;
            x < k.width && y < k.height && does::shines(k.does_at(n)) && k.blocks[n] >= 0 && !self.has_gaps(of, p, n)
        };
        let only = |n: usize| match &k.terrain {
            Some(t) => t.iter().any(|(part, &[x, y])| part.starts_with('c') && y * k.width + x == n),
            None => {
                let (x, y) = (n % k.width, n / k.width);
                x > 0 && y > 0 && (y - 1..=y + 1).all(|y| (x - 1..=x + 1).all(|x| water(x, y)))
            }
        };
        if only(cell) {
            return None;
        }
        let all: Vec<Points> = (0..k.width * k.height)
            .filter(|&n| only(n) && water(n % k.width, n / k.width))
            .flat_map(|n| self.sets[of].art[p].cut.square(n))
            .collect();
        let colours: Group = counted(all.iter().flatten()).into_keys().collect();
        let land: Vec<Points> =
            art.iter().map(|px| px.iter().map(|c| c.filter(|c| !colours.contains(c))).collect()).collect();
        (!colours.is_empty() && land.iter().flatten().any(Option::is_some)).then_some(land)
    }

    /// The tiles of a square and what it does. `shores`: the land is over the edge of the water, which is where it has
    /// to be for the reflections to be in the water.
    fn drawn(&self, s: usize, number: u16, shores: bool) -> ([Option<Tile>; 8], (u16, u8)) {
        let mut tiles: [Option<Tile>; 8] = Default::default();
        let (over, under) = match self.sets[s].is(number) {
            Is::Mix(m) => {
                let mix = self.sets[s].book.mixes[m];
                (mix.over, Some(mix.under))
            }
            _ => (number, None),
        };
        let Some((of, Is::Piece(p, cell))) = self.is(s, over) else {
            lay(&mut tiles, 0, self.ground(s, number, 4));
            let dry = !self.is_low(s, number, 4) && self.is_whole(&tiles);
            return (tiles, (0, if dry { NORMAL } else { COVERED }));
        };
        let k = &self.sets[of].book.pieces[p];
        let id = k.does_at(cell);
        let under = under.unwrap_or(k.floor);
        let behind = k.walk_at(cell) == 2;
        let gaps = self.has_gaps(of, p, cell);
        let art = self.sets[of].art[p].cut.square(cell);
        let low = if gaps { self.is_low(s, under, 4) } else { does::is_low(id) };
        if gaps {
            let ground = self.ground(s, under, 4);
            if shores && does::shines(id) && !behind && !low {
                if let Some(land) = self.around(&art, k.every, &ground) {
                    lay(&mut tiles, 0, Ground::Mine(art, k.every));
                    land.into_iter().enumerate().for_each(|(q, tile)| tiles[4 + q] = tile);
                    return (tiles, (does::behaviour(&self.told, id), COVERED));
                }
            }
            lay(&mut tiles, 0, ground);
        }
        if let Some(land) =
            (shores && !gaps && !behind && does::shines(id)).then(|| self.bank((of, p), cell, &art)).flatten()
        {
            lay(&mut tiles, 0, Ground::Mine(art, k.every));
            lay(&mut tiles, 4, Ground::Mine(land, k.every));
            return (tiles, (does::behaviour(&self.told, id), COVERED));
        }
        // What leaves nothing to see under it goes in the first half.
        lay(&mut tiles, if gaps || behind { 4 } else { 0 }, Ground::Mine(art, k.every));
        let does = match id {
            "" if behind && gaps => self.behaviour_of(s, under),
            "" if gaps => does::over(&self.told, self.behaviour_of(s, under)),
            id => does::behaviour(&self.told, id),
        };
        // Something on the land and under the player takes both of the layers under them: the ground is at the bottom.
        // The game is told not to draw reflections there (`ForgeOwnLand`).
        let way = match (behind, !low && self.is_whole(&tiles)) {
            (true, true) if gaps => NORMAL,
            (true, _) => SPLIT,
            (false, true) if !gaps => NORMAL,
            _ => COVERED,
        };
        (tiles, (does, way))
    }

    /// The colours its tiles need, as the lists have to have them.
    fn groups(tiles: &[([Option<Tile>; 8], (u16, u8))]) -> BTreeSet<Group> {
        let mine = tiles.iter().flat_map(|(t, _)| t).filter_map(|t| match t {
            Some(Tile::Mine(poses, _)) => Some(counted(poses.iter().flatten()).into_keys().collect::<Group>()),
            _ => None,
        });
        mine.filter(|g| !g.is_empty()).collect()
    }

    /// The set as it goes to the engine.
    pub(super) fn made(&mut self, s: usize) -> Rc<Made> {
        if let Some(made) = &self.made[s] {
            return made.clone();
        }
        let basic = self.basic().filter(|&b| b != s).map(|b| self.made(b));
        let mut made = self.make(s, basic.as_deref(), true);
        // The land over the edges of the water takes tiles of its own: without room for them it goes under, as it was.
        if !self.has_room(s, &made, basic.as_deref()) {
            made = self.make(s, basic.as_deref(), false);
        }
        let made = Rc::new(made);
        self.made[s] = Some(made.clone());
        made
    }

    fn has_room(&self, s: usize, made: &Made, basic: Option<&Made>) -> bool {
        let seat = self.sets[s].seat;
        let clips = |m: &Made| m.clips.iter().map(Clip::told).collect::<Vec<_>>();
        made.sheet.tiles.len() <= seat.tiles
            && made.sheet.squares.len() <= seat.squares
            && made.sheet.colours.len() <= seat.lists
            && moving::fits(&basic.into_iter().chain([made]).map(clips).collect::<Vec<_>>())
    }

    fn make(&self, s: usize, basic: Option<&Made>, shores: bool) -> Made {
        let (set, seat) = (&self.sets[s], self.sets[s].seat);
        let last = set.numbers().last().map_or(0, |&n| (n as usize).saturating_sub(seat.square));
        let used = set.numbers();
        let floor = seat.square as u16;
        let drawn: Vec<([Option<Tile>; 8], (u16, u8))> = (0..=last)
            .map(|n| (seat.square + n) as u16)
            .map(|n| self.drawn(s, if used.contains(&n) { n } else { floor }, shores))
            .collect();

        // The colours. What the basic set has is there for all.
        let theirs = basic.map(|b| b.sheet.colours.clone()).unwrap_or_default();
        let has = |g: &Group| theirs.iter().position(|list| g.iter().all(|c| list.contains(c)));
        let need: BTreeSet<Group> = Self::groups(&drawn).into_iter().filter(|g| has(g).is_none()).collect();
        let arranged = arranged(&set.book.lists, seat.lists, &need);
        let exact = arranged.is_some();
        let lists = arranged.unwrap_or_else(|| {
            // It only happens to a thing on a ground it was not made for: the closest colours there are.
            let tiles: Vec<Points> = need.iter().map(|g| g.iter().map(|&c| Some(c)).collect()).collect();
            forced(&set.book.lists, seat.lists, &tiles)
        });

        // The tiles: first the ones that are still, then the ones that move, which the game writes over in a row.
        let mut sheet = Sheet { tiles: vec![[0; 64]], colours: lists, squares: Vec::new(), ways: Vec::new() };
        let mut known = Known::default();
        let mut movers: BTreeMap<(usize, usize), (Known, Vec<Vec<[u8; 64]>>)> = BTreeMap::new();
        enum Entry {
            Still(u16),
            Moves((usize, usize), u16, u16),
        }
        let mut entries: Vec<[Entry; 8]> = Vec::with_capacity(drawn.len());
        for (tiles, _) in &drawn {
            entries.push(std::array::from_fn(|i| {
                let (mut poses, every, list) = match &tiles[i] {
                    None => return Entry::Still(0),
                    Some(Tile::Raw(e)) => return Entry::Still(*e),
                    Some(Tile::Cut(px, _)) if px == &[0; 64] => return Entry::Still(0),
                    Some(Tile::Cut(px, list)) => (vec![*px], 0, *list),
                    Some(Tile::Mine(poses, every)) => {
                        let group: Group = counted(poses.iter().flatten()).into_keys().collect();
                        if group.is_empty() {
                            return Entry::Still(0);
                        }
                        let (list, colours) = match has(&group) {
                            Some(l) => (l, &theirs[l]),
                            None => {
                                let l = list_of(&sheet.colours, &group);
                                (seat.list + l, &sheet.colours[l])
                            }
                        };
                        let slot = |c: Colour| {
                            colours.iter().position(|o| *o == c).unwrap_or_else(|| cover::closest(colours, c)) as u8 + 1
                        };
                        let tile = |px: &Points| std::array::from_fn(|i| px[i].map_or(0, slot));
                        (poses.iter().map(tile).collect::<Vec<[u8; 64]>>(), *every, (list as u16) << 12)
                    }
                };
                if poses.iter().all(|p| *p == poses[0]) {
                    poses.truncate(1);
                }
                let key = (poses.len(), every);
                let there = |e: u16| Entry::Still(e | list);
                // A tile that moves at another pace is another tile.
                if poses.len() == 1 {
                    if let Some(e) = basic.and_then(|b| b.known.get(&poses)).or_else(|| known.get(&poses)) {
                        return there(e);
                    }
                    let number = (seat.tile + sheet.tiles.len()) as u16;
                    sheet.tiles.push(poses[0]);
                    known.learn(number, &poses);
                    return there(number);
                }
                let clip = basic.and_then(|b| b.clips.iter().find(|c| (c.poses(), c.every) == key));
                if let Some(e) = clip.and_then(|c| c.known.get(&poses)) {
                    return there(e);
                }
                let (known, frames) = movers.entry(key).or_default();
                let e = known.get(&poses).unwrap_or_else(|| {
                    known.learn(frames.len() as u16, &poses);
                    frames.push(poses);
                    frames.len() as u16 - 1
                });
                Entry::Moves(key, e, list)
            }));
        }
        let mut clips: Vec<Clip> = Vec::new();
        let mut firsts: BTreeMap<(usize, usize), u16> = BTreeMap::new();
        for (&key, (_, tiles)) in &movers {
            let first = seat.tile + sheet.tiles.len();
            firsts.insert(key, first as u16);
            sheet.tiles.extend(tiles.iter().map(|poses| poses[0]));
            clips.push(Clip::new(key.1, first, tiles));
        }
        let number = |e: &Entry| match *e {
            Entry::Still(e) => e,
            // The turns of a tile are bits over its number, which is small until here.
            Entry::Moves(key, e, list) => (firsts[&key] + (e & 0x3FF)) | (e & 0xC00) | list,
        };
        sheet.squares = entries.iter().map(|all| std::array::from_fn(|i| number(&all[i]))).collect();
        sheet.ways = drawn.iter().map(|(_, way)| *way).collect();
        Made { sheet, clips, known, exact }
    }

    /// Whether all of a set has its place.
    pub(super) fn fits(&mut self, s: usize) -> bool {
        let made = self.made(s);
        let basic = self.basic().filter(|&b| b != s).map(|b| self.made(b));
        self.has_room(s, &made, basic.as_deref())
    }

    /// Whether everything that changed fits where it is.
    pub(super) fn all_fit(&mut self) -> bool {
        self.changed.clone().into_iter().all(|s| self.fits(s))
    }

    /// Whether the edges under other things have taken more than there was to spare: some colour is not its own.
    pub(super) fn crowded(&mut self) -> bool {
        !self.plain && self.changed.clone().into_iter().any(|s| !self.made(s).exact)
    }

    /// How full a set is, in hundredths: of tiles, of squares or of colours, what there is less of.
    pub(super) fn full(&mut self, s: usize) -> u8 {
        let made = self.made(s);
        let seat = self.sets[s].seat;
        let part = |used: usize, room: usize| (used * 100).div_ceil(room).min(100) as u8;
        let colours = made.sheet.colours.iter().map(Vec::len).sum();
        part(made.sheet.tiles.len(), seat.tiles)
            .max(part(self.sets[s].numbers().len() + 1, seat.squares))
            .max(part(colours, seat.lists * colours::COLOURS))
    }

    /// The first square that no piece and no map has, and is not one of `not`. `known`: it cannot be one the game
    /// knows by its number.
    fn free(&self, s: usize, known: bool, not: &BTreeSet<u16>) -> Option<u16> {
        let (seat, used) = (self.sets[s].seat, self.sets[s].numbers());
        // A map can still have the number of something that is gone.
        let is_free = |n: &u16| !used.contains(n) && !not.contains(n) && !self.painted[s].contains(n);
        let mut free = (1..seat.squares).map(|n| (seat.square + n) as u16).filter(is_free);
        let first = free.next()?;
        if !does::TAKEN.contains(&first) {
            return Some(first);
        }
        // The ones the game knows are for when there are no others.
        free.find(|n| !does::TAKEN.contains(n)).or((!known).then_some(first))
    }

    fn numbers_painted(&self, s: usize) -> BTreeSet<u16> {
        let first = self.limits.metatiles as u16;
        let of = |d: &&Drawing| d.set == s || self.sets[s].names.basic;
        let here = |b: &u16| (*b < first) == self.sets[s].names.basic;
        self.drawings.iter().filter(of).flat_map(|d| &d.blocks).map(|b| b & 0x3FF).filter(here).collect()
    }

    /// Gives a number to each square of a piece. `keep`: the ones it would rather have, because the maps have them.
    /// `None` if there are not enough.
    pub(super) fn number(&self, s: usize, k: &mut Kept, art: &Art, keep: &[Option<u16>]) -> Option<()> {
        type Way = (u8, String);
        let way = |k: &Kept, cell: usize| -> Way { (k.walk_at(cell), k.does_at(cell).to_string()) };
        let floor = |k: &Kept, gaps: bool| if gaps { Some(k.floor & 0x3FF) } else { None };
        // Two squares that are the same in everything are one.
        let mut same: HashMap<(Vec<Points>, usize, Way, Option<u16>), u16> = HashMap::new();
        for (other, a) in self.sets[s].book.pieces.iter().zip(&self.sets[s].art) {
            for (cell, &b) in other.blocks.iter().enumerate().filter(|(_, &b)| b >= 0) {
                let key = (a.cut.square(cell), other.every, way(other, cell), floor(other, a.gaps[cell]));
                same.entry(key).or_insert((b & 0x3FF) as u16);
            }
        }
        let mut given: BTreeSet<u16> = BTreeSet::new();
        let mut blocks = Vec::with_capacity(k.width * k.height);
        let mut wanted = keep.iter().flatten().copied().collect::<BTreeSet<u16>>();
        for cell in 0..k.width * k.height {
            if art.is_empty_at(cell) {
                blocks.push(-1);
                continue;
            }
            let key = (art.cut.square(cell), k.every, way(k, cell), floor(k, art.gaps[cell]));
            let number = match same.get(&key) {
                Some(&n) => n,
                None => {
                    let known = does::is_known_by_number(k.does_at(cell));
                    let kept = keep.get(cell).copied().flatten().filter(|n| !given.contains(n));
                    let kept = kept.filter(|n| !(known && does::TAKEN.contains(n)));
                    let taken: BTreeSet<u16> = given.union(&wanted).copied().collect();
                    let n = match kept {
                        Some(n) => n,
                        None => self.free(s, known, &taken)?,
                    };
                    given.insert(n);
                    wanted.remove(&n);
                    same.insert(key, n);
                    n
                }
            };
            let behind = k.walk_at(cell) == 2 && k.does_at(cell).is_empty() && art.gaps[cell];
            let bits = match k.floor >> 10 {
                floor if behind && floor & 3 == 0 => floor,
                _ => does::bits(k.walk_at(cell), k.does_at(cell)),
            };
            blocks.push((number | bits << 10) as i32);
        }
        k.blocks = blocks;
        k.door = k.door_at.is_some();
        Some(())
    }

    /// The block to paint for a thing on a ground, with the mix made if there was none. `None` if there is no square
    /// left for it.
    pub(super) fn put(&mut self, s: usize, over: u16, under: Option<u16>) -> Option<u16> {
        let Some((of, Is::Piece(p, cell))) = self.is(s, over) else { return Some(over) };
        let own = self.sets[of].book.pieces[p].blocks[cell] as u16;
        let (floor, edges) = (self.sets[of].book.pieces[p].floor, self.sets[of].book.pieces[p].terrain.is_some());
        // A ground with edges takes the place of itself, it does not go over it.
        let again = |u: u16| edges && matches!(self.is(s, u), Some((o, Is::Piece(q, _))) if (o, q) == (of, p));
        let under = under.filter(|&u| !again(u)).and_then(|u| self.stays_under(s, u));
        let Some(under) = under.filter(|u| self.has_gaps(of, p, cell) && u & 0x3FF != floor & 0x3FF) else {
            return Some(own);
        };
        let over = own & 0x3FF;
        let same = |m: &&Mix| m.over == over && m.under & 0x3FF == under & 0x3FF;
        let here = self.basic().into_iter().chain([s]);
        if let Some(m) = here.flat_map(|s| &self.sets[s].book.mixes).find(same) {
            return Some(self.block_on(s, over, under, m.square));
        }
        // Of two things of the basic set, there: the maps next to it can show it.
        let first = self.limits.metatiles as u16;
        let shared = self.basic().filter(|_| over < first && under & 0x3FF < first);
        let known = does::is_known_by_number(self.sets[of].book.pieces[p].does_at(cell));
        let (at, square) =
            shared.into_iter().chain([s]).find_map(|at| Some((at, self.free(at, known, &BTreeSet::new())?)))?;
        self.sets[at].book.mixes.push(Mix { square, under, over });
        self.touch(at);
        Some(self.block_on(s, over, under, square))
    }

    /// Takes away the mixes no map has.
    pub(super) fn sweep(&mut self) {
        for s in 0..self.sets.len() {
            let painted = self.numbers_painted(s);
            let mixes = &mut self.sets[s].book.mixes;
            let had = mixes.len();
            mixes.retain(|m| painted.contains(&m.square));
            if mixes.len() != had {
                self.touch(s);
            }
        }
    }

    /// Brings an image into a set, in the colours there is room for: the art, and the points whose colour changed and
    /// how much.
    pub(super) fn settle(&mut self, s: usize, cut: &Cut) -> Settled {
        let basic = self.basic().filter(|&b| b != s).map(|b| self.made(b));
        let theirs = basic.map(|b| b.sheet.colours.clone()).unwrap_or_default();
        let made = self.made(s);
        let numbers = self.sets[s].numbers();
        let drawn: Vec<_> = numbers.iter().map(|&n| self.drawn(s, n, true)).collect();
        let has = |g: &Group| theirs.iter().any(|list| g.iter().all(|c| list.contains(c)));
        let need = Self::groups(&drawn).into_iter().filter(|g| !has(g)).collect();
        // A tile that moves has one list for all its poses: they are looked at as one.
        let (tiles, n) = (cut.tiles(), cut.poses.len());
        let cells = cut.width * cut.height;
        let at = |cell: usize, pose: usize, q: usize| (cell * n + pose) * 4 + q;
        let joined: Vec<Points> = (0..cells * 4)
            .map(|t| (0..n).flat_map(|pose| tiles[at(t / 4, pose, t % 4)].iter().copied()).collect())
            .collect();
        let mine = |px: &Points| has(&counted(px).into_keys().collect());
        let new: Vec<Points> = joined.iter().filter(|px| !mine(px)).cloned().collect();
        let seen = settled(&made.sheet.colours, self.sets[s].seat.lists, &need, &new);
        let lists = seen.lists;
        let mut seen = seen.tiles.into_iter();
        let mut out = tiles.clone();
        let (mut changed, mut count, mut off) = (BTreeSet::new(), 0usize, 0usize);
        for (t, px) in joined.iter().enumerate() {
            let shown = if mine(px) { px.clone() } else { seen.next().unwrap_or_else(|| px.clone()) };
            for (i, (now, was)) in shown.iter().zip(px).enumerate() {
                out[at(t / 4, i / 64, t % 4)][i % 64] = *now;
                let (Some(now), Some(was)) = (now, was) else { continue };
                count += 1;
                if now != was {
                    changed.insert(*was);
                    off += usize::from((0..3).any(|ch| was[ch].abs_diff(now[ch]) > CLOSE));
                }
            }
        }
        Settled { cut: cut.with(&out), lists, approx: changed.len(), off: off * 20 > count }
    }

    /// Reads again what is drawn with these sets, after a map has changed of set.
    pub(super) fn again(&mut self, c: &Ctx) -> Result<()> {
        self.read_drawings(c)?;
        self.painted = (0..self.sets.len()).map(|s| self.numbers_painted(s)).collect();
        Ok(())
    }

    /// A piece a map drawn with the set `s` can have, by its image, by the name another program gave it or by its own
    /// name if no other has it.
    pub(super) fn find_piece(&self, s: usize, id: &str) -> Option<(usize, usize)> {
        let shared = self.basic().filter(|&b| b != s);
        let (here, id) = match id.strip_prefix(SHARED) {
            Some(id) => (shared.or(self.basic()).into_iter().collect::<Vec<_>>(), id),
            None => ([s].into_iter().chain(shared).collect(), id),
        };
        let all = |is: &dyn Fn(&Kept) -> bool| -> Vec<(usize, usize)> {
            let of = |&s: &usize| self.sets[s].book.pieces.iter().enumerate().map(move |(p, k)| ((s, p), k));
            here.iter().flat_map(of).filter(|(_, k)| is(k)).map(|(at, _)| at).collect()
        };
        let exact = all(&|k| k.image == id || k.key.as_deref() == Some(id));
        exact.first().copied().or_else(|| match all(&|k| k.name == id)[..] {
            [one] => Some(one),
            _ => None,
        })
    }

    /// The block of a piece that is a ground: its middle, if it has edges.
    fn ground_of(&self, (s, p): (usize, usize)) -> Option<u16> {
        let k = &self.sets[s].book.pieces[p];
        let cell = match k.terrain.as_ref().and_then(|t| t.get("c")) {
            Some([x, y]) => y * k.width + x,
            None => k.blocks.iter().position(|&b| b >= 0)?,
        };
        let is = !self.has_gaps(s, p, cell) && (k.walk_at(cell) == 1 || does::is_water(k.does_at(cell)));
        is.then(|| k.blocks[cell] as u16)
    }

    pub(super) fn ground_named(&self, s: usize, id: &str) -> Option<u16> {
        self.ground_of(self.find_piece(s, id)?)
    }

    /// The floor of a group when no map says another: what its first maps were left with or, if it has nothing of the
    /// game's, its first ground.
    pub(super) fn default_floor(&self, s: usize) -> Option<u16> {
        if self.basic().is_none() {
            return Some(self.sets[s].book.floor);
        }
        let here: BTreeSet<usize> = self.basic().into_iter().chain([s]).collect();
        here.into_iter().find_map(|s| (0..self.sets[s].book.pieces.len()).find_map(|p| self.plain_ground((s, p))))
    }

    /// The block of a piece where nothing happens to the player.
    fn plain_ground(&self, (s, p): (usize, usize)) -> Option<u16> {
        let k = &self.sets[s].book.pieces[p];
        let block = self.ground_of((s, p))?;
        let cell = k.cell_of(block & 0x3FF)?;
        (k.does_at(cell).is_empty() && k.walk_at(cell) == 1).then_some(block)
    }

    /// A piece has come to a group that had no floor: if it is a ground, it is the floor of the things that were
    /// there before, and of its maps.
    pub(super) fn new_ground(&mut self, at: (usize, usize)) {
        let Some(block) = self.basic().and(self.sets[at.0].book.pieces.get(at.1)).and_then(|_| self.plain_ground(at))
        else {
            return;
        };
        for s in 0..self.sets.len() {
            // Only where it can be seen from.
            if (s != at.0 && !self.sets[at.0].names.basic) || self.default_floor(s) != Some(block) {
                continue;
            }
            let mut any = false;
            for k in self.sets[s].book.pieces.iter_mut().filter(|k| k.floor == BLANK) {
                k.floor = block;
                any = true;
            }
            if any {
                self.touch(s);
            }
            // A map that had no floor either was left with nothing on it.
            for d in self.drawings.iter_mut().filter(|d| d.set == s) {
                for b in d.blocks.iter_mut().filter(|b| **b & 0x3FF == 0) {
                    (*b, d.changed) = (block, true);
                }
            }
        }
        self.painted = (0..self.sets.len()).map(|s| self.numbers_painted(s)).collect();
    }

    /// What one sees of a ground, 16 × 16.
    pub(super) fn shown(&self, s: usize, block: u16) -> Vec<[u8; 4]> {
        match (self.ground(s, block, 4), &self.game) {
            (Ground::Mine(poses, _), _) => poses[0].iter().map(|&c| seen(c)).collect(),
            (Ground::Game(quad), Some(game)) => (0..256)
                .map(|i| {
                    let e = quad[i / 16 / 8 * 2 + i % 16 / 8];
                    let (x, y) = (i % 8, i / 16 % 8);
                    let (x, y) = (if e & 0x400 != 0 { 7 - x } else { x }, if e & 0x800 != 0 { 7 - y } else { y });
                    let ink = game.primary.tiles.get((e & 0x3FF) as usize).map_or(0, |t| t[y * 8 + x]);
                    let list = if ink == 0 { 0 } else { (e >> 12) as usize };
                    game.primary.palettes.get(list).map_or([0, 0, 0, 255], |l| l[ink as usize])
                })
                .collect(),
            _ => vec![[0, 0, 0, 255]; 256],
        }
    }

    /// Writes down what changed: the books, the maps, and what the engine reads of the sets some map uses.
    pub(super) fn write(&mut self, c: &Ctx) -> Result<()> {
        self.sweep();
        for (rel, bytes) in std::mem::take(&mut self.pending) {
            write(c, &rel, &bytes)?;
        }
        for d in self.drawings.iter_mut().filter(|d| d.changed) {
            write(c, &d.rel, &d.blocks.iter().flat_map(|b| b.to_le_bytes()).collect::<Vec<u8>>())?;
            d.changed = false;
        }
        for s in std::mem::take(&mut self.changed) {
            let made = self.made(s);
            let set = &mut self.sets[s];
            set.book.format = FORMAT;
            set.book.drawn = DRAWN;
            set.book.lists = if made.exact { made.sheet.colours.clone() } else { set.book.lists.clone() };
            set.book.clips = made.clips.iter().map(Clip::told).collect();
            write(c, &book_rel(&set.names.tag), (serde_json::to_string_pretty(&set.book)? + "\n").as_bytes())?;
        }
        engine::sync(c, Some(self))
    }

    /// The files of the engine of one of its sets.
    pub(super) fn files(&mut self, s: usize) -> Result<Vec<(String, Vec<u8>)>> {
        let made = self.made(s);
        let mut out = made.sheet.files(self.sets[s].seat, self.wide)?;
        for (n, clip) in made.clips.iter().enumerate() {
            out.extend(clip.files(n)?);
        }
        Ok(out)
    }
}

/// A colour as the game shows it, black where there is nothing.
fn seen(c: Option<Colour>) -> [u8; 4] {
    let [r, g, b] = c.map_or([0; 3], cover::shown);
    [r, g, b, 255]
}

/// An image in the colours there is room for.
pub(super) struct Settled {
    pub cut: Cut,
    /// Lists of the set where all has its place.
    pub lists: Lists,
    /// Colours of the image that are shown as a close one instead.
    pub approx: usize,
    /// Whether a good part of the image is seen in colours that are not like its own.
    pub off: bool,
}

/// Where an image is kept as it is shown.
pub(super) fn shown_rel(image: &str) -> String {
    format!("{}.visto.png", image.trim_end_matches(".png"))
}
