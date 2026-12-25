//! Just enough of C's preprocessor to read the engine's tables the way its compiler does.
//!
//! What a Pokémon is like depends on the engine's settings (`P_UPDATED_STATS >= GEN_6 ? 65 : 60`, `#if
//! P_GBA_STYLE_SPECIES_GFX`…): Forge shows and copies the value the game will have, not both.

use std::collections::HashMap;

/// How deep one name may lead to another.
const DEPTH: usize = 16;

/// The names defined so far, with what each stands for, and the ones that take arguments.
#[derive(Debug, Clone)]
pub(crate) struct Defs(HashMap<String, String>, HashMap<String, Macro>);

/// What `#define ONE(a, b) a + b` makes of its arguments.
#[derive(Debug, Clone)]
struct Macro {
    takes: Vec<String>,
    gives: String,
}

impl Default for Defs {
    fn default() -> Self {
        Defs([("TRUE", "1"), ("FALSE", "0")].map(|(k, v)| (k.to_string(), v.to_string())).into(), HashMap::new())
    }
}

pub(crate) fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// The text without its comments. What is between quotes stays, and so does every line in its place.
pub(crate) fn plain(text: &str) -> String {
    let b = text.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match (b[i], b.get(i + 1)) {
            (q @ (b'"' | b'\''), _) => {
                let start = i;
                i += 1;
                while i < b.len() && b[i] != q && b[i] != b'\n' {
                    i += if b[i] == b'\\' { 2 } else { 1 };
                }
                i = (i + 1).min(b.len());
                // A quote nobody closes ends with its line.
                if b.get(i - 1) == Some(&b'\n') && b[i - 1] != q {
                    i -= 1;
                }
                out.extend(&b[start..i]);
            }
            (b'/', Some(b'/')) => {
                while i < b.len() && b[i] != b'\n' {
                    i += 1;
                }
            }
            (b'/', Some(b'*')) => {
                out.push(b' ');
                i += 2;
                while i < b.len() && !(b[i] == b'*' && b.get(i + 1) == Some(&b'/')) {
                    if b[i] == b'\n' {
                        out.push(b'\n');
                    }
                    i += 1;
                }
                i = (i + 2).min(b.len());
            }
            (c, _) => {
                out.push(c);
                i += 1;
            }
        }
    }
    // Only whole comments went, and they begin and end with a letter of ASCII.
    String::from_utf8(out).unwrap_or_default()
}

/// How long what is between quotes at the start of `text` is, with them.
fn quoted(text: &str) -> usize {
    let mut end = 1;
    while let Some(&b) = text.as_bytes().get(end) {
        end += if b == b'\\' { 2 } else { 1 };
        if b == b'"' {
            break;
        }
    }
    end.min(text.len())
}

/// Where what opens at the start of `text` closes, counting it. What is between quotes does not count.
pub(crate) fn closes(text: &str) -> Option<usize> {
    let (mut depth, mut quoted, mut skip) = (0usize, false, false);
    for (i, c) in text.char_indices() {
        match c {
            _ if skip => skip = false,
            '\\' if quoted => skip = true,
            '"' => quoted = !quoted,
            _ if quoted => {}
            '{' | '(' | '[' => depth += 1,
            '}' | ')' | ']' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(i + 1);
                }
            }
            _ => {}
        }
    }
    None
}

/// Splits by the commas that are not inside of anything.
pub(crate) fn args(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let (mut depth, mut quoted, mut skip, mut start) = (0i32, false, false, 0);
    for (i, c) in text.char_indices() {
        match c {
            _ if skip => skip = false,
            '\\' if quoted => skip = true,
            '"' => quoted = !quoted,
            _ if quoted => {}
            '{' | '(' | '[' => depth += 1,
            '}' | ')' | ']' => depth -= 1,
            ',' if depth == 0 => {
                out.push(text[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
    }
    out.push(text[start..].trim());
    out.retain(|a| !a.is_empty());
    out
}

/// One of the `#if` the reading is inside of.
struct Level {
    /// The one around it is being read.
    outer: bool,
    /// One of its branches has been read already.
    done: bool,
    now: bool,
}

impl Defs {
    /// Reads a file: learns its names and returns the lines the compiler sees, without comments.
    pub(crate) fn read(&mut self, text: &str) -> String {
        let text = plain(text);
        let mut out = String::with_capacity(text.len());
        let mut levels: Vec<Level> = Vec::new();
        let mut lines = text.lines();
        while let Some(line) = lines.next() {
            let on = levels.last().is_none_or(|l| l.now);
            let Some(order) = line.trim_start().strip_prefix('#') else {
                if on {
                    out.push_str(line);
                    out.push('\n');
                }
                continue;
            };
            let mut order = order.trim().to_string();
            while let Some(cut) = order.strip_suffix('\\') {
                order = format!("{} {}", cut.trim_end(), lines.next().unwrap_or("").trim());
            }
            let (what, rest) = order.split_at(order.find(|c| !is_word(c)).unwrap_or(order.len()));
            let rest = rest.trim();
            match what {
                "if" | "ifdef" | "ifndef" => {
                    let yes = on
                        && match what {
                            "if" => self.holds(rest),
                            "ifdef" => self.0.contains_key(rest),
                            _ => !self.0.contains_key(rest),
                        };
                    levels.push(Level { outer: on, done: yes, now: yes });
                }
                "elif" | "else" => {
                    let Some(l) = levels.last_mut() else { continue };
                    let yes = l.outer && !l.done && (what == "else" || self.holds(rest));
                    *l = Level { outer: l.outer, done: l.done || yes, now: yes };
                }
                "endif" => {
                    levels.pop();
                }
                "define" if on => {
                    let (name, value) = rest.split_at(rest.find(|c| !is_word(c)).unwrap_or(rest.len()));
                    // One with arguments is nobody's value.
                    match value.strip_prefix('(').and_then(|v| v.split_once(')')) {
                        Some((takes, gives)) => {
                            let takes = takes.split(',').map(|a| a.trim().to_string()).collect();
                            self.1.insert(name.to_string(), Macro { takes, gives: gives.trim().to_string() });
                        }
                        None => {
                            self.0.insert(name.to_string(), value.trim().to_string());
                        }
                    }
                }
                "undef" if on => {
                    self.0.remove(rest);
                    self.1.remove(rest);
                }
                _ => {}
            }
        }
        out
    }

    /// Whether an `#if` is read. A name nobody has defined is 0, as in C.
    fn holds(&self, condition: &str) -> bool {
        Reader::new(self, condition, true, 0).whole().is_some_and(|n| n != 0)
    }

    /// The number an expression comes to, if everything in it is known.
    pub(crate) fn number(&self, expression: &str) -> Option<i64> {
        Reader::new(self, expression, false, 0).whole()
    }

    /// The text with every defined name turned into what it stands for, except between quotes.
    pub(crate) fn expand(&self, text: &str) -> String {
        self.expand_to(text, 0)
    }

    /// `B_UPDATED_MOVE_TYPES >= GEN_2 ? TYPE_FIGHTING : TYPE_NORMAL` → the one the game has.
    pub(crate) fn chosen<'a>(&self, text: &'a str) -> &'a str {
        let text = text.trim();
        let inside = text.starts_with('(') && closes(text) == Some(text.len());
        if let Some((condition, rest)) = (if inside { &text[1..text.len() - 1] } else { text }).split_once('?') {
            if let (Some((one, other)), Some(n)) = (rest.split_once(':'), self.number(condition)) {
                return self.chosen(if n != 0 { one } else { other });
            }
        }
        text
    }

    /// What `NAME(…)` or `NAME` stands for, if that is all there is in the text. What comes out may have others inside.
    pub(crate) fn called(&self, text: &str) -> Option<String> {
        let text = text.trim();
        let Some(end) = text.find(|c| !is_word(c)) else { return self.0.get(text).cloned() };
        let (name, rest) = text.split_at(end);
        let one = self.1.get(name)?;
        let rest = rest.trim_start();
        let inside = rest.starts_with('(').then(|| closes(rest)).flatten().filter(|end| *end == rest.len())?;
        let given = args(&rest[1..inside - 1]);
        let of = |word: &str| {
            let at = one.takes.iter().position(|a| a == if word == "__VA_ARGS__" { "..." } else { word })?;
            Some(match word {
                "__VA_ARGS__" => given.get(at..).unwrap_or(&[]).join(", "),
                _ => given.get(at).copied().unwrap_or_default().to_string(),
            })
        };
        let mut out = String::with_capacity(one.gives.len());
        let mut rest = one.gives.as_str();
        while let Some(c) = rest.chars().next() {
            let len = match c {
                '"' => quoted(rest),
                '#' if rest.starts_with("##") => {
                    // What is on each side becomes one word.
                    out.truncate(out.trim_end().len());
                    rest = rest[2..].trim_start();
                    continue;
                }
                c if is_word(c) => rest.find(|c| !is_word(c)).unwrap_or(rest.len()),
                c => c.len_utf8(),
            };
            let piece = &rest[..len];
            match of(piece) {
                Some(given) if is_word(c) => out.push_str(&given),
                _ => out.push_str(piece),
            }
            rest = &rest[len..];
        }
        Some(out)
    }

    fn expand_to(&self, text: &str, depth: usize) -> String {
        let mut out = String::with_capacity(text.len());
        let mut rest = text;
        while let Some(c) = rest.chars().next() {
            if c == '"' {
                let end = quoted(rest);
                out.push_str(&rest[..end]);
                rest = &rest[end..];
            } else if is_word(c) {
                let (word, after) = rest.split_at(rest.find(|c| !is_word(c)).unwrap_or(rest.len()));
                match self.0.get(word) {
                    Some(value) if depth < DEPTH => out.push_str(&self.expand_to(value, depth + 1)),
                    _ => out.push_str(word),
                }
                rest = after;
            } else {
                out.push(c);
                rest = &rest[c.len_utf8()..];
            }
        }
        out
    }
}

/// Works out an expression, from left to right.
struct Reader<'a> {
    defs: &'a Defs,
    words: Vec<&'a str>,
    at: usize,
    /// A name nobody has defined counts as 0.
    lenient: bool,
    depth: usize,
}

/// What joins two values, from what is done last to what is done first.
const JOINTS: [&[&str]; 6] = [&["||"], &["&&"], &["==", "!="], &["<=", ">=", "<", ">"], &["+", "-"], &["*", "/", "%"]];

impl<'a> Reader<'a> {
    fn new(defs: &'a Defs, text: &'a str, lenient: bool, depth: usize) -> Self {
        let mut words = Vec::new();
        let mut rest = text.trim_start();
        while let Some(c) = rest.chars().next() {
            let len = if is_word(c) {
                rest.find(|c| !is_word(c)).unwrap_or(rest.len())
            } else if ["||", "&&", "==", "!=", "<=", ">="].iter().any(|j| rest.starts_with(j)) {
                2
            } else {
                c.len_utf8()
            };
            words.push(&rest[..len]);
            rest = rest[len..].trim_start();
        }
        Reader { defs, words, at: 0, lenient, depth }
    }

    fn whole(&mut self) -> Option<i64> {
        let n = self.choice()?;
        (self.at == self.words.len()).then_some(n)
    }

    fn take(&mut self, word: &str) -> bool {
        let there = self.words.get(self.at) == Some(&word);
        self.at += there as usize;
        there
    }

    /// `condition ? one : other`
    fn choice(&mut self) -> Option<i64> {
        let condition = self.joined(0)?;
        if !self.take("?") {
            return Some(condition);
        }
        let one = self.choice()?;
        if !self.take(":") {
            return None;
        }
        let other = self.choice()?;
        Some(if condition != 0 { one } else { other })
    }

    fn joined(&mut self, level: usize) -> Option<i64> {
        let Some(joints) = JOINTS.get(level) else { return self.value() };
        let mut a = self.joined(level + 1)?;
        while let Some(joint) = joints.iter().find(|j| self.words.get(self.at) == Some(j)) {
            self.at += 1;
            let b = self.joined(level + 1)?;
            a = match *joint {
                "||" => (a != 0 || b != 0) as i64,
                "&&" => (a != 0 && b != 0) as i64,
                "==" => (a == b) as i64,
                "!=" => (a != b) as i64,
                "<=" => (a <= b) as i64,
                ">=" => (a >= b) as i64,
                "<" => (a < b) as i64,
                ">" => (a > b) as i64,
                "+" => a.checked_add(b)?,
                "-" => a.checked_sub(b)?,
                "*" => a.checked_mul(b)?,
                "/" => a.checked_div(b)?,
                _ => a.checked_rem(b)?,
            };
        }
        Some(a)
    }

    fn value(&mut self) -> Option<i64> {
        let word = *self.words.get(self.at)?;
        self.at += 1;
        match word {
            "(" => {
                let n = self.choice()?;
                self.take(")").then_some(n)
            }
            "!" => Some((self.value()? == 0) as i64),
            "-" => self.value()?.checked_neg(),
            "+" => self.value(),
            "defined" => {
                let open = self.take("(");
                let name = *self.words.get(self.at)?;
                self.at += 1;
                (!open || self.take(")")).then_some(self.defs.0.contains_key(name) as i64)
            }
            _ if word.starts_with(|c: char| c.is_ascii_digit()) => {
                let digits = word.trim_end_matches(['u', 'U', 'l', 'L']);
                match digits.strip_prefix("0x").or_else(|| digits.strip_prefix("0X")) {
                    Some(hex) => i64::from_str_radix(hex, 16).ok(),
                    None => digits.parse().ok(),
                }
            }
            _ if word.starts_with(is_word) => match self.defs.0.get(word) {
                Some(value) if self.depth < DEPTH => {
                    Reader::new(self.defs, value, self.lenient, self.depth + 1).whole()
                }
                None if self.lenient => Some(0),
                _ => None,
            },
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comments_go_and_quotes_stay() {
        let text = "a // b\n\"x // y\" /* one\ntwo */ c\n'\"' /*z*/ d\n\"é \\\" // é\" // é\n";
        assert_eq!(plain(text), "a \n\"x // y\"  \n c\n'\"'   d\n\"é \\\" // é\" \n");
        assert_eq!(plain("\"open\nnext // x"), "\"open\nnext ");
    }

    #[test]
    fn reads_what_the_compiler_would() {
        let mut d = Defs::default();
        d.read("#define GEN_1 0\n#define GEN_6 5\n#define GEN_9 8\n#define LATEST GEN_9 // the last one\n#define STATS LATEST\n#define OLD_LOOK FALSE\n#define PEBBLIT TRUE\n");
        let text = "#if PEBBLIT\none\n#if OLD_LOOK\ntwo\n#elif STATS >= GEN_6 && \\\n    !OLD_LOOK\nthree\n#else\nfour\n#endif\n#endif //PEBBLIT\n#ifdef NOBODY\nfive\n#endif\n#ifndef NOBODY\nsix\n#endif\n#if NOBODY\n#define SIX 6\n#else\n#define PAIR(a, b) a, b\n#define KIND_2 TYPE_ROCK\n#endif\n";
        assert_eq!(d.read(text), "one\nthree\nsix\n");
        assert_eq!(d.number("SIX"), None);
        assert_eq!(d.expand("{ PAIR(KIND_2), \"KIND_2\", KIND_22 }"), "{ PAIR(TYPE_ROCK), \"KIND_2\", KIND_22 }");
    }

    #[test]
    fn makes_what_a_macro_makes() {
        let mut d = Defs::default();
        d.read(
            "#define FORM(form, color, ...) \\\n    { .pic = gPic_Bug ##form, .name = _(\"form\"), .bodyColor = color, OTHER(form, 2) .list = { __VA_ARGS__ } }\n#define OTHER(a, b) .a##b = MAX(a, b),\n#define PLAIN 3\n",
        );
        assert_eq!(
            d.called("FORM(IcySnow, (1, 2), A, B)").unwrap(),
            "{ .pic = gPic_BugIcySnow, .name = _(\"form\"), .bodyColor = (1, 2), OTHER(IcySnow, 2) .list = { A, B } }"
        );
        assert_eq!(d.called(" OTHER(Icy, 2) ").unwrap(), ".Icy2 = MAX(Icy, 2),");
        for text in ["OTHER(Icy, 2).x", "NOBODY(1)", "OTHER", "OTHER(1", "", ".x = OTHER(1, 2)"] {
            assert_eq!(d.called(text), None, "{text}");
        }
        assert_eq!((d.called(" PLAIN"), d.number("PLAIN")), (Some("3".to_string()), Some(3)));
    }

    #[test]
    fn works_out_the_values() {
        let mut d = Defs::default();
        d.read("#define GEN_5 4\n#define GEN_9 8\n#define YIELD GEN_9\n#define NEXT GEN_9 + 1\n#define LOOP LOOP\n");
        for (text, n) in [
            ("45", Some(45)),
            ("(YIELD >= GEN_5) ? 62 : 65", Some(62)),
            ("YIELD < GEN_5 ? 1 : YIELD == GEN_9 ? 2 : 3", Some(2)),
            ("0x10 * 2 - 3 - 1", Some(28)),
            ("NEXT > GEN_9 || NOBODY", None),
            ("-(3 + 4) % 4", Some(-3)),
            ("defined(YIELD) && !defined NOBODY", Some(1)),
            ("1 / 0", None),
            ("2 +", None),
            ("ITEM_X", None),
            ("LOOP", None),
        ] {
            assert_eq!(d.number(text), n, "{text}");
        }
    }
}
