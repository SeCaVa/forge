//! What the engine's tool does to a text with the words of the person's (`palabras.cpp`), done here too: to show how
//! it will read, to know what no longer fits, and to try the tool against it.

use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Letter,
    Other,
    Space,
    /// `\n`, `\l` and `\p`.
    Break,
    /// `{PLAYER}`.
    Braces,
    /// From a closing quote to the one that goes on with the same text.
    Seam,
}

/// A piece of a text.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Piece<'a> {
    kind: Kind,
    text: std::borrow::Cow<'a, str>,
}

/// What ties the words that go together: «los», «tres» and «Pokémon», «envenenado». Each number is a place in a sentence
/// next to one of the words of the person's: where there is one of them, or several, after the word itself, and after
/// something that is said of it; and these two again when there are several. The six of the same word go together (see
/// [`With::same`]).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct With {
    /// Only there. 0: anywhere.
    pub needs: u8,
    /// Where what goes after it is.
    pub sets: u8,
    /// Only if what goes after it is one of those words: «el» before «Mochila», and before nothing else. How far from
    /// it, from 1 to 3: another of these can be in between if it goes nearer, or if both of them go next to the word.
    /// So «todo el» goes with «Gimnasio», and in «igual que el del Gimnasio» that «el» is of something else. 0: anywhere.
    pub tied: u8,
}

impl With {
    /// How many places there are for each word.
    pub const PLACES: u8 = 6;
    /// In [`With::sets`]: what goes after it is said of what goes before it, if that is one of those words too. «El
    /// entrenador del Gimnasio está cansado».
    pub const BACK: u8 = u8::MAX;

    /// The place there is after a word, when there was another one next to it.
    fn back(self, place: u8) -> u8 {
        match (self.sets, place.checked_sub(1).map(|n| n % Self::PLACES)) {
            (Self::BACK, Some(2 | 4)) => place,
            // What is said of it goes with it.
            (Self::BACK, Some(3 | 5)) => place - 1,
            (Self::BACK, _) => 0,
            (sets, _) => sets,
        }
    }

    fn same(a: u8, b: u8) -> bool {
        a != 0 && b != 0 && (a - 1) / Self::PLACES == (b - 1) / Self::PLACES
    }
}

/// One of the lines of the list.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Entry {
    pub from: String,
    pub to: String,
    pub with: With,
    /// Something Forge has written itself, cut in other places: it is worked out each time the game is made.
    pub own: bool,
}

impl Entry {
    pub fn new(from: impl Into<String>, to: impl Into<String>) -> Entry {
        Entry { from: from.into(), to: to.into(), ..Entry::default() }
    }

    /// As it is in the list, or `None` if it is not one of its lines.
    pub fn read(line: &str) -> Option<Entry> {
        let mut parts = line.split('\t');
        let mut entry = Entry::new(parts.next()?, parts.next()?);
        let with = parts.next().unwrap_or_default();
        entry.own = with == "*";
        if let Some((needs, sets)) = with.split_once('>') {
            let (sets, tied) = sets.split_once('!').unwrap_or((sets, "0"));
            entry.with = With { needs: needs.parse().ok()?, sets: sets.parse().ok()?, tied: tied.parse().ok()? };
        }
        Some(entry)
    }

    pub fn line(&self) -> String {
        let With { needs, sets, tied } = self.with;
        let with = match (self.own, self.with == With::default()) {
            (true, _) => "\t*".into(),
            (_, true) => String::new(),
            (_, _) if tied > 0 => format!("\t{needs}>{sets}!{tied}"),
            _ => format!("\t{needs}>{sets}"),
        };
        format!("{}\t{}{with}\n", self.from, self.to)
    }

    /// Whether what is written brings its own line breaks: it is a whole box of a speech, cut in other places.
    pub fn is_page(&self) -> bool {
        self.to.contains('\\')
    }

    /// Whether it is not one of the words, but what is said around it. Which word: a number for each.
    pub fn around(&self) -> Option<u8> {
        let place = |n: u8| (n - 1) % With::PLACES;
        let after = self.with.needs != 0 && place(self.with.needs) > 1;
        (self.with.tied > 0 || after).then(|| self.word()).flatten()
    }

    /// The word it goes with, by its number.
    pub fn word(&self) -> Option<u8> {
        Some((self.with.sets.max(self.with.needs)).checked_sub(1)? / With::PLACES)
    }
}

struct Word<'a> {
    /// Without anybody before it that begins with a capital letter: «Ball», but not «Shadow Ball».
    alone: bool,
    from: Vec<Vec<Piece<'a>>>,
    to: &'a str,
    /// See [`Entry::is_page`].
    page: bool,
    with: With,
}

/// The list, ready to be looked in by the first word of each one: the longest ones first.
pub(crate) struct Table<'a>(HashMap<String, Vec<Word<'a>>>);

fn is_letter(c: char) -> bool {
    c.is_ascii_alphabetic() || (('À'..='ÿ').contains(&c) && c != '×' && c != '÷')
}

fn is_capital(c: char) -> bool {
    c.is_ascii_uppercase() || (('À'..='Þ').contains(&c) && c != '×')
}

/// How long the seam that starts in a closing quote is, or 0 if the text ends there.
fn seam(s: &str, asm: bool) -> usize {
    let skip = |s: &str, of: &[char]| s.len() - s.trim_start_matches(of).len();
    let mut at = 1 + skip(&s[1..], &[' ', '\t', '\r', '\n']);
    if asm {
        if !s[at..].starts_with(".string") {
            return 0;
        }
        at += 7;
        at += skip(&s[at..], &[' ', '\t']);
    }
    if s[at..].starts_with('"') {
        at + 1
    } else {
        0
    }
}

/// A text, from after its first quote to its last one: its pieces, and how long it is.
fn cut(s: &str, asm: bool) -> (Vec<Piece<'_>>, usize) {
    let (mut out, mut at) = (Vec::new(), 0);
    while let Some(c) = s[at..].chars().next() {
        let rest = &s[at..];
        let (kind, length) = match c {
            '"' => match seam(rest, asm) {
                0 => break,
                n => (Kind::Seam, n),
            },
            '\\' if rest.len() > 1 => {
                let order = rest[1..].chars().next().unwrap_or(' ');
                (if matches!(order, 'n' | 'l' | 'p') { Kind::Break } else { Kind::Other }, 1 + order.len_utf8())
            }
            '{' => {
                let end = rest.find(['}', '"']).unwrap_or(rest.len());
                (Kind::Braces, end + rest[end..].starts_with('}') as usize)
            }
            ' ' => (Kind::Space, 1),
            c => (if is_letter(c) { Kind::Letter } else { Kind::Other }, c.len_utf8()),
        };
        out.push(Piece { kind, text: rest[..length].into() });
        at += length;
    }
    (out, at)
}

/// What is looked for in a place of a text: the whole word, if it is a letter.
fn key(text: &[Piece], at: usize) -> Option<String> {
    let first = text.get(at)?;
    let letters = text[at..].iter().take_while(|p| p.kind == Kind::Letter);
    Some(if first.kind == Kind::Letter { letters.map(|p| p.text.as_ref()).collect() } else { first.text.to_string() })
}

impl<'a> Table<'a> {
    pub(crate) fn new(entries: &'a [Entry]) -> Table<'a> {
        let mut out: HashMap<String, Vec<Word>> = HashMap::new();
        for entry in entries {
            let (alone, from) = match entry.from.strip_prefix('~') {
                Some(from) => (true, from),
                None => (false, entry.from.as_str()),
            };
            let pieces = cut(from, false).0;
            let Some(key) = key(&pieces, 0).filter(|_| pieces[0].kind != Kind::Space) else { continue };
            let from = pieces.split(|p| p.kind == Kind::Space).map(<[Piece]>::to_vec).collect();
            let word = Word { alone, from, to: &entry.to, page: entry.is_page(), with: entry.with };
            out.entry(key).or_default().push(word);
        }
        Table(out)
    }

    /// A text of the engine, as it is written between its quotes, with these words.
    pub(crate) fn say(&self, text: &str) -> String {
        self.change(cut(text, false).0)
    }

    /// A whole file of the engine.
    #[cfg(test)]
    pub(crate) fn file(&self, s: &str) -> String {
        let (mut out, mut from, mut at) = (String::with_capacity(s.len()), 0, 0);
        while at < s.len() {
            let Some((start, asm)) = text_at(s, at) else {
                at += 1;
                continue;
            };
            let (pieces, length) = cut(&s[start..], asm);
            out.push_str(&s[from..start]);
            out.push_str(&self.change(pieces));
            from = start + length;
            at = from;
        }
        out + &s[from..]
    }

    fn change(&self, mut text: Vec<Piece>) -> String {
        let (mut out, mut at) = (String::new(), 0);
        // The place there is next to a word that has been found, and where it is.
        let mut next = (0, 0);
        while at < text.len() {
            match self.found(&text, at, next) {
                Some((word, (end, gaps))) => {
                    word.put(&mut out, gaps, &mut text[end..]);
                    next = after(&text, end, word.with.back(if next.1 == at { next.0 } else { 0 }));
                    at = end;
                }
                None => {
                    out.push_str(&text[at].text);
                    at += 1;
                }
            }
        }
        out
    }

    /// The one of the list that is in a place of a text: the first one that fits.
    fn found(&self, text: &[Piece], at: usize, next: (u8, usize)) -> Option<(&Word<'a>, (usize, Vec<Gap>))> {
        // None of the list starts in the middle of a word.
        let before = text[..at].iter().rev().find(|p| p.kind != Kind::Seam);
        if text.get(at)?.kind == Kind::Letter && before.is_some_and(|p| p.kind == Kind::Letter) {
            return None;
        }
        self.0.get(&key(text, at)?)?.iter().find_map(|w| {
            let here = w.with.needs == 0 || (w.with.needs, at) == next;
            let (end, gaps) = if here { w.fits(text, at)? } else { return None };
            (w.with.tied == 0 || self.goes_on(text, end, w.with)).then_some((w, (end, gaps)))
        })
    }

    /// Whether what is after something is one of the words it goes with, or something else that goes with them.
    fn goes_on(&self, text: &[Piece], end: usize, With { sets, tied, .. }: With) -> bool {
        let next = after(text, end, sets);
        next.0 != 0
            && self.found(text, next.1, next).is_some_and(|(w, _)| match w.with.tied {
                0 => With::same(w.with.sets, sets),
                near => w.with.sets == sets && (near < tied || near == 1),
            })
    }
}

/// Where the next word is, and what place it is, after one that ends there.
fn after(text: &[Piece], end: usize, sets: u8) -> (u8, usize) {
    match gap(text, end).filter(|_| sets != 0) {
        Some((at, _)) => (sets, at),
        None => (0, 0),
    }
}

/// If a text of the game starts in this place of a file, where its first letter is, and whether it is of a script.
#[cfg(test)]
fn text_at(s: &str, at: usize) -> Option<(usize, bool)> {
    let bytes = s.as_bytes();
    let name = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    if !matches!(bytes[at], b'.' | b'_' | b'C') || (at > 0 && name(bytes[at - 1])) {
        return None;
    }
    let rest = &s[at..];
    for kind in [".string", "__", "_", "COMPOUND_STRING"] {
        let Some(after) = rest.strip_prefix(kind).filter(|r| r.bytes().next().is_some_and(|b| !name(b))) else {
            continue;
        };
        let asm = kind == ".string";
        let mut after = after.trim_start_matches([' ', '\t']);
        if !asm {
            let Some(inside) = after.strip_prefix('(') else { continue };
            after = inside.trim_start_matches([' ', '\t', '\r', '\n']);
        }
        if let Some(text) = after.strip_prefix('"') {
            return Some((s.len() - text.len(), asm));
        }
    }
    None
}

/// What is between two words: whether they are in two lines, and the seams.
#[derive(Default)]
struct Gap {
    order: String,
    seams: String,
}

fn gap(text: &[Piece], mut at: usize) -> Option<(usize, Gap)> {
    let (mut gap, mut any) = (Gap::default(), false);
    while let Some(p) = text.get(at) {
        match p.kind {
            Kind::Seam => gap.seams.push_str(&p.text),
            Kind::Break if gap.order.is_empty() => gap.order = p.text.to_string(),
            Kind::Space => {}
            _ => break,
        }
        any |= p.kind != Kind::Seam;
        at += 1;
    }
    any.then_some((at, gap))
}

fn alone(text: &[Piece], at: usize) -> bool {
    let before = text[..at].iter().rev();
    let blank = |p: &&Piece| matches!(p.kind, Kind::Space | Kind::Break | Kind::Seam);
    if !before.clone().find(|p| p.kind != Kind::Seam).is_some_and(|p| matches!(p.kind, Kind::Space | Kind::Break)) {
        return true;
    }
    let word = before.skip_while(blank).take_while(|p| p.kind == Kind::Letter).last();
    !word.is_some_and(|first| first.text.starts_with(is_capital))
}

impl Word<'_> {
    /// Where it ends, if it is in this place of a text, and what is between its words.
    fn fits(&self, text: &[Piece], start: usize) -> Option<(usize, Vec<Gap>)> {
        let (mut at, mut gaps) = (start, Vec::new());
        for (n, letters) in self.from.iter().enumerate() {
            if n > 0 {
                let (after, gap) = gap(text, at)?;
                at = after;
                gaps.push(gap);
            }
            if !text[at..].iter().map(|p| &p.text).take(letters.len()).eq(letters.iter().map(|p| &p.text)) {
                return None;
            }
            at += letters.len();
        }
        let is_letter = |p: Option<&Piece>| p.is_some_and(|p| p.kind == Kind::Letter);
        let after = text[at..].iter().find(|p| p.kind != Kind::Seam);
        let inside = (is_letter(text[..at].last()) && is_letter(after)) || (self.alone && !alone(text, start));
        // A box is one from its beginning to its end: inside a longer one it is said, but not cut like this.
        let box_ends = |p: &Piece| p.text == "\\p";
        let whole = || {
            text[..start].iter().rev().find(|p| p.kind != Kind::Seam).is_none_or(box_ends)
                && after.is_none_or(|p| box_ends(p) || p.text == "$")
                && gaps.iter().all(|g| g.order != "\\p")
        };
        (!inside && (!self.page || whole())).then_some((at, gaps))
    }

    /// Writes what it is here. A line break that has no place in it any more goes to the first space after it; if the
    /// line ends before, it is not needed, and the one that ends it takes its place.
    fn put(&self, out: &mut String, gaps: Vec<Gap>, after: &mut [Piece]) {
        let (mut orders, seams): (Vec<String>, String) = {
            let seams = gaps.iter().map(|g| g.seams.as_str()).collect();
            (gaps.into_iter().map(|g| g.order).collect(), seams)
        };
        if self.page {
            out.push_str(self.to);
            out.push_str(&seams);
            return;
        }
        let room = self.to.matches(' ').count();
        while orders.len() > room {
            let Some(space) = orders.iter().position(String::is_empty) else { break };
            orders.remove(space);
        }
        let mut orders = orders.into_iter();
        for (n, word) in self.to.split(' ').enumerate() {
            if n > 0 {
                out.push_str(&orders.next().filter(|o| !o.is_empty()).unwrap_or_else(|| " ".into()));
            }
            out.push_str(word);
        }
        out.push_str(&seams);
        for order in orders {
            let Some(p) = after.iter_mut().find(|p| matches!(p.kind, Kind::Space | Kind::Break)) else { continue };
            if p.kind == Kind::Space {
                *p = Piece { kind: Kind::Break, text: order.into() };
            } else if order == "\\n" && p.text == "\\l" {
                p.text = order.into();
            }
        }
    }
}
