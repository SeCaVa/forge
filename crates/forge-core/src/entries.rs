//! The tables of the engine with an entry for each thing (`[MOVE_POUND] = { … }`), for the ones the person can change
//! and add to: the moves and the items.
//!
//! What the person changes of an entry of the engine is said again after the table, field by field, in a file of
//! Forge's own that the table brings in: the entry itself is never touched, so it does not matter how the engine
//! writes it nor what it depends on.

use crate::cpre::{closes, is_word, Defs};
use crate::error::Result;
use crate::fsx as fs;
use crate::gamedata::read_text;
use crate::host::Host;
use crate::page::Page;
use crate::pokemon::{parts, said, Part};

/// One thing of the table, with what the engine says of it once its settings have been looked at.
#[derive(Debug, Clone)]
pub(crate) struct Row {
    pub id: String,
    pub says: Vec<Part>,
}

impl Row {
    pub(crate) fn value(&self, field: &str) -> &str {
        self.says.iter().find(|p| p.name == field).map_or("", |p| p.value())
    }
}

pub(crate) struct Table {
    pub defs: Defs,
    pub rows: Vec<Row>,
}

impl Table {
    /// Reads the entries of `rel` whose key begins with `prefix`, with the engine's `settings`. The rules of the
    /// project change some of them after this is read to write the game: what is like an entry would be one thing the
    /// first time and another the next one.
    pub(crate) fn read(host: &Host, root: &str, rel: &str, prefix: &str, settings: &[&str]) -> Result<Table> {
        let _kept = fs::warm(host, root, &settings.iter().chain([&rel]).collect::<Vec<_>>());
        let mut defs = Defs::default();
        for rel in settings {
            defs.read(&crate::rules::as_it_came(&read_text(host, root, rel)?));
        }
        let text = defs.read(&read_text(host, root, rel)?);
        Ok(Table { rows: rows(&text, prefix), defs })
    }

    pub(crate) fn row(&self, id: &str) -> Option<&Row> {
        self.rows.iter().find(|r| r.id == id)
    }

    pub(crate) fn number(&self, row: &Row, field: &str) -> Option<i64> {
        self.defs.number(row.value(field))
    }

    /// The one of several words the game has: `B_X >= GEN_2 ? TYPE_BUG : TYPE_NORMAL`.
    pub(crate) fn word(&self, row: &Row, field: &str) -> String {
        self.defs.chosen(row.value(field)).to_string()
    }

    /// What a field says in the letters of the game.
    pub(crate) fn told(&self, row: &Row, field: &str) -> String {
        // What is said with a name of the file's own (`BINDING_TURNS`) goes with the rest of the text.
        said(&self.defs.expand(row.value(field))).replace("{POKEBLOCK}", "POKéBLOCK").replace("{PKMN}", "PKMN")
    }
}

fn rows(text: &str, prefix: &str) -> Vec<Row> {
    let mut out = Vec::new();
    let mut rest = text;
    let mark = format!("[{prefix}");
    while let Some(at) = rest.find(&mark) {
        rest = &rest[at + 1..];
        let Some((id, after)) = rest.split_once(']') else { break };
        let Some(value) = after.trim_start().strip_prefix('=').map(str::trim_start) else { continue };
        let Some(end) = value.starts_with('{').then(|| closes(value)).flatten() else { continue };
        if id.chars().all(is_word) {
            out.push(Row { id: id.to_string(), says: parts(&value[1..end - 1]) });
        }
        rest = &value[end..];
    }
    out
}

/// The names of the person's things by their number, with a gap where one was taken away: what comes after it keeps
/// the number the saved games know it by.
pub(crate) fn numbered<'a>(own: impl Iterator<Item = (usize, &'a str)>, prefix: &str) -> Vec<String> {
    let mut names: Vec<Option<String>> = Vec::new();
    for (slot, id) in own {
        if names.len() <= slot {
            names.resize(slot + 1, None);
        }
        names[slot] = Some(format!("{prefix}FORGE_{id}"));
    }
    let gap = |n: usize| format!("{prefix}FORGE__LIBRE_{n}");
    names.into_iter().enumerate().map(|(n, name)| name.unwrap_or_else(|| gap(n))).collect()
}

/// Has the table that starts with the line `first` bring in Forge's file at its end. What it says again is meant to be
/// said twice.
pub(crate) fn bring_in(page: &mut Page, first: &str, before: Option<&str>, table: &str) -> Result<()> {
    let include = |rel: &str| format!("#include \"{}\"", rel.rsplit_once('/').map_or(rel, |(_, name)| name));
    let start = page.find(0, |l| l.starts_with(first))?;
    let end = page.find(start, |l| l == "};")?;
    page.put(end + 1, &["#pragma GCC diagnostic pop".to_string()]);
    page.put(end, &[include(table)]);
    let quiet = ["#pragma GCC diagnostic push", "#pragma GCC diagnostic ignored \"-Woverride-init\""];
    let lines: Vec<String> = before.map(include).into_iter().chain(quiet.map(String::from)).collect();
    page.put(start, &lines);
    Ok(())
}

/// The lines that say an entry again: whole, for one of the person's, or some of its fields, for one of the engine's.
pub(crate) fn whole(id: &str, says: &[Part]) -> String {
    let lines: String = says
        .iter()
        .map(|p| format!("        {}{}\n", p.text, if p.text.starts_with('.') { "," } else { "" }))
        .collect();
    format!("    [{id}] =\n    {{\n{lines}    }},\n\n")
}

pub(crate) fn again(id: &str, says: &[Part]) -> String {
    says.iter().map(|p| format!("    [{id}]{},\n", p.text)).collect()
}

/// The entry of `base` with some of its fields changed for others.
pub(crate) fn with(base: &Row, new: Vec<Part>) -> Vec<Part> {
    let kept = base.says.iter().filter(|p| !new.iter().any(|n| n.name == p.name)).cloned();
    let mut out = new.clone();
    out.extend(kept);
    out
}

/// A text of several lines for the engine, that takes it as it is written.
pub(crate) fn text_of(lines: &[String]) -> String {
    let lines: Vec<String> =
        lines.iter().map(|l| format!("            \"{}", crate::scene::escape(l))).collect::<Vec<_>>();
    format!("COMPOUND_STRING(\n{}\")", lines.join("\\n\"\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_table_is_read_and_said_again() {
        let text = "const struct A gA[] =\n{\n    [MOVE_A] =\n    {\n        .name = COMPOUND_STRING(\"One\"),\n        .description = COMPOUND_STRING(\n            \"first\\n\"\n            \"second\"),\n        .power = 40,\n        .more = { .deep = { 1, 2 } },\n    },\n\n    [MOVE_B] = MACRO(1),\n    [MOVE_C] =\n    {\n        .power = 0,\n    },\n};\n";
        let rows = rows(text, "MOVE_");
        assert_eq!(rows.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(), ["MOVE_A", "MOVE_C"]);
        assert_eq!(said(rows[0].value("description")), "first second");
        assert_eq!(rows[0].value("more"), "{ .deep = { 1, 2 } }");
        let new = with(&rows[0], vec![Part::field("power", 60)]);
        assert_eq!(new.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["power", "name", "description", "more"]);
        assert!(whole("MOVE_X", &new).starts_with("    [MOVE_X] =\n    {\n        .power = 60,\n        .name = "));
        assert_eq!(again("MOVE_A", &new[..1]), "    [MOVE_A].power = 60,\n");

        const START: &str = "// SeCaVa Forge >>> prueba";
        let mut page = Page::new("a.h", text, START, "bad");
        bring_in(&mut page, "const struct A gA[]", None, "src/data/forge_a.h").unwrap();
        let now = page.text();
        assert!(now.contains("#include \"forge_a.h\"\n// SeCaVa Forge <<<\n};\n"), "{now}");
        assert_eq!(crate::page::without(&now, START), text);
    }

    #[test]
    fn a_gap_keeps_the_numbers_of_the_rest() {
        let own = [(2, "C"), (0, "A")];
        assert_eq!(numbered(own.into_iter(), "X_"), ["X_FORGE_A", "X_FORGE__LIBRE_1", "X_FORGE_C"]);
        assert!(numbered(std::iter::empty(), "X_").is_empty());
    }
}
