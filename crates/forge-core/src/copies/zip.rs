//! ZIP files, as much of them as a project in a file needs: any program can open what [`Writer`] makes, and [`read`]
//! understands what others make of the same (a folder compressed again by hand, say).
//!
//! What is read comes from anybody: nothing in it is believed until it has been looked at, and what it says it takes
//! is never reserved before it is there.

use crate::error::{ForgeError, Result};
use flate2::{read::DeflateDecoder, write::DeflateEncoder, Compression};
use std::io::{Read, Seek, SeekFrom, Write};

/// The most that all the files of one may take once they are out. A whole engine is a third of this.
const MOST: u64 = 1 << 30;
/// The most files.
const MOST_FILES: usize = 60_000;

const LOCAL: u32 = 0x0403_4b50;
const ENTRY: u32 = 0x0201_4b50;
const END: u32 = 0x0605_4b50;
/// Names in UTF-8.
const UTF8: u16 = 0x0800;
const STORED: u16 = 0;
const DEFLATED: u16 = 8;

/// The first of January of 1980 at midnight, the beginning of time for a ZIP: a file here has no date to tell.
const DATE: [u16; 2] = [0, 0x21];

/// Writes one, file after file.
pub(super) struct Writer<W: Write> {
    out: W,
    at: u32,
    list: Vec<u8>,
    count: u32,
}

fn full() -> ForgeError {
    ForgeError::new("pack_big", "")
}

impl<W: Write> Writer<W> {
    pub fn new(out: W) -> Self {
        Writer { out, at: 0, list: Vec::new(), count: 0 }
    }

    fn put(&mut self, bytes: &[u8]) -> Result<()> {
        self.out.write_all(bytes)?;
        self.at = u32::try_from(bytes.len()).ok().and_then(|n| self.at.checked_add(n)).ok_or_else(full)?;
        Ok(())
    }

    pub fn add(&mut self, name: &str, bytes: &[u8]) -> Result<()> {
        let mut small = DeflateEncoder::new(Vec::new(), Compression::default());
        small.write_all(bytes)?;
        let small = small.finish()?;
        // Pictures are compressed already.
        let (how, body) = if small.len() < bytes.len() { (DEFLATED, small.as_slice()) } else { (STORED, bytes) };
        let size = |n: usize| u32::try_from(n).map_err(|_| full());
        let long = u16::try_from(name.len()).map_err(|_| ForgeError::new("pack_bad", name))?;
        let at = self.at;
        let mut head = Vec::new();
        for n in [UTF8, how, DATE[0], DATE[1]] {
            head.extend(n.to_le_bytes());
        }
        for n in [crc32fast::hash(bytes), size(body.len())?, size(bytes.len())?] {
            head.extend(n.to_le_bytes());
        }
        head.extend(long.to_le_bytes());
        head.extend(0u16.to_le_bytes());
        // 2.0 is the version of ZIP that knows of folders and of this way of compressing.
        let local = [&LOCAL.to_le_bytes()[..], &20u16.to_le_bytes(), &head, name.as_bytes()].concat();
        self.put(&local)?;
        self.put(body)?;
        self.list.extend(ENTRY.to_le_bytes());
        self.list.extend([20u16, 20].iter().flat_map(|n| n.to_le_bytes()));
        self.list.extend(&head);
        // No comment, first disk, nothing said of the file; and where it starts.
        self.list.extend([0u8; 2 + 2 + 2 + 4]);
        self.list.extend(at.to_le_bytes());
        self.list.extend(name.as_bytes());
        self.count += 1;
        Ok(())
    }

    pub fn finish(mut self) -> Result<W> {
        let (at, list) = (self.at, std::mem::take(&mut self.list));
        self.put(&list)?;
        let count = u16::try_from(self.count).map_err(|_| full())?;
        let mut end = END.to_le_bytes().to_vec();
        end.extend([0u16, 0, count, count].iter().flat_map(|n| n.to_le_bytes()));
        end.extend([list.len() as u32, at].iter().flat_map(|n| n.to_le_bytes()));
        end.extend(0u16.to_le_bytes());
        self.put(&end)?;
        Ok(self.out)
    }
}

/// One that has been opened: the list of what is in it.
pub(super) struct Archive<R: Read + Seek> {
    from: R,
    pub entries: Vec<Entry>,
}

#[derive(Debug, Clone)]
pub(super) struct Entry {
    pub name: String,
    pub size: u64,
    small: u64,
    how: u16,
    crc: u32,
    at: u64,
}

fn bad(what: &str) -> ForgeError {
    ForgeError::new("pack_bad", what)
}

fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?))
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

impl<R: Read + Seek> Archive<R> {
    pub fn open(mut from: R) -> Result<Self> {
        let long = from.seek(SeekFrom::End(0))?;
        // The end of the list is at the end, but for a comment.
        let tail = long.min(22 + 0xFFFF);
        from.seek(SeekFrom::Start(long - tail))?;
        let mut end = Vec::new();
        from.read_to_end(&mut end)?;
        let at = (0..end.len().saturating_sub(21)).rev().find(|&i| u32_at(&end, i) == Some(END));
        let end = at.map(|at| &end[at..]).ok_or_else(|| bad("zip"))?;
        let part = |at| u32_at(end, at).map(u64::from).ok_or_else(|| bad("zip"));
        let (count, size, start) = (u16_at(end, 10).ok_or_else(|| bad("zip"))?, part(12)?, part(16)?);
        if start.checked_add(size).is_none_or(|n| n > long) {
            return Err(bad("zip"));
        }
        from.seek(SeekFrom::Start(start))?;
        let mut list = Vec::new();
        from.by_ref().take(size).read_to_end(&mut list)?;
        let (mut entries, mut rest, mut total) = (Vec::new(), list.as_slice(), 0u64);
        for _ in 0..count {
            let entry = (|| {
                (u32_at(rest, 0)? == ENTRY).then_some(())?;
                let [name, extra, comment] = [28, 30, 32].map(|at| u16_at(rest, at).map(usize::from));
                let name_end = 46 + name?;
                let one = Entry {
                    // What is not UTF-8 is from before there was any, and no name of a project is like that.
                    name: String::from_utf8(rest.get(46..name_end)?.to_vec()).ok()?.replace('\\', "/"),
                    how: u16_at(rest, 10)?,
                    crc: u32_at(rest, 16)?,
                    small: u32_at(rest, 20)?.into(),
                    size: u32_at(rest, 24)?.into(),
                    at: u32_at(rest, 42)?.into(),
                };
                rest = rest.get(name_end + extra? + comment?..)?;
                Some(one)
            })()
            .ok_or_else(|| bad("zip"))?;
            total += entry.size;
            entries.push(entry);
        }
        if total > MOST || entries.len() > MOST_FILES {
            return Err(full());
        }
        Ok(Archive { from, entries })
    }

    /// What one of its files holds, once it is certain that it is what was put in it.
    pub fn read(&mut self, entry: &Entry) -> Result<Vec<u8>> {
        let broken = || bad(&entry.name);
        self.from.seek(SeekFrom::Start(entry.at))?;
        let mut head = [0; 30];
        self.from.read_exact(&mut head).map_err(|_| broken())?;
        if u32_at(&head, 0) != Some(LOCAL) {
            return Err(broken());
        }
        let skip = [26, 28].iter().filter_map(|&at| u16_at(&head, at)).map(i64::from).sum();
        self.from.seek(SeekFrom::Current(skip))?;
        let body = self.from.by_ref().take(entry.small);
        let mut out = Vec::new();
        // One byte more than it says: enough to know that it lies.
        match entry.how {
            STORED => body.take(entry.size + 1).read_to_end(&mut out),
            DEFLATED => DeflateDecoder::new(body).take(entry.size + 1).read_to_end(&mut out),
            _ => return Err(broken()),
        }
        .map_err(|_| broken())?;
        if out.len() as u64 != entry.size || crc32fast::hash(&out) != entry.crc {
            return Err(broken());
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn some() -> Vec<(&'static str, Vec<u8>)> {
        vec![
            ("LEEME.txt", "hola ñ".into()),
            ("proyecto/vacío", vec![]),
            ("proyecto/largo.c", b"int a;\n".repeat(5000)),
            ("proyecto/ruido.png", (0..5000u32).map(|n| (n.wrapping_mul(2_654_435_761) >> 13) as u8).collect()),
        ]
    }

    fn whole() -> Vec<u8> {
        let mut z = Writer::new(Vec::new());
        some().iter().for_each(|(name, bytes)| z.add(name, bytes).unwrap());
        z.finish().unwrap()
    }

    fn all(bytes: &[u8]) -> Result<Vec<(String, Vec<u8>)>> {
        let mut a = Archive::open(Cursor::new(bytes))?;
        a.entries.clone().iter().map(|e| Ok((e.name.clone(), a.read(e)?))).collect()
    }

    #[test]
    fn what_is_written_is_read_back_here_and_anywhere() {
        let zip = whole();
        assert!(zip.len() < 7000, "{}", zip.len());
        let expected: Vec<(String, Vec<u8>)> = some().into_iter().map(|(n, b)| (n.into(), b)).collect();
        assert_eq!(all(&zip).unwrap(), expected);
        // Python has a reader and a writer of its own.
        let file = std::env::temp_dir().join(format!("forge-zip-{}.zip", std::process::id()));
        std::fs::write(&file, &zip).unwrap();
        let py = "import sys,zipfile;z=zipfile.ZipFile(sys.argv[1]);assert z.testzip() is None;\
                  a=[(n,z.read(n)) for n in z.namelist()];o=zipfile.ZipFile(sys.argv[1],'w',zipfile.ZIP_DEFLATED);\
                  o.comment=b'x'*300;[o.writestr(n,b) for n,b in a];o.close();print(len(a))";
        let out = std::process::Command::new("python3").args(["-c", py]).arg(&file).output().unwrap();
        assert_eq!(String::from_utf8_lossy(&out.stdout), "4\n", "{}", String::from_utf8_lossy(&out.stderr));
        assert_eq!(all(&std::fs::read(&file).unwrap()).unwrap(), expected);
        std::fs::remove_file(&file).unwrap();
    }

    #[test]
    fn a_broken_one_is_an_error_and_nothing_else() {
        let zip = whole();
        let good = all(&zip).unwrap();
        assert!(all(b"").is_err() && all(b"PK\x05\x06").is_err() && all(&[0; 5000]).is_err());
        // Cut anywhere, or with any byte changed: it says so, or what comes out is what was put in.
        for at in (0..zip.len()).step_by(7) {
            assert!(all(&zip[..at]).is_err(), "{at}");
            let mut other = zip.clone();
            other[at] ^= 0x55;
            if let Ok(out) = all(&other) {
                let same = out.iter().zip(&good).filter(|(a, b)| a.1 == b.1).count();
                assert_eq!((out.len(), same), (good.len(), good.len()), "{at}");
            }
        }
        // One that says it is small and is not.
        let mut z = Writer::new(Vec::new());
        z.add("bomba", &vec![0; 1 << 20]).unwrap();
        let mut bomb = z.finish().unwrap();
        let size = (1u32 << 20).to_le_bytes();
        let list = bomb.windows(4).rposition(|w| w == size).unwrap();
        bomb[list..list + 4].copy_from_slice(&10u32.to_le_bytes());
        assert_eq!(all(&bomb).unwrap_err().code, "pack_bad");
    }
}
