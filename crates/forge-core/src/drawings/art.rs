//! The files of the game a drawing is made of: which parts of which pictures its poses are, and where its colours
//! come from.

use super::sheet::{alike, cut, digits, paste, sixteen, Colour, Sheet, COLOURS};
use crate::cover::{closest, merge, read_colours, read_indexed, write_colours, write_indexed, Indexed};
use crate::error::{ForgeError, Result};
use crate::kept::Files;
use crate::pokeart::{write_print, write_sprite};
use std::collections::BTreeMap;

/// Where a pose is: which of the files, and its corner in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct Cell {
    pub file: usize,
    pub at: (usize, usize),
}

/// Where the colours of a drawing come from. A file is a list of colours or a picture with its own inside.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Ink {
    /// A list of its own, or one other drawings use too, and the one of the shiny one. `engine`: the game's own ones,
    /// when they are not in the same files.
    Own { normal: String, shiny: Option<String>, engine: Option<(String, Option<String>)> },
    /// One of the lists that all of its kind share: which files they are in, the one it has, and the game's own.
    Lists { files: Vec<String>, now: usize, engine: usize },
    /// One colour, that the game chooses.
    Print,
    /// A picture of 256 colours, that has its list from this one on.
    Deep { colours: String, from: u8 },
}

/// The colours a print is shown with.
pub(crate) const PRINT: [Colour; 2] = [[248, 248, 248], [96, 96, 96]];
/// Colours in the list of a [`Ink::Deep`].
const DEEP: usize = 32;

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Art {
    /// Of each pose.
    pub size: (usize, usize),
    pub files: Vec<String>,
    pub cells: Vec<Cell>,
    pub ink: Ink,
    /// Its files are Forge's: there is nothing of the game's to go back to.
    pub mine: bool,
    /// A picture may only have the first of its poses. The ones it lacks are like the one before until they are drawn.
    pub grows: bool,
}

/// Every place of a picture where a pose of that size is, row by row.
pub(crate) fn places(img: &Indexed, (w, h): (usize, usize)) -> Vec<(usize, usize)> {
    let (across, down) = (img.w / w.max(1), img.h / h.max(1));
    (0..down).flat_map(|y| (0..across).map(move |x| (x * w, y * h))).collect()
}

/// A picture that has been given a second pose goes back to being as high as it was once the two are the same.
pub(crate) fn shrink(img: &mut Indexed, was: usize) {
    if img.h == 2 * was && img.px[..img.w * was] == img.px[img.w * was..] {
        img.h = was;
        img.px.truncate(img.w * was);
    }
}

pub(crate) fn colours_of(f: &Files, rel: &str, bytes: &[u8]) -> Result<Vec<Colour>> {
    let read =
        if rel.ends_with(".png") { read_indexed(bytes, rel).map(|i| i.colours) } else { read_colours(bytes, rel) };
    read.map_err(|e| f.bad(e.detail))
}

impl Art {
    /// All it is made of, to read it in one go.
    pub(crate) fn rels(&self) -> Vec<String> {
        let mut out = self.files.clone();
        match &self.ink {
            Ink::Own { normal, shiny, engine } => {
                let (first, other) = engine.as_ref().map_or((None, None), |(n, s)| (Some(n), s.as_ref()));
                out.extend([Some(normal), shiny.as_ref(), first, other].into_iter().flatten().cloned())
            }
            Ink::Lists { files, .. } => out.extend(files.iter().cloned()),
            Ink::Deep { colours, .. } => out.push(colours.clone()),
            Ink::Print => {}
        }
        out
    }

    fn bytes(&self, f: &Files, rel: &str, engine: bool) -> Result<Vec<u8>> {
        if engine && !self.mine {
            return f.original(rel);
        }
        // A sign with the words of the world is not the person's: it goes over whatever has been drawn.
        match crate::words::without_signs(f, &[rel])?.remove(rel) {
            Some(bytes) => Ok(bytes),
            None => f.bytes(rel),
        }
    }

    fn picture(&self, f: &Files, rel: &str, engine: bool) -> Result<Indexed> {
        read_indexed(&self.bytes(f, rel, engine)?, rel).map_err(|e| f.bad(e.detail))
    }

    /// Its picture has no place for that pose yet.
    fn lacks(&self, img: &Indexed, c: &Cell) -> bool {
        self.grows && c.at.1 > 0 && c.at.1 >= img.h
    }

    fn list(&self, f: &Files, rel: &str, engine: bool) -> Result<Vec<Colour>> {
        colours_of(f, rel, &self.bytes(f, rel, engine)?)
    }

    /// Every list there is to choose from, if it takes one of the shared ones: the game's, even if one of them is the
    /// person's now for the Pokémon that are theirs.
    pub(crate) fn lists(&self, f: &Files) -> Result<Vec<Vec<Colour>>> {
        let Ink::Lists { files, .. } = &self.ink else { return Ok(Vec::new()) };
        files.iter().map(|rel| Ok(sixteen(&self.list(f, rel, true)?))).collect()
    }

    /// The drawing as it is, or as the game has it (`engine`).
    pub(crate) fn sheet(&self, f: &Files, engine: bool) -> Result<Sheet> {
        let (w, h) = self.size;
        let pictures: Vec<Indexed> =
            self.files.iter().map(|rel| self.picture(f, rel, engine)).collect::<Result<_>>()?;
        let mut poses = Vec::new();
        for c in &self.cells {
            let img = &pictures[c.file];
            if self.lacks(img, c) {
                poses.extend(poses.last().cloned());
                continue;
            }
            if c.at.0 + w > img.w || c.at.1 + h > img.h {
                return Err(f.bad(format!("{}: {}×{}", self.files[c.file], img.w, img.h)));
            }
            poses.push(cut(img, c.at, (w, h)));
        }
        let (mut shiny, mut list) = (None, None);
        let colours = match &self.ink {
            Ink::Own { normal, shiny: other, engine: first } => {
                let first = first.as_ref().filter(|_| engine);
                if let Some(rel) = first.map_or(other.as_ref(), |(_, shiny)| shiny.as_ref()) {
                    shiny = Some(sixteen(&self.list(f, rel, engine)?));
                }
                self.list(f, first.map_or(normal, |(normal, _)| normal), engine)?
            }
            Ink::Lists { files, now, engine: first } => {
                let at = if engine { *first } else { *now };
                list = Some(at);
                self.list(f, files.get(at).ok_or_else(|| f.bad(format!("list {at}")))?, true)?
            }
            Ink::Print => PRINT.to_vec(),
            Ink::Deep { colours, from } => {
                let all = self.list(f, colours, engine)?;
                shallow(&mut poses, &all, *from)
            }
        };
        if poses.iter().flatten().any(|&p| p as usize >= COLOURS) {
            return Err(f.bad(format!("{}: {COLOURS}", self.files.join(", "))));
        }
        let poses = poses.iter().map(|p| digits(p)).collect();
        Ok(Sheet { width: w, height: h, poses, colours: sixteen(&colours), shiny, looks: Vec::new(), list })
    }

    /// Writes only what is not already so. What ends up as the game had it goes back to being the game's.
    pub(crate) fn save(&self, f: &Files, sheet: &Sheet) -> Result<()> {
        let points = sheet.points()?;
        sheet.plain()?;
        if (sheet.width, sheet.height) != self.size || points.len() != self.cells.len() {
            return Err(ForgeError::new("drawing_bad", format!("{}×{}×{}", sheet.width, sheet.height, points.len())));
        }
        if let Ink::Deep { colours, from } = &self.ink {
            return self.save_deep(f, sheet, &points, colours, *from);
        }
        crate::words::lift_signs_of(f, &self.files.iter().map(String::as_str).collect::<Vec<_>>())?;
        let inside = match &self.ink {
            Ink::Own { normal, shiny, engine } => {
                for (rel, colours) in [(Some(normal), Some(&sheet.colours)), (shiny.as_ref(), sheet.shiny.as_ref())] {
                    if let (Some(rel), Some(colours)) = (rel.filter(|r| !r.ends_with(".png")), colours) {
                        self.save_list(f, rel, colours, self.mine || engine.is_some())?;
                    }
                }
                normal.as_str()
            }
            _ => "",
        };
        for (n, rel) in self.files.iter().enumerate() {
            let mut img = self.picture(f, rel, false)?;
            let before = img.px.clone();
            let mut last: Option<&Vec<u8>> = None;
            for (c, pose) in self.cells.iter().zip(&points).filter(|(c, _)| c.file == n) {
                if self.lacks(&img, c) {
                    if last == Some(pose) {
                        continue;
                    }
                    img.h = c.at.1 + self.size.1;
                    img.px.resize(img.w * img.h, 0);
                }
                paste(&mut img, c.at, self.size.0, pose);
                last = Some(pose);
            }
            if self.grows && !self.mine {
                shrink(&mut img, self.picture(f, rel, true)?.h);
            }
            let own = inside == rel;
            if img.px == before && !(own && !alike(&img.colours, &sheet.colours)) {
                continue;
            }
            let bytes = match self.ink {
                Ink::Print => write_print(&img)?,
                // The colours the game took from this file are still the ones of others.
                Ink::Own { engine: Some(_), .. } => {
                    write_sprite(&Indexed { colours: sixteen(&img.colours), ..img.clone() })?
                }
                _ => write_sprite(&Indexed { colours: sheet.colours.clone(), ..img.clone() })?,
            };
            if self.mine {
                f.write(rel, &bytes)?;
                continue;
            }
            let first = self.picture(f, rel, true)?;
            let back = img.px == first.px && (!own || alike(&first.colours, &sheet.colours));
            f.put(rel, (!back).then_some(&bytes[..]))?;
        }
        Ok(())
    }

    /// `mine`: a file of Forge's.
    fn save_list(&self, f: &Files, rel: &str, colours: &[Colour], mine: bool) -> Result<()> {
        if mine {
            return f.write(rel, &write_colours(colours));
        }
        if alike(&self.list(f, rel, false)?, colours) {
            return Ok(());
        }
        let back = alike(&self.list(f, rel, true)?, colours);
        f.put(rel, (!back).then(|| write_colours(colours)).as_deref())
    }

    /// The numbers of these go from `from` on, and their list is longer: what is not used of it stays black.
    fn save_deep(&self, f: &Files, sheet: &Sheet, points: &[Vec<u8>], colours: &str, from: u8) -> Result<()> {
        if sheet.same(&self.sheet(f, false)?) {
            return Ok(());
        }
        if sheet.same(&self.sheet(f, true)?) {
            return [colours, &self.files[0]].into_iter().try_for_each(|rel| f.put(rel, None));
        }
        let mut img = self.picture(f, &self.files[0], false)?;
        for (c, pose) in self.cells.iter().zip(points) {
            let pose: Vec<u8> = pose.iter().map(|&p| if p == 0 { 0 } else { from + p }).collect();
            paste(&mut img, c.at, self.size.0, &pose);
        }
        let mut list = sheet.colours.clone();
        list.resize(DEEP, [0; 3]);
        img.colours.resize(256, [0; 3]);
        img.colours[from as usize..][..DEEP].copy_from_slice(&list);
        f.put(&self.files[0], Some(&write_indexed(&img)?))?;
        f.put(colours, Some(&write_colours(&list)))
    }
}

/// Brings poses painted with a long list down to one of sixteen, and gives that list.
fn shallow(poses: &mut [Vec<u8>], all: &[Colour], from: u8) -> Vec<Colour> {
    let mut count: BTreeMap<u8, u32> = BTreeMap::new();
    for p in poses.iter_mut().flatten() {
        // Only the number 0 is see-through: the first of its list is a colour like the rest.
        *p = if *p < from { 0 } else { *p - from + 1 };
        *count.entry(*p).or_default() += (*p != 0) as u32;
    }
    count.remove(&0);
    let colour = |p: u8| all.get(p as usize - 1).copied().unwrap_or_default();
    // One Forge wrote: nothing to do but to count from the see-through one again.
    if count.keys().all(|&p| p > 1 && (p as usize) <= COLOURS) {
        poses.iter_mut().flatten().for_each(|p| *p = p.saturating_sub(1));
        return sixteen(all);
    }
    let mut of: BTreeMap<Colour, u32> = BTreeMap::new();
    for (&p, n) in &count {
        *of.entry(colour(p).map(|v| v >> 3)).or_default() += n;
    }
    let list = if of.len() < COLOURS { of.keys().copied().collect() } else { merge(&of, COLOURS - 1) };
    let number: BTreeMap<u8, u8> =
        count.keys().map(|&p| (p, closest(&list, colour(p).map(|v| v >> 3)) as u8 + 1)).collect();
    poses.iter_mut().flatten().for_each(|p| *p = number.get(p).copied().unwrap_or(0));
    std::iter::once([0; 3]).chain(list.iter().map(|c| c.map(|v| v << 3))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cover::tests::temp;
    use crate::host::Host;

    const PNG: &str = "graphics/a.png";
    const PAL: &str = "graphics/a.pal";
    const SHINY: &str = "graphics/b.pal";

    fn greys(n: usize) -> Vec<Colour> {
        (0..n).map(|i| [(i % 32) as u8 * 8; 3]).collect()
    }

    /// A project with a picture of three poses of 8×8 in a row, its colours in another file, and one of its own.
    fn project(tag: &str) -> (std::path::PathBuf, String) {
        let dir = temp(tag);
        std::fs::create_dir_all(dir.join("graphics")).unwrap();
        let px: Vec<u8> = (0..8 * 24).map(|i| (i % 24 / 8 + 1) as u8).collect();
        let img = Indexed { w: 24, h: 8, px, colours: greys(16) };
        std::fs::write(dir.join(PNG), write_sprite(&img).unwrap()).unwrap();
        std::fs::write(dir.join(PAL), write_colours(&greys(12))).unwrap();
        std::fs::write(dir.join(SHINY), write_colours(&greys(16))).unwrap();
        let root = dir.to_string_lossy().to_string();
        (dir, root)
    }

    fn art(ink: Ink) -> Art {
        let cell = |n: usize| Cell { file: 0, at: (n * 8, 0) };
        Art { size: (8, 8), files: vec![PNG.into()], cells: vec![cell(0), cell(2)], ink, mine: false, grows: false }
    }

    #[test]
    fn writes_what_changes_and_gives_it_back_whole() {
        let (dir, root) = project("art");
        let read = |rel: &str| std::fs::read(dir.join(rel)).unwrap();
        let first = [PNG, PAL, SHINY].map(read);
        let f = Files::new(&Host::Native, &root, "drawing_file");
        let a = art(Ink::Own { normal: PAL.into(), shiny: Some(SHINY.into()), engine: None });
        let was = a.sheet(&f, false).unwrap();
        assert_eq!(was.poses, ["1".repeat(64), "3".repeat(64)]);
        assert_eq!((was.colours.len(), was.colours[11], was.colours[12]), (16, [88; 3], [0; 3]));
        // the same: nothing is touched
        a.save(&f, &was).unwrap();
        assert_eq!([PNG, PAL, SHINY].map(read), first);
        assert!(!dir.join("forge").exists());
        // one pose: the other file stays as it is, and so does the part nobody drew
        let mut now = was.clone();
        now.poses[1] = "f".repeat(64);
        a.save(&f, &now).unwrap();
        let img = read_indexed(&read(PNG), PNG).unwrap();
        assert_eq!((img.px[0], img.px[8], img.px[16], img.colours.len()), (1, 2, 15, 16));
        assert_eq!([PAL, SHINY].map(read), [first[1].clone(), first[2].clone()]);
        assert_eq!(a.sheet(&f, true).unwrap(), was);
        // only the colours of the shiny one
        now.shiny.as_mut().unwrap()[2] = [248, 0, 0];
        a.save(&f, &now).unwrap();
        assert_eq!(a.sheet(&f, false).unwrap(), now);
        assert_eq!(read(PAL), first[1]);
        // and back, one thing after another
        now.poses[1] = was.poses[1].clone();
        a.save(&f, &now).unwrap();
        assert_eq!(read(PNG), first[0]);
        a.save(&f, &was).unwrap();
        assert_eq!([PNG, PAL, SHINY].map(read), first);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn colours_inside_of_the_picture_and_shared_ones() {
        let (dir, root) = project("art-ink");
        let read = |rel: &str| std::fs::read(dir.join(rel)).unwrap();
        let first = read(PNG);
        let f = Files::new(&Host::Native, &root, "drawing_file");
        let a = art(Ink::Own { normal: PNG.into(), shiny: None, engine: None });
        let was = a.sheet(&f, false).unwrap();
        let mut now = was.clone();
        now.colours[3] = [0, 0, 248];
        a.save(&f, &now).unwrap();
        assert_eq!(a.sheet(&f, false).unwrap(), now);
        a.save(&f, &was).unwrap();
        assert_eq!(read(PNG), first);

        let lists = vec![PAL.to_string(), SHINY.to_string()];
        let a = art(Ink::Lists { files: lists, now: 1, engine: 0 });
        assert_eq!((a.sheet(&f, false).unwrap().list, a.sheet(&f, true).unwrap().list), (Some(1), Some(0)));
        assert_eq!(a.lists(&f).unwrap().len(), 2);
        // the ones everybody uses are not written
        a.save(&f, &now).unwrap();
        assert_eq!(read(PNG), first);

        let a = art(Ink::Print);
        let mut print = a.sheet(&f, false).unwrap();
        print.poses = vec!["01".repeat(32), "0".repeat(64)];
        a.save(&f, &print).unwrap();
        let img = read_indexed(&read(PNG), PNG).unwrap();
        assert_eq!((img.colours.len(), &img.px[..4]), (2, &[0, 1, 0, 1][..]));
        let wrong = Sheet { width: 16, height: 4, ..print };
        assert_eq!(a.save(&f, &wrong).unwrap_err().code, "drawing_bad");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_picture_with_a_long_list() {
        let (dir, root) = project("art-deep");
        let read = |rel: &str| std::fs::read(dir.join(rel)).unwrap();
        let px = (0..64).map(|i| if i < 8 { 0 } else { 64 + (i % 32) as u8 }).collect();
        std::fs::write(dir.join(PNG), write_indexed(&Indexed { w: 8, h: 8, px, colours: greys(256) }).unwrap())
            .unwrap();
        std::fs::write(dir.join(PAL), write_colours(&(0..32).map(|i| [i * 8, 0, 0]).collect::<Vec<_>>())).unwrap();
        let first = [PNG, PAL].map(read);
        let f = Files::new(&Host::Native, &root, "drawing_file");
        let mut a = art(Ink::Deep { colours: PAL.into(), from: 64 });
        a.cells.truncate(1);
        let was = a.sheet(&f, false).unwrap();
        assert!(was.poses[0].starts_with("00000000") && !was.poses[0][8..].contains('0'));
        a.save(&f, &was).unwrap();
        assert_eq!([PNG, PAL].map(read), first);
        let mut now = was.clone();
        now.colours[4] = [0, 248, 0];
        now.poses[0].replace_range(0..3, "444");
        a.save(&f, &now).unwrap();
        assert_eq!(a.sheet(&f, false).unwrap(), now);
        let img = read_indexed(&read(PNG), PNG).unwrap();
        assert_eq!((img.px[0], img.px[4]), (68, 0));
        a.save(&f, &was).unwrap();
        assert_eq!([PNG, PAL].map(read), first);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
