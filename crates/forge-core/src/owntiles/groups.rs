//! The groups of the person's graphics: one for each kind of place they draw («the wood», «the town»).

use super::family::{books, read_book};
use super::*;

/// How the sets of a group with nothing of the game's are called.
const WHOLE: &str = "ForgeMio";
const BASIC: &str = "ForgeBase";

/// A group of the person's graphics.
#[derive(Debug, Clone, Serialize)]
pub struct Group {
    pub id: String,
    /// The name they gave to it. The first one of each kind of map has none.
    #[serde(rename = "titulo")]
    pub title: Option<String>,
    /// Nothing in it is of the game.
    #[serde(rename = "todo")]
    pub whole: bool,
    /// Pieces of its own, and the ones it has in common with others.
    #[serde(rename = "piezas")]
    pub pieces: usize,
    #[serde(rename = "comunes")]
    pub common: usize,
    /// The groups it has them in common with: their maps can be next to each other.
    #[serde(rename = "con")]
    pub with: Vec<String>,
    /// How full it is, in hundredths.
    #[serde(rename = "lleno")]
    pub full: u8,
    /// The maps that are drawn with it.
    #[serde(rename = "mapas")]
    pub maps: Vec<String>,
    /// The map it was asked for has it now.
    #[serde(rename = "puesto")]
    pub using: bool,
    /// The map it was asked for keeps the game's things it has: the group goes with the same ones.
    #[serde(rename = "conserva")]
    pub keeps: bool,
}

/// The groups there are. With a map, only the ones it can have, and the first one goes with what the map has now even
/// if it has not been made yet.
pub fn groups(host: &Host, root: &str, map: Option<&str>) -> Result<Vec<Group>> {
    let c = Ctx { host, root };
    let idx = map::index_tilesets(&c)?;
    let layouts = map::layouts(&c)?;
    let place = map.map(|m| Place::of(&c, m)).transpose()?;
    let frlg = crate::project::game_of(host, root) == crate::project::Game::Firered;
    let wide = place.as_ref().map_or(frlg, |p| p.wide);
    let all = books(&c)?;
    let maps = map::list(host, root)?;
    let mut out = Vec::new();
    for (tag, book) in all.iter().filter(|(_, book)| !book.basic) {
        let sym = format!("gTileset_{tag}");
        let first = |p: &&String| !is_own(p) && Names::of(&idx, p).tag == *tag;
        let Some(primary) = book.with.clone().or_else(|| idx.structs.keys().find(first).cloned()) else { continue };
        let is_wide = if book.format < 2 { primary.ends_with("Frlg") } else { book.wide };
        if is_wide != wide {
            continue;
        }
        let mine = |l: &&Value| l["secondary_tileset"] == sym.as_str();
        let ids: Vec<&str> = layouts.iter().filter(mine).filter_map(|l| l["id"].as_str()).collect();
        let whole = is_own(&primary);
        let common = if whole { read_book(&c, primary.trim_start_matches("gTileset_"))? } else { None };
        let with = all.iter().filter(|(t, b)| whole && t != tag && b.with.as_ref() == Some(&primary));
        let mut family = Family::load(&c, &idx, &primary, wide)?;
        let full = family.find(&sym).map_or(0, |s| family.full(s));
        out.push(Group {
            id: tag.clone(),
            title: book.title.clone(),
            whole,
            pieces: book.pieces.len(),
            common: common.map_or(0, |b| b.pieces.len()),
            with: with.map(|(t, _)| t.clone()).collect(),
            full,
            maps: maps.iter().filter(|m| ids.contains(&m.layout.as_str())).map(|m| m.name.clone()).collect(),
            using: place.as_ref().is_some_and(|p| p.secondary() == sym),
            keeps: place.as_ref().is_some_and(|p| p.primary() == primary),
        });
    }
    if let Some(p) = place.filter(|p| !is_own(p.primary()) && !out.iter().any(|g| g.id == p.names.tag)) {
        out.push(Group {
            id: p.names.tag.clone(),
            title: None,
            whole: false,
            pieces: 0,
            common: 0,
            with: Vec::new(),
            full: 0,
            maps: Vec::new(),
            using: false,
            keeps: true,
        });
    }
    // The ones that go with what the map has, before.
    out.sort_by_key(|g| (!g.using, !g.keeps, g.title.is_some(), g.id.clone()));
    Ok(out)
}

/// Makes a group with nothing in it. `map`: one of the kind it is for; it does not change. `whole`: with nothing of
/// the game's. `with`: a group it has a part in common with, so that their maps can be next to each other.
pub fn create(
    host: &Host,
    root: &str,
    map: Option<&str>,
    title: &str,
    whole: bool,
    with: Option<&str>,
) -> Result<String> {
    fs::together(host, root, || {
        let c = Ctx { host, root };
        let title = said(title)?;
        let all = books(&c)?;
        if all.iter().any(|(_, b)| !b.basic && b.title.as_ref() == Some(&title)) {
            return Err(ForgeError::new("tiles_group_twice", title));
        }
        let taken = |tag: &str| {
            all.iter().any(|(t, _)| t == tag) || fs::exists(c.path(&format!("{KEPT}/{tag}"))) || {
                let idx = map::index_tilesets(&c);
                idx.is_ok_and(|idx| idx.structs.contains_key(&format!("gTileset_{tag}")))
            }
        };
        let place = map.map(|m| Place::of(&c, m)).transpose()?;
        let mut book = Book { format: FORMAT, title: Some(title), ..Book::default() };
        let save = |tag: &str, book: &Book| {
            write(&c, &family::book_rel(tag), (serde_json::to_string_pretty(book)? + "\n").as_bytes())
        };
        let tag;
        if let Some(other) = with {
            let of = read_book(&c, other)?.filter(|b| b.with.as_deref().is_some_and(is_own));
            let of = of.ok_or_else(|| ForgeError::new("tiles_no_common", other.to_string()))?;
            (book.with, book.wide) = (of.with, of.wide);
        } else if whole {
            let frlg = crate::project::game_of(host, root) == crate::project::Game::Firered;
            book.wide = place.as_ref().map_or(frlg, |p| p.wide);
            let n = (1..).find(|n| !taken(&format!("{BASIC}{n}"))).unwrap_or(1);
            let dir = Some(basic_dir(n));
            save(
                &format!("{BASIC}{n}"),
                &Book { format: FORMAT, dir, basic: true, wide: book.wide, floor: BLANK, ..Book::default() },
            )?;
            book.with = Some(format!("gTileset_{BASIC}{n}"));
        } else {
            let place = place.ok_or_else(|| ForgeError::new("tiles_group_map", ""))?;
            if is_own(place.primary()) {
                // What the map has now is nothing of the game's: neither will the new one have.
                (book.with, book.wide) = (Some(place.primary().to_string()), place.wide);
            } else {
                let sets = Sets::load(&c, &place.layout)?;
                book.floor = basic_floor(&c, &place, &sets)?;
                (book.with, book.wide) = (Some(place.primary().to_string()), place.wide);
                let base = place.names;
                // The first one keeps the name it has always had.
                let n = (1..).find(|&n| !taken(&numbered(&base.tag, n))).unwrap_or(1);
                tag = numbered(&base.tag, n);
                book.dir = Some(if n == 1 { base.dir } else { format!("{}_{n}", base.dir) });
                save(&tag, &book)?;
                return Ok(tag);
            }
        }
        let n = (1..).find(|n| !taken(&format!("{WHOLE}{n}"))).unwrap_or(1);
        (book.dir, book.floor) = (Some(format!("data/tilesets/secondary/forge_mio_{n}")), BLANK);
        tag = format!("{WHOLE}{n}");
        save(&tag, &book)?;
        Ok(tag)
    })
}

fn basic_dir(n: usize) -> String {
    format!("data/tilesets/primary/forge_base_{n}")
}

/// Takes away the files of a basic set that was taken away without them.
pub(super) fn forgotten(c: &Ctx, tag: &str) -> Result<()> {
    match tag.strip_prefix(BASIC).and_then(|n| n.parse().ok()) {
        Some(n) if read_book(c, tag)?.is_none() => engine::retire(c, &basic_dir(n), &[]),
        _ => Ok(()),
    }
}

fn numbered(tag: &str, n: usize) -> String {
    if n == 1 {
        tag.to_string()
    } else {
        format!("{tag}{n}")
    }
}

pub fn rename(host: &Host, root: &str, group: &str, title: &str) -> Result<()> {
    fs::together(host, root, || {
        let c = Ctx { host, root };
        let mut book = read_book(&c, group)?.ok_or_else(|| ForgeError::new("tiles_group_gone", group.to_string()))?;
        let title = said(title)?;
        if books(&c)?.iter().any(|(t, b)| t != group && !b.basic && b.title.as_ref() == Some(&title)) {
            return Err(ForgeError::new("tiles_group_twice", title));
        }
        book.title = Some(title);
        write(&c, &family::book_rel(group), (serde_json::to_string_pretty(&book)? + "\n").as_bytes())
    })
}

/// Takes away a group no map has. The images the person gave stay in the project.
pub fn remove(host: &Host, root: &str, group: &str) -> Result<()> {
    fs::together(host, root, || {
        let c = Ctx { host, root };
        mend(&c)?;
        let gone = || ForgeError::new("tiles_group_gone", group.to_string());
        let book = read_book(&c, group)?.filter(|b| !b.basic).ok_or_else(gone)?;
        let sym = format!("gTileset_{group}");
        let layouts = map::layouts(&c)?;
        let used = |key: &str, sym: &str| match layouts.iter().find(|l| l[key] == sym) {
            Some(l) => Err(ForgeError::new("tiles_group_used", l["name"].as_str().unwrap_or_default())),
            None => Ok(()),
        };
        used("secondary_tileset", &sym)?;
        let mut tags = vec![group.to_string()];
        // What it had in common goes with the last one that had it.
        if let Some(basic) = book.with.as_deref().filter(|w| is_own(w)) {
            if !books(&c)?.iter().any(|(t, b)| t != group && b.with.as_deref() == Some(basic)) {
                used("primary_tileset", basic)?;
                tags.push(basic.trim_start_matches("gTileset_").to_string());
            }
        }
        engine::sync(&c, None)?;
        for tag in tags {
            let rel = family::book_rel(&tag);
            fs::retire(c.path(&rel), b"").map_err(|e| ForgeError::new("map_write", format!("{rel}: {e}")))?;
        }
        Ok(())
    })
}
