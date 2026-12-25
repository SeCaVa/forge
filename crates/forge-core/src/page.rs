//! The lines Forge puts in a file of the engine, always between two marks, so that taking them away leaves the file
//! as it came.

use crate::error::{ForgeError, Result};

/// The line a block of Forge's ends with. What it starts with says what it is.
pub(crate) const END: &str = "// SeCaVa Forge <<<";
/// What the first line of every block starts with.
const MARK: &str = "// SeCaVa Forge >>>";
/// A line of the engine's that has one of Forge's in its place.
const ORIGINAL: &str = "// original: ";

/// The engine's text without the blocks that start with that line, and with its own lines back.
///
/// Forge once put a block inside another one of the same part, and taking them away left the end of the outer one
/// loose, with the engine's line in it: that line goes back to its place too.
pub(crate) fn without(text: &str, start: &str) -> String {
    let mut out: Vec<&str> = Vec::new();
    let (mut inside, mut theirs) = (false, false);
    for line in text.split_inclusive('\n') {
        let t = line.trim();
        if t == start {
            inside = true;
        } else if inside {
            inside = t != END;
            out.extend(line.strip_prefix(ORIGINAL));
        } else if let Some(was) = left(&out).filter(|_| t == END && !theirs) {
            out.truncate(out.len() - 2);
            out.push(was);
        } else {
            theirs = (theirs || t.starts_with(MARK)) && t != END;
            out.push(line);
        }
    }
    out.concat()
}

/// The engine's line in what is left of a block, that ends with what Forge had put in its place and that line. If what
/// is before it is a whole block, both are still another part's: whoever put them takes them away, and without the end
/// of that block the rest of the file would go with it.
fn left<'a>(lines: &[&'a str]) -> Option<&'a str> {
    match lines {
        [.., put, was] if put.trim() != END => was.strip_prefix(ORIGINAL),
        _ => None,
    }
}

/// A file of the engine, line by line, to put Forge's in.
pub(crate) struct Page {
    rel: &'static str,
    pub(crate) lines: Vec<String>,
    eol: &'static str,
    start: &'static str,
    /// What is wrong when the engine is not as Forge knows it.
    code: &'static str,
}

impl Page {
    pub(crate) fn new(rel: &'static str, text: &str, start: &'static str, code: &'static str) -> Page {
        let eol = if text.contains("\r\n") { "\r\n" } else { "\n" };
        let lines = text.split('\n').map(|l| l.trim_end_matches('\r').to_string()).collect();
        Page { rel, lines, eol, start, code }
    }

    /// The first line of the engine's from `from` on that is like that. The ones Forge has put are not looked at,
    /// neither another part's nor this one's: a block inside another one would go with it, and leave half of the
    /// other behind.
    pub(crate) fn find(&self, from: usize, like: impl Fn(&str) -> bool) -> Result<usize> {
        let mut ours = false;
        let at = self.lines[from..].iter().position(|line| {
            let line = line.trim();
            ours |= line.starts_with(MARK);
            let seen = !ours && like(line);
            ours &= line != END;
            seen
        });
        at.map(|n| from + n).ok_or_else(|| ForgeError::new(self.code, self.rel))
    }

    /// Puts a block of Forge's before the line `at`.
    pub(crate) fn put(&mut self, at: usize, block: &[String]) {
        self.lines.splice(at..at, self.marked(block, None));
    }

    /// Puts it in the place of the line `at`.
    pub(crate) fn swap(&mut self, at: usize, block: &[String]) {
        let original = format!("{ORIGINAL}{}", self.lines[at]);
        self.lines.splice(at..=at, self.marked(block, Some(original)));
    }

    fn marked(&self, block: &[String], original: Option<String>) -> Vec<String> {
        let start = [self.start.to_string()];
        start.into_iter().chain(block.iter().cloned()).chain(original).chain([END.to_string()]).collect()
    }

    pub(crate) fn text(&self) -> String {
        self.lines.join(self.eol)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_put_comes_out() {
        const START: &str = "// SeCaVa Forge >>> cosas";
        for eol in ["\n", "\r\n"] {
            let text = ["one", "    two = 2,", "};", ""].join(eol);
            let mut page = Page::new("x.h", &text, START, "bad");
            let at = page.find(0, |l| l.starts_with("two")).unwrap();
            page.swap(at, &["    two = 3,".into()]);
            let end = page.find(at, |l| l == "};").unwrap();
            page.put(end, &["    mine,".into(), "    too,".into()]);
            let now = page.text();
            let lines: Vec<&str> = now.lines().collect();
            assert_eq!(lines[1..6], [START, "    two = 3,", "// original:     two = 2,", END, START]);
            assert_eq!(without(&now, START), text);
            // the ones of another part of Forge's stay
            assert_eq!(without(&now, "// SeCaVa Forge >>> otras"), now);
        }
        // Two that look for the same line: the second one does not go inside the block of the first.
        const OTHERS: &str = "// SeCaVa Forge >>> otras";
        let mut page = Page::new("x.h", "one\ntwo\ntwo\n", START, "bad");
        page.swap(1, &["two".into()]);
        let mut page = Page::new("x.h", &page.text(), OTHERS, "bad");
        assert_eq!(page.find(0, |l| l == "two").unwrap(), 5);
        page.put(5, &["mine".into()]);
        assert_eq!(without(&page.text(), START), format!("one\ntwo\n{OTHERS}\nmine\n{END}\ntwo\n"));
        assert_eq!(without(&without(&page.text(), OTHERS), START), "one\ntwo\ntwo\n");
        let page = Page::new("x.h", "", START, "bad");
        assert_eq!(page.find(0, |l| l == "nothing").unwrap_err().code, "bad");
    }

    /// What is put can be the same as another line that is looked for afterwards: only the engine's own is found.
    #[test]
    fn what_has_just_been_put_is_not_the_engines() {
        const START: &str = "// SeCaVa Forge >>> cosas";
        let mut page = Page::new("x.h", "one\ntwo\n", START, "bad");
        page.swap(0, &["two".into()]);
        assert_eq!(page.find(0, |l| l == "two").unwrap(), 4);
        page.swap(4, &["three".into()]);
        assert_eq!(without(&page.text(), START), "one\ntwo\n");
    }

    /// A project of when it could be found: with one block inside the other, and with what was left of the outer one.
    #[test]
    fn a_block_that_was_put_inside_another_comes_out_whole() {
        const START: &str = "// SeCaVa Forge >>> cosas";
        for eol in ["\n", "\r\n"] {
            let text = |lines: &[&str]| lines.iter().map(|l| format!("{l}{eol}")).collect::<String>();
            let inner = [START, START, "    three;", "// original:     two;", END, "// original:     one;", END, "end"];
            let left = ["    two;", "// original:     one;", END, "end"];
            let again = [START, "    four;", "// original:     two;", END, "// original:     one;", END, "end"];
            for broken in [&inner[..], &left, &again] {
                assert_eq!(without(&text(broken), START), text(&["    one;", "end"]), "{broken:?}");
            }
            // the ones of another part, that say it the same way, are not touched
            const OTHER: &str = "// SeCaVa Forge >>> otras";
            let theirs = text(&[OTHER, "    two;", "// original:     one;", END, "end"]);
            assert_eq!(without(&theirs, START), theirs);
            // nor are theirs one inside another: they can still take them away whole
            for broken in [&inner[..], &again] {
                let theirs = text(broken).replace(START, OTHER);
                assert_eq!(without(&theirs, START), theirs);
                assert_eq!(without(&theirs, OTHER), text(&["    one;", "end"]));
            }
        }
    }
}
