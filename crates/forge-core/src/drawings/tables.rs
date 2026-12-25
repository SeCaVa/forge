//! Reading the lists the engine keeps its drawings in, once its settings have been looked at (see [`crate::cpre`]).

use super::Step;
use crate::cpre::{args, closes, is_word, Defs};

/// `… NAME[] = value;` and `… NAME = value;`: what each name is given, in order.
pub(crate) fn given(text: &str) -> Vec<(&str, &str)> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find(['=', ';']) {
        let (before, after) = (&rest[..at], rest[at + 1..].trim_start());
        if rest.as_bytes()[at] == b';' {
            rest = after;
            continue;
        }
        let name = before.split('[').next().unwrap_or_default().trim_end();
        let name = &name[name.rfind(|c| !is_word(c)).map_or(0, |n| n + 1)..];
        let end = if after.starts_with('{') { closes(after) } else { after.find(';') }.unwrap_or(after.len());
        out.push((name, after[..end].trim()));
        rest = &after[end..];
    }
    out
}

/// What is between the braces, thing by thing.
pub(crate) fn inside(value: &str) -> Vec<&str> {
    args(value.trim().strip_prefix('{').and_then(|v| v.strip_suffix('}')).unwrap_or_default())
}

/// `[KEY] = value` or `.key = value`.
pub(crate) fn keyed(entry: &str) -> Option<(&str, &str)> {
    let (key, value) = entry.split_once('=')?;
    let key = key.trim();
    Some((key.strip_prefix('.').or_else(|| key.strip_prefix('[')?.strip_suffix(']'))?.trim(), value.trim()))
}

/// What is said between quotes, in order.
pub(crate) fn quotes(text: &str) -> impl Iterator<Item = &str> {
    text.split('"').skip(1).step_by(2)
}

/// The picture or the list of colours a built file comes from.
pub(crate) fn source(file: &str) -> String {
    let start = file.rfind('/').map_or(0, |n| n + 1);
    match file[start..].find('.').map(|dot| file.split_at(start + dot)) {
        Some((name, end)) if end.starts_with(".4bpp") => format!("{name}.png"),
        Some((name, end)) if end.starts_with(".gbapal") => format!("{name}.pal"),
        _ => file.to_string(),
    }
}

/// `sAnim_X[] = { ANIMCMD_FRAME(3, 8), ANIMCMD_FRAME(0, 8, .hFlip = TRUE), ANIMCMD_JUMP(0) }`
pub(crate) fn steps(defs: &Defs, value: &str) -> Vec<Step> {
    // One after another, with commas between them or without.
    let one = |cmd: &str| {
        let said = cmd.strip_prefix("ANIMCMD_FRAME")?.trim_start();
        let of = args(&said[1..closes(said)? - 1]);
        let number = |i: usize| defs.number(of.get(i)?);
        Some(Step {
            pose: number(0)?.try_into().ok()?,
            // The game shows sixty of them a second.
            ms: (number(1)?.clamp(1, 120) * 1000 / 60) as u32,
            flip: of.iter().any(|a| keyed(a).is_some_and(|(k, v)| k == "hFlip" && defs.number(v) == Some(1))),
        })
    };
    value.match_indices("ANIMCMD_FRAME").filter_map(|(at, _)| one(&value[at..])).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_each_name_is_given() {
        let text = "extern const u8 gOther[];\nconst u32 gPic_A[] = MADE(\"a/b.4bpp.lz\", \"x\");\nstatic const struct T sAnim_A[2] =\n{\n    ANIMCMD_FRAME(3, 6),\n    ANIMCMD_FRAME(0, 1 + 5, .hFlip = TRUE),\n    ANIMCMD_JUMP(0),\n};\nconst struct I gInfo = {\n    .width = 16,\n    [KEY] = &gPic_A,\n};\n";
        let all = given(text);
        assert_eq!(all.iter().map(|(name, _)| *name).collect::<Vec<_>>(), ["gPic_A", "sAnim_A", "gInfo"]);
        assert_eq!(quotes(all[0].1).map(source).collect::<Vec<_>>(), ["a/b.png", "x"]);
        assert_eq!(source("graphics/x.y/c.gbapal"), "graphics/x.y/c.pal");
        let step = |pose, flip| Step { pose, flip, ms: 100 };
        assert_eq!(steps(&Defs::default(), all[1].1), [step(3, false), step(0, true)]);
        let rows: Vec<_> = inside(all[2].1).into_iter().filter_map(keyed).collect();
        assert_eq!(rows, [("width", "16"), ("KEY", "&gPic_A")]);
    }
}
