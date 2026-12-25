//! Pictures of overworld sprites (people, Pokémon...) for the NPC picker and
//! the map, read from the project's own graphics. Nothing is stored by Forge.

use crate::error::{ForgeError, Result};
use crate::fsx as fs;
use crate::gamedata::read_text;
use crate::host::Host;
use std::collections::HashMap;

const DIR: &str = "src/data/object_events";
const MOVEMENT: &str = "src/event_object_movement.c";

/// Source text the lookups need, read once, and where each name is written in it. Finding a sprite takes
/// five names; looking each one up through a megabyte of text, for every sprite of the game, took half a second.
pub struct Sources {
    objects: String,
    movement: String,
    /// `[NAME]` in `objects` → right after it.
    entries: HashMap<String, usize>,
    /// `NAME = {` → right after it.
    structs: HashMap<String, usize>,
    /// `NAME[] = {` → right after it.
    tables: HashMap<String, usize>,
    /// `NAME[] = ` → right after it.
    files: HashMap<String, usize>,
    /// `NAME}` in `movement` → where the name starts, or the comma before it when it is written `, NAME}`.
    tags: HashMap<String, usize>,
}

fn is_name(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// Where each name followed by `mark` is first written in `text`: the name → (where it starts, where the mark ends).
fn first_places(text: &str, mark: &str) -> HashMap<String, (usize, usize)> {
    let bytes = text.as_bytes();
    let mut out = HashMap::new();
    for (at, _) in text.match_indices(mark) {
        let start = (0..at).rev().take_while(|&i| is_name(bytes[i])).last().unwrap_or(at);
        if start < at {
            out.entry(text[start..at].to_string()).or_insert((start, at + mark.len()));
        }
    }
    out
}

/// The last place up to `i` where `text` can be cut.
fn floor(text: &str, i: usize) -> usize {
    let i = i.min(text.len());
    (0..=i).rev().find(|&e| text.is_char_boundary(e)).unwrap_or(0)
}

impl Sources {
    fn index(objects: String, movement: String) -> Sources {
        let ends = |mark: &str| first_places(&objects, mark).into_iter().map(|(k, (_, end))| (k, end)).collect();
        let (structs, tables, files) = (ends(" = {"), ends("[] = {"), ends("[] = "));
        // `[NAME]`: the name must fill the brackets.
        let mut entries = HashMap::new();
        let bytes = objects.as_bytes();
        for (at, _) in objects.match_indices(']') {
            let start = (0..at).rev().take_while(|&i| is_name(bytes[i])).last().unwrap_or(at);
            if start < at && start > 0 && bytes[start - 1] == b'[' {
                entries.entry(objects[start..at].to_string()).or_insert(at + 1);
            }
        }
        // `, NAME}` where there is one, and otherwise the name wherever a brace closes after it (the table
        // pads its names with spaces).
        let mut tags: HashMap<String, usize> = HashMap::new();
        let mut plain: HashMap<String, usize> = HashMap::new();
        let moves = movement.as_bytes();
        for (at, _) in movement.match_indices('}') {
            let start = (0..at).rev().take_while(|&i| is_name(moves[i])).last().unwrap_or(at);
            if start == at {
                continue;
            }
            let name = &movement[start..at];
            if movement[..start].ends_with(", ") {
                tags.entry(name.to_string()).or_insert(start - 2);
            } else {
                plain.entry(name.to_string()).or_insert(start);
            }
        }
        for (name, start) in plain {
            tags.entry(name).or_insert(start);
        }
        Sources { objects, movement, entries, structs, tables, files, tags }
    }
}

impl Sources {
    pub fn load(host: &Host, root: &str) -> Result<Sources> {
        let mut objects = String::new();
        let dir = host.host_path(&format!("{}/{DIR}", root.trim_end_matches('/')));
        let headers: Vec<String> = fs::names(&dir)
            .map_err(|e| ForgeError::new("game_data_missing", format!("object_events: {e}")))?
            .iter()
            .filter(|name| name.ends_with(".h"))
            .map(|name| format!("{DIR}/{name}"))
            .collect();
        let _kept = fs::warm(host, root, &headers.iter().map(String::as_str).chain([MOVEMENT]).collect::<Vec<_>>());
        for rel in &headers {
            objects.push_str(&read_text(host, root, rel).unwrap_or_default());
            objects.push('\n');
        }
        let movement = read_text(host, root, MOVEMENT).unwrap_or_default();
        Ok(Sources::index(objects, movement))
    }
}

/// Text right after the first `needle`, up to `limit` bytes.
fn after<'a>(text: &'a str, needle: &str, limit: usize) -> Option<&'a str> {
    let i = text.find(needle)? + needle.len();
    let end = (i + limit).min(text.len());
    let end = (0..=end - i).rev().map(|n| i + n).find(|&e| text.is_char_boundary(e)).unwrap_or(i);
    Some(&text[i..end])
}

fn ident(s: &str, prefix: &str) -> Option<String> {
    let i = s.find(prefix)?;
    Some(s[i..].chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect())
}

fn field(block: &str, name: &str) -> Option<String> {
    let rest = after(block, &format!(".{name} = "), 120)?;
    Some(rest.split([',', '\n']).next()?.trim().to_string())
}

/// First quoted path in `s`, with the extension swapped for `ext`.
fn source_path(s: &str, ext: &str) -> Option<String> {
    let start = s.find('"')? + 1;
    let len = s[start..].find('"')?;
    let p = &s[start..start + len];
    Some(match p.rfind('.') {
        Some(dot) => format!("{}{ext}", &p[..dot]),
        None => p.to_string(),
    })
}

struct Located {
    png: String,
    pal: Option<String>,
    width: usize,
    height: usize,
}

fn locate(src: &Sources, gfx: &str) -> Option<Located> {
    let objects = src.objects.as_str();
    let from = |place: &HashMap<String, usize>, name: &str, limit: usize| -> Option<&str> {
        let i = *place.get(name)?;
        Some(&objects[i..floor(objects, i + limit)])
    };
    let info = ident(from(&src.entries, gfx, 200)?, "gObjectEventGraphicsInfo_")?;
    let block = from(&src.structs, &info, 1200)?;
    let block = &block[..block.find("};").unwrap_or(block.len())];
    let width = field(block, "width")?.parse().ok()?;
    let height = field(block, "height")?.parse().ok()?;
    let table = field(block, "images")?;
    let pic = ident(from(&src.tables, &table, 300)?, "gObjectEventPic_")?;
    let png = source_path(from(&src.files, &pic, 300)?, ".png")?;
    let pal = field(block, "paletteTag").and_then(|tag| {
        let line_end = *src.tags.get(&tag)?;
        let line_start = src.movement[..line_end].rfind('{')?;
        let sym = ident(&src.movement[line_start..line_end], "gObjectEventPal_")?;
        source_path(from(&src.files, &sym, 300)?, ".pal")
    });
    Some(Located { png, pal, width, height })
}

fn jasc(text: &str) -> Option<Vec<[u8; 3]>> {
    let mut lines = text.lines();
    (lines.next()?.trim() == "JASC-PAL").then_some(())?;
    lines.next();
    let n: usize = lines.next()?.trim().parse().ok()?;
    let mut out = Vec::new();
    for l in lines.take(n) {
        let v: Vec<u8> = l.split_whitespace().filter_map(|x| x.parse().ok()).collect();
        if v.len() >= 3 {
            out.push([v[0], v[1], v[2]]);
        }
    }
    Some(out)
}

/// First frame of the sprite as an RGBA PNG (colour 0 transparent).
pub fn picture(host: &Host, root: &str, src: &Sources, gfx: &str) -> Result<Vec<u8>> {
    let loc = locate(src, gfx).ok_or_else(|| ForgeError::new("sprite_unknown", gfx.to_string()))?;
    draw(host, root, gfx, loc)
}

fn draw(host: &Host, root: &str, gfx: &str, loc: Located) -> Result<Vec<u8>> {
    let missing = || ForgeError::new("sprite_unknown", gfx.to_string());
    let path = |rel: &str| host.file(root, rel);
    let file = fs::read(path(&loc.png)).map_err(|_| missing())?;
    let mut decoder = png::Decoder::new(std::io::Cursor::new(file));
    decoder.set_transformations(png::Transformations::IDENTITY);
    let mut reader = decoder.read_info().map_err(|e| ForgeError::new("sprite_unknown", format!("{gfx}: {e}")))?;
    let info = reader.info().clone();
    let mut buf = vec![0; reader.output_buffer_size().unwrap_or(0)];
    let frame = reader.next_frame(&mut buf).map_err(|e| ForgeError::new("sprite_unknown", format!("{gfx}: {e}")))?;
    if info.color_type != png::ColorType::Indexed {
        return Err(ForgeError::new("sprite_unknown", format!("{gfx}: no indexado")));
    }
    let own: Vec<[u8; 3]> =
        info.palette.as_deref().unwrap_or(&[]).chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect();
    let palette = loc
        .pal
        .and_then(|p| fs::read_to_string(path(&p)).ok())
        .and_then(|t| jasc(&t))
        .filter(|p| p.len() >= 16)
        .unwrap_or(own);
    let bits = info.bit_depth as usize;
    let index = |x: usize, y: usize| -> usize {
        let row = &buf[y * frame.line_size..];
        match bits {
            8 => row[x] as usize,
            4 => ((row[x / 2] >> if x % 2 == 0 { 4 } else { 0 }) & 0xF) as usize,
            2 => ((row[x / 4] >> (6 - 2 * (x % 4))) & 3) as usize,
            _ => ((row[x / 8] >> (7 - x % 8)) & 1) as usize,
        }
    };
    let (w, h) = (loc.width.min(frame.width as usize), loc.height.min(frame.height as usize));
    let mut rgba = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            let i = index(x, y);
            let c = palette.get(i).copied().unwrap_or([255, 0, 255]);
            rgba.extend_from_slice(&[c[0], c[1], c[2], if i == 0 { 0 } else { 255 }]);
        }
    }
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, w as u32, h as u32);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let err = |e: png::EncodingError| ForgeError::new("sprite_unknown", e.to_string());
        enc.write_header().map_err(err)?.write_image_data(&rgba).map_err(err)?;
    }
    Ok(out)
}

/// Pictures for many sprites; the ones that cannot be found are left out.
pub fn pictures(host: &Host, root: &str, ids: &[String]) -> Result<HashMap<String, Vec<u8>>> {
    let src = Sources::load(host, root)?;
    let found: Vec<(&String, Located)> = ids.iter().filter_map(|id| Some((id, locate(&src, id)?))).collect();
    // Hundreds of small images and their colours: all of them in one go.
    let files: Vec<&str> = found.iter().flat_map(|(_, l)| [Some(l.png.as_str()), l.pal.as_deref()]).flatten().collect();
    let _kept = fs::warm(host, root, &files);
    Ok(found.into_iter().filter_map(|(id, loc)| draw(host, root, id, loc).ok().map(|p| (id.clone(), p))).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_a_sprite_through_its_names() {
        let objects = r#"
const u32 gObjectEventPic_Ana[] = INCBIN_U32("graphics/object_events/pics/people/ana.4bpp");
const u16 gObjectEventPal_Ana[] = INCBIN_U16("graphics/object_events/palettes/ana.gbapal");
const u16 gObjectEventPal_Eva[] = INCBIN_U16("graphics/object_events/palettes/eva.gbapal");
static const struct SpriteFrameImage sPicTable_Ana[] = {
    overworld_frame(gObjectEventPic_Ana, 2, 4, 0),
};
const struct ObjectEventGraphicsInfo gObjectEventGraphicsInfo_Ana = {
    .tileTag = TAG_NONE,
    .paletteTag = OBJ_EVENT_PAL_TAG_ANA,
    .width = 16,
    .height = 32,
    .images = sPicTable_Ana,
};
const struct ObjectEventGraphicsInfo gObjectEventGraphicsInfo_Eva = {
    .paletteTag = OBJ_EVENT_PAL_TAG_EVA,
    .width = 32,
    .height = 32,
    .images = sPicTable_Ana,
};
const struct ObjectEventGraphicsInfo *const gObjectEventGraphicsInfoPointers[] = {
    [OBJ_EVENT_GFX_ANA] = &gObjectEventGraphicsInfo_Ana,
    [OBJ_EVENT_GFX_EVA] = &gObjectEventGraphicsInfo_Eva,
    [OBJ_EVENT_GFX_LUIS] = &gObjectEventGraphicsInfo_Luis,
};
"#;
        // The game's table pads the names of some rows with spaces.
        let movement = "static const struct SpritePalette sPalettes[] = {\n    {gObjectEventPal_Ana, OBJ_EVENT_PAL_TAG_ANA},\n    {gObjectEventPal_Eva,   OBJ_EVENT_PAL_TAG_EVA  },\n    {gObjectEventPal_Eva,   OBJ_EVENT_PAL_TAG_EVA},\n};\n";
        let src = Sources::index(objects.into(), movement.into());
        let seen = |gfx: &str| locate(&src, gfx).map(|l| (l.png, l.pal, l.width, l.height));
        let pics = "graphics/object_events/pics/people";
        let pals = "graphics/object_events/palettes";
        assert_eq!(
            seen("OBJ_EVENT_GFX_ANA"),
            Some((format!("{pics}/ana.png"), Some(format!("{pals}/ana.pal")), 16, 32))
        );
        // another sprite drawn from the same pictures with its own colours
        assert_eq!(
            seen("OBJ_EVENT_GFX_EVA"),
            Some((format!("{pics}/ana.png"), Some(format!("{pals}/eva.pal")), 32, 32))
        );
        // named in the list, but nothing more is said of it; and not named at all
        assert_eq!(seen("OBJ_EVENT_GFX_LUIS"), None);
        assert_eq!(seen("OBJ_EVENT_GFX_NADIE"), None);
        assert_eq!(seen("GFX_ANA"), None);
    }

    #[test]
    fn real_sprites() {
        let Ok(root) = std::env::var("FORGE_TEST_DECOMP") else { return };
        let host = Host::Native;
        let data = crate::gamedata::load(&host, &root).unwrap();
        let ids: Vec<String> = data.sprites.iter().map(|c| c.id.clone()).collect();
        let pics = pictures(&host, &root, &ids).unwrap();
        assert!(pics.contains_key("OBJ_EVENT_GFX_BOY_1"));
        assert!(pics.len() * 10 > ids.len() * 8, "{} de {}", pics.len(), ids.len());
        if let Ok(out) = std::env::var("FORGE_TEST_OUT") {
            fs::write(format!("{out}/boy_1.png"), &pics["OBJ_EVENT_GFX_BOY_1"]).unwrap();
        }
    }
}
