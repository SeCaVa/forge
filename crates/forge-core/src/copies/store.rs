//! Where the copies of a project are: a git repository of Forge's own inside the project (`forge/copias`), with its own
//! index and its own references. The person's git, if there is one, is only looked at the first time, to borrow what it
//! already has kept of the engine: its branch, its index and its history are never touched, and nothing of the copies
//! needs it afterwards.
//!
//! git is what there is inside WSL for this: it knows what has changed among thirty thousand files in a moment, without
//! one trip from Windows for each. All of it runs there, in one go for each thing asked.

use crate::error::{cause, ForgeError, Result};
use crate::host::Host;
use std::io::{Read, Write};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::mpsc;
use std::time::Duration;

/// The folder of the copies, inside the project.
pub(super) const DIR: &str = "forge/copias";
/// Longest that one thing asked of git may take. The first copy of a project without git reads all of it.
const LIMIT: Duration = Duration::from_secs(300);

/// What the engine makes when the game is made, of what its own list of ignored files names (`.gitignore`). A file is
/// left out of the copies only when both lists have it: what a project ignores and is not here (the settings of
/// Porymap, somebody's tools) is kept, and so is what is here and a project keeps by hand.
const COMPILED: &str = "\
*.o
*.i
*.a
*.elf
*.gba
*.map
*.sym
*.dump
*.ddump
*.sav
*.sa[0-9]
*.sg[0-9m]
*.ss[0-9]
*.sna
/poke*-*.png
*.1bpp
*.4bpp
*.8bpp
*.gbapal
*.lz
*.smol
*.fastSmol
*.smolTM
*.rl
*.rlfast
*.latfont
*.hwjpnfont
*.fwjpnfont
/graphics/unused/redyellowgreen_frame.bin
/sound/**/*.bin
/sound/songs/midi/*.s
/data/maps/**/connections.inc
/data/maps/**/events.inc
/data/maps/**/header.inc
/data/maps/headers.inc
/data/maps/groups.inc
/data/layouts/layouts.inc
/data/layouts/layouts_table.inc
/include/constants/heal_locations.h
/include/constants/layouts.h
/include/constants/map_event_ids.h
/include/constants/map_groups.h
/include/constants/region_map_sections.h
/include/constants/script_commands.h
/include/constants/wild_encounter.h
/src/data/map_group_count.h
/src/data/battle_partners.h
/src/data/pokemon/teachable_learnsets.h
/src/data/trainers.h
/src/data/trainers_frlg.h
/src/data/debug_trainers.h
/src/data/tutor_moves.h
/src/data/heal_locations.h
/src/data/wild_encounters.h
/src/data/region_map/region_map_entries.h
/src/data/mining_minigame/enums.h
/src/data/mining_minigame/objects.h
/src/data/mining_minigame/tile_data.h
/test/battle/trainer_control.h
/test/battle/partner_control.h
/tools/**
!/tools/**/
!/tools/**/*.c
!/tools/**/*.cpp
!/tools/**/*.h
!/tools/**/*.py
!/tools/**/Makefile
!/tools/mgba/**
/docs/book/
__pycache__/
.map_version
.fuse_hidden*
.DS_Store
Thumbs.db
*.Identifier
!/forge/**
";

/// What is never in a copy: the copies themselves, a change that is being written, what the compiler makes and what goes
/// with the saved games, that stay as they are on going back to one.
const NEVER: &str = "\
/build/
/forge/copias/
/forge/pendiente.json
/forge/pendiente.json.*
/forge/partidas_vigiladas.txt
.forge_prueba
";

/// What every script begins with. Nothing of the settings of whoever uses the computer, nor of a git around the
/// project, has a say in it; and the files are kept as they are, byte for byte, whatever the engine says of line ends.
const BEGIN: &str = r#"umask 022;
unset GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE GIT_OBJECT_DIRECTORY GIT_ALTERNATE_OBJECT_DIRECTORIES GIT_COMMON_DIR GIT_NAMESPACE GIT_ATTR_SOURCE GIT_CONFIG_PARAMETERS GIT_CONFIG_COUNT GIT_CONFIG GIT_DEFAULT_HASH;
export LC_ALL=C.UTF-8 GIT_CONFIG_NOSYSTEM=1 GIT_CONFIG_GLOBAL=/dev/null GIT_TERMINAL_PROMPT=0 GIT_AUTHOR_NAME=SeCaVa-Forge GIT_AUTHOR_EMAIL=forge@localhost GIT_COMMITTER_NAME=SeCaVa-Forge GIT_COMMITTER_EMAIL=forge@localhost;
D=forge/copias;
g() { GIT_DIR="$D" GIT_WORK_TREE=. GIT_INDEX_FILE="$D/index" git -c core.fsmonitor=false -c core.untrackedCache=false -c core.splitIndex=false -c core.hooksPath=/dev/null -c core.excludesFile=/dev/null -c core.attributesFile=/dev/null -c core.autocrlf=false -c core.safecrlf=false -c core.fileMode=true -c core.symlinks=true -c core.ignoreCase=false -c core.precomposeUnicode=false -c core.quotePath=false -c core.compression=1 -c core.logAllRefUpdates=false -c gc.auto=0 "$@"; };
no() { echo "$2" >&2; exit "$1"; };
command -v git > /dev/null || no 72 git;
if [ -L forge ] || [ -L "$D" ]; then no 71 "$D"; fi;
"#;

/// Makes the folder of the copies if it is not there, and leaves it alone if it is. `listo` is the last thing made:
/// without it, whatever cut it short, it starts again over what there was.
///
/// What the project's own git has kept of the engine is linked, not copied: it takes no room, and it stays when that
/// git throws its own away. A disk where files cannot be linked gets them copied.
///
/// What git was writing when something cut it short is thrown away: it can be as large as the project, and nobody else
/// would. Only the one whose turn it is does it, as nobody is writing then.
const MAKE: &str = r#"sweep() { rm -f "$D"/objects/pack/tmp_* "$D"/objects/??/tmp_* "$D"/objects/tmp_*; };
mkdir -p "$D" || no 1 "$D";
if command -v flock > /dev/null; then exec 9> "$D/turno" && flock -w 60 9 || no 73 turno; sweep; fi;
if [ ! -e "$D/listo" ]; then
  git init -q --bare --template= --object-format=sha1 "$D" 2> /dev/null || git init -q --bare --template= "$D" || no 1 "$D";
  mkdir -p "$D/info" && echo '*' > "$D/.gitignore" && rm -f "$D/index" "$D/index.lock" || no 1 "$D";
fi;
printf '[core]\n\trepositoryformatversion = 0\n\tfilemode = true\n\tbare = true\n' > "$D/config" &&
echo '* -text -filter -ident -eol -working-tree-encoding' > "$D/info/attributes" &&
printf %s "$1" | tr ' ' '\n' > "$D/info/nunca" && printf %s "$2" | tr ' ' '\n' > "$D/info/fabricado" || no 1 "$D/info";
rm -f "$D/index.lock";
BIG='-c core.bigFileThreshold=512m';
if [ ! -e "$D/listo" ]; then
  BIG='-c core.bigFileThreshold=1';
  if [ -e .git ] && [ "$(git rev-parse --show-object-format 2> /dev/null)" != sha256 ] && P=$(git rev-parse --git-path objects/pack 2> /dev/null); then
    for f in "$P"/pack-*.pack; do
      [ -e "${f%.pack}.idx" ] || continue;
      n=$(basename "$f" .pack);
      echo forge > "$D/objects/pack/$n.keep";
      for x in pack idx; do
        [ "${f%.pack}.$x" -ef "$D/objects/pack/$n.$x" ] || ln -f "${f%.pack}.$x" "$D/objects/pack/$n.$x" 2> /dev/null || cp -f "${f%.pack}.$x" "$D/objects/pack/$n.$x" || no 1 "$D/objects/pack";
      done;
    done;
    H=$(git rev-parse -q --verify 'HEAD^{tree}' 2> /dev/null) && g read-tree "$H" 2> /dev/null && g ls-tree --name-only "$H" > "$D/info/motor" || rm -f "$D/index" "$D/index.lock";
  fi;
fi;
"#;

/// Leaves the index of the copies as the files of the project are now, and in `T` the tree of all of it. It fails if a
/// folder or a file cannot be read: a copy without them would take them away on going back to it. Nor does it look at a
/// project where another Forge is in the middle of a change.
///
/// The index is told first which files are the same with another date: otherwise each would be read every time.
///
/// The list of what is never kept goes the last: the last one to name a file is the one that counts.
///
/// Folders with a git of their own inside the project are not looked into by git: their files are found by name.
///
/// When git cannot make it out, it is tried once more reading every file again: an index that is broken, or something
/// that was written down and is lost, is of no harm as long as the project is there. On a disk with no room left even
/// the complaints of git are lost: whether there is any is asked apart, before what git left half written is thrown away.
const LOOK: &str = r#"gather() {
  W=74;
  g update-index -q --refresh > /dev/null 2>&1;
  { g diff-files -z --name-only && g ls-files -z -o -X "$D/info/nunca" --exclude-per-directory=.gitignore && g ls-files -z -o -X "$D/info/fabricado" -X "$D/info/nunca"; } > "$D/lista" 2> "$D/quejas" && [ ! -s "$D/quejas" ] || return 1;
  if grep -qz '/$' "$D/lista" 2> /dev/null; then
    grep -z '/$' "$D/lista" | sort -zu | xargs -0 -I '{}' find './{}' -name .git -prune -o '(' -type f -o -type l ')' -print0 > "$D/dentro" 2> "$D/quejas" || return 1;
    cat "$D/dentro" >> "$D/lista"; rm -f "$D/dentro";
  fi;
  g $BIG update-index -z --add --replace --remove --stdin < "$D/lista" 2> "$D/quejas" || return 1;
  W=1;
  T=$(g write-tree 2> "$D/quejas");
};
room() { S=$({ head -c 65536 /dev/zero > "$D/hueco"; } 2>&1 | grep 'No space left\|quota exceeded'); rm -f "$D/hueco"; [ -z "$S" ]; };
lost() { S="$S $(cat "$D/quejas")"; rm -f "$D/lista" "$D/quejas" "$D/index.lock"; if command -v flock > /dev/null; then sweep; fi; no "$W" "$S"; };
look() {
  [ ! -e forge/pendiente.json ] || no 73 pendiente;
  gather || {
    { room && ! grep -q 'ermission denied' "$D/quejas" && { rm -f "$D/index" "$D/index.lock"; BIG='-c core.bigFileThreshold=1'; gather; }; } || { [ -n "$S" ] || room; lost; };
    [ -n "$T" ] || lost;
  };
  rm -f "$D/lista" "$D/quejas";
  [ ! -e forge/pendiente.json ] || no 73 pendiente;
};
T=;
S=;
"#;

/// Every copy, with what is written down in it.
const LIST: &str = r#"if [ -e "$D/listo" ]; then
  g for-each-ref --format='%(objectname) %(refname)' refs/copias 2> /dev/null | g cat-file --batch='%(objecttype) %(objectsize) %(rest)' 2> /dev/null;
fi;
true"#;

/// The two lists of files, in one line each for the command line of Windows.
fn never() -> String {
    NEVER.replace('\n', " ")
}

pub(super) fn compiled() -> String {
    COMPILED.replace('\n', " ")
}

/// What git says of a copy: when it is, what it is of and what was written down with it.
pub(super) struct Ref {
    pub id: String,
    pub tree: String,
    pub note: String,
}

/// When keeping the project as it is needs no new copy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Unless {
    Never,
    /// The last one there is has the same.
    Last,
    /// Any of them has the same.
    Any,
}

/// What came of keeping the project as it is.
pub(super) struct Kept {
    pub tree: String,
    /// The copy that has it: the one that was made, or one there was already with the same.
    pub id: String,
    pub new: bool,
    /// Every copy there is now, the oldest first.
    pub all: Vec<Ref>,
}

/// A file that is not the same in two trees.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Diff {
    pub path: String,
    /// The kind of file in each of the two (`100644`, `100755` if it can be run, `120000` a link), and what it holds.
    /// `None` where it is not there.
    pub from: Option<(u32, String)>,
    pub to: Option<(u32, String)>,
}

pub(super) struct Store<'a> {
    pub host: &'a Host,
    pub root: &'a str,
}

const LINK: u32 = 0o120000;
const REPO: u32 = 0o160000;

impl Diff {
    /// Links are kept in a copy and left alone on going back: nothing is ever written through one.
    pub fn odd(&self) -> bool {
        let odd = |side: &Option<(u32, String)>| side.as_ref().is_some_and(|(mode, _)| [LINK, REPO].contains(mode));
        odd(&self.from) || odd(&self.to)
    }

    pub fn same_contents(&self) -> bool {
        matches!((&self.from, &self.to), (Some((_, a)), Some((_, b))) if a == b)
    }
}

/// Reads what [`LIST`] answers: every copy, the oldest first.
fn listed(out: &[u8]) -> Vec<Ref> {
    let mut all = Vec::new();
    let mut rest = out;
    while let Some(end) = rest.iter().position(|b| *b == b'\n') {
        let head = String::from_utf8_lossy(&rest[..end]).into_owned();
        rest = &rest[end + 1..];
        let parts: Vec<&str> = head.split(' ').collect();
        // «<name> missing»: a reference to nothing.
        let ["commit", size, name] = parts[..] else { continue };
        let Some(body) = size.parse::<usize>().ok().and_then(|size| rest.get(..size)) else { break };
        rest = rest.get(body.len() + 1..).unwrap_or_default();
        let text = String::from_utf8_lossy(body);
        let tree = text.lines().next().and_then(|l| l.strip_prefix("tree "));
        let note = text.split_once("\n\n").map(|(_, note)| note.trim());
        if let (Some(tree), Some(note), Some(id)) = (tree, note, name.strip_prefix("refs/copias/")) {
            all.push(Ref { id: id.to_string(), tree: tree.to_string(), note: note.to_string() });
        }
    }
    all.sort_by(|a, b| a.id.cmp(&b.id));
    all
}

/// Runs a program giving it something to read, and gives back how it ended, what it answered and what it complained of.
pub(super) fn ran(mut command: Command, input: Vec<u8>) -> Result<(ExitStatus, Vec<u8>, String)> {
    command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = command.spawn()?;
    let mut stdin = child.stdin.take().expect("piped");
    std::thread::spawn(move || {
        let _ = stdin.write_all(&input);
    });
    let (says, hears) = mpsc::channel();
    let listen = |mut from: Box<dyn Read + Send>, error: bool| {
        let says = says.clone();
        std::thread::spawn(move || {
            let mut all = Vec::new();
            let read = from.read_to_end(&mut all);
            let _ = says.send((error, read.map(|_| all)));
        });
    };
    listen(Box::new(child.stdout.take().expect("piped")), false);
    listen(Box::new(child.stderr.take().expect("piped")), true);
    let (mut out, mut said) = (Vec::new(), Vec::new());
    for _ in 0..2 {
        match hears.recv_timeout(LIMIT) {
            Ok((error, Ok(all))) => *if error { &mut said } else { &mut out } = all,
            Ok((_, Err(e))) => return Err(e.into()),
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(ForgeError::new("copies_slow", ""));
            }
        }
    }
    Ok((child.wait()?, out, String::from_utf8_lossy(&said).trim().to_string()))
}

impl Store<'_> {
    /// Runs a script in the folder of the project and gives back what it answers. It changes nothing of the project.
    pub fn run(&self, script: &str, args: &[&str], input: Vec<u8>) -> Result<Vec<u8>> {
        // In one line for the command line of Windows.
        let whole = [BEGIN, script].concat().replace('\n', " ");
        let all: Vec<&str> = ["-c", &whole, "forge"].into_iter().chain(args.iter().copied()).collect();
        let (ended, out, said) = ran(self.host.reader("sh", &all, Some(self.root)), input)?;
        if ended.success() {
            return Ok(out);
        }
        let code = match (ended.code(), cause(&said)) {
            (_, Some(why)) => why,
            (Some(71), _) => "save_through_link",
            (Some(72), _) => "copies_git",
            (Some(73), _) => "copies_busy",
            (Some(74), _) => "copies_unreadable",
            (Some(75), _) => "copies_gone",
            (Some(76), _) => "copies_broken",
            _ => "copies_failed",
        };
        Err(ForgeError::new(code, said))
    }

    /// Gets the folder of the copies ready, with what the project holds now already in it, while the project may go on
    /// changing: what comes after only has to look at what is different. It is long only the first time.
    pub fn prime(&self) -> Result<()> {
        if crate::fsx::exists(self.host.file(self.root, &format!("{DIR}/listo"))) {
            return Ok(());
        }
        let script = [MAKE, LOOK, "look; : > \"$D/listo\""].concat();
        self.run(&script, &[&never(), &compiled()], Vec::new()).map(drop)
    }

    /// The tree of the project as it is now.
    pub fn now(&self) -> Result<String> {
        let script = [MAKE, LOOK, "look; : > \"$D/listo\"; echo \"$T\""].concat();
        let out = self.run(&script, &[&never(), &compiled()], Vec::new())?;
        Ok(String::from_utf8_lossy(&out).trim().to_string())
    }

    /// Keeps the project as it is now as the copy `id`, with `note` written down with it. Its reference is the last
    /// thing written, once everything it needs is on the disk: a copy that is in the list is whole. `unless` says when no copy
    /// is made. `id` may end up being a later one, so that they are always in the order
    /// they were made, whatever the clock says.
    pub fn keep(&self, id: u64, note: &str, unless: Unless) -> Result<Kept> {
        // All of it is looked for, also what other copies already have: it takes a moment, and it is the time to know.
        const KEEP: &str = r#"look;
A=$3;
O=$(g for-each-ref --format='%(refname)' refs/copias 2> /dev/null | sed 's|.*/||' | sort -n | tail -n 1);
if [ "${O:-0}" -ge "$A" ]; then A=$((O + 1)); fi;
E=$(g for-each-ref --format='%(objectname)^{tree} %(refname)' refs/copias 2> /dev/null | g cat-file --batch-check='%(objectname) %(rest)' 2> /dev/null | sed -n "s|^$T refs/copias/||p" | sort -n | tail -n 1);
case "$5" in siempre) E=;; ultima) [ "$E" = "$O" ] || E=;; esac;
if [ -z "$E" ]; then
  if ! g rev-list --objects --quiet "$T" 2> "$D/quejas"; then
    rm -f "$D/index"; BIG='-c core.bigFileThreshold=1'; look;
    g rev-list --objects --quiet "$T" 2> "$D/quejas" || no 76 "$(cat "$D/quejas")";
  fi;
  rm -f "$D/quejas";
  C=$(printf '%s\n' "$4" | g commit-tree "$T") || no 1 commit-tree;
  sync -f "$D" 2> /dev/null || sync;
  g update-ref "refs/copias/$A" "$C" "" || no 1 update-ref;
  sync -f "$D" 2> /dev/null || sync;
fi;
: > "$D/listo";
echo "$T $A ${E:-nueva}";
"#;
        let script = [MAKE, LOOK, KEEP, LIST].concat();
        let unless = match unless {
            Unless::Never => "siempre",
            Unless::Last => "ultima",
            Unless::Any => "",
        };
        let out = self.run(&script, &[&never(), &compiled(), &id.to_string(), note, unless], Vec::new())?;
        let bad = || ForgeError::new("copies_failed", "keep");
        let end = out.iter().position(|b| *b == b'\n').ok_or_else(bad)?;
        let said = String::from_utf8_lossy(&out[..end]).into_owned();
        let [tree, id, same] = said.split(' ').collect::<Vec<_>>()[..] else { return Err(bad()) };
        let new = same == "nueva";
        let id = if new { id } else { same }.to_string();
        Ok(Kept { tree: tree.to_string(), id, new, all: listed(&out[end + 1..]) })
    }

    /// Writes something else down with a copy that is there.
    pub fn rewrite(&self, id: &str, note: &str) -> Result<()> {
        const REWRITE: &str = r#"O=$(g rev-parse -q --verify "refs/copias/$3") || no 75 "$3";
C=$(printf '%s\n' "$4" | g commit-tree "$O^{tree}") || no 1 commit-tree;
sync -f "$D" 2> /dev/null || sync;
g update-ref "refs/copias/$3" "$C" "$O" || no 1 update-ref"#;
        self.run(&[MAKE, REWRITE].concat(), &[&never(), &compiled(), id, note], Vec::new()).map(drop)
    }

    /// Takes copies off the list. What only they had goes later, when enough has gathered to be worth it: never what
    /// has just been written, which may be of a copy that another window is making.
    pub fn drop(&self, ids: &[&str]) -> Result<()> {
        const DROP: &str = r#"while read -r i; do g update-ref -d "refs/copias/$i" || no 1 "$i"; done;
if [ "$(find "$D/objects" -type f -path '*/??/*' | wc -l)" -gt 6000 ]; then g gc -q --prune=2.days.ago 2> /dev/null; fi;
true"#;
        let list: String = ids.iter().map(|id| format!("{id}\n")).collect();
        self.run(&[MAKE, DROP].concat(), &[&never(), &compiled()], list.into_bytes()).map(drop)
    }

    /// Every copy, the oldest first. One whose reference cannot be followed is left out: the rest are still there.
    pub fn refs(&self) -> Result<Vec<Ref>> {
        Ok(listed(&self.run(LIST, &[], Vec::new())?))
    }

    /// What differs in each of those pairs of trees.
    pub fn diffs(&self, pairs: &[(&str, &str)]) -> Result<Vec<Vec<Diff>>> {
        let list: String = pairs.iter().map(|(a, b)| format!("{a} {b}\n")).collect();
        let out = self.run("g diff-tree --stdin -r -z --raw --no-renames --no-abbrev", &[], list.into_bytes())?;
        let mut all: Vec<Vec<Diff>> = Vec::new();
        let mut rest = out.as_slice();
        let bad = || ForgeError::new("copies_failed", "diff-tree");
        while let Some(first) = rest.first() {
            if *first != b':' {
                let end = rest.iter().position(|b| *b == b'\n').ok_or_else(bad)?;
                rest = &rest[end + 1..];
                all.push(Vec::new());
                continue;
            }
            let mut parts = rest.splitn(3, |b| *b == 0);
            let (head, path) = (parts.next().ok_or_else(bad)?, parts.next().ok_or_else(bad)?);
            rest = parts.next().unwrap_or_default();
            let head = String::from_utf8_lossy(&head[1..]).into_owned();
            let [mode_a, mode_b, a, b, _] = head.split(' ').collect::<Vec<_>>()[..] else { return Err(bad()) };
            let side = |mode: &str, id: &str| match u32::from_str_radix(mode, 8) {
                Ok(0) | Err(_) => None,
                Ok(mode) => Some((mode, id.to_string())),
            };
            // A name this program cannot write is one it cannot put back either.
            let Ok(path) = String::from_utf8(path.to_vec()) else { continue };
            all.last_mut().ok_or_else(bad)?.push(Diff { path, from: side(mode_a, a), to: side(mode_b, b) });
        }
        if all.len() != pairs.len() {
            return Err(bad());
        }
        Ok(all)
    }

    /// What those files held, in the order they are asked for.
    pub fn contents(&self, ids: &[&str]) -> Result<Vec<Vec<u8>>> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let list: String = ids.iter().map(|id| format!("{id}\n")).collect();
        let out = self.run("g cat-file --batch='%(objectsize)'", &[], list.into_bytes())?;
        let broken = |i: usize| ForgeError::new("copies_broken", ids[i]);
        let (mut all, mut rest) = (Vec::with_capacity(ids.len()), out.as_slice());
        for i in 0..ids.len() {
            let end = rest.iter().position(|b| *b == b'\n').ok_or_else(|| broken(i))?;
            // «<id> missing» is no number.
            let size: usize =
                std::str::from_utf8(&rest[..end]).ok().and_then(|n| n.parse().ok()).ok_or_else(|| broken(i))?;
            rest = &rest[end + 1..];
            all.push(rest.get(..size).ok_or_else(|| broken(i))?.to_vec());
            rest = rest.get(size + 1..).ok_or_else(|| broken(i))?;
        }
        Ok(all)
    }

    /// The names of what the engine came with right in its folder, where git could tell. See [`super::theirs`].
    pub fn top(&self) -> Vec<String> {
        let list = crate::fsx::read_to_string(self.host.file(self.root, &format!("{DIR}/info/motor")));
        list.unwrap_or_default().lines().map(str::to_string).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scripts_know_the_name_of_the_note_of_a_change() {
        assert!(LOOK.contains(crate::fsx::NOTE) && NEVER.contains(crate::fsx::NOTE));
        assert!(BEGIN.contains(DIR) && NEVER.contains(DIR));
        assert!(NEVER.contains(&format!("\n/{}\n", crate::mapedit::GUARDED)));
        // Each list goes in one argument with its lines apart by spaces.
        assert!(!NEVER.contains(' ') && !COMPILED.contains(' '));
    }
}
