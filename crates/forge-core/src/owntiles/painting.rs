//! Painting with the person's pieces: a thing on whatever ground there is, a ground with its edges, what goes around
//! a map, and a whole map in one go.

use super::*;

/// A square to paint.
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct Stroke {
    pub x: usize,
    pub y: usize,
    /// The whole block of a piece's square, as the piece has it.
    pub block: u16,
    /// The ground it goes on. If nobody says, the one the map has there.
    #[serde(default, rename = "debajo")]
    pub under: Option<u16>,
}

/// Paints squares of a map, each thing on its ground, and returns the drawing as it is left.
pub fn paint(host: &Host, root: &str, map: &str, strokes: &[Stroke]) -> Result<Vec<u16>> {
    fs::together(host, root, || {
        let c = Ctx { host, root };
        let place = Place::of(&c, map)?;
        if !place.using() {
            let cells: Vec<_> =
                strokes.iter().map(|s| crate::mapedit::Cell { x: s.x, y: s.y, block: s.block }).collect();
            crate::mapedit::paint(host, root, map, &cells)?;
            return Ok(Place::of(&c, map)?.blocks);
        }
        on_bench(&c, map, |b| {
            let (d, width) = drawing(b)?;
            for stroke in strokes {
                let at = stroke.y * width + stroke.x;
                let now = b.family.drawings[d].blocks.get(at).copied().filter(|_| stroke.x < width);
                let outside = || ForgeError::new("map_cell_outside", format!("{map} {},{}", stroke.x, stroke.y));
                let now = now.ok_or_else(outside)?;
                b.family.drawings[d].blocks[at] = lay(b, stroke.block, stroke.under.unwrap_or(now))?;
            }
            b.family.drawings[d].changed = true;
            finish(&c, b)?;
            Ok(b.family.drawings[d].blocks.clone())
        })
    })
}

/// The drawing of the map a bench is for, among the ones of its family, and how wide it is.
fn drawing(b: &Bench) -> Result<(usize, usize)> {
    let rel = b.place.as_ref().and_then(|p| p.layout["blockdata_filepath"].as_str()).unwrap_or_default();
    let at = b.family.drawings.iter().position(|d| d.rel == rel);
    let at = at.ok_or_else(|| ForgeError::new("map_file_missing", rel.to_string()))?;
    Ok((at, b.family.drawings[at].width))
}

/// The block for a thing on a ground. How the player is on it is the one of the thing, unless `block` says another.
fn lay(b: &mut Bench, block: u16, under: u16) -> Result<u16> {
    let Some((of, Is::Piece(p, cell))) = b.family.is(b.s, block) else { return Ok(block) };
    let own = b.family.sets[of].book.pieces[p].blocks[cell] as u16;
    let full = || ForgeError::new("tiles_full", b.family.sets[of].book.pieces[p].name.clone());
    let full = full();
    let put = b.family.put(b.s, block, Some(under)).ok_or(full)?;
    Ok(if own == block { put } else { put & 0x3FF | block & !0x3FF })
}

/// Writes what was painted, if there is room for all the squares it needs.
fn finish(c: &Ctx, b: &mut Bench) -> Result<()> {
    b.family.sweep();
    if !b.family.all_fit() || b.family.crowded() {
        return Err(ForgeError::new("tiles_full_grounds", ""));
    }
    b.family.write(c)
}

/// Does something with the pieces of a map. If there is no room for the edges of the grounds under other things, it
/// is done again without them: nothing is written until it all has its place.
fn on_bench<T>(c: &Ctx, map: &str, act: impl Fn(&mut Bench) -> Result<T>) -> Result<T> {
    let go = |plain: bool| {
        let mut b = bench(c, map)?;
        b.family.plain = plain;
        act(&mut b)
    };
    match go(false) {
        Err(e) if e.code.starts_with("tiles_full") => go(true),
        done => done,
    }
}

// ---------------------------------------------------------------- grounds with edges

/// Which part of a ground with edges a square is, by whether there is ground on each side of it: up, down, left and
/// right, and then the corners in the order up left, up right, down left, down right.
pub(super) fn part(side: [bool; 4], corner: [bool; 4]) -> &'static str {
    match side {
        [true, true, true, true] => match corner {
            [false, true, true, true] => "ino",
            [true, false, true, true] => "ine",
            [true, true, false, true] => "iso",
            [true, true, true, false] => "ise",
            _ => "c",
        },
        [false, true, false, true] => "no",
        [false, true, true, true] => "n",
        [false, true, true, false] => "ne",
        [true, true, false, true] => "o",
        [true, true, true, false] => "e",
        [true, false, false, true] => "so",
        [true, false, true, true] => "s",
        [true, false, true, false] => "se",
        // A strip one square wide has no part of its own: the side that leaves more to see.
        [false, false, true, true] => "n",
        [true, true, false, false] => "o",
        [false, true, false, false] => "n",
        [true, false, false, false] => "s",
        [false, false, true, false] => "e",
        [false, false, false, true] => "o",
        [false, false, false, false] => "c",
    }
}

/// The square of the image for a part: the middle has others to change with, and what the image does not have is its
/// middle.
fn part_cell(k: &Kept, part: &str, x: usize, y: usize) -> usize {
    let terrain = k.terrain.as_ref();
    let get = |part: &str| terrain.and_then(|t| t.get(part)).map(|[x, y]| y * k.width + x);
    let middle = || {
        let others: Vec<usize> = (2..).map_while(|n| get(&format!("c{n}"))).collect();
        // The plain one most of the time, and always the same in the same place.
        let turn = (x.wrapping_mul(7919) ^ y.wrapping_mul(104_729)).wrapping_mul(31) / 8 % (5 + others.len());
        turn.checked_sub(5).map_or_else(|| get("c").unwrap_or(0), |n| others[n])
    };
    match part {
        "c" => middle(),
        part => get(part).unwrap_or_else(middle),
    }
}

// ---------------------------------------------------------------- a whole map

/// What goes on a square: a piece of one square, one of the squares of a piece (across and down), or a block of the
/// game's.
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum What {
    Piece(String),
    Square(String, usize, usize),
    Block(u16),
}

/// Where a ground with edges is.
#[derive(Debug, Clone, Deserialize)]
pub struct Spread {
    #[serde(rename = "terreno")]
    pub ground: String,
    /// Across, down, wide and tall. It can go out of the map.
    #[serde(default)]
    pub rects: Vec<[i64; 4]>,
    #[serde(default, rename = "casillas")]
    pub cells: Vec<[i64; 2]>,
    /// Other grounds of the plan it has no edge with: the beach goes on into the sea.
    #[serde(default, rename = "junta")]
    pub joined: Vec<String>,
}

type Rows = Vec<Vec<Option<What>>>;

/// A map from the ground up, in the order it is laid: the filling, the ground square by square, the grounds with
/// edges, and what is over it, square by square or piece by piece.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Plan {
    /// With neither this nor the ground, the rest goes on the map as it is.
    #[serde(default, rename = "relleno")]
    pub fill: Option<String>,
    #[serde(default, rename = "suelo")]
    pub ground: Option<Rows>,
    #[serde(default, rename = "terrenos")]
    pub spreads: Vec<Spread>,
    #[serde(default, rename = "encima")]
    pub over: Option<Rows>,
    /// Each piece and where its first corner goes, which can be out of the map.
    #[serde(default, rename = "piezas")]
    pub pieces: Vec<(String, i64, i64)>,
    /// Square by square, whether the player can be there (1) or not (0), where it is not as the pieces say.
    #[serde(default, rename = "paso")]
    pub walk: Option<Vec<Vec<Option<u8>>>>,
    #[serde(default, rename = "borde")]
    pub border: Option<Around>,
}

/// A whole map: what it is, and what is on it.
#[derive(Debug, Clone, Deserialize)]
pub struct WholeMap {
    /// Folder name, e.g. `MiPueblo`, and the name its author gave it.
    #[serde(rename = "nombre")]
    pub name: String,
    #[serde(default, rename = "titulo")]
    pub title: Option<String>,
    #[serde(rename = "ancho")]
    pub width: usize,
    #[serde(rename = "alto")]
    pub height: usize,
    /// The group of the person's images it is drawn with.
    #[serde(rename = "grupo")]
    pub group: String,
    /// The map it takes the music, the weather… from, if it has to be made.
    #[serde(rename = "como")]
    pub like: String,
    #[serde(flatten)]
    pub plan: Plan,
}

/// What was painted.
#[derive(Debug, Clone, Serialize)]
pub struct Painted {
    /// The map was not there before.
    #[serde(rename = "nuevo")]
    pub made: bool,
    #[serde(rename = "casillas")]
    pub cells: usize,
    /// How full each of the sets of the group is, in hundredths: its own and, if it has one, the shared one.
    #[serde(rename = "lleno")]
    pub full: Vec<u8>,
}

/// The block of a square of a piece, or `None` where the piece has nothing.
fn block_of(b: &Bench, what: &What) -> Result<Option<u16>> {
    let (id, cell) = match what {
        What::Block(block) => return Ok(Some(*block)),
        What::Piece(id) => (id, None),
        What::Square(id, x, y) => (id, Some((*x, *y))),
    };
    let (s, p) = b.family.find_piece(b.s, id).ok_or_else(|| ForgeError::new("tiles_piece_gone", id))?;
    let k = &b.family.sets[s].book.pieces[p];
    let cell = match cell {
        None => k.terrain.as_ref().and_then(|t| t.get("c")).map_or(0, |[x, y]| y * k.width + x),
        Some((x, y)) if x < k.width && y < k.height => y * k.width + x,
        Some((x, y)) => return Err(ForgeError::new("tiles_square_gone", format!("{id} {x},{y}"))),
    };
    Ok(u16::try_from(k.blocks[cell]).ok())
}

/// Paints a whole map in one go.
pub fn paint_map(host: &Host, root: &str, map: &str, plan: &Plan) -> Result<Painted> {
    fs::together(host, root, || {
        let c = Ctx { host, root };
        on_bench(&c, map, |b| lay_plan(&c, b, plan))
    })
}

fn lay_plan(c: &Ctx, b: &mut Bench, plan: &Plan) -> Result<Painted> {
    let (d, width) = drawing(b)?;
    let size = b.family.drawings[d].blocks.len();
    let height = size / width.max(1);
    let inside = |x: i64, y: i64| {
        let (x, y) = (usize::try_from(x).ok()?, usize::try_from(y).ok()?);
        (x < width && y < height).then_some(y * width + x)
    };

    // The ground: the one that is said or, if the squares are said one by one, what there was under everything. With
    // neither, the plan is something more for the map as it is.
    let mut blocks: Vec<u16> = match &plan.fill {
        Some(id) => {
            let block = b.family.ground_named(b.s, id).ok_or_else(|| ForgeError::new("tiles_no_ground", id))?;
            vec![block; size]
        }
        None if plan.ground.is_none() => b.family.drawings[d].blocks.clone(),
        None => b.family.drawings[d]
            .blocks
            .iter()
            .map(|&block| b.family.ground_under(b.s, block).unwrap_or(b.floor))
            .collect(),
    };
    let by_rows = |b: &mut Bench, rows: &Option<Rows>, blocks: &mut [u16]| -> Result<()> {
        let Some(rows) = rows else { return Ok(()) };
        if rows.len() != height || rows.iter().any(|r| r.len() != width) {
            return Err(ForgeError::new("tiles_rows", format!("{width}×{height}")));
        }
        for (at, what) in rows.iter().flatten().enumerate() {
            if let Some(block) = what.as_ref().map(|what| block_of(b, what)).transpose()?.flatten() {
                blocks[at] = lay(b, block, blocks[at])?;
            }
        }
        Ok(())
    };
    by_rows(b, &plan.ground, &mut blocks)?;
    let place = |spread: &Spread| -> Vec<bool> {
        let mut is = vec![false; size];
        for &[x, y, w, h] in &spread.rects {
            let all = (y..y + h).flat_map(|y| (x..x + w).map(move |x| (x, y)));
            all.filter_map(|(x, y)| inside(x, y)).for_each(|at| is[at] = true);
        }
        spread.cells.iter().filter_map(|&[x, y]| inside(x, y)).for_each(|at| is[at] = true);
        is
    };
    for spread in &plan.spreads {
        let is = place(spread);
        let mut near = is.clone();
        for other in plan.spreads.iter().filter(|other| spread.joined.contains(&other.ground)) {
            near.iter_mut().zip(place(other)).for_each(|(near, is)| *near |= is);
        }
        self::spread(b, &spread.ground, &is, &near, width, &mut blocks)?;
    }
    by_rows(b, &plan.over, &mut blocks)?;
    for (id, x, y) in &plan.pieces {
        let (s, p) = b.family.find_piece(b.s, id).ok_or_else(|| ForgeError::new("tiles_piece_gone", id))?;
        let k = b.family.sets[s].book.pieces[p].clone();
        for (cell, &block) in k.blocks.iter().enumerate().filter(|(_, &b)| b >= 0) {
            if let Some(at) = inside(x + (cell % k.width) as i64, y + (cell / k.width) as i64) {
                blocks[at] = lay(b, block as u16, blocks[at])?;
            }
        }
    }
    if let Some(rows) = &plan.walk {
        if rows.len() != height || rows.iter().any(|r| r.len() != width) {
            return Err(ForgeError::new("tiles_rows", format!("{width}×{height}")));
        }
        for (block, walk) in blocks.iter_mut().zip(rows.iter().flatten()) {
            let Some(walk) = walk else { continue };
            *block = *block & 0x3FF | does::bits(*walk, "") << 10;
        }
    }
    let cells = blocks.iter().zip(&b.family.drawings[d].blocks).filter(|(a, b)| a != b).count();
    b.family.drawings[d].blocks = blocks;
    b.family.drawings[d].changed = true;
    if let Some(around) = &plan.border {
        surround(c, b, around)?;
    }
    finish(c, b)?;
    let s = b.s;
    let sets: BTreeSet<usize> = [s].into_iter().chain(b.family.basic()).collect();
    Ok(Painted { made: false, cells, full: sets.into_iter().rev().map(|s| b.family.full(s)).collect() })
}

/// Leaves a map as it is said, from its size to what goes around it. One that is not there is made; one that is keeps
/// its people, its doors and its scenes.
pub fn place_map(host: &Host, root: &str, whole: &WholeMap) -> Result<Painted> {
    use crate::mapedit::{self, NewMap, Resize};
    fs::together(host, root, || {
        let c = Ctx { host, root };
        let name = &whole.name;
        let made = !fs::exists(c.path(&map::map_rel(name)));
        if made {
            let new = NewMap {
                name: name.clone(),
                title: whole.title.clone(),
                width: whole.width,
                height: whole.height,
                template: whole.like.clone(),
                group: None,
                copy: false,
                own: true,
                own_group: Some(whole.group.clone()),
            };
            mapedit::create(host, root, &new)?;
        } else {
            // A drawing that other maps have too is not changed for them.
            mapedit::own_layout(host, root, name)?;
            adopt(host, root, name, Some(&whole.group))?;
            let (_, layout, _) = map::load_blocks(&c, name)?;
            let grow = |key: &str, to: usize| to as i64 - layout[key].as_i64().unwrap_or(0);
            let (right, down) = (grow("width", whole.width), grow("height", whole.height));
            if (right, down) != (0, 0) {
                mapedit::resize(host, root, name, &Resize { up: 0, down, left: 0, right })?;
            }
        }
        Ok(Painted { made, ..paint_map(host, root, name, &whole.plan)? })
    })
}

/// Lays a ground with edges where `is` says, each square with the part it needs for what is `near`. The edge of the
/// map is no edge.
fn spread(b: &mut Bench, id: &str, is: &[bool], near: &[bool], width: usize, blocks: &mut [u16]) -> Result<()> {
    let (s, p) = b.family.find_piece(b.s, id).ok_or_else(|| ForgeError::new("tiles_piece_gone", id))?;
    let k = b.family.sets[s].book.pieces[p].clone();
    let height = is.len() / width.max(1);
    for at in (0..is.len()).filter(|&at| is[at]) {
        let (x, y) = (at % width, at / width);
        let goes_on = |dx: i32, dy: i32| {
            let go = |v: usize, by: i32, most: usize| (v as i32 + by).clamp(0, most as i32 - 1) as usize;
            near[go(y, dy, height) * width + go(x, dx, width)]
        };
        let part = part(
            [goes_on(0, -1), goes_on(0, 1), goes_on(-1, 0), goes_on(1, 0)],
            [goes_on(-1, -1), goes_on(1, -1), goes_on(-1, 1), goes_on(1, 1)],
        );
        let cell = part_cell(&k, part, x, y);
        if let Ok(block) = u16::try_from(k.blocks[cell]) {
            blocks[at] = lay(b, block, blocks[at])?;
        }
    }
    Ok(())
}

// ---------------------------------------------------------------- around the map

/// The copy of what goes around a map, as it was before the person chose.
const BORDERS: &str = "forge/original/bordes";
/// Squares on each side of what goes around a map: Esmeralda has two, and Rojo Fuego the ones the map says.
const AROUND: (usize, usize) = (2, 8);

/// What goes around a map: a piece, one of its squares, or squares one by one.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Around {
    #[serde(default, rename = "pieza")]
    pub piece: Option<What>,
    /// Row by row.
    #[serde(default, rename = "casillas")]
    pub cells: Option<Vec<Vec<What>>>,
    /// The ground under its gaps.
    #[serde(default, rename = "suelo")]
    pub ground: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Border {
    /// As it is seen, repeated enough to know what it is like.
    #[serde(rename = "imagen", serialize_with = "crate::picture::as_url")]
    pub png: Vec<u8>,
    #[serde(rename = "ancho")]
    pub width: usize,
    #[serde(rename = "alto")]
    pub height: usize,
    #[serde(rename = "bloques")]
    pub blocks: Vec<u16>,
    /// The most squares on each side.
    #[serde(rename = "lado")]
    pub side: usize,
    /// The person chose it, and there is a way back.
    #[serde(rename = "mio")]
    pub mine: bool,
}

#[derive(Serialize, Deserialize)]
struct BorderNote {
    format: u32,
    /// The sets the map had: with others, its numbers are of other things.
    primary_tileset: Value,
    secondary_tileset: Value,
    /// Only the maps of Rojo Fuego's kind say it.
    border_width: Option<Value>,
    border_height: Option<Value>,
}

fn border_rel(layout: &Value) -> String {
    layout["border_filepath"].as_str().unwrap_or_default().to_string()
}

/// What a map had around, if the person changed it.
fn border_note(c: &Ctx, layout: &Value) -> Result<Option<BorderNote>> {
    let rel = format!("{BORDERS}/{}.json", border_rel(layout));
    if !fs::exists(c.path(&rel)) {
        return Ok(None);
    }
    // What is left of one that was forgotten is empty.
    let text = c.read(&rel)?;
    Ok(if text.is_empty() { None } else { Some(serde_json::from_slice(&text)?) })
}

/// How big what goes around a map is.
fn border_size(layout: &Value, len: usize) -> (usize, usize) {
    let of = |key: &str| layout[key].as_u64().map_or(2, |n| (n as usize).max(1));
    let (w, h) = if layout["layout_version"] == "frlg" { (of("border_width"), of("border_height")) } else { (2, 2) };
    if w * h <= len {
        (w, h)
    } else {
        (len.clamp(1, 2), 1)
    }
}

pub fn border(host: &Host, root: &str, map: &str) -> Result<Border> {
    let c = Ctx { host, root };
    let (_, layout, _) = map::load_blocks(&c, map)?;
    let blocks: Vec<u16> =
        c.read(&border_rel(&layout))?.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect();
    let (width, height) = border_size(&layout, blocks.len());
    let sets = Sets::load(&c, &layout)?;
    let (w, h) = (width * width.max(4).div_ceil(width), height * height.max(4).div_ceil(height));
    let mut img = map::canvas(w * 16, h * 16, sets.backdrop());
    for at in 0..w * h {
        if let Some(&block) = blocks.get(at / w % height * width + at % w % width) {
            sets.draw(&mut img, w * 16, at % w * 16, at / w * 16, (block & 0x3FF) as usize);
        }
    }
    Ok(Border {
        png: map::encode_png(&img, w * 16, h * 16)?,
        width,
        height,
        blocks,
        side: if layout["layout_version"] == "frlg" { AROUND.1 } else { AROUND.0 },
        mine: border_note(&c, &layout)?.is_some(),
    })
}

/// Chooses what goes around a map.
pub fn set_border(host: &Host, root: &str, map: &str, around: &Around) -> Result<()> {
    fs::together(host, root, || {
        let c = Ctx { host, root };
        let place = Place::of(&c, map)?;
        if place.using() {
            let mut b = bench(&c, map)?;
            surround(&c, &mut b, around)?;
            return finish(&c, &mut b);
        }
        // With the game's graphics there are only squares of the game's.
        let blocks = |rows: &Vec<Vec<What>>| -> Result<Vec<Vec<u16>>> {
            let one = |what: &What| match what {
                What::Block(block) => Ok(*block),
                _ => Err(ForgeError::new("tiles_not_own", map.to_string())),
            };
            rows.iter().map(|row| row.iter().map(one).collect()).collect()
        };
        let rows = match (&around.piece, &around.cells) {
            (Some(one), _) => blocks(&vec![vec![one.clone()]])?,
            (None, Some(rows)) => blocks(rows)?,
            (None, None) => return Err(ForgeError::new("tiles_border", "")),
        };
        let (width, height, blocks) = whole(&rows, place.wide)?;
        keep_border(&c, &place.layout)?;
        size_border(&c, &place.layout, width, height)?;
        write(&c, &border_rel(&place.layout), &bytes(&blocks))
    })
}

fn bytes(blocks: &[u16]) -> Vec<u8> {
    blocks.iter().flat_map(|b| b.to_le_bytes()).collect()
}

/// The squares of a border, as many as the game wants: one alone is repeated.
fn whole(rows: &[Vec<u16>], wide: bool) -> Result<(usize, usize, Vec<u16>)> {
    let (w, h) = (rows.first().map_or(0, Vec::len), rows.len());
    let most = if wide { AROUND.1 } else { AROUND.0 };
    if w == 0 || rows.iter().any(|r| r.len() != w) {
        return Err(ForgeError::new("tiles_border", ""));
    }
    if w > most || h > most {
        return Err(ForgeError::new("tiles_border_big", format!("{w}×{h} > {most}×{most}")));
    }
    // Two by two is what every map of the games has.
    let (width, height) = (if w == 1 { 2 } else { w }, if h == 1 { 2 } else { h });
    Ok((width, height, (0..width * height).map(|i| rows[i / width % h][i % width % w]).collect()))
}

/// Lays what goes around the map of a bench, on its ground.
fn surround(c: &Ctx, b: &mut Bench, around: &Around) -> Result<()> {
    let Some(place) = &b.place else { return Err(ForgeError::new("tiles_not_own", "")) };
    let (layout, wide) = (place.layout.clone(), place.wide);
    let rows: Vec<Vec<What>> = match (&around.piece, &around.cells) {
        (Some(What::Piece(id)), _) => {
            let (s, p) = b.family.find_piece(b.s, id).ok_or_else(|| ForgeError::new("tiles_piece_gone", id))?;
            let k = &b.family.sets[s].book.pieces[p];
            if k.terrain.is_some() {
                vec![vec![What::Piece(id.clone())]]
            } else {
                (0..k.height).map(|y| (0..k.width).map(|x| What::Square(id.clone(), x, y)).collect()).collect()
            }
        }
        (Some(one), _) => vec![vec![one.clone()]],
        (None, Some(rows)) => rows.clone(),
        (None, None) => return Err(ForgeError::new("tiles_border", "")),
    };
    let ground = match &around.ground {
        Some(id) => b.family.ground_named(b.s, id).ok_or_else(|| ForgeError::new("tiles_no_ground", id))?,
        None => b.floor,
    };
    let mut blocks: Vec<Vec<u16>> = Vec::new();
    for row in &rows {
        let mut out = Vec::new();
        for what in row {
            // Where the piece has nothing, its ground.
            out.push(match block_of(b, what)? {
                Some(block) => lay(b, block, ground)?,
                None => ground,
            });
        }
        blocks.push(out);
    }
    let (width, height, blocks) = whole(&blocks, wide)?;
    keep_border(c, &layout)?;
    size_border(c, &layout, width, height)?;
    let rel = border_rel(&layout);
    let d = b.family.drawings.iter().position(|d| d.rel == rel);
    let d = d.ok_or_else(|| ForgeError::new("map_file_missing", rel))?;
    (b.family.drawings[d].width, b.family.drawings[d].blocks, b.family.drawings[d].changed) = (width, blocks, true);
    Ok(())
}

/// Says in the list of layouts how big what goes around one is, if its kind says it.
fn size_border(c: &Ctx, layout: &Value, width: usize, height: usize) -> Result<()> {
    if layout["layout_version"] != "frlg" {
        return Ok(());
    }
    change_layout(c, layout, |l| {
        l["border_width"] = json!(width);
        l["border_height"] = json!(height);
    })
}

/// Gives a layout the size it had around, or none if it did not say it.
pub(super) fn border_was(layout: &mut Value, size: &[Option<Value>; 2]) {
    let Some(layout) = layout.as_object_mut() else { return };
    for (key, had) in ["border_width", "border_height"].iter().zip(size) {
        match had {
            Some(had) => drop(layout.insert(key.to_string(), had.clone())),
            None => drop(layout.shift_remove(*key)),
        }
    }
}

pub(super) fn change_layout(c: &Ctx, layout: &Value, change: impl FnOnce(&mut Value)) -> Result<()> {
    let mut layouts = c.json(LAYOUTS)?;
    let entry = layouts["layouts"]
        .as_array_mut()
        .and_then(|all| all.iter_mut().find(|l| l["id"] == layout["id"]))
        .ok_or_else(|| ForgeError::new("map_layout_unknown", layout["id"].to_string()))?;
    change(entry);
    write(c, LAYOUTS, (serde_json::to_string_pretty(&layouts)? + "\n").as_bytes())
}

/// Keeps what goes around a map the first time the person changes it.
fn keep_border(c: &Ctx, layout: &Value) -> Result<()> {
    let rel = border_rel(layout);
    let note = format!("{BORDERS}/{rel}.json");
    if border_note(c, layout)?.is_some() {
        return Ok(());
    }
    write(c, &format!("{BORDERS}/{rel}"), &c.read(&rel)?)?;
    let had = BorderNote {
        format: 1,
        primary_tileset: layout["primary_tileset"].clone(),
        secondary_tileset: layout["secondary_tileset"].clone(),
        border_width: layout.get("border_width").cloned(),
        border_height: layout.get("border_height").cloned(),
    };
    write(c, &note, (serde_json::to_string_pretty(&had)? + "\n").as_bytes())
}

/// A map has gone back to the game's graphics, and to what it had around with them. What was chosen after it left them
/// is nothing to go back to.
pub(super) fn border_with_map(c: &Ctx, layout: &Value) -> Result<()> {
    match border_note(c, layout)? {
        Some(note) if note.secondary_tileset.as_str().is_some_and(is_own) => forget_border(c, layout),
        _ => Ok(()),
    }
}

/// What a layout had around goes with the ones copied from it.
pub(super) fn border_copied(c: &Ctx, from: &Value, to: &Value) -> Result<()> {
    if border_note(c, from)?.is_none() {
        return Ok(());
    }
    ["", ".json"].iter().try_for_each(|end| {
        let rel = |layout| format!("{BORDERS}/{}{end}", border_rel(layout));
        write(c, &rel(to), &c.read(&rel(from))?)
    })
}

/// Forgets what a map had around: it has it again.
pub(super) fn forget_border(c: &Ctx, layout: &Value) -> Result<()> {
    let rel = format!("{BORDERS}/{}", border_rel(layout));
    for rel in [rel.clone(), rel + ".json"] {
        if fs::exists(c.path(&rel)) {
            fs::retire(c.path(&rel), b"").map_err(|e| ForgeError::new("map_write", format!("{rel}: {e}")))?;
        }
    }
    Ok(())
}

/// Leaves around a map what it had before the person chose. If its graphics are others now, its floor.
pub fn border_back(host: &Host, root: &str, map: &str) -> Result<()> {
    fs::together(host, root, || {
        let c = Ctx { host, root };
        let place = Place::of(&c, map)?;
        let layout = &place.layout;
        let rel = border_rel(layout);
        let kept = format!("{BORDERS}/{rel}");
        let note = border_note(&c, layout)?.ok_or_else(|| ForgeError::new("tiles_no_way_back", map.to_string()))?;
        let mut was = c.read(&kept)?;
        if note.primary_tileset != layout["primary_tileset"] || note.secondary_tileset != layout["secondary_tileset"] {
            let floor =
                if place.using() { bench(&c, map)?.floor } else { basic_floor(&c, &place, &Sets::load(&c, layout)?)? };
            was = bytes(&vec![floor; was.len() / 2]);
        }
        write(&c, &rel, &was)?;
        let size = [note.border_width, note.border_height];
        change_layout(&c, layout, |l| border_was(l, &size))?;
        if place.using() && !note.secondary_tileset.as_str().is_some_and(is_own) {
            // It is of the game's graphics: the map will have it again when it goes back to them.
            before_around(&c, layout, &c.read(&kept)?, size)?;
        }
        forget_border(&c, layout)?;
        if place.using() {
            // The squares only the border had are not needed any more.
            settle_engine(&c, &place.idx, place.primary(), place.wide)?;
        }
        Ok(())
    })
}

// ---------------------------------------------------------------- what the painter needs to know

/// A square with gaps: it is drawn on whatever ground there is.
#[derive(Debug, Clone, Serialize)]
pub struct Thing {
    pub id: u16,
    /// As its piece has it.
    #[serde(rename = "bloque")]
    pub block: u16,
    /// The ground its picture has under it.
    #[serde(rename = "suelo")]
    pub floor: u16,
    /// The player passes behind it.
    #[serde(rename = "detras")]
    pub behind: bool,
}

/// A ground with edges, to paint with it.
#[derive(Debug, Clone, Serialize)]
pub struct Edged {
    /// Its piece.
    pub id: String,
    #[serde(rename = "nombre")]
    pub name: String,
    /// The block of each of its parts.
    #[serde(rename = "partes")]
    pub parts: BTreeMap<String, u16>,
}

/// Squares that move at the same pace.
#[derive(Debug, Clone, Serialize)]
pub struct Moving {
    #[serde(rename = "fotogramas")]
    pub every: usize,
    #[serde(rename = "posturas")]
    pub poses: usize,
    pub ids: Vec<u16>,
    /// A row for each of them, with its poses side by side, without the ground of the ones that are over one.
    #[serde(rename = "imagen", serialize_with = "crate::picture::as_url")]
    pub png: Vec<u8>,
}

/// What the painter needs to know of the person's pieces besides their blocks.
#[derive(Debug, Clone, Serialize, Default)]
pub struct Told {
    #[serde(rename = "cosas")]
    pub things: Vec<Thing>,
    /// The things without their ground, see-through where it is seen: eight in a row, in the same order.
    #[serde(rename = "encima", serialize_with = "change::maybe_url")]
    pub over: Option<Vec<u8>>,
    /// The squares that stay under other things, with how one walks on them.
    #[serde(rename = "suelos")]
    pub grounds: Vec<u16>,
    /// Of them, the ones that are plain ground: what is seen past the edge of another.
    #[serde(rename = "llanos")]
    pub flat: Vec<u16>,
    /// Squares that are a thing on another ground: the square, what is under (a block) and what is over (a square).
    #[serde(rename = "mezclas")]
    pub mixes: Vec<[u16; 3]>,
    /// Squares nothing is on, not to offer them.
    #[serde(rename = "libres")]
    pub unused: Vec<u16>,
    #[serde(rename = "terrenos")]
    pub edged: Vec<Edged>,
    #[serde(rename = "mueven")]
    pub moving: Vec<Moving>,
}

/// The pieces a map can be painted with, and what the painter needs to know of them. A set whose images cannot be read
/// has its pieces all the same.
pub(crate) fn told(c: &Ctx, layout: &Value) -> (Vec<Piece>, Option<Told>) {
    let sym = |key: &str| layout[key].as_str().unwrap_or_default();
    if !is_own(sym("secondary_tileset")) {
        return (Vec::new(), None);
    }
    let known = || -> Result<Told> {
        let idx = map::index_tilesets(c)?;
        let mut family = Family::load(c, &idx, sym("primary_tileset"), layout["layout_version"] == "frlg")?;
        let s = family.find(sym("secondary_tileset")).ok_or_else(|| ForgeError::new("tiles_group_gone", ""))?;
        tell(&mut family, s)
    };
    (pieces(c, layout), known().ok())
}

fn tell(family: &mut Family, s: usize) -> Result<Told> {
    let mut out = Told::default();
    let here: BTreeSet<usize> = family.basic().into_iter().chain([s]).collect();
    let mut over: Vec<Vec<[u8; 4]>> = Vec::new();
    let mut moving: BTreeMap<(usize, usize), Vec<(u16, Vec<Vec<[u8; 4]>>)>> = BTreeMap::new();
    for of in here {
        let last = family.made(of).sheet.squares.len();
        let first = family.sets[of].seat.square;
        for number in (first..first + last).map(|n| n as u16) {
            let is = family.sets[of].is(number);
            if is == Is::Floor && number as usize != first {
                out.unused.push(number);
                continue;
            }
            if let Is::Mix(m) = is {
                let mix = family.sets[of].book.mixes[m];
                out.mixes.push([mix.square, mix.under, mix.over]);
            }
            let Is::Piece(p, cell) = is else { continue };
            let k = family.sets[of].book.pieces[p].clone();
            let poses = family.sets[of].art[p].cut.square(cell);
            let mut seen = poses.iter().map(|px| px.iter().map(|&c| rgba(c)).collect::<Vec<_>>());
            if poses.iter().any(|px| *px != poses[0]) {
                let every = moving.entry((k.every, poses.len())).or_default();
                every.push((number, seen.clone().collect()));
            }
            if family.has_gaps(of, p, cell) {
                over.extend(seen.next());
                let block = k.blocks[cell] as u16;
                out.things.push(Thing { id: number, block, floor: k.floor, behind: k.walk_at(cell) == 2 });
            }
            let block = k.blocks[cell] as u16;
            if family.stays_under(s, block) == Some(block) {
                out.grounds.push(block);
            }
            if family.is_ground(s, block) {
                out.flat.push(number);
            }
        }
        for k in family.sets[of].book.pieces.iter().filter(|k| k.terrain.is_some()) {
            let part = |(part, [x, y]): (&String, &[usize; 2])| {
                Some((part.clone(), u16::try_from(k.blocks[y * k.width + x]).ok()?))
            };
            let parts = k.terrain.iter().flatten().filter_map(part).collect();
            out.edged.push(Edged { id: k.image.clone(), name: k.name.clone(), parts });
        }
    }
    if !over.is_empty() {
        out.over = Some(sheet_of(&over, 8)?);
    }
    for ((every, poses), squares) in moving {
        let frames: Vec<Vec<[u8; 4]>> = squares.iter().flat_map(|(_, frames)| frames.clone()).collect();
        let ids = squares.iter().map(|(id, _)| *id).collect();
        out.moving.push(Moving { every, poses, ids, png: sheet_of(&frames, poses)? });
    }
    Ok(out)
}

fn rgba(c: Option<colours::Colour>) -> [u8; 4] {
    c.map_or([0; 4], |c| {
        let [r, g, b] = cover::shown(c);
        [r, g, b, 255]
    })
}

/// Squares of 16 × 16 in rows.
fn sheet_of(squares: &[Vec<[u8; 4]>], across: usize) -> Result<Vec<u8>> {
    let (w, h) = (across * 16, squares.len().div_ceil(across) * 16);
    let mut img = map::canvas(w, h, [0; 4]);
    for (n, px) in squares.iter().enumerate() {
        for (i, c) in px.iter().enumerate() {
            let o = ((n / across * 16 + i / 16) * w + n % across * 16 + i % 16) * 4;
            img[o..o + 4].copy_from_slice(c);
        }
    }
    map::encode_png(&img, w, h)
}
