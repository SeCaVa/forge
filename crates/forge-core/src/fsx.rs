//! File access that survives WSL dozing off, and that does not go for the files of a project one at a time.
//!
//! On Windows the project lives inside WSL and Forge reads it through
//! `\\wsl.localhost\<distro>\…`. When nothing has run in the distribution for
//! a while Windows stops it, and the next file access can fail with a network
//! error («Se agotó el tiempo de espera del semáforo», os error 121) while it
//! starts again. These functions mirror `std::fs`: on such an error they wake
//! the distribution and try again. Every module uses them as `fs`.
//!
//! Every access through that path is also a trip into WSL and back. A stretch of code that reads many files
//! asks for them first with [`warm`], which brings them all in one trip.
//!
//! And a change is rarely one file. [`together`] holds the files of a change back until all of them are
//! known and then writes them in a way that a cut in the middle cannot leave half done.

use crate::error::{ForgeError, Result};
use crate::host::{Host, NOWHERE};
use serde::{Deserialize, Serialize};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, TryLockError};
use std::time::{Duration, Instant};

/// Pauses between attempts, in milliseconds. The distribution is woken before each.
const WAITS: [u64; 4] = [250, 1000, 2000, 4000];
/// After giving up, later accesses fail at once for this long instead of each
/// waiting its own turn (a screen may read hundreds of files).
const GIVE_UP_FOR: Duration = Duration::from_secs(10);
/// Longest wait for the distribution to answer.
const WAKE_LIMIT: Duration = Duration::from_secs(20);

/// Windows errors of a network path that is not answering right now:
/// REM_NOT_LIST, BAD_NETPATH, DEV_NOT_EXIST, UNEXP_NET_ERR, NETNAME_DELETED,
/// BAD_NET_NAME, SEM_TIMEOUT, NETWORK_UNREACHABLE, TIMEOUT.
const LOST: [i32; 9] = [51, 53, 55, 59, 64, 67, 121, 1231, 1460];

/// Whether an error of that kind and with that number says that the files have stopped answering.
fn lost(kind: io::ErrorKind, code: Option<i32>) -> bool {
    kind == io::ErrorKind::TimedOut || code.is_some_and(|c| LOST.contains(&c))
}

fn transient(e: &io::Error) -> bool {
    lost(e.kind(), e.raw_os_error())
}

/// Whether an error of that kind and with that number says that what was asked for is not there. «Not found» by
/// itself does not: it is also the kind Rust gives two of the numbers above (53 and 67, the machine or the share
/// that Windows cannot find), which is what a WSL that has stopped answering can look like.
fn gone(kind: io::ErrorKind, code: Option<i32>) -> bool {
    kind == io::ErrorKind::NotFound && !lost(kind, code)
}

/// Whether an error says that the file or folder asked for is not there. Every «is it missing?» goes through
/// here: a project that cannot be reached is not a project where that file is missing, and taking one for the
/// other ends in writing a new file over the one that could not be read.
pub fn absent(e: &io::Error) -> bool {
    gone(e.kind(), e.raw_os_error())
}

/// Whether an error text (as shown in `ForgeError::detail`) is one of those.
pub fn lost_wsl(detail: &str) -> bool {
    LOST.iter().any(|c| detail.contains(&format!("(os error {c})")))
}

/// `\\wsl.localhost\Ubuntu\home\…` or `\\wsl$\Ubuntu\…` → `Ubuntu`.
fn wsl_distro(path: &Path) -> Option<String> {
    let text = path.to_string_lossy();
    let rest = text.strip_prefix("\\\\wsl.localhost\\").or_else(|| text.strip_prefix("\\\\wsl$\\"))?;
    let distro = rest.split('\\').next()?;
    (!distro.is_empty()).then(|| distro.to_string())
}

/// Starts the distribution (running any command does) and waits for it.
fn wake(distro: &str) {
    let host = Host::Wsl { distro: distro.to_string() };
    let mut command = host.reader("true", &[], None);
    command.stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    let Ok(mut child) = command.spawn() else { return };
    let start = Instant::now();
    while let Ok(None) = child.try_wait() {
        if start.elapsed() > WAKE_LIMIT {
            let _ = child.kill();
            let _ = child.wait();
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    // What kept it awake went with it.
    if child.wait().is_ok_and(|s| s.success()) {
        host.keep_awake();
    }
}

/// Remembers that WSL did not come back, so the next accesses do not wait again.
#[derive(Default)]
struct Breaker(Mutex<Option<Instant>>);

impl Breaker {
    fn open(&self) -> bool {
        self.0.lock().map(|t| t.is_some_and(|t| t.elapsed() < GIVE_UP_FOR)).unwrap_or(false)
    }
    fn set(&self, on: bool) {
        if let Ok(mut t) = self.0.lock() {
            *t = on.then(Instant::now);
        }
    }
}

static BREAKER: Breaker = Breaker(Mutex::new(None));

fn retry_with<T>(
    path: &Path,
    breaker: &Breaker,
    mut op: impl FnMut() -> io::Result<T>,
    mut wake: impl FnMut(&str),
    mut sleep: impl FnMut(u64),
) -> io::Result<T> {
    let first = op();
    let (Err(e), Some(distro)) = (&first, wsl_distro(path)) else { return first };
    if !transient(e) || breaker.open() {
        return first;
    }
    let mut last = first;
    for wait in WAITS {
        wake(&distro);
        sleep(wait);
        last = op();
        match &last {
            Err(e) if transient(e) => continue,
            _ => {
                breaker.set(false);
                return last;
            }
        }
    }
    breaker.set(true);
    last
}

thread_local! {
    /// While it is set this thread goes to the files once and takes what it gets: it neither wakes WSL nor
    /// waits for it.
    static QUICK: Cell<bool> = const { Cell::new(false) };
}

/// Sets `QUICK` for as long as it lives.
struct Quick(bool);

impl Quick {
    fn on() -> Quick {
        Quick(QUICK.with(|q| q.replace(true)))
    }
}

impl Drop for Quick {
    fn drop(&mut self) {
        QUICK.with(|q| q.set(self.0));
    }
}

thread_local! {
    /// The first time, since it was last asked, that the files did not answer this thread whatever it tried:
    /// which file and how. [`whole`] and [`together`] ask, because not everything that goes to the files says
    /// so: «is it there?» answers no, and a caller may take a file that cannot be read for one that is empty.
    static UNANSWERED: RefCell<Option<String>> = const { RefCell::new(None) };
    /// How many [`whole`] this thread is inside of.
    static ASKED: Cell<usize> = const { Cell::new(0) };
}

/// What is noted in `UNANSWERED`, leaving `left` there instead.
fn unanswered(left: Option<String>) -> Option<String> {
    UNANSWERED.with(|u| u.replace(left))
}

/// Does one thing the app was asked for, and does not let it answer with what it made of files that had
/// stopped answering.
///
/// Not everything that goes to the files says that it could not: «is it there?» answers no, and here and
/// there what cannot be read is taken for what is not there. A screen drawn from such an answer shows a
/// project with things missing, and saving from that screen would write them away for good. So when `asked`
/// answers and, while it worked, the files gave up on this thread, the answer is that failure: code `io`,
/// with the file and what the system said.
///
/// The same when it fails: what it says is wrong may be something it worked out from those files, that a
/// file is missing when it only did not answer, and the person would be sent after the wrong thing.
///
/// What says by itself that it could not does not count: [`finish`], and the writing of a change, which ends
/// the way [`together`] tells and keeps its own words. One of these inside another answers for what happens
/// inside it, and the one around it for all of it.
pub fn whole<T>(asked: impl FnOnce() -> Result<T>) -> Result<T> {
    struct Inside;
    impl Drop for Inside {
        fn drop(&mut self) {
            ASKED.with(|a| a.set(a.get() - 1));
        }
    }
    // What came before is the concern of whoever asked for it, if anybody did: of a thing that this one is
    // part of.
    let part = ASKED.with(Cell::get) > 0;
    let before = unanswered(None);
    ASKED.with(|a| a.set(a.get() + 1));
    let inside = Inside;
    let out = asked();
    drop(inside);
    let lost = unanswered(None);
    // And that one hears of what happened here as well, whatever it makes of how this ends.
    if part {
        unanswered(before.or_else(|| lost.clone()));
    }
    match (out, lost) {
        (Err(e), Some(_)) if e.code == "io" || e.code.starts_with("save_") => Err(e),
        (_, Some(lost)) => Err(ForgeError::new("io", lost)),
        (out, None) => out,
    }
}

fn retry<T>(path: &Path, kind: Trip, mut op: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    trip(kind);
    let out = if QUICK.with(Cell::get) {
        op()
    } else {
        #[cfg(test)]
        PATIENT.with(|p| p.set(p.get() + 1));
        retry_with(path, &BREAKER, op, wake, |ms| std::thread::sleep(Duration::from_millis(ms)))
    };
    if let Err(e) = out.as_ref() {
        if transient(e) {
            UNANSWERED.with(|u| {
                u.borrow_mut().get_or_insert_with(|| format!("{}: {e}", path.display()));
            });
        }
    }
    out
}

/// What the files answer to one thing that is asked of them. Whatever is made of the answer comes after it,
/// so that the tests, which make the files stop answering here (see `cut_now`), go the same way as a real
/// failure does.
fn answered<T>(ask: impl FnOnce() -> io::Result<T>) -> io::Result<T> {
    #[cfg(test)]
    cut_now()?;
    ask()
}

/// The ways of going to the files of a project. From Windows each one is a trip into WSL and back.
#[derive(Clone, Copy)]
enum Trip {
    /// Reading a file.
    Read,
    /// Asking whether something is there.
    Ask,
    /// Listing a folder.
    List,
    /// Writing a file, or making or removing a folder.
    Write,
    /// Writing a file of a change and having the disk keep it before going on (see [`to_disk`]).
    Save,
    /// Running the program that brings many files in one answer.
    Fetch,
}

impl Trip {
    /// What it takes from Windows, in thousandths of a millisecond. Measured on a real PC (Windows 11 with
    /// WSL 2, December 2026, a project with 941 maps): reading a small file 3.5 to 3.8 ms (6.3 the first time),
    /// writing one 2 ms, asking whether a file is there 0.6 ms, listing a folder of 941 entries 8 ms, and
    /// starting a program inside WSL 115 to 145 ms, after which `tar` hands over the 941 files in some 10 ms
    /// more: 125 to 170 ms in all, against 3.4 to 5.9 s one by one. And on the same PC, writing a file of
    /// 60 KB took 2.1 ms, and 4.1 ms when the disk was made to keep it before going on.
    const fn cost(self) -> u64 {
        match self {
            Trip::Read => 4_000,
            Trip::Ask => 600,
            Trip::List => 8_000,
            Trip::Write => 2_000,
            Trip::Save => 4_000,
            Trip::Fetch => 130_000,
        }
    }
}

thread_local! {
    static TRIPS: Cell<u64> = const { Cell::new(0) };
    static WAIT: Cell<u64> = const { Cell::new(0) };
    static MISSES: Cell<u64> = const { Cell::new(0) };
    static LOOSE: Cell<u64> = const { Cell::new(0) };
}

fn trip(kind: Trip) {
    TRIPS.with(|t| t.set(t.get() + 1));
    WAIT.with(|w| w.set(w.get() + kind.cost()));
}

/// How many times this thread has gone to the files of a project, one by one or with a program that brings many.
/// From Windows each one is a trip into WSL and back.
pub fn trips() -> u64 {
    TRIPS.with(|t| t.get())
}

/// How long those trips keep a person waiting on Windows, going by what each kind of trip takes on a real PC
/// (see [`Trip::cost`]). On Linux, where the files are at hand, it is what the same screen would cost there:
/// the tests keep every screen that reads the whole project within a wait nobody notices.
pub fn wait() -> Duration {
    Duration::from_micros(WAIT.with(|w| w.get()))
}

/// How many times this thread asked for many files in one go and did not get them. It is what tells, in the
/// record of a machine where that way of reading does not work, why its screens are as slow as they were.
pub fn misses() -> u64 {
    MISSES.with(|m| m.get())
}

/// How many files this thread has written at once, outside any change (see [`together`]). Nothing that
/// changes a project should: the run that plays the whole app checks that this stays where it was.
pub fn loose() -> u64 {
    LOOSE.with(|l| l.get())
}

/// What the file holds: as the change this thread is making leaves it, if it writes it (see [`together`]).
pub fn read(path: impl AsRef<Path>) -> io::Result<Vec<u8>> {
    if taken(path.as_ref()) {
        return Err(io::ErrorKind::NotFound.into());
    }
    if let Some(bytes) = pending(path.as_ref()).or_else(|| ahead(path.as_ref())) {
        return Ok(bytes);
    }
    retry(path.as_ref(), Trip::Read, || answered(|| fs::read(path.as_ref())))
}

pub fn read_to_string(path: impl AsRef<Path>) -> io::Result<String> {
    if taken(path.as_ref()) {
        return Err(io::ErrorKind::NotFound.into());
    }
    if let Some(bytes) = pending(path.as_ref()).or_else(|| ahead(path.as_ref())) {
        return String::from_utf8(bytes).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e));
    }
    retry(path.as_ref(), Trip::Read, || answered(|| fs::read_to_string(path.as_ref())))
}

/// Writes a file. Inside [`together`], a file of the project waits with the rest of the change.
pub fn write(path: impl AsRef<Path>, contents: impl AsRef<[u8]>) -> io::Result<()> {
    forget(path.as_ref());
    if hold(path.as_ref(), Some(contents.as_ref()))? {
        return Ok(());
    }
    LOOSE.with(|l| l.set(l.get() + 1));
    retry(path.as_ref(), Trip::Write, || fs::write(path.as_ref(), contents.as_ref()))
}

pub fn create_dir_all(path: impl AsRef<Path>) -> io::Result<()> {
    if hold_dir(path.as_ref())? {
        return Ok(());
    }
    retry(path.as_ref(), Trip::Write, || fs::create_dir_all(path.as_ref()))
}

/// Takes away a file Forge itself made and nothing needs any more, once the change under way is on disk (see
/// [`together`]). `left` is what stays in it if it cannot go: somebody has it open, or this is no change. So it has to
/// be as good as no file. Nothing of the person's goes this way.
pub fn retire(path: impl AsRef<Path>, left: impl AsRef<[u8]>) -> io::Result<()> {
    write(path.as_ref(), left)?;
    CHANGE.with(|c| {
        if let Some(change) = c.borrow_mut().as_mut() {
            change.retired.insert(path.as_ref().to_path_buf());
        }
    });
    Ok(())
}

/// Takes a file of the project away as part of the change under way (see [`together`]): it goes with the rest of the
/// change or not at all, and to this thread it is already gone. This is what going back to a copy of the project needs
/// ([`crate::copies`]), where whatever goes has just been saved; it is no way to get rid of anything of the person's.
/// The folders it leaves empty go with it.
pub fn remove(path: impl AsRef<Path>) -> io::Result<()> {
    let path = path.as_ref();
    if !changing() {
        return Err(io::Error::other("a file only goes as part of a change"));
    }
    forget(path);
    hold(path, None).map(drop)
}

/// Only the tests clear up after themselves: nothing in Forge takes away a folder of anyone's.
#[cfg(test)]
pub fn remove_dir_all(path: impl AsRef<Path>) -> io::Result<()> {
    AHEAD.with(|a| a.borrow_mut().retain(|kept, _| !kept.starts_with(path.as_ref())));
    retry(path.as_ref(), Trip::Write, || fs::remove_dir_all(path.as_ref()))
}

/// Creates (or empties) a file for writing, at once: it is for what is made outside a project, and never part
/// of a change (see [`together`]).
pub fn create(path: impl AsRef<Path>) -> io::Result<fs::File> {
    forget(path.as_ref());
    retry(path.as_ref(), Trip::Write, || fs::File::create(path.as_ref()))
}

/// The names of what is in a folder, in order: what is there, and what the change this thread is making puts
/// there (see [`together`]).
pub fn names(path: impl AsRef<Path>) -> io::Result<Vec<String>> {
    let path = path.as_ref();
    // A name that cannot be read is a listing that was cut short, not a folder with less in it.
    let there = retry(path, Trip::List, || {
        answered(|| {
            fs::read_dir(path)?
                .map(|e| Ok(e?.file_name().to_string_lossy().into_owned()))
                .collect::<io::Result<Vec<_>>>()
        })
    });
    let mut names = match there {
        Ok(names) => names,
        // A folder that only the change has made so far. One that is there and does not answer is not that.
        Err(e) if absent(&e) && pending_there(path) => Vec::new(),
        Err(e) => return Err(e),
    };
    names.extend(pending_names(path));
    names.sort();
    names.dedup();
    if TAKING.with(Cell::get) {
        names.retain(|name| !taken(&path.join(name)));
    }
    Ok(names)
}

/// Like `Path::exists`, but a dozing WSL does not read as «not there».
pub fn exists(path: impl AsRef<Path>) -> bool {
    if taken(path.as_ref()) {
        return false;
    }
    if pending_there(path.as_ref()) || AHEAD.with(|a| a.borrow().contains_key(path.as_ref())) {
        return true;
    }
    retry(path.as_ref(), Trip::Ask, || match answered(|| fs::metadata(path.as_ref())) {
        Ok(_) => Ok(true),
        Err(e) if transient(&e) => Err(e),
        Err(_) => Ok(false),
    })
    .unwrap_or(false)
}

// ---------------------------------------------------------------- many files in one go

// Every file the desktop app opens inside WSL is a trip from Windows to Linux and back, and a screen that reads a
// thousand small files (every map of the project) spends most of its time on the trips. One program run inside
// WSL reads them all there and hands them over in one answer.

/// Fewer files than this are read one by one: starting the program takes as long as reading some thirty of
/// them (see [`Trip::cost`]), whatever it then brings. On the PC where it was measured, eight files took
/// 22 ms one by one and 125 ms this way.
const WORTH_IT: usize = 32;
/// Longest wait for that program to start answering: starting WSL can take seconds.
const FETCH_LIMIT: Duration = Duration::from_secs(30);
/// Longest silence once it is answering. It reads a thousand files in a moment: one that stops midway is not
/// going to finish.
const STALL_LIMIT: Duration = Duration::from_secs(10);
/// After a fetch that did not work, the files of that host are read one by one for this long: a host where the
/// program is missing, or does not answer, must not keep every screen waiting for it again.
const ONE_BY_ONE_FOR: Duration = Duration::from_secs(600);

/// The hosts where fetching did not work, and when.
static NO_FETCH: Mutex<Vec<(Host, Instant)>> = Mutex::new(Vec::new());

fn gave_up(host: &Host) -> bool {
    NO_FETCH.lock().map(|list| list.iter().any(|(h, at)| h == host && at.elapsed() < ONE_BY_ONE_FOR)).unwrap_or(false)
}

fn give_up(host: &Host) {
    MISSES.with(|m| m.set(m.get() + 1));
    if let Ok(mut list) = NO_FETCH.lock() {
        list.retain(|(h, _)| h != host);
        list.push((host.clone(), Instant::now()));
    }
}

thread_local! {
    /// What [`warm`] read ahead for this thread.
    static AHEAD: RefCell<HashMap<PathBuf, Vec<u8>>> = RefCell::new(HashMap::new());
}

#[cfg(test)]
thread_local! {
    static ANYWHERE: Cell<bool> = const { Cell::new(false) };
}

fn ahead(path: &Path) -> Option<Vec<u8>> {
    AHEAD.with(|a| a.borrow().get(path).cloned())
}

/// A file that is about to change is read again the next time.
fn forget(path: &Path) {
    AHEAD.with(|a| a.borrow_mut().remove(path));
}

/// Drops everything that was read ahead for this thread. [`Host::command`] does it: a program that runs in the
/// project (`make`, `git`) may change any file of it.
pub(crate) fn forget_all() {
    AHEAD.with(|a| a.borrow_mut().clear());
}

/// Keeps the files [`warm`] read until it is dropped. It stays on the thread that asked: the files are kept
/// for that thread, and it is the one that has to let go of them.
#[must_use = "the files are only kept while this is alive"]
pub struct Warm(Vec<PathBuf>, std::marker::PhantomData<*const ()>);

impl Warm {
    fn of(kept: Vec<PathBuf>) -> Warm {
        Warm(kept, std::marker::PhantomData)
    }
}

impl Drop for Warm {
    fn drop(&mut self) {
        AHEAD.with(|a| {
            let mut a = a.borrow_mut();
            for p in &self.0 {
                a.remove(p);
            }
        });
    }
}

/// Makes [`warm`] fetch on this thread whatever the host, as it does on Windows.
#[cfg(test)]
pub(crate) fn anywhere(on: bool) {
    ANYWHERE.with(|a| a.set(on));
}

/// Whether the files of this host are far enough to be worth fetching together. `FORGE_LEER_DE_GOLPE` asks for
/// it anywhere, to try on Linux what the app does on Windows.
fn far(host: &Host) -> bool {
    static ASKED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    #[cfg(test)]
    if ANYWHERE.with(|a| a.get()) {
        return true;
    }
    matches!(host, Host::Wsl { .. }) || *ASKED.get_or_init(|| std::env::var_os("FORGE_LEER_DE_GOLPE").is_some())
}

/// Reads the files `rels` of the folder `root` (a path inside the host) in one go, and keeps them for this
/// thread while the answer is alive: [`read`], [`read_to_string`] and [`exists`] find them without another trip.
///
/// What is read does not change: a file that is not there, or that could not be fetched, is read the usual way
/// when it is asked for; writing a file through this module drops what was kept of it, and running a program
/// in the host drops everything. It is meant to be held around a stretch of code that only reads: what it keeps
/// is the file as it was when this was called.
///
/// Where fetching does not work (no `tar` in the host, or a host that does not answer) nothing is kept, and for
/// a while nothing is asked of that host again: everything is read one by one, as slow as that is and no slower.
pub fn warm<S: AsRef<str>>(host: &Host, root: &str, rels: &[S]) -> Warm {
    if !far(host) || gave_up(host) {
        return Warm::of(Vec::new());
    }
    let root = root.trim_end_matches('/');
    let place = |rel: &str| host.file(root, rel);
    let mut wanted: Vec<&str> = Vec::new();
    AHEAD.with(|a| {
        let a = a.borrow();
        let mut seen = HashSet::new();
        for rel in rels.iter().map(|r| r.as_ref()) {
            // What the change under way has written is read from it, not from the project.
            if fetchable(rel) && seen.insert(rel) && !a.contains_key(&place(rel)) && !held(&place(rel)) {
                wanted.push(rel);
            }
        }
    });
    if wanted.len() < WORTH_IT {
        return Warm::of(Vec::new());
    }
    let Some(files) = fetch(host, root, &wanted) else {
        give_up(host);
        return Warm::of(Vec::new());
    };
    let asked: HashSet<&str> = wanted.iter().copied().collect();
    let mut kept = Vec::new();
    AHEAD.with(|a| {
        let mut a = a.borrow_mut();
        for (name, bytes) in files {
            if asked.contains(name.as_str()) {
                let path = place(&name);
                a.insert(path.clone(), bytes);
                kept.push(path);
            }
        }
    });
    Warm::of(kept)
}

/// A name `tar` can be handed and hands back as it is: a plain path under the project. Nothing that it could
/// take for one of its options, and no way out of the folder.
fn fetchable(rel: &str) -> bool {
    !rel.is_empty()
        && !rel.starts_with(['-', '/'])
        && !rel.contains(['\0', '\n', '\\'])
        && rel.split('/').all(|part| !part.is_empty() && part != "." && part != "..")
}

/// Runs `tar` inside the host over the listed files and reads its answer. `None` when it cannot be done here.
fn fetch(host: &Host, root: &str, rels: &[&str]) -> Option<Vec<(String, Vec<u8>)>> {
    trip(Trip::Fetch);
    // What a link points to (-h), each name with its own copy even when two names are one file. The list comes
    // in by the standard input, one name after another with a zero byte between them, which also tells tar to
    // take every name as it is written.
    const HOW: [&str; 7] = ["-chf", "-", "--hard-dereference", "--no-recursion", "--null", "-T", "-"];
    let list: Vec<u8> = rels.iter().flat_map(|r| r.bytes().chain([0])).collect();
    // A file of the list that is not there makes tar end with an error and still hand over the rest: what
    // tells a whole answer from a broken one is its end mark, not how tar ended.
    untar(&answer(host.reader("tar", &HOW, Some(root)), list, FETCH_LIMIT, STALL_LIMIT)?)
}

/// Starts a program, hands it `input` and reads all it answers. `None` if it does not start, if it takes longer
/// than `first` to begin answering, or if it then stays silent for longer than `between`. It never waits longer
/// than that for anything.
fn answer(mut command: Command, input: Vec<u8>, first: Duration, between: Duration) -> Option<Vec<u8>> {
    command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    let mut child = command.spawn().ok()?;
    let (to, from) = (child.stdin.take(), child.stdout.take());
    // From other threads: the program starts answering before it has read all it is handed, and one that never
    // ends must not hold the screen for ever.
    std::thread::spawn(move || {
        if let Some(mut to) = to {
            let _ = to.write_all(&input);
        }
    });
    let (send, parts) = std::sync::mpsc::channel::<Option<Vec<u8>>>();
    std::thread::spawn(move || {
        let Some(mut from) = from else { return };
        let mut buffer = vec![0u8; 1 << 16];
        loop {
            match from.read(&mut buffer) {
                // Its end, told apart from an answer that could not be read to its end.
                Ok(0) => return drop(send.send(None)),
                Ok(n) if send.send(Some(buffer[..n].to_vec())).is_err() => return,
                Ok(_) => {}
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(_) => return,
            }
        }
    });
    let (mut all, mut limit) = (Vec::new(), first);
    let whole = loop {
        match parts.recv_timeout(limit) {
            Ok(Some(part)) => {
                all.extend_from_slice(&part);
                limit = between;
            }
            Ok(None) => break true,
            Err(_) => break false,
        }
    };
    // Nothing more is wanted of it. With it gone the two threads end by themselves: nothing here waits for them.
    let _ = child.kill();
    let _ = child.wait();
    whole.then_some(all)
}

/// The files of a tar archive, with their names. `None` if it is cut short or is something else.
fn untar(archive: &[u8]) -> Option<Vec<(String, Vec<u8>)>> {
    const BLOCK: usize = 512;
    let text = |field: &[u8]| -> String {
        let end = field.iter().position(|&b| b == 0).unwrap_or(field.len());
        String::from_utf8_lossy(&field[..end]).into_owned()
    };
    let (mut out, mut at, mut long_name) = (Vec::new(), 0, None::<String>);
    loop {
        let header = archive.get(at..at + BLOCK)?;
        if header.iter().all(|&b| b == 0) {
            return Some(out);
        }
        // Every header says what its own bytes add up to, counting that number as eight spaces.
        let sum: u32 =
            header.iter().enumerate().map(|(i, &b)| if (148..156).contains(&i) { 32 } else { b as u32 }).sum();
        if &header[257..262] != b"ustar" || u32::from_str_radix(text(&header[148..156]).trim(), 8).ok() != Some(sum) {
            return None;
        }
        let size = usize::from_str_radix(text(&header[124..136]).trim(), 8).ok()?;
        let data = archive.get(at + BLOCK..(at + BLOCK).checked_add(size)?)?;
        match header[156] {
            // The name of the next file when it does not fit in its header, in the two ways tar has to say it.
            b'L' => long_name = Some(text(data)),
            b'x' => long_name = pax_path(data).or(long_name),
            b'0' | 0 => {
                let name = match long_name.take() {
                    Some(name) => name,
                    None => match (text(&header[345..500]), text(&header[..100])) {
                        (prefix, name) if prefix.is_empty() => name,
                        (prefix, name) => format!("{prefix}/{name}"),
                    },
                };
                out.push((name, data.to_vec()));
            }
            _ => long_name = None,
        }
        at += BLOCK + size.div_ceil(BLOCK) * BLOCK;
    }
}

/// The `path` of a block of `<length> <key>=<value>\n` records, each as long as its first number says.
fn pax_path(mut records: &[u8]) -> Option<String> {
    let mut path = None;
    while let Some(space) = records.iter().position(|&b| b == b' ') {
        let len: usize = std::str::from_utf8(&records[..space]).ok()?.parse().ok()?;
        let record = records.get(space + 1..len.checked_sub(1)?)?;
        if let Some(value) = record.strip_prefix(b"path=") {
            path = Some(String::from_utf8_lossy(value).into_owned());
        }
        records = records.get(len..).unwrap_or_default();
    }
    path
}

// ---------------------------------------------------------------- several files, all of them or none

// A change made in Forge is rarely one file: a new map is its drawing, its place in three lists and its
// scripts. Written one after another, a cut in the middle (the PC going off, WSL stopping, the app being
// closed) leaves a project that is neither as it was nor as it was meant to be, and that the game may not
// compile from. Inside [`together`] the files of the project that are written wait, and once the change is
// whole they are noted down in one file of the project and only then written: a note that is found there
// later is a change that was cut short, and its files are written again. The note and each file are on the
// disk before the next step is taken, and the note goes last: a cut of power is one more cut in the middle.

/// Where the files of a change are noted down while they are being written, inside the project. It is there
/// only for that long.
pub const NOTE: &str = "forge/pendiente.json";
const NOTE_FORMAT: u32 = 1;
/// The format of a note with files that go ([`Noted::gone`]). A Forge from before there were any would take it for a
/// broken one and forget it: with a number it does not know, it leaves it alone and says so.
const NOTE_FORMAT_GONE: u32 = 2;

/// The note: every file of a change, whole.
#[derive(Serialize, Deserialize)]
struct Note {
    format: u32,
    files: Vec<Noted>,
}

/// A file of a note, with what the change leaves in it as text or, when it is not text, with its bytes in
/// hexadecimal; or with neither of them if the change takes it away.
#[derive(Serialize, Deserialize)]
struct Noted {
    path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    hex: Option<String>,
    /// The change takes the file away (see [`remove`]).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    gone: bool,
    /// What the file held before the change, as [`print`] tells it. A file that was not there has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    was: Option<String>,
}

/// A file of a note, ready to be written: the name the project gives it, what the change leaves in it (`None` if
/// it takes it away) and what it held before (see [`Noted::was`]).
struct Wanted {
    rel: String,
    bytes: Option<Vec<u8>>,
    was: Option<String>,
}

/// What tells one content of a file from another without keeping it: the note says with it what each file
/// held before the change, so that a file somebody else has changed since is not taken for one still to write.
pub(crate) fn print(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    hexadecimal(&Sha256::digest(bytes))
}

fn hexadecimal(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        out.push(DIGITS[usize::from(b >> 4)] as char);
        out.push(DIGITS[usize::from(b & 15)] as char);
    }
    out
}

impl Noted {
    fn of(path: &str, bytes: Option<&[u8]>, was: Option<String>) -> Noted {
        let (mut text, mut hex) = (None, None);
        if let Some(bytes) = bytes {
            match std::str::from_utf8(bytes) {
                Ok(all) => text = Some(all.to_string()),
                Err(_) => hex = Some(hexadecimal(bytes)),
            }
        }
        Noted { path: path.to_string(), text, hex, gone: bytes.is_none(), was }
    }

    fn wanted(self) -> Option<Wanted> {
        let bytes = match (self.text, self.hex, self.gone) {
            (Some(text), None, false) => Some(text.into_bytes()),
            (None, Some(hex), false) if hex.len() % 2 == 0 && hex.is_ascii() => Some(
                (0..hex.len())
                    .step_by(2)
                    .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).ok())
                    .collect::<Option<Vec<u8>>>()?,
            ),
            (None, None, true) => None,
            _ => return None,
        };
        fetchable(&self.path).then_some(Wanted { rel: self.path, bytes, was: self.was })
    }
}

/// The files a note names, if it is a whole note: one that was cut short while it was written is not, and
/// then nothing of its change had been written yet. `Err`, with its format, for a note that is whole and
/// written in a way this Forge does not know: a newer Forge made it, and it is not this one's to throw away.
fn noted(text: &[u8]) -> std::result::Result<Option<Vec<Wanted>>, u64> {
    #[derive(Deserialize)]
    struct Format {
        format: u64,
    }
    let Ok(Format { format }) = serde_json::from_slice(text) else { return Ok(None) };
    if format != u64::from(NOTE_FORMAT) && format != u64::from(NOTE_FORMAT_GONE) {
        return Err(format);
    }
    let Ok(note) = serde_json::from_slice::<Note>(text) else { return Ok(None) };
    Ok(note.files.into_iter().map(Noted::wanted).collect())
}

/// Whether the way from a project down to one of its files goes through a link. What a note names is written
/// only into the project itself: a project that comes from somewhere else may hold links that lead out of it,
/// and a note that came with it could name them. So no change is written through one either: a note that
/// could not be finished later is never started. `plain` keeps what has already been seen not to be a link.
///
/// It fails, too, when a file is where one of the folders on the way should be: nothing can be written below
/// it, and Windows says of what is below a file what it says of a file that is new, that it is not there.
fn through_link(root: &Path, rel: &str, plain: &mut HashSet<PathBuf>) -> io::Result<bool> {
    let mut at = root.to_path_buf();
    let mut parts = rel.split('/').peekable();
    while let Some(part) = parts.next() {
        at.push(part);
        if plain.contains(&at) {
            continue;
        }
        let asked = retry(&at, Trip::Ask, || answered(|| fs::symlink_metadata(&at)));
        match asked {
            Ok(found) if found.file_type().is_symlink() => return Ok(true),
            Ok(found) if parts.peek().is_some() && !found.is_dir() => {
                return Err(io::Error::from(io::ErrorKind::NotADirectory));
            }
            Ok(_) => drop(plain.insert(at.clone())),
            // What is not there has nothing below it either.
            Err(e) if absent(&e) => return Ok(false),
            Err(e) => return Err(e),
        }
    }
    Ok(false)
}

/// A change under way: the files it has written so far, which have not reached the project yet.
struct Change {
    /// The project, as a path of this machine.
    root: PathBuf,
    /// The files in the order they were first written: the name the project gives each, its path and what
    /// it holds, or `None` if the change takes it away.
    files: Vec<(String, PathBuf, Option<Vec<u8>>)>,
    /// Where each one is in `files`.
    at: HashMap<PathBuf, usize>,
    /// The folders it has made.
    dirs: HashSet<PathBuf>,
    /// The files of `files` that go away once it is on disk (see [`retire`]).
    retired: HashSet<PathBuf>,
    /// The ones of `files` that have been written more than once (see [`Change::settle`]).
    again: HashSet<usize>,
}

impl Change {
    /// Leaves out what has been written more than once and is in the end just as it is on the disk: something was taken
    /// off a file and put back. So it keeps its date, and `make` does not do again what comes out of it.
    fn settle(&mut self) {
        let again = std::mem::take(&mut self.again);
        let mut each = 0..;
        self.files.retain(|(_, path, bytes)| {
            let twice = each.next().is_some_and(|i| again.contains(&i));
            !(twice && bytes.is_some() && now(path, false).is_ok_and(|held| held == *bytes))
        });
        self.at.clear();
    }
}

thread_local! {
    /// The change this thread is making with [`together`].
    static CHANGE: RefCell<Option<Change>> = const { RefCell::new(None) };
    /// Whether that change takes any file away: hardly any does, and then nothing has to be looked up.
    static TAKING: Cell<bool> = const { Cell::new(false) };
}

/// How the project names a file of its own: its path from the root, with `/` whatever this machine uses.
/// `None` for anything that is not plainly inside it.
fn rel_of(root: &Path, path: &Path) -> Option<String> {
    let parts: Option<Vec<&str>> = path
        .strip_prefix(root)
        .ok()?
        .components()
        .map(|c| match c {
            Component::Normal(part) => part.to_str(),
            _ => None,
        })
        .collect();
    let rel = parts?.join("/");
    fetchable(&rel).then_some(rel)
}

/// A project is saving something outside its folder. One made by somebody else can have any path written in its
/// files, so what is saved is only ever saved inside it.
#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct Outside(String);

fn outside(path: &Path) -> io::Error {
    io::Error::new(io::ErrorKind::PermissionDenied, Outside(path.display().to_string()))
}

/// Keeps a write for the change this thread is making, or that it takes the file away (`None`). `false` when it is
/// making none: then it is written at once. A file that is not one of its project is not written at all.
fn hold(path: &Path, contents: Option<&[u8]>) -> io::Result<bool> {
    CHANGE.with(|c| {
        let mut c = c.borrow_mut();
        let Some(change) = c.as_mut() else { return Ok(false) };
        let rel = rel_of(&change.root, path).filter(|rel| rel != NOWHERE).ok_or_else(|| outside(path))?;
        change.retired.remove(path);
        let contents = contents.map(<[u8]>::to_vec);
        TAKING.with(|t| t.set(t.get() || contents.is_none()));
        match change.at.get(path) {
            Some(&i) => {
                change.files[i].2 = contents;
                change.again.insert(i);
            }
            None => {
                change.at.insert(path.to_path_buf(), change.files.len());
                change.files.push((rel, path.to_path_buf(), contents));
            }
        }
        Ok(true)
    })
}

/// The same for a folder that is made: it is there for the rest of the change, and made with its files.
fn hold_dir(path: &Path) -> io::Result<bool> {
    CHANGE.with(|c| {
        let mut c = c.borrow_mut();
        let Some(change) = c.as_mut() else { return Ok(false) };
        if path != change.root && rel_of(&change.root, path).is_none() {
            return Err(outside(path));
        }
        change.dirs.insert(path.to_path_buf());
        Ok(true)
    })
}

/// The file as the change this thread is making leaves it, if it writes it.
fn pending(path: &Path) -> Option<Vec<u8>> {
    CHANGE.with(|c| {
        let c = c.borrow();
        let change = c.as_ref()?;
        change.at.get(path).and_then(|&i| change.files[i].2.clone())
    })
}

/// Whether the change this thread is making takes that file away.
fn taken(path: &Path) -> bool {
    TAKING.with(Cell::get)
        && CHANGE.with(|c| {
            let c = c.borrow();
            c.as_ref().is_some_and(|change| change.at.get(path).is_some_and(|&i| change.files[i].2.is_none()))
        })
}

/// Whether the change this thread is making writes that file.
fn held(path: &Path) -> bool {
    CHANGE.with(|c| c.borrow().as_ref().is_some_and(|change| change.at.contains_key(path)))
}

/// Whether the change this thread is making puts something there: a file, or a folder with something in it.
fn pending_there(path: &Path) -> bool {
    CHANGE.with(|c| {
        c.borrow().as_ref().is_some_and(|change| {
            change.dirs.iter().any(|d| d.starts_with(path))
                || change.files.iter().any(|(_, file, bytes)| bytes.is_some() && file.starts_with(path))
        })
    })
}

/// What the change this thread is making puts right inside a folder.
fn pending_names(dir: &Path) -> Vec<String> {
    CHANGE.with(|c| {
        let c = c.borrow();
        let Some(change) = c.as_ref() else { return Vec::new() };
        let inside = |p: &PathBuf| match p.strip_prefix(dir).ok()?.components().next()? {
            Component::Normal(name) => Some(name.to_string_lossy().into_owned()),
            _ => None,
        };
        let written = change.files.iter().filter(|(_, _, bytes)| bytes.is_some()).map(|(_, file, _)| file);
        written.chain(&change.dirs).filter_map(inside).collect()
    })
}

/// Whether this thread is in the middle of a change (see [`together`]).
pub(crate) fn changing() -> bool {
    CHANGE.with(|c| c.borrow().is_some())
}

/// Opens the change of this thread and, whatever happens, leaves none open behind.
struct Open;

impl Open {
    fn of(root: PathBuf) -> Open {
        let change = Change {
            root,
            files: Vec::new(),
            at: HashMap::new(),
            dirs: HashSet::new(),
            retired: HashSet::new(),
            again: HashSet::new(),
        };
        CHANGE.with(|c| *c.borrow_mut() = Some(change));
        TAKING.with(|t| t.set(false));
        Open
    }

    fn close(self) -> Option<Change> {
        TAKING.with(|t| t.set(false));
        CHANGE.with(|c| c.borrow_mut().take())
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        TAKING.with(|t| t.set(false));
        CHANGE.with(|c| *c.borrow_mut() = None);
    }
}

/// What this process knows of the note of a project.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Known {
    /// Nothing: it has not looked since it started.
    Unread,
    /// There is none.
    Clean,
    /// A change it made was cut short: the note has what is left to write.
    Midway,
    /// A note of its own is still there with nothing left to write: it only has to go.
    Stale,
}

/// What this process knows of the note of a project, and what it has done about it that nobody has heard of.
struct Watch {
    known: Known,
    /// How many files it has written to finish changes that had been cut short, since the person last had
    /// the project opened in front of them ([`told`]). While there are any, whatever they have on screen was
    /// read before those files were written, and no change asked from there is made.
    news: usize,
}

/// A project this process has changed or opened.
#[derive(Clone)]
struct Seen {
    /// Its path on this machine.
    place: PathBuf,
    /// Where it is, to go back to it by itself (see [`mend`]).
    host: Host,
    root: String,
    /// What is known of its note. Whoever holds it is the only one changing the project.
    watch: Arc<Mutex<Watch>>,
}

/// Every project this process has changed or opened.
static KNOWN: Mutex<Vec<Seen>> = Mutex::new(Vec::new());

/// What is known of the note of the project at `root`, a path inside the host with no `/` at its end.
fn watch_of(host: &Host, root: &str) -> Arc<Mutex<Watch>> {
    let place = host.host_path(root);
    let mut all = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(seen) = all.iter().find(|seen| seen.place == place) {
        return seen.watch.clone();
    }
    let watch = Arc::new(Mutex::new(Watch { known: Known::Unread, news: 0 }));
    all.push(Seen { place, host: host.clone(), root: root.to_string(), watch: watch.clone() });
    watch
}

/// What is known of a note, if nobody is changing its project right now. It never waits.
fn free(watch: &Mutex<Watch>) -> Option<MutexGuard<'_, Watch>> {
    match watch.try_lock() {
        Ok(watch) => Some(watch),
        Err(TryLockError::Poisoned(e)) => Some(e.into_inner()),
        Err(TryLockError::WouldBlock) => None,
    }
}

#[cfg(test)]
thread_local! {
    /// How many more times this thread writes for good before the files stop answering, as when Windows loses
    /// WSL: the write after those leaves its file half written, and every one after it fails too.
    static CUT_AFTER: Cell<Option<usize>> = const { Cell::new(None) };
    /// Whether the files have stopped answering this thread altogether: asking and reading fail as well.
    static SILENT: Cell<bool> = const { Cell::new(false) };
    /// How many more files the disk keeps for this thread, and the kind of error it gives after those every
    /// time it is asked to keep one (see `to_disk`). The files are written all the same.
    static SYNC_FAILS: Cell<Option<(usize, io::ErrorKind)>> = const { Cell::new(None) };
    /// How many files this thread has had the disk keep.
    static SYNCED: Cell<usize> = const { Cell::new(0) };
    /// How many more times the files answer this thread when they are asked or read, before they stop
    /// answering that (see `deaf_after`). What is written goes on being written.
    static ASKS_LEFT: Cell<Option<usize>> = const { Cell::new(None) };
    /// How many more times the files answer this thread before one thing that is asked or read of them goes
    /// unanswered, that one and no other (see `miss_one_after`).
    static MISS_AT: Cell<Option<usize>> = const { Cell::new(None) };
    /// How many times this thread has gone to the files ready to wake WSL and wait for it (see `retry`).
    static PATIENT: Cell<usize> = const { Cell::new(0) };
}

/// Cuts the writing of this thread after `writes` more files (see `CUT_AFTER`), or mends it with `None`.
/// Whatever is asked or read goes on answering.
#[cfg(test)]
pub(crate) fn cut_after(writes: Option<usize>) {
    CUT_AFTER.with(|c| c.set(writes));
    SILENT.with(|s| s.set(false));
    ASKS_LEFT.with(|a| a.set(None));
    MISS_AT.with(|m| m.set(None));
}

/// Makes the files stop answering what this thread asks or reads of them after `asks` more times, until
/// `cut_after(None)`: a cut that comes while the files are being looked at, before anything is written.
#[cfg(test)]
pub(crate) fn deaf_after(asks: usize) {
    ASKS_LEFT.with(|a| a.set(Some(asks)));
}

/// Makes one thing that this thread asks or reads of the files go unanswered: the one after `asks` more. The
/// files answer again from the next on, as when they come back while something is being done.
#[cfg(test)]
pub(crate) fn miss_one_after(asks: usize) {
    MISS_AT.with(|m| m.set(Some(asks)));
}

/// Makes the files stop answering this thread from now on, whatever it does with them, until
/// `cut_after(None)`.
#[cfg(test)]
pub(crate) fn silence() {
    CUT_AFTER.with(|c| c.set(Some(0)));
    SILENT.with(|s| s.set(true));
}

/// Makes this process forget what it knows of the note of a project, as a new start of the app does.
#[cfg(test)]
pub(crate) fn restart(host: &Host, root: &str) {
    let place = host.host_path(root.trim_end_matches('/'));
    KNOWN.lock().unwrap_or_else(PoisonError::into_inner).retain(|seen| seen.place != place);
}

/// «Se agotó el tiempo de espera del semáforo»: what Windows says when it loses WSL.
#[cfg(test)]
fn lost_now() -> io::Error {
    io::Error::from_raw_os_error(121)
}

#[cfg(test)]
fn cut_here(path: &Path, half: Option<&[u8]>) -> io::Result<()> {
    match CUT_AFTER.with(|c| c.get()) {
        None => Ok(()),
        Some(0) => {
            if let Some(bytes) = half.filter(|_| !SILENT.with(Cell::get)) {
                let _ = fs::write(path, &bytes[..bytes.len() / 2]);
            }
            Err(lost_now())
        }
        Some(left) => {
            CUT_AFTER.with(|c| c.set(Some(left - 1)));
            Ok(())
        }
    }
}

/// Fails when the files do not answer what is asked or read of them: they have stopped altogether (see
/// `silence`), they had only so many answers left (see `deaf_after`), or this is the one time they do not
/// (see `miss_one_after`).
#[cfg(test)]
fn cut_now() -> io::Result<()> {
    if SILENT.with(Cell::get) {
        return Err(lost_now());
    }
    match MISS_AT.with(Cell::get) {
        None => {}
        Some(0) => {
            MISS_AT.with(|m| m.set(None));
            return Err(lost_now());
        }
        Some(left) => MISS_AT.with(|m| m.set(Some(left - 1))),
    }
    match ASKS_LEFT.with(Cell::get) {
        None => Ok(()),
        Some(0) => Err(lost_now()),
        Some(left) => {
            ASKS_LEFT.with(|a| a.set(Some(left - 1)));
            Ok(())
        }
    }
}

/// Whether an error from asking the disk to keep a file says only that it cannot be asked that here: a kind of
/// file, or a driver, that has no such thing. Anything else (the files have stopped answering, the disk is
/// full or failing) means that the file may not be there after a cut of power.
fn no_such_thing(e: &io::Error) -> bool {
    matches!(e.kind(), io::ErrorKind::Unsupported | io::ErrorKind::InvalidInput)
        // On Windows, INVALID_FUNCTION and NOT_SUPPORTED: what a driver that keeps nothing answers.
        || (cfg!(windows) && matches!(e.raw_os_error(), Some(1 | 50)))
}

/// Has the disk keep what a file holds before going on. Without it, what was written is for some seconds only
/// in the memory of the machine, and a cut of power in those seconds leaves the file as it was, or empty.
/// Where the disk cannot be asked that at all, the file is as safe as it gets there, and it is no failure.
fn to_disk(file: &fs::File) -> io::Result<()> {
    #[cfg(test)]
    let kept = match SYNC_FAILS.with(Cell::get) {
        Some((0, kind)) => Err(io::Error::from(kind)),
        Some((left, kind)) => {
            SYNC_FAILS.with(|s| s.set(Some((left - 1, kind))));
            file.sync_all()
        }
        None => file.sync_all(),
    };
    #[cfg(not(test))]
    let kept = file.sync_all();
    match kept {
        Err(e) if !no_such_thing(&e) => Err(e),
        _ => {
            #[cfg(test)]
            SYNCED.with(|s| s.set(s.get() + 1));
            Ok(())
        }
    }
}

/// Writes a file of the project for good, making its folder if it is not there yet: when it answers, the file
/// is on the disk (see [`to_disk`]).
fn put(path: &Path, bytes: &[u8]) -> io::Result<()> {
    forget(path);
    let write = || {
        retry(path, Trip::Save, || {
            let mut file = fs::File::create(path)?;
            file.write_all(bytes)?;
            to_disk(&file)
        })
    };
    #[cfg(test)]
    let first = cut_here(path, Some(bytes)).and_then(|()| write());
    #[cfg(not(test))]
    let first = write();
    match first {
        // Its folder is not there yet. For a project that does not answer no folder is made.
        Err(e) if absent(&e) => {
            let Some(dir) = path.parent() else { return Err(e) };
            retry(dir, Trip::Write, || fs::create_dir_all(dir))?;
            write()
        }
        done => done,
    }
}

/// Has the disk keep a file that already holds what a change leaves in it: whoever wrote it may have been cut
/// short before the disk had it, and the note must not go while a cut of power could still take the file back.
/// A file that cannot be opened to ask for that is left alone: it holds the right thing, and there is no more
/// to do about it.
fn keep(path: &Path) -> io::Result<()> {
    retry(path, Trip::Save, || match answered(|| fs::OpenOptions::new().write(true).open(path)) {
        Ok(file) => to_disk(&file),
        Err(e) if transient(&e) => Err(e),
        Err(_) => Ok(()),
    })
}

/// Takes the note of a project away. Forge removes nothing but files of its own: this one, the one that [`room`]
/// makes and the ones it wrote and nothing needs any more ([`retire`]); and, going back to a copy of the project, the
/// ones that were not there then and have just been saved ([`remove`]).
fn clear(note: &Path) -> io::Result<()> {
    let removed = retry(note, Trip::Write, || {
        #[cfg(test)]
        cut_here(note, None)?;
        fs::remove_file(note)
    });
    match removed {
        // It is gone only if it is truly not there: a note that cannot be reached is still waiting.
        Err(e) if !absent(&e) => Err(e),
        _ => Ok(()),
    }
}

/// Leaves a file of the project as a change wants it: with those bytes, or gone. What goes needs nothing asked of the
/// disk: the note of the change goes after it from the same disk, that never keeps the later of the two and not the
/// earlier.
fn leave(path: &Path, bytes: Option<&[u8]>) -> io::Result<()> {
    match bytes {
        Some(bytes) => put(path, bytes),
        None => clear(path),
    }
}

/// What a file of the project holds on the disk right now, whatever this thread has waiting or has read
/// ahead; `None` if it is not there. `writable` opens it as a change does, to write it: a file that could not
/// be written fails here, before anything is touched.
fn now(path: &Path, writable: bool) -> io::Result<Option<Vec<u8>>> {
    let held = retry(path, Trip::Read, || {
        answered(|| {
            let mut all = Vec::new();
            fs::OpenOptions::new().read(true).write(writable).open(path)?.read_to_end(&mut all)?;
            Ok(all)
        })
    });
    match held {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if absent(&e) => Ok(None),
        Err(e) => Err(e),
    }
}

/// How far the writing of a change got before it could not go on.
enum Cut {
    /// It was not started, because it could not have been written whole. Not even the note was touched.
    Refused(ForgeError),
    /// Nothing of the project was touched.
    Before(String),
    /// Some of its files are written and all of them are noted down.
    Midway(String),
    /// Every file is written, and only the note is still there.
    After,
}

/// A file of Forge's own that is made in a folder and taken away at once, to know that a new file can be made
/// there (see [`room`]).
const PROBE: &str = ".forge_prueba";

/// The last folder that is there on the way from a project down to a file of it that is not: where that file,
/// and whatever folders it still needs, will be made. `plain` holds what [`through_link`] found on that way.
fn bottom(root: &Path, path: &Path, plain: &HashSet<PathBuf>) -> PathBuf {
    let mut dir = path.parent().unwrap_or(root);
    while dir != root && !plain.contains(dir) {
        dir = dir.parent().unwrap_or(root);
    }
    dir.to_path_buf()
}

/// Whether a new file can be made in a folder of the project: it makes one of Forge's own there and takes it
/// away. Nothing else tells, from Windows, of a folder inside WSL that belongs to another user.
fn room(dir: &Path) -> io::Result<()> {
    let probe = dir.join(PROBE);
    match retry(&probe, Trip::Write, || answered(|| fs::File::create(&probe).map(drop))) {
        Ok(()) => {}
        // The project itself is not there yet: its first file makes it, and its folders with it.
        Err(e) if absent(&e) => return Ok(()),
        Err(e) => return Err(e),
    }
    // One that could not be taken away is empty and plainly Forge's, and the next one is made over it.
    let _ = retry(&probe, Trip::Write, || fs::remove_file(&probe));
    Ok(())
}

/// Looks at everything a change writes before any of it is touched: that the note and every file can be
/// written, and what each file holds now, which goes into the note (see [`Noted::was`]). A change that could
/// not be written whole is not started: its note would be one that nothing could finish later.
fn ready(change: &Change) -> Result<Vec<Option<String>>> {
    let mut plain = HashSet::new();
    // The note is written first, and where a project that comes from somewhere else may have put a link.
    let note = |e: io::Error| ForgeError::new("save_failed", format!("{NOTE}: {e}"));
    if through_link(&change.root, NOTE, &mut plain).map_err(note)? {
        return Err(ForgeError::new("save_through_link", NOTE));
    }
    let mut roomy = HashSet::new();
    let mut was = Vec::with_capacity(change.files.len());
    for (rel, path, bytes) in &change.files {
        let failed = |e: io::Error| ForgeError::new("save_failed", format!("{rel}: {e}"));
        if through_link(&change.root, rel, &mut plain).map_err(failed)? {
            return Err(ForgeError::new("save_through_link", rel.clone()));
        }
        let held = now(path, bytes.is_some()).map_err(failed)?;
        // A file that is not there yet can be opened by nobody: what tells is whether one can be made where
        // it goes. Once for each folder, however many new files go into it. One that goes asks the same of its folder.
        if held.is_none() != bytes.is_none() {
            let dir = bottom(&change.root, path, &plain);
            if !roomy.contains(&dir) {
                room(&dir).map_err(failed)?;
                roomy.insert(dir);
            }
        }
        was.push(held.map(|held| print(&held)));
    }
    Ok(was)
}

/// Writes the files of a change: the note first, then each file, and then the note goes.
fn commit(host: &Host, root: &str, change: &Change) -> std::result::Result<(), Cut> {
    if !change.files.is_empty() {
        let was = ready(change).map_err(Cut::Refused)?;
        let note = host.host_path(&format!("{root}/{NOTE}"));
        let files: Vec<Noted> =
            change.files.iter().zip(was).map(|((rel, _, bytes), was)| Noted::of(rel, bytes.as_deref(), was)).collect();
        let format = if files.iter().any(|f| f.gone) { NOTE_FORMAT_GONE } else { NOTE_FORMAT };
        let text = serde_json::to_vec(&Note { format, files }).map_err(|e| Cut::Before(e.to_string()))?;
        put(&note, &text).map_err(|e| Cut::Before(format!("{NOTE}: {e}")))?;
        for (rel, path, bytes) in &change.files {
            leave(path, bytes.as_deref()).map_err(|e| Cut::Midway(format!("{rel}: {e}")))?;
        }
        clear(&note).map_err(|_| Cut::After)?;
    }
    // A folder made with nothing in it has no part in the note: nothing is lost with it.
    for dir in change.dirs.iter().filter(|dir| !change.files.iter().any(|(_, file, _)| file.starts_with(dir))) {
        let _ = retry(dir, Trip::Write, || fs::create_dir_all(dir));
    }
    Ok(())
}

/// What is left to do about a file that a note names.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Left {
    /// It holds what the change leaves in it, or is gone if that is what it does with it.
    Done,
    /// It is as the change found it, or half written: it is still to be written.
    Todo,
    /// The change wrote it and somebody has changed it since: it stays as they left it.
    Theirs,
    /// Somebody has changed it and the change had not got to it: only the person can say which one stays.
    Clash,
}

/// What is left to do about each file of a note, going by what the files hold now.
///
/// The files of a change are written one after another, in the order of the note. So a file that plainly
/// holds what the change wrote, or the beginning of it, says that every file before it was written too: one
/// of those that now holds something else was changed afterwards by somebody, and is theirs. A file that
/// holds something else and has no such sign after it was changed before the change got to it.
fn left(host: &Host, root: &str, files: &[Wanted]) -> Result<Vec<Left>> {
    let mut each = Vec::with_capacity(files.len());
    // The last file the writing is known to have got to.
    let mut reached = None;
    for (i, file) in files.iter().enumerate() {
        let held = now(&host.host_path(&format!("{root}/{}", file.rel)), false)
            .map_err(|e| ForgeError::new("save_pending", format!("{}: {e}", file.rel)))?;
        let as_before = held.as_deref().map(print) == file.was;
        let left = match (&held, &file.bytes) {
            _ if held == file.bytes => Some(Left::Done),
            _ if as_before => Some(Left::Todo),
            // cut short in the middle of this very file
            (Some(held), Some(bytes)) if bytes.starts_with(held) => Some(Left::Todo),
            _ => None,
        };
        if left.is_some() && !as_before {
            reached = Some(i);
        }
        each.push(left);
    }
    let unknown = |i: usize| if reached.is_some_and(|reached| i < reached) { Left::Theirs } else { Left::Clash };
    Ok(each.into_iter().enumerate().map(|(i, left)| left.unwrap_or_else(|| unknown(i))).collect())
}

/// Whether a project with no note in it has nothing waiting: only if the project itself is there. Files that
/// have stopped answering can look like files that are not there, and then so does the whole project.
fn nothing_waiting(host: &Host, root: &str) -> Result<()> {
    let place = host.host_path(root);
    match retry(&place, Trip::Ask, || answered(|| fs::metadata(&place))) {
        Ok(_) => Ok(()),
        Err(e) => Err(ForgeError::new("save_pending", format!("{NOTE}: {e}"))),
    }
}

/// Finishes a change of the project that was cut short: writes the files its note names that are still to be
/// written and takes the note away. It adds to `written` each file it writes, also when it then cannot go on:
/// what it wrote is written, however it ends.
///
/// A file that somebody has changed since the change was cut short is not written over (see [`left`]). Where
/// only the person can say which one stays it fails with `save_changed`, naming those files, and touches
/// nothing; unless `over` says that the change is the one that stays.
///
/// Fails with `save_pending` while it cannot be done, with `save_newer` for the note of a newer Forge, and with
/// `save_link` for a note that would write through a link: neither of those two is touched.
fn settle(host: &Host, root: &str, over: bool, written: &mut usize) -> Result<()> {
    let note = host.host_path(&format!("{root}/{NOTE}"));
    let stuck = |what: &str, e: io::Error| ForgeError::new("save_pending", format!("{what}: {e}"));
    match retry(&note, Trip::Ask, || answered(|| fs::metadata(&note))) {
        Ok(_) => {}
        // Nothing is waiting only when it is truly not there: a note that cannot be reached may be.
        Err(e) if absent(&e) => return nothing_waiting(host, root),
        Err(e) => return Err(stuck(NOTE, e)),
    }
    let Some(text) = now(&note, false).map_err(|e| stuck(NOTE, e))? else { return nothing_waiting(host, root) };
    let files = match noted(&text) {
        // A note that is not whole was cut short while it was written, before any file of its change.
        Ok(files) => files.unwrap_or_default(),
        Err(format) => return Err(ForgeError::new("save_newer", format!("{NOTE}: {format}"))),
    };
    let (place, mut plain) = (host.host_path(root), HashSet::new());
    for file in &files {
        if through_link(&place, &file.rel, &mut plain).map_err(|e| stuck(&file.rel, e))? {
            return Err(ForgeError::new("save_link", file.rel.clone()));
        }
    }
    let left = left(host, root, &files)?;
    let clash: Vec<&str> =
        files.iter().zip(&left).filter(|(_, left)| **left == Left::Clash).map(|(file, _)| file.rel.as_str()).collect();
    if !over && !clash.is_empty() {
        return Err(ForgeError::new("save_changed", clash.join(", ")));
    }
    for (file, left) in files.iter().zip(&left) {
        let path = host.host_path(&format!("{root}/{}", file.rel));
        match left {
            Left::Todo | Left::Clash => {
                leave(&path, file.bytes.as_deref()).map_err(|e| stuck(&file.rel, e))?;
                *written += 1;
            }
            Left::Done if file.bytes.is_some() => keep(&path).map_err(|e| stuck(&file.rel, e))?,
            Left::Done | Left::Theirs => {}
        }
    }
    clear(&note).map_err(|e| stuck(NOTE, e))?;
    let gone: Vec<PathBuf> = files.iter().filter(|f| f.bytes.is_none()).map(|f| place.join(&f.rel)).collect();
    leave_no_empty(&place, gone.iter().map(PathBuf::as_path));
    Ok(())
}

/// [`settle`], keeping count of what it writes for whoever has to be told.
fn settled(host: &Host, root: &str, watch: &mut Watch) -> Result<()> {
    let mut written = 0;
    let out = settle(host, root, false, &mut written);
    // Whatever it wrote went in behind whoever has the project in front of them, also when it could not go
    // on: the next time it may find nothing left to write, and what they are looking at would still be old.
    watch.news += written;
    out?;
    // A change this process saw cut short was said to be unfinished: that it is finished now is news even
    // when only its note was left. After a new start it is news only if something was still to be written.
    if watch.known == Known::Midway && written == 0 {
        watch.news += 1;
    }
    watch.known = Known::Clean;
    Ok(())
}

/// Does what there is to do about the note of a project, going by what is known of it: finishes the change
/// that was cut short, or takes away the note that is only in the way. Says what keeps it from that, if
/// anything does.
fn tidy(host: &Host, root: &str, watch: &mut Watch) -> Option<ForgeError> {
    match watch.known {
        Known::Clean => None,
        Known::Unread | Known::Midway => settled(host, root, watch).err(),
        Known::Stale => {
            if clear(&host.host_path(&format!("{root}/{NOTE}"))).is_ok() {
                watch.known = Known::Clean;
            }
            None
        }
    }
}

/// Makes a change to the project at `root` (a path inside the host) of which either everything is saved or
/// nothing is.
///
/// While `change` runs, the files of the project that this thread writes through this module are kept
/// instead of written, and this thread reads them as it left them. If `change` fails, nothing has been
/// written. If it succeeds they are noted down in [`NOTE`], written, and the note is taken away, each of
/// those on the disk before the next (see [`to_disk`]): when the writing is cut short the note stays, and
/// whatever the app is asked next ([`mend`]), the next change to the project or opening it ([`finish`]) writes
/// what it names before anything else.
///
/// A change inside another is part of it. One project is changed by one thread at a time. No program may be
/// run in the project from inside a change: it would not see what is still waiting.
///
/// Fails with `save_failed` when nothing could be written, or when the files stopped answering while the
/// change was being worked out, and with `save_through_link` when one of its files is behind a link (in all
/// three the project is as it was), with `save_unfinished` when it was cut short (it
/// will be finished by itself), with `save_pending`, `save_newer`, `save_link` or `save_changed` when an
/// earlier change cannot be finished, and with `save_recovered` when files of an earlier change have been
/// written, by this call or by anything else that was asked ([`mend`], [`finish`]), and the person has not
/// had the project opened in front of them since ([`told`]): then `change` has not run, because whoever asked
/// for it was not looking at the project as it now is. And none runs until they are.
pub fn together<T>(host: &Host, root: &str, change: impl FnOnce() -> Result<T>) -> Result<T> {
    if changing() {
        return change();
    }
    let root = root.trim_end_matches('/');
    let place = host.host_path(root);
    let watch = watch_of(host, root);
    let mut watch = watch.lock().unwrap_or_else(PoisonError::into_inner);
    if matches!(watch.known, Known::Unread | Known::Midway) {
        settled(host, root, &mut watch)?;
    }
    // The one who hears it opens the project again and asks, from there, for what is still wanted. Until
    // then whatever else is asked comes from the same screen, which goes on showing the project as it was.
    if watch.news > 0 {
        return Err(ForgeError::new("save_recovered", ""));
    }
    let open = Open::of(place);
    // What the files did not answer before the change began is its concern when both are part of one thing
    // that was asked for ([`whole`]): then the change was worked out from that too.
    let asked = ASKED.with(Cell::get) > 0;
    let earlier = unanswered(None).filter(|_| asked);
    let out = change();
    let done = open.close();
    let lost = earlier.or(unanswered(None));
    // Whoever asked for the whole thing hears of it as well, however the change ends: of that, and not of
    // what the writing could not do, which is told by how it ends and by nothing else.
    let heard = lost.clone().filter(|_| asked);
    let out = out.and_then(|value| {
        let Some(mut done) = done else { return Ok(value) };
        // While the change was being worked out the files stopped answering, and it went on: something it
        // could not read may have been taken for missing or empty. Nothing worked out that way is written.
        if let Some(lost) = lost.filter(|_| !done.files.is_empty()) {
            return Err(ForgeError::new("save_failed", lost));
        }
        done.settle();
        written(host, root, &mut watch, &done).map(|()| value)
    });
    unanswered(heard);
    out
}

/// Takes away the folders of a project where the last file has just gone. One that has anything in it stays.
fn leave_no_empty<'a>(root: &Path, gone: impl Iterator<Item = &'a Path>) {
    let mut asked = HashSet::new();
    for file in gone {
        for dir in file.ancestors().skip(1).take_while(|dir| *dir != root && dir.starts_with(root)) {
            if !asked.insert(dir.to_path_buf()) {
                break;
            }
            trip(Trip::Write);
            if fs::remove_dir(dir).is_err() {
                break;
            }
        }
    }
}

/// Does something that needs the whole project to stay as it is meanwhile: no change of it starts in this process until
/// it ends, and one that was cut short is finished before. From inside a change, that change is what there is.
pub(crate) fn still<T>(host: &Host, root: &str, quietly: impl FnOnce() -> Result<T>) -> Result<T> {
    if changing() {
        return quietly();
    }
    let root = root.trim_end_matches('/');
    let watch = watch_of(host, root);
    let mut watch = watch.lock().unwrap_or_else(PoisonError::into_inner);
    match tidy(host, root, &mut watch) {
        Some(stuck) => Err(stuck),
        None => quietly(),
    }
}

/// Writes a change that is whole ([`commit`]) and keeps what is known of the note of its project.
fn written(host: &Host, root: &str, watch: &mut Watch, done: &Change) -> Result<()> {
    match commit(host, root, done) {
        Ok(()) => {
            // A change that wrote no file wrote no note either: one that was left behind is still there.
            if !done.files.is_empty() {
                watch.known = Known::Clean;
            }
            // Now that no note would bring them back. One that stays does no harm: whoever retired it saw to that.
            for file in &done.retired {
                trip(Trip::Write);
                #[cfg(test)]
                if cut_here(file, None).is_err() {
                    continue;
                }
                let _ = fs::remove_file(file);
            }
            let gone = done.files.iter().filter(|(_, _, bytes)| bytes.is_none());
            leave_no_empty(&done.root, gone.map(|(_, file, _)| file.as_path()));
            Ok(())
        }
        Err(Cut::Refused(why)) => Err(why),
        Err(Cut::Before(why)) => {
            // Whatever is left of the note is not to be written. It goes now if it can; if not, with whatever
            // is asked next, or under the note of the next change.
            watch.known = Known::Stale;
            tidy(host, root, watch);
            Err(ForgeError::new("save_failed", why))
        }
        Err(Cut::Midway(why)) => {
            watch.known = Known::Midway;
            Err(ForgeError::new("save_unfinished", why))
        }
        Err(Cut::After) => {
            watch.known = Known::Stale;
            Ok(())
        }
    }
}

/// How the saving of a project stands, for whoever shows the project.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Saving {
    /// How many files have been written to finish changes that had been cut short, since the person last had
    /// the project opened in front of them (see [`told`]). Whether the change is finished, `stuck` says.
    pub finished: usize,
    /// What keeps a change that was cut short from being finished, if anything does: an error with one of
    /// the codes `save_pending`, `save_newer`, `save_link` and `save_changed`.
    pub stuck: Option<ForgeError>,
}

/// Finishes, if it can, a change of the project that was cut short (see [`together`]), and says how the
/// saving stands. Reading what a project is does it, in the middle of whatever was asked, so that what is read
/// is never half a change. It does not wait for whoever is at the project right now, and does nothing from
/// inside a change: then it has nothing to say, which is not saying that nothing is waiting. Whoever is going
/// to tell the person asks with [`saving`].
pub fn finish(host: &Host, root: &str) -> Saving {
    stands(host, root, false, false).unwrap_or_default()
}

/// How the saving of a project stands, to tell the person: [`finish`], after whoever is at the project right
/// now is done with it. What it says is what there is.
pub fn saving(host: &Host, root: &str) -> Saving {
    stands(host, root, true, false).unwrap_or_default()
}

/// The person has the project in front of them as it now is, because it has just been opened for them: how
/// its saving stands ([`saving`]), and what that says has been written counts as seen. The next change they
/// ask for is made.
pub fn told(host: &Host, root: &str) -> Saving {
    stands(host, root, true, true).unwrap_or_default()
}

/// [`finish`], [`saving`] and [`told`]: `wait` for whoever is at the project, and whether what is `said` now
/// counts as seen. `None` when it could not look: from inside a change, or with somebody at the project and
/// no waiting.
fn stands(host: &Host, root: &str, wait: bool, said: bool) -> Option<Saving> {
    if changing() {
        return None;
    }
    let root = root.trim_end_matches('/');
    let watch = watch_of(host, root);
    let mut watch = if wait { watch.lock().unwrap_or_else(PoisonError::into_inner) } else { free(&watch)? };
    // What it cannot do, it says in its answer: that is not the files giving up on whoever asked (`whole`).
    let before = unanswered(None);
    let stuck = tidy(host, root, &mut watch);
    unanswered(before);
    let finished = if said { std::mem::take(&mut watch.news) } else { watch.news };
    Some(Saving { finished, stuck })
}

/// What the person can say about a change that was cut short and that Forge will not finish by itself.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Resolve {
    /// The change is the one that stays: what is left of it is written, also over the files somebody has
    /// changed since.
    Finish,
    /// The project stays as it is: what was left of the change is not written.
    Leave,
}

/// Where the note of a change goes when the person says to leave the project as it is (see [`Resolve::Leave`]):
/// nothing they made is thrown away for good.
pub const SET_ASIDE: &str = "forge/pendiente_descartado.json";

/// Does what the person says about a change that was cut short and cannot be finished by itself (see
/// [`Saving::stuck`]). It still never writes through a link, and never touches the note of a newer Forge.
pub fn resolve(host: &Host, root: &str, how: Resolve) -> Result<()> {
    if changing() {
        return Err(ForgeError::new("internal", "resolve inside a change"));
    }
    let root = root.trim_end_matches('/');
    let watch = watch_of(host, root);
    let mut watch = watch.lock().unwrap_or_else(PoisonError::into_inner);
    let done = match how {
        Resolve::Finish => {
            let mut written = 0;
            let out = settle(host, root, true, &mut written);
            // What it wrote before it could not go on is behind whatever they have on screen (see `settled`).
            watch.news += written;
            out?;
            true
        }
        Resolve::Leave => set_aside(host, root)?,
    };
    watch.known = Known::Clean;
    // They have just said what they want of it, and that is what was done: there is nothing left to tell
    // them. Unless they said to leave a change that was no longer waiting: something else that was asked
    // finished it behind the words they answered, and that is still to be told.
    if done {
        watch.news = 0;
    }
    Ok(())
}

/// Takes the note of a project out of the way without writing any of its files: it is kept as [`SET_ASIDE`].
/// Says whether there was one.
fn set_aside(host: &Host, root: &str) -> Result<bool> {
    let note = host.host_path(&format!("{root}/{NOTE}"));
    let stuck = |what: &str, e: io::Error| ForgeError::new("save_pending", format!("{what}: {e}"));
    let Some(text) = now(&note, false).map_err(|e| stuck(NOTE, e))? else {
        return nothing_waiting(host, root).map(|()| false);
    };
    if let Err(format) = noted(&text) {
        return Err(ForgeError::new("save_newer", format!("{NOTE}: {format}")));
    }
    let (place, mut plain) = (host.host_path(root), HashSet::new());
    if through_link(&place, SET_ASIDE, &mut plain).map_err(|e| stuck(SET_ASIDE, e))? {
        return Err(ForgeError::new("save_link", SET_ASIDE));
    }
    put(&host.host_path(&format!("{root}/{SET_ASIDE}")), &text).map_err(|e| stuck(SET_ASIDE, e))?;
    clear(&note).map_err(|e| stuck(NOTE, e))?;
    Ok(true)
}

/// Finishes, where it can, every change this process left cut short, whatever its project (see [`together`]).
/// The app does it before each thing it is asked to do: a change that was cut short because the files stopped
/// answering is whole again the first time they answer, whatever is asked then. While nothing is waiting it
/// does not go to the files at all, and while they do not answer it tries once and does not wait: what was
/// asked may have nothing to do with that project.
pub fn mend() {
    mend_those(|_| true)
}

/// [`mend`] for the projects that `mine` picks by their path on this machine.
fn mend_those(mine: impl Fn(&Path) -> bool) {
    if changing() {
        return;
    }
    let waiting: Vec<Seen> = {
        let all = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
        let waits = |seen: &&Seen| {
            mine(&seen.place) && free(&seen.watch).is_some_and(|w| matches!(w.known, Known::Midway | Known::Stale))
        };
        all.iter().filter(waits).cloned().collect()
    };
    if waiting.is_empty() {
        return;
    }
    let _once = Quick::on();
    let before = unanswered(None);
    for seen in waiting {
        let Some(mut watch) = free(&seen.watch) else { continue };
        tidy(&seen.host, &seen.root, &mut watch);
    }
    // Nor is what was asked to blame for a change of before that still cannot be finished.
    unanswered(before);
}

/// For the tests of whatever changes a project: makes the same change again and again, each time with the files
/// ceasing to answer one write later, and checks that the project always ends as it was or as the whole change
/// leaves it, and never in between.
#[cfg(test)]
pub(crate) mod cuts {
    use super::*;
    use std::collections::BTreeMap;

    /// Every file under a folder, by its path from it. The copies of a project are apart from what it is.
    pub(crate) fn files(dir: &Path) -> BTreeMap<String, Vec<u8>> {
        fn walk(dir: &Path, from: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
            for e in fs::read_dir(dir).into_iter().flatten().flatten() {
                let p = e.path();
                if p.ends_with("forge/copias") {
                    continue;
                }
                if p.is_dir() {
                    walk(&p, from, out);
                } else {
                    let rel = p.strip_prefix(from).unwrap().to_string_lossy().replace('\\', "/");
                    out.insert(rel, fs::read(&p).unwrap());
                }
            }
        }
        let mut out = BTreeMap::new();
        walk(dir, dir, &mut out);
        out
    }

    /// The files that are not the same in two of those, for a failure that can be read.
    fn differ(a: &BTreeMap<String, Vec<u8>>, b: &BTreeMap<String, Vec<u8>>) -> Vec<String> {
        let names: std::collections::BTreeSet<&String> = a.keys().chain(b.keys()).collect();
        names.into_iter().filter(|n| a.get(*n) != b.get(*n)).cloned().collect()
    }

    /// The files of a project somewhere else, for [`everywhere`] to begin from how it is now.
    pub(crate) fn copy(was: &BTreeMap<String, Vec<u8>>, to: &str) -> String {
        for (rel, bytes) in was {
            let path = Path::new(to).join(rel);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, bytes).unwrap();
        }
        to.to_string()
    }

    /// `fresh` gives the root of a new copy of the same project every time, and `change` makes to it one change
    /// of the app (one [`together`]). Says how many writes the whole change takes, the note among them.
    pub(crate) fn everywhere(fresh: impl Fn() -> String, change: impl Fn(&str) -> Result<()>) -> usize {
        let host = Host::Native;
        let done = |root: &str| {
            restart(&host, root);
            fs::remove_dir_all(root).unwrap();
        };
        let root = fresh();
        let before = files(Path::new(&root));
        change(&root).expect("the whole change");
        let after = files(Path::new(&root));
        assert!(!after.contains_key(NOTE), "the note of a whole change is gone");
        assert_ne!(differ(&before, &after), Vec::<String>::new(), "the change writes something");
        done(&root);

        for cut in 0.. {
            let root = fresh();
            let dir = Path::new(&root);
            assert_eq!(differ(&files(dir), &before), Vec::<String>::new(), "every copy starts the same");
            // What was to go and could not is left with nothing in it, which is as good (see [`retire`]).
            let but_empty = |wanted: &BTreeMap<String, Vec<u8>>| {
                let mut now = files(dir);
                now.retain(|rel, bytes| !bytes.is_empty() || wanted.contains_key(rel));
                differ(&now, wanted)
            };
            cut_after(Some(cut));
            let out = change(&root);
            let reached = CUT_AFTER.with(|c| c.get()) == Some(0) && (out.is_err() || dir.join(NOTE).exists());
            cut_after(None);
            if !reached {
                out.expect("the whole change again");
                assert_eq!(but_empty(&after), Vec::<String>::new(), "a change is the same every time");
                done(&root);
                return cut;
            }
            let code = out.err().map_or("", |e| e.code);
            let mut now = files(dir);
            let note = now.remove(NOTE);
            // Either nothing of the project has been touched, or everything it needs is noted down.
            match code {
                "save_failed" => assert_eq!(differ(&now, &before), Vec::<String>::new(), "cut {cut}: untouched"),
                "save_unfinished" | "" => {
                    assert!(note.is_some_and(|n| matches!(noted(&n), Ok(Some(_)))), "cut {cut}: the note is whole")
                }
                other => panic!("cut {cut}: {other}"),
            }
            // The app starts again and opens the project.
            restart(&host, &root);
            finish(&host, &root);
            let wanted = if code == "save_failed" { &before } else { &after };
            assert_eq!(but_empty(wanted), Vec::<String>::new(), "cut {cut}: whole after opening again");
            done(&root);
        }
        unreachable!()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wsl() -> PathBuf {
        PathBuf::from("\\\\wsl.localhost\\Ubuntu\\home\\ana\\juego\\data\\maps\\map_groups.json")
    }

    /// Runs `op` answering with `errors` first (os codes) and `Ok` after that.
    fn run(path: &Path, breaker: &Breaker, errors: &[i32]) -> (io::Result<u8>, usize, Vec<String>, Vec<u64>) {
        let calls = RefCell::new(0usize);
        let woken = RefCell::new(Vec::new());
        let slept = RefCell::new(Vec::new());
        let r = retry_with(
            path,
            breaker,
            || {
                let n = *calls.borrow();
                *calls.borrow_mut() += 1;
                match errors.get(n) {
                    Some(&code) => Err(io::Error::from_raw_os_error(code)),
                    None => Ok(7),
                }
            },
            |d| woken.borrow_mut().push(d.to_string()),
            |ms| slept.borrow_mut().push(ms),
        );
        let n = *calls.borrow();
        (r, n, woken.into_inner(), slept.into_inner())
    }

    #[test]
    fn finds_the_distribution_in_the_path() {
        assert_eq!(wsl_distro(&wsl()).as_deref(), Some("Ubuntu"));
        assert_eq!(wsl_distro(Path::new("\\\\wsl$\\Debian\\home")).as_deref(), Some("Debian"));
        assert_eq!(wsl_distro(Path::new("/home/ana/juego")), None);
        assert_eq!(wsl_distro(Path::new("C:\\Users\\ana\\rom.gba")), None);
    }

    #[test]
    fn wakes_wsl_and_tries_again() {
        let (r, calls, woken, slept) = run(&wsl(), &Breaker::default(), &[121, 53]);
        assert_eq!(r.unwrap(), 7);
        assert_eq!(calls, 3);
        assert_eq!(woken, ["Ubuntu", "Ubuntu"]);
        assert_eq!(slept, [250, 1000]);
    }

    #[test]
    fn a_missing_file_is_not_retried() {
        // "file not found" is number 2 on Windows and on Linux alike
        let (r, calls, woken, _) = run(&wsl(), &Breaker::default(), &[2]);
        assert!(r.is_err());
        assert_eq!((calls, woken.len()), (1, 0));
    }

    #[test]
    fn files_outside_wsl_are_not_retried() {
        let (r, calls, _, _) = run(Path::new("/home/ana/juego/x.json"), &Breaker::default(), &[121]);
        assert!(r.is_err());
        assert_eq!(calls, 1);
    }

    #[test]
    fn gives_up_and_then_fails_at_once() {
        let breaker = Breaker::default();
        let (r, calls, woken, slept) = run(&wsl(), &breaker, &[121; 9]);
        assert_eq!(r.unwrap_err().raw_os_error(), Some(121));
        assert_eq!((calls, woken.len()), (1 + WAITS.len(), WAITS.len()));
        assert_eq!(slept, WAITS);
        // the next file does not wait its own turn
        let (r, calls, woken, _) = run(&wsl(), &breaker, &[121; 9]);
        assert!(r.is_err());
        assert_eq!((calls, woken.len()), (1, 0));
        // and a success later on clears it
        breaker.set(false);
        let (r, calls, _, _) = run(&wsl(), &breaker, &[121]);
        assert_eq!((r.unwrap(), calls), (7, 2));
    }

    #[test]
    fn recognises_the_error_text() {
        assert!(lost_wsl("data/maps/map_groups.json: Se agotó el tiempo de espera del semáforo. (os error 121)"));
        assert!(!lost_wsl(
            "data/maps/map_groups.json: El sistema no puede encontrar el archivo especificado. (os error 2)"
        ));
        assert!(!lost_wsl("x (os error 1210)"));
    }

    #[test]
    fn reads_and_writes_like_std() {
        let dir = std::env::temp_dir().join(format!("forge_fsx_{}", std::process::id()));
        let _ = remove_dir_all(&dir);
        create_dir_all(dir.join("a")).unwrap();
        let file = dir.join("a/b.txt");
        assert!(!exists(&file));
        write(&file, "hola").unwrap();
        assert!(exists(&file));
        assert_eq!(read_to_string(&file).unwrap(), "hola");
        assert_eq!(read(&file).unwrap(), b"hola");
        assert_eq!(names(dir.join("a")).unwrap(), ["b.txt"]);
        assert!(create(dir.join("c.bin")).is_ok());
        assert_eq!(names(&dir).unwrap(), ["a", "c.bin"]);
        assert!(names(dir.join("nada")).is_err());
        assert!(read(dir.join("nada")).is_err());
        remove_dir_all(&dir).unwrap();
    }

    // ------------------------------------------------------------ many files in one go

    /// A folder of the test's own, with these files, and its path as the core takes it.
    fn folder(tag: &str, files: &[(&str, &[u8])]) -> (PathBuf, String) {
        let dir = std::env::temp_dir().join(format!("forge_fsx_{tag}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        for (rel, bytes) in files {
            let p = dir.join(rel);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, bytes).unwrap();
        }
        let root = dir.to_string_lossy().into_owned();
        (dir, root)
    }

    /// Forty small files `n/<i>.txt` holding their own number: enough to be worth fetching together.
    fn forty() -> Vec<(String, Vec<u8>)> {
        (0..40).map(|i| (format!("n/{i}.txt"), format!("soy el {i}").into_bytes())).collect()
    }

    fn borrowed(files: &[(String, Vec<u8>)]) -> Vec<(&str, &[u8])> {
        files.iter().map(|(n, b)| (n.as_str(), b.as_slice())).collect()
    }

    /// What `op` costs in trips.
    fn cost<T>(op: impl FnOnce() -> T) -> (T, u64) {
        let before = trips();
        let out = op();
        (out, trips() - before)
    }

    #[test]
    fn counts_every_trip_to_the_files() {
        let (dir, _) = folder("viajes", &[("a.txt", b"a")]);
        assert_eq!(cost(|| read(dir.join("a.txt")).unwrap()).1, 1);
        assert_eq!(cost(|| exists(dir.join("nada"))).1, 1);
        assert_eq!(cost(|| write(dir.join("b.txt"), "b").unwrap()).1, 1);
        assert_eq!(cost(|| names(&dir).unwrap().len()).1, 1);
        // each thread counts its own: a screen is not charged for what another one reads
        let elsewhere = std::thread::spawn(trips).join().unwrap();
        assert_eq!(elsewhere, 0);
        // and each kind of trip weighs what it takes from Windows: asking is cheap, reading is not
        let waited = |op: &dyn Fn()| {
            let before = wait();
            op();
            wait() - before
        };
        let ask = waited(&|| assert!(exists(dir.join("a.txt"))));
        let read_one = waited(&|| drop(read(dir.join("a.txt"))));
        assert!(Duration::ZERO < ask && ask * 4 < read_one, "{ask:?} {read_one:?}");
        assert_eq!(
            waited(&|| drop(fetch(&Host::Native, &dir.to_string_lossy(), &["a.txt"]))),
            Duration::from_millis(130)
        );
        // which is where the number of files worth fetching together comes from
        assert!(read_one * (WORTH_IT as u32) >= Duration::from_millis(120));
        assert!(read_one * (WORTH_IT as u32 / 2) < Duration::from_millis(130));
        fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn brings_many_files_in_one_trip() {
        let long =
            format!("{}/{}/fin.bin", "carpeta_de_nombre_muy_largo".repeat(3), "otra_carpeta_mas_larga".repeat(4));
        let mut files = forty();
        files.push(("vacio.txt".into(), Vec::new()));
        files.push(("justo.bin".into(), vec![7; 512]));
        files.push(("grande.bin".into(), (0..70_000u32).map(|n| (n % 251) as u8).collect()));
        files.push((long.clone(), b"lejos".to_vec()));
        files.push(("con espacio y eñe.txt".into(), "sí".as_bytes().to_vec()));
        let (dir, root) = folder("golpe", &borrowed(&files));
        std::os::unix::fs::symlink(dir.join("n/3.txt"), dir.join("enlace.txt")).unwrap();
        fs::hard_link(dir.join("n/4.txt"), dir.join("otro_nombre.txt")).unwrap();
        fs::create_dir_all(dir.join("una_carpeta")).unwrap();

        let mut asked: Vec<&str> = files.iter().map(|(n, _)| n.as_str()).collect();
        asked.extend(["enlace.txt", "otro_nombre.txt", "no_esta.txt", "una_carpeta", "n/no_esta/tampoco.txt"]);
        let (got, trips) = cost(|| fetch(&Host::Native, &root, &asked).unwrap());
        assert_eq!(trips, 1);
        let got: HashMap<String, Vec<u8>> = got.into_iter().collect();
        for (name, bytes) in &files {
            assert_eq!(got.get(name), Some(bytes), "{name}");
        }
        // a link comes as what it points to; what is not a file, or is not there, does not come
        assert_eq!(got.get("enlace.txt").map(Vec::as_slice), Some(&b"soy el 3"[..]));
        assert_eq!(got.get("otro_nombre.txt").map(Vec::as_slice), Some(&b"soy el 4"[..]));
        assert_eq!(got.len(), files.len() + 2);
        fs::remove_dir_all(dir).unwrap();
    }

    /// The archive `tar` makes of `names` in `dir`, written the way `format` says.
    #[cfg(unix)]
    fn archive(dir: &Path, format: &str, names: &[&str]) -> Vec<u8> {
        let out = std::process::Command::new("tar")
            .args(["-chf", "-", "--no-recursion", &format!("--format={format}")])
            .args(names)
            .current_dir(dir)
            .output()
            .unwrap();
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        out.stdout
    }

    #[cfg(unix)]
    #[test]
    fn reads_every_way_tar_writes_a_name() {
        // 90 bytes fit in the header; 130 need its second field; 280 need a note before the file.
        let name = |len: usize| {
            let mut n = String::new();
            while n.len() + 40 < len {
                n.push_str("una_carpeta_con_un_nombre_de_40_letras__/");
            }
            format!("{n}{}", "x".repeat(len - n.len()))
        };
        let names = [name(90), name(130), name(280)];
        let files: Vec<(String, Vec<u8>)> =
            names.iter().map(|n| (n.clone(), n.len().to_string().into_bytes())).collect();
        let (dir, _) = folder("nombres", &borrowed(&files));
        let listed: Vec<&str> = names.iter().map(String::as_str).collect();
        for format in ["gnu", "ustar", "posix", "oldgnu"] {
            // `ustar` has no way to write the longest name: tar leaves it out and says so
            let fits = if format == "ustar" { &listed[..2] } else { &listed[..] };
            let got = untar(&archive(&dir, format, fits)).unwrap();
            assert_eq!(got, files[..fits.len()], "{format}");
        }
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_broken_archive_is_no_answer() {
        let mut header = vec![0u8; 512];
        header[..5].copy_from_slice(b"a.txt");
        header[124..135].copy_from_slice(b"00000000005");
        header[156] = b'0';
        header[257..262].copy_from_slice(b"ustar");
        let sum = |h: &[u8]| {
            h.iter().enumerate().map(|(i, &b)| if (148..156).contains(&i) { 32 } else { b as u32 }).sum::<u32>()
        };
        let signed = |mut h: Vec<u8>| {
            let text = format!("{:06o}\0 ", sum(&h));
            h[148..156].copy_from_slice(text.as_bytes());
            h
        };
        let header = signed(header);
        let mut whole = header.clone();
        whole.extend(b"hola\n");
        whole.resize(1024, 0);
        whole.resize(1024 + 1024, 0);
        assert_eq!(untar(&whole), Some(vec![("a.txt".to_string(), b"hola\n".to_vec())]));
        // cut before the end mark, cut inside a file, not an archive at all, nothing
        assert_eq!(untar(&whole[..1024]), None);
        assert_eq!(untar(&whole[..700]), None);
        assert_eq!(untar(b"wsl: no se encuentra la distribucion"), None);
        assert_eq!(untar(&[]), None);
        // a size that is not a number, or bigger than the archive
        let with_size = |size: &[u8; 11]| {
            let mut h = header.clone();
            h[124..135].copy_from_slice(size);
            let mut bad = signed(h);
            bad.extend(&whole[512..]);
            bad
        };
        assert_eq!(untar(&with_size(b"00000000005")), untar(&whole));
        assert_eq!(untar(&with_size(b"zzzzzzzzzzz")), None);
        assert_eq!(untar(&with_size(b"77777777777")), None);
        // a header that does not add up: a byte changed on the way
        let mut changed = whole.clone();
        changed[2] ^= 1;
        assert_eq!(untar(&changed), None);
        // an empty archive is a whole answer with nothing in it
        assert_eq!(untar(&[0u8; 1024]), Some(Vec::new()));
    }

    #[test]
    fn asks_tar_only_for_plain_names_of_the_project() {
        for good in ["a.txt", "data/maps/Uno/map.json", "con espacio/eñe.png", "a-b/-c.txt"] {
            assert!(fetchable(good), "{good}");
        }
        for bad in [
            "",
            "-T",
            "--checkpoint-action=exec=x",
            "/etc/passwd",
            "../fuera.txt",
            "a/../b.txt",
            "a//b.txt",
            "a/",
            "./a.txt",
            "a\nb",
            "a\0b",
            "a\\b",
        ] {
            assert!(!fetchable(bad), "{bad:?}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn keeps_what_it_read_ahead_while_asked_to() {
        let files = forty();
        let (dir, root) = folder("guarda", &borrowed(&files));
        let rels: Vec<&str> = files.iter().map(|(n, _)| n.as_str()).collect();
        let (h, at) = (Host::Native, |rel: &str| dir.join(rel));
        let read_all = || rels.iter().map(|r| read(at(r)).unwrap()).collect::<Vec<_>>();
        let expected: Vec<Vec<u8>> = files.iter().map(|(_, b)| b.clone()).collect();

        // one by one: a trip each
        assert_eq!(cost(read_all), (expected.clone(), 40));

        anywhere(true);
        let (kept, trips) = cost(|| warm(&h, &root, &rels));
        assert_eq!(trips, 1);
        // now they are here: reading them, as bytes or as text, and asking whether they are there
        assert_eq!(cost(read_all), (expected.clone(), 0));
        assert_eq!(cost(|| read_to_string(at("n/7.txt")).unwrap()), ("soy el 7".to_string(), 0));
        assert_eq!(cost(|| exists(at("n/7.txt"))), (true, 0));
        // the root may come with its bar at the end
        assert_eq!(cost(|| warm(&h, &format!("{root}/"), &rels).0.len()), (0, 0));
        // what was not asked for is read the usual way, and so is what is not there
        fs::write(at("otro.txt"), "otro").unwrap();
        assert_eq!(cost(|| read(at("otro.txt")).unwrap()), (b"otro".to_vec(), 1));
        assert_eq!(read(at("nada.txt")).unwrap_err().kind(), io::ErrorKind::NotFound);
        assert!(!exists(at("nada.txt")));

        // what is kept is the file as it was...
        fs::write(at("n/1.txt"), "cambiado por fuera").unwrap();
        assert_eq!(read(at("n/1.txt")).unwrap(), b"soy el 1");
        // ...until it is written through here,
        write(at("n/2.txt"), "nuevo").unwrap();
        assert_eq!(cost(|| read(at("n/2.txt")).unwrap()), (b"nuevo".to_vec(), 1));
        // or whoever asked lets go
        drop(kept);
        assert_eq!(cost(|| read(at("n/1.txt")).unwrap()), (b"cambiado por fuera".to_vec(), 1));
        assert_eq!(cost(read_all).1, 40);
        anywhere(false);
        fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn forgets_what_may_have_changed() {
        let files = forty();
        let (dir, root) = folder("olvida", &borrowed(&files));
        let rels: Vec<&str> = files.iter().map(|(n, _)| n.as_str()).collect();
        let (h, at) = (Host::Native, |rel: &str| dir.join(rel));
        anywhere(true);

        // a folder that is removed takes what was kept of it
        let kept = warm(&h, &root, &rels);
        assert_eq!(kept.0.len(), 40);
        remove_dir_all(at("n")).unwrap();
        assert!(!exists(at("n/4.txt")));
        assert!(read(at("n/4.txt")).is_err());
        drop(kept);

        // a program that runs in the project may change any file: nothing is kept past it
        let (dir2, root2) = folder("olvida2", &borrowed(&files));
        let kept = warm(&h, &root2, &rels);
        assert_eq!(cost(|| read(dir2.join("n/5.txt")).unwrap()).1, 0);
        let status = h.shell("printf cambiado > n/5.txt", Some(&root2)).status().unwrap();
        assert!(status.success());
        assert_eq!(cost(|| read(dir2.join("n/5.txt")).unwrap()), (b"cambiado".to_vec(), 1));
        drop(kept);

        // who asks inside another's stretch only lets go of what it brought itself
        let outer = warm(&h, &root2, &rels);
        fs::write(dir2.join("extra.txt"), "extra").unwrap();
        let mut wider = rels.clone();
        wider.push("extra.txt");
        let (inner, trips) = cost(|| warm(&h, &root2, &wider));
        assert_eq!((inner.0.len(), trips), (0, 0), "one more file is read by itself");
        let again: Vec<String> = (0..40).map(|i| format!("m/{i}.txt")).collect();
        for rel in &again {
            fs::create_dir_all(dir2.join("m")).unwrap();
            fs::write(dir2.join(rel), "m").unwrap();
        }
        let inner = warm(&h, &root2, &again.iter().map(String::as_str).chain(rels.iter().copied()).collect::<Vec<_>>());
        assert_eq!(inner.0.len(), 40);
        drop(inner);
        assert_eq!(cost(|| read(dir2.join("n/6.txt")).unwrap()).1, 0, "the outer one still holds its own");
        assert_eq!(cost(|| read(dir2.join("m/6.txt")).unwrap()).1, 1);
        drop(outer);
        assert_eq!(cost(|| read(dir2.join("n/6.txt")).unwrap()).1, 1);

        anywhere(false);
        fs::remove_dir_all(dir).unwrap();
        fs::remove_dir_all(dir2).unwrap();
    }

    #[test]
    fn reads_one_by_one_where_the_files_are_near_or_few() {
        let files = forty();
        let (dir, root) = folder("cerca", &borrowed(&files));
        let rels: Vec<&str> = files.iter().map(|(n, _)| n.as_str()).collect();
        // on this machine's own disk nothing is fetched (unless the run asks for it everywhere)
        if std::env::var_os("FORGE_LEER_DE_GOLPE").is_none() {
            assert_eq!(cost(|| warm(&Host::Native, &root, &rels).0.len()), (0, 0));
        }
        // and a handful of files is not worth starting a program for
        anywhere(true);
        assert_eq!(cost(|| warm(&Host::Native, &root, &rels[..WORTH_IT - 1]).0.len()), (0, 0));
        // the same file asked many times is one file
        assert_eq!(cost(|| warm(&Host::Native, &root, &[rels[0]; 40]).0.len()), (0, 0));
        anywhere(false);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_host_that_cannot_run_tar_reads_one_by_one() {
        // No WSL here: the program does not start, and every file is read the usual way.
        let files = forty();
        let (dir, root) = folder("sin_tar", &borrowed(&files));
        let rels: Vec<&str> = files.iter().map(|(n, _)| n.as_str()).collect();
        let far_away = Host::Wsl { distro: "NoExiste".into() };
        if cfg!(not(windows)) {
            let kept = warm(&far_away, &root, &rels);
            assert!(kept.0.is_empty());
            assert_eq!(read(dir.join("n/9.txt")).unwrap(), b"soy el 9");
        }
        // the place a file is kept under is the one the rest of the core reads it from
        let place = far_away.host_path(&format!("{root}/n/9.txt"));
        assert!(place.to_string_lossy().starts_with("\\\\wsl.localhost\\NoExiste\\"));
        fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_host_where_it_did_not_work_is_not_asked_again() {
        let files = forty();
        let (dir, root) = folder("seguro", &borrowed(&files));
        let rels: Vec<&str> = files.iter().map(|(n, _)| n.as_str()).collect();
        let nowhere = Host::Wsl { distro: "TampocoExiste".into() };
        let before = misses();
        // the first time it is tried, and it is known that it did not work
        assert_eq!(cost(|| warm(&nowhere, &root, &rels).0.len()), (0, 1));
        assert_eq!(misses() - before, 1);
        // after that the screens do not spend a moment on it
        assert_eq!(cost(|| warm(&nowhere, &root, &rels).0.len()), (0, 0));
        assert_eq!(misses() - before, 1);
        // another host is another matter
        anywhere(true);
        assert_eq!(cost(|| warm(&Host::Native, &root, &rels).0.len()), (40, 1));
        anywhere(false);
        fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_program_is_waited_for_only_so_long() {
        let sh = |script: &str| {
            let mut c = Command::new("sh");
            c.args(["-c", script]);
            c
        };
        let (long, short) = (Duration::from_secs(20), Duration::from_millis(300));
        // what it is handed reaches it whole and its answer comes back whole, however long both are
        let much: Vec<u8> = (0..3_000_000u32).map(|n| (n % 253) as u8).collect();
        assert_eq!(answer(sh("cat"), much.clone(), long, long), Some(much));
        assert_eq!(answer(sh("cat"), Vec::new(), long, long), Some(Vec::new()));
        // how it ends does not matter here, only what it said
        assert_eq!(answer(sh("printf hola; exit 3"), Vec::new(), long, long), Some(b"hola".to_vec()));
        // one that never starts answering, and one that stops midway: neither is waited for
        let started = Instant::now();
        assert_eq!(answer(sh("exec sleep 60"), Vec::new(), short, long), None);
        assert_eq!(answer(sh("printf hola; exec sleep 60"), Vec::new(), long, short), None);
        // nor one that takes what it is handed and never says a word
        assert_eq!(answer(sh("exec sleep 60"), vec![7; 3_000_000], short, long), None);
        assert!(started.elapsed() < Duration::from_secs(15), "{:?}", started.elapsed());
        // and a program that is not there is no answer
        assert_eq!(answer(Command::new("forge_no_existe_este_programa"), Vec::new(), long, long), None);
    }

    // ------------------------------------------------------------ several files, all of them or none

    /// A project of the test's own with three files, and the change the tests make to it: one file changed,
    /// one that is not text, and a new one in a folder that is not there yet.
    fn project(tag: &str) -> (PathBuf, String) {
        folder(tag, &[("data/a.json", b"{\"a\": 1}\n"), ("data/b.bin", &[0, 1, 2, 3]), ("otro.txt", b"igual")])
    }

    const NEW_A: &[u8] = b"{\"a\": 2, \"letra\": \"\xc3\xb1\"}\n";
    const NEW_B: &[u8] = &[0xff, 0xfe, 0x00, 0x80, 0x0a, 0x0d];
    const NEW_C: &[u8] = b"nuevo\n";

    fn change(dir: &Path) -> Result<u8> {
        write(dir.join("data/a.json"), NEW_A)?;
        write(dir.join("data/b.bin"), NEW_B)?;
        create_dir_all(dir.join("data/nuevo/dentro"))?;
        write(dir.join("data/nuevo/dentro/c.txt"), NEW_C)?;
        Ok(7)
    }

    /// The three files as they are on the disk right now, whatever this thread has waiting.
    fn on_disk(dir: &Path) -> [Option<Vec<u8>>; 3] {
        ["data/a.json", "data/b.bin", "data/nuevo/dentro/c.txt"].map(|rel| fs::read(dir.join(rel)).ok())
    }

    fn before() -> [Option<Vec<u8>>; 3] {
        [Some(b"{\"a\": 1}\n".to_vec()), Some(vec![0, 1, 2, 3]), None]
    }

    fn after() -> [Option<Vec<u8>>; 3] {
        [Some(NEW_A.to_vec()), Some(NEW_B.to_vec()), Some(NEW_C.to_vec())]
    }

    fn code<T>(r: Result<T>) -> &'static str {
        r.err().map_or("", |e| e.code)
    }

    /// A project with a file in a folder of its own, for the changes that take files away.
    fn with_a_corner(tag: &str) -> (PathBuf, String) {
        let files: [(&str, &[u8]); 4] =
            [("data/a.json", b"a"), ("data/fuera/hondo/x.bin", &[255, 0]), ("data/b.bin", b"b"), ("otro.txt", b"o")];
        folder(tag, &files)
    }

    #[test]
    fn a_change_takes_files_away_whole_or_not_at_all() {
        use std::cell::Cell;
        let times = Cell::new(0);
        let fresh = || {
            times.set(times.get() + 1);
            with_a_corner(&format!("quitar-{}", times.get())).1
        };
        let writes = cuts::everywhere(fresh, |root| {
            let dir = Path::new(root);
            let done = together(&Host::Native, root, || {
                remove(dir.join("data/fuera/hondo/x.bin"))?;
                write(dir.join("data/a.json"), b"A")?;
                write(dir.join("nuevo.txt"), b"n")?;
                remove(dir.join("data/b.bin"))?;
                // To whoever is making the change they are gone already, and what is written again is there.
                assert!(absent(&read(dir.join("data/b.bin")).unwrap_err()));
                assert!(absent(&read_to_string(dir.join("data/b.bin")).unwrap_err()));
                assert!(!exists(dir.join("data/b.bin")) && exists(dir.join("data/a.json")));
                assert_eq!(names(dir.join("data"))?, ["a.json", "fuera"]);
                remove(dir.join("nuevo.txt"))?;
                write(dir.join("nuevo.txt"), b"N")?;
                assert_eq!(read(dir.join("nuevo.txt"))?, b"N");
                Ok(())
            });
            done?;
            // With the note still there they wait for it to be settled, like any other thing left to do.
            let folder = dir.join("data/fuera").exists();
            assert!(!folder || dir.join(NOTE).exists(), "the folders left empty go too");
            assert!(dir.join("data").exists());
            Ok(())
        });
        // The note, four files and the note again; one that was not there counts as nothing.
        assert_eq!(writes, 6);
        // And after a cut the folders go when the change is finished.
        let (dir, root) = with_a_corner("quitar-carpetas");
        cut_after(Some(2));
        let out = together(&Host::Native, &root, || {
            write(dir.join("data/a.json"), b"A")?;
            remove(dir.join("data/fuera/hondo/x.bin"))?;
            Ok(remove(dir.join("no-hay.txt"))?)
        });
        cut_after(None);
        assert_eq!(code(out), "save_unfinished");
        assert!(dir.join("data/fuera/hondo/x.bin").exists());
        restart(&Host::Native, &root);
        assert_eq!(finish(&Host::Native, &root).finished, 1);
        assert!(!dir.join("data/fuera").exists() && dir.join("data/b.bin").exists());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn what_goes_is_only_what_was_there_when_the_change_was_made() {
        let (dir, root) = with_a_corner("quitar-ajeno");
        // Outside a change nothing goes, and nothing outside the project goes with one.
        assert!(remove(dir.join("data/b.bin")).is_err() && dir.join("data/b.bin").exists());
        let out = together(&Host::Native, &root, || Ok(remove(dir.parent().unwrap().join("ajeno.txt"))?));
        assert_eq!(code(out), "outside_project");
        cut_after(Some(1));
        let out = together(&Host::Native, &root, || Ok(remove(dir.join("data/b.bin"))?));
        cut_after(None);
        assert_eq!(code(out), "save_unfinished");
        // Somebody works on the file in the meantime: only they can say whether it goes.
        fs::write(dir.join("data/b.bin"), b"mine").unwrap();
        restart(&Host::Native, &root);
        assert_eq!(finish(&Host::Native, &root).stuck.map(|e| e.code), Some("save_changed"));
        assert_eq!(fs::read(dir.join("data/b.bin")).unwrap(), b"mine");
        // A Forge that knows nothing of files that go does not take the note for a broken one.
        let note: serde_json::Value = serde_json::from_slice(&fs::read(dir.join(NOTE)).unwrap()).unwrap();
        assert_eq!((&note["format"], &note["files"][0]["gone"]), (&2.into(), &true.into()));
        resolve(&Host::Native, &root, Resolve::Finish).unwrap();
        assert!(!dir.join("data/b.bin").exists() && !dir.join(NOTE).exists());
        // Something that is a folder now is not a file to take away.
        fs::create_dir(dir.join("data/b.bin")).unwrap();
        let out = together(&Host::Native, &root, || Ok(remove(dir.join("data/b.bin"))?));
        assert_eq!(code(out), "save_failed");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_change_is_written_whole_at_its_end() {
        let (dir, root) = project("entero");
        let h = Host::Native;
        let out = {
            together(&h, &root, || {
                assert!(changing());
                let done = change(&dir)?;
                // this thread sees its change, and the disk does not have it yet
                assert_eq!(read(dir.join("data/a.json")).unwrap(), NEW_A);
                assert_eq!(read_to_string(dir.join("data/nuevo/dentro/c.txt")).unwrap(), "nuevo\n");
                assert!(exists(dir.join("data/nuevo/dentro/c.txt")) && exists(dir.join("data/nuevo")));
                assert!(!exists(dir.join("data/nada")) && exists(dir.join("otro.txt")));
                assert_eq!(names(dir.join("data")).unwrap(), ["a.json", "b.bin", "nuevo"]);
                assert_eq!(names(dir.join("data/nuevo/dentro")).unwrap(), ["c.txt"]);
                // a folder it makes and leaves empty is there too, with nothing in it
                create_dir_all(dir.join("data/vacia"))?;
                assert_eq!(names(dir.join("data/vacia")).unwrap(), Vec::<String>::new());
                assert!(names(dir.join("data/nada")).is_err() && !dir.join("data/vacia").exists());
                assert_eq!(on_disk(&dir), before());
                assert!(!dir.join(NOTE).exists());
                // a file written twice is written once, as it was left
                write(dir.join("data/a.json"), b"otra cosa")?;
                write(dir.join("data/a.json"), NEW_A)?;
                // and what is not of the project is not written, now or later
                let beside = dir.with_extension("fuera");
                for place in [beside.clone(), dir.join("../fuera.txt"), dir.join("data/../../fuera.txt")] {
                    let refused = write(&place, b"no").unwrap_err();
                    assert_eq!(ForgeError::from(refused).code, "outside_project", "{}", place.display());
                    assert!(create_dir_all(&place).is_err());
                }
                assert!(!beside.exists() && !dir.join("../fuera.txt").exists());
                Ok(done)
            })
        };
        assert_eq!(out.unwrap(), 7);
        assert!(!changing());
        assert_eq!(on_disk(&dir), after());
        assert_eq!(fs::read(dir.join("otro.txt")).unwrap(), b"igual");
        assert!(dir.join("data/vacia").is_dir());
        // the note is there only while the files are being written
        assert!(!dir.join(NOTE).exists());
        restart(&h, &root);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn what_ends_as_it_was_keeps_its_date() {
        let ((dir, root), host) = (project("vuelve"), Host::Native);
        let old = std::time::SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000);
        for name in ["a", "b", "c"] {
            std::fs::write(dir.join(name), name).unwrap();
            std::fs::File::options().write(true).open(dir.join(name)).unwrap().set_modified(old).unwrap();
        }
        let date = |name: &str| std::fs::metadata(dir.join(name)).unwrap().modified().unwrap();
        together(&host, &root, || {
            // Something is taken off, somebody else changes one of them, and it is put back.
            for name in ["a", "b", "c"] {
                write(dir.join(name), "")?;
            }
            write(dir.join("a"), "a")?;
            write(dir.join("b"), "otra")?;
            write(dir.join("nuevo"), "")?;
            write(dir.join("nuevo"), "n")?;
            retire(dir.join("c"), "c")?;
            Ok(())
        })
        .unwrap();
        assert_eq!(date("a"), old);
        assert!(date("b") > old);
        assert_eq!(std::fs::read(dir.join("b")).unwrap(), b"otra");
        assert_eq!(std::fs::read(dir.join("nuevo")).unwrap(), b"n");
        // One that goes away goes, even with the contents it had.
        assert!(!dir.join("c").exists() && !dir.join(NOTE).exists());
        restart(&host, &root);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_change_costs_little_more_than_its_files() {
        let (dir, root) = project("coste");
        let h = Host::Native;
        // The first change of a project since the app started: is a note waiting? No, and the project is
        // there. Then a look at what is going to be written: that no folder or file on the way is a link (the
        // folder of the note, which is not there; `data`, the two files that are there, and the folder of the
        // new one, which is not), what each file holds now (the new one, nothing) and that a file can be made
        // where the new one goes (one is made in `data` and taken away). The note, whose folder is not there
        // yet (a write that fails, the folder, the write); the two files that were there; the new one, whose
        // folder is not there either; and the note away.
        assert_eq!(cost(|| together(&h, &root, || change(&dir)).unwrap()), (7, 2 + (1 + 4 + 3 + 2) + 3 + 2 + 3 + 1));
        // From then on: the look (the folder of the note and the note; the folder of the file, the file, what
        // it holds), the note, the file and the note away. Making a folder that is there costs nothing.
        let one = || {
            together(&h, &root, || {
                create_dir_all(dir.join("data"))?;
                Ok(write(dir.join("data/a.json"), b"{}")?)
            })
        };
        assert_eq!(cost(|| one().unwrap()).1, (2 + 3) + 3);
        // However many new files go into a folder, one is made there to try it, once.
        let more = || {
            together(&h, &root, || {
                write(dir.join("data/mas/uno.txt"), b"1")?;
                write(dir.join("data/mas/dos.txt"), b"2")?;
                Ok(write(dir.join("data/mas/tres/tres.txt"), b"3")?)
            })
        };
        // The look: the note's way (2), each file's way down to the folder that is not there (data is seen
        // once: 1 + 1, 1, 1) and what it holds (3), and the try (2). The note (1), the files (the first one
        // of each new folder costs three, the other one), and the note away.
        assert_eq!(cost(|| more().unwrap()).1, (2 + 4 + 3 + 2) + 1 + (3 + 1 + 3) + 1);
        assert!(!cuts::files(&dir).keys().any(|name| name.ends_with(PROBE)), "nothing of the try is left");
        // A change that only reads, or that fails, writes nothing: not even the note.
        assert_eq!(cost(|| together(&h, &root, || Ok(read(dir.join("otro.txt"))?.len())).unwrap()), (5, 1));
        let failed: Result<()> = together(&h, &root, || {
            write(dir.join("data/a.json"), b"no")?;
            Err(ForgeError::new("json", ""))
        });
        assert_eq!((code(failed), names(dir.join("forge")).unwrap().len()), ("json", 0));
        assert_eq!(fs::read(dir.join("data/a.json")).unwrap(), b"{}");
        restart(&h, &root);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_change_that_fails_writes_nothing() {
        let (dir, root) = project("nada");
        let h = Host::Native;
        let failed: Result<()> = together(&h, &root, || {
            change(&dir)?;
            Err(ForgeError::new("map_name_taken", "x"))
        });
        assert_eq!(code(failed), "map_name_taken");
        assert_eq!(on_disk(&dir), before());
        assert!(!dir.join("forge").exists() && !dir.join("data/nuevo").exists() && !changing());
        // nor does one that breaks down in the middle, and the project can be changed afterwards
        let broke = std::panic::catch_unwind(|| {
            let (h, (dir, root)) = (Host::Native, project_again("nada"));
            let _: Result<()> = together(&h, &root, || {
                change(&dir)?;
                panic!("a medias")
            });
        });
        assert!(broke.is_err() && !changing());
        assert_eq!(on_disk(&dir), before());
        assert_eq!(together(&h, &root, || change(&dir)).unwrap(), 7);
        assert_eq!(on_disk(&dir), after());
        restart(&h, &root);
        fs::remove_dir_all(dir).unwrap();
    }

    /// The folder [`folder`] made for `tag`, without making it again.
    fn project_again(tag: &str) -> (PathBuf, String) {
        let dir = std::env::temp_dir().join(format!("forge_fsx_{tag}_{}", std::process::id()));
        let root = dir.to_string_lossy().into_owned();
        (dir, root)
    }

    #[test]
    fn a_change_inside_another_is_part_of_it() {
        let (dir, root) = project("dentro");
        let h = Host::Native;
        let out = together(&h, &root, || {
            write(dir.join("otro.txt"), b"distinto")?;
            let inner = together(&h, &root, || change(&dir))?;
            assert_eq!(on_disk(&dir), before());
            assert!(changing());
            Ok(inner + 1)
        });
        assert_eq!(out.unwrap(), 8);
        assert_eq!((on_disk(&dir), fs::read(dir.join("otro.txt")).unwrap()), (after(), b"distinto".to_vec()));
        restart(&h, &root);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_file_nobody_needs_goes_when_the_change_is_on_disk() {
        let (dir, root) = project("retirado");
        let h = Host::Native;
        let (file, a) = (dir.join("data/b.bin"), dir.join("data/a.json"));
        let there = || fs::read(&file).ok();
        let both = || {
            write(&a, NEW_A)?;
            Ok(retire(&file, b"nada")?)
        };
        // Until then it is where it was, and it stays when the change is not made.
        let failed: Result<()> = together(&h, &root, || {
            both()?;
            assert_eq!(there(), before()[1]);
            Err(ForgeError::new("json", ""))
        });
        assert_eq!((code(failed), on_disk(&dir)), ("json", before()));
        together(&h, &root, both).unwrap();
        assert_eq!((there(), fs::read(&a).unwrap()), (None, NEW_A.to_vec()));
        // Written again in the same change, it is wanted after all.
        together(&h, &root, || {
            retire(&file, b"nada")?;
            Ok(write(&file, NEW_B)?)
        })
        .unwrap();
        assert_eq!(there(), Some(NEW_B.to_vec()));
        // The files stop answering as each of the two is written (1 and 2), as the note goes (3) and as this one
        // does (4): whatever is left of it does no harm, and it goes the next time.
        for cut in 1..=4 {
            fs::write(&file, NEW_B).unwrap();
            fs::write(&a, b"{}").unwrap();
            cut_after(Some(cut));
            let out = together(&h, &root, both);
            cut_after(None);
            assert_eq!(code(out), if cut < 3 { "save_unfinished" } else { "" }, "corte {cut}");
            restart(&h, &root);
            finish(&h, &root);
            told(&h, &root);
            assert_eq!((there(), fs::read(&a).unwrap()), (Some(b"nada".to_vec()), NEW_A.to_vec()), "corte {cut}");
            together(&h, &root, both).unwrap();
            assert_eq!((there(), dir.join(NOTE).exists()), (None, false), "corte {cut}");
        }
        // Outside a change nothing is taken away.
        fs::write(&file, NEW_B).unwrap();
        retire(&file, b"nada").unwrap();
        assert_eq!(there(), Some(b"nada".to_vec()));
        restart(&h, &root);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_change_that_is_cut_short_is_finished_later() {
        let h = Host::Native;
        // The files stop answering in the middle of the note (0), in the middle of each of the three files (1 to
        // 3) and when only the note is left to take away (4).
        for cut in 0..=4 {
            for same_run in [true, false] {
                let (dir, root) = project(&format!("corte{cut}{same_run}"));
                // the folder of the note is there, as in a project that has been changed before
                fs::create_dir_all(dir.join("forge")).unwrap();
                cut_after(Some(cut));
                let out = together(&h, &root, || change(&dir));
                cut_after(None);
                let (wanted, left) = match cut {
                    0 => ("save_failed", before()),
                    1 => ("save_unfinished", [Some(NEW_A[..NEW_A.len() / 2].to_vec()), before()[1].clone(), None]),
                    2 => ("save_unfinished", [after()[0].clone(), Some(NEW_B[..3].to_vec()), None]),
                    3 => ("save_unfinished", [after()[0].clone(), after()[1].clone(), None]),
                    _ => ("", after()),
                };
                assert_eq!((code(out), on_disk(&dir)), (wanted, left), "corte {cut}");
                assert!(!changing());
                // the note is whole from the moment the first file is touched
                let whole_note = fs::read(dir.join(NOTE)).is_ok_and(|text| matches!(noted(&text), Ok(Some(_))));
                assert_eq!((dir.join(NOTE).exists(), whole_note), (true, cut >= 1), "corte {cut}");

                let finished = if cut == 0 { before() } else { after() };
                if same_run {
                    // The app goes on: what was cut midway is finished by the next change, which is not made.
                    let next = together(&h, &root, || Ok(write(dir.join("otro.txt"), b"despues")?));
                    assert_eq!(code(next), if (1..=3).contains(&cut) { "save_recovered" } else { "" }, "corte {cut}");
                    assert_eq!(on_disk(&dir), finished, "corte {cut}");
                    let other = if (1..=3).contains(&cut) { "igual" } else { "despues" };
                    assert_eq!(fs::read_to_string(dir.join("otro.txt")).unwrap(), other, "corte {cut}");
                    // Nor is the one after it: whoever asks is still looking at the project as it was. Once it
                    // has been opened again in front of them, what they ask is made as ever.
                    let again = together(&h, &root, || Ok(write(dir.join("otro.txt"), b"otra vez")?));
                    assert_eq!(code(again), if (1..=3).contains(&cut) { "save_recovered" } else { "" }, "corte {cut}");
                    told(&h, &root);
                    together(&h, &root, || Ok(write(dir.join("otro.txt"), b"al final")?)).unwrap();
                    assert_eq!(fs::read_to_string(dir.join("otro.txt")).unwrap(), "al final");
                } else {
                    // The app is started again: opening the project finishes it, writing only the files that
                    // were still to be written, and says so until the person has the project in front of them.
                    restart(&h, &root);
                    let left = [0, 3, 2, 1, 0][cut];
                    assert_eq!((finish(&h, &root).finished, finish(&h, &root).finished), (left, left), "corte {cut}");
                    assert_eq!(on_disk(&dir), finished, "corte {cut}");
                    told(&h, &root);
                    assert_eq!(finish(&h, &root).finished, 0);
                    together(&h, &root, || Ok(write(dir.join("otro.txt"), b"al final")?)).unwrap();
                }
                assert!(!dir.join(NOTE).exists(), "corte {cut}");
                assert_eq!(on_disk(&dir), finished, "corte {cut}");
                restart(&h, &root);
                fs::remove_dir_all(dir).unwrap();
            }
        }
    }

    #[test]
    fn a_change_that_cannot_be_finished_stops_the_next_one() {
        let (dir, root) = project("atascado");
        let h = Host::Native;
        cut_after(Some(3));
        assert_eq!(code(together(&h, &root, || change(&dir))), "save_unfinished");
        // The files still cannot be written: nothing else is changed meanwhile, and it says which file it is
        // at, which is the one that was left to write.
        cut_after(Some(0));
        let stuck = together(&h, &root, || Ok(write(dir.join("otro.txt"), b"despues")?)).unwrap_err();
        assert_eq!(stuck.code, "save_pending");
        let at = "data/nuevo/dentro/c.txt: ";
        assert!(stuck.detail.starts_with(at) && lost_wsl_text(&stuck.detail), "{}", stuck.detail);
        // whoever opens the project is told the same, and nothing is said to be finished
        let now = finish(&h, &root);
        assert_eq!((now.finished, now.stuck.map(|e| (e.code, e.detail))), (0, Some(("save_pending", stuck.detail))));
        assert_eq!(fs::read(dir.join("otro.txt")).unwrap(), b"igual");
        // they answer again
        cut_after(None);
        let now = finish(&h, &root);
        assert_eq!((now.finished, now.stuck.is_none()), (1, true));
        assert_eq!(on_disk(&dir), after());
        told(&h, &root);
        together(&h, &root, || Ok(write(dir.join("otro.txt"), b"despues")?)).unwrap();
        assert_eq!(fs::read(dir.join("otro.txt")).unwrap(), b"despues");
        restart(&h, &root);
        fs::remove_dir_all(dir).unwrap();
    }

    /// Whether an error text names the error the cut of the tests gives, whatever words this system has for it.
    fn lost_wsl_text(detail: &str) -> bool {
        detail.contains("(os error 121)")
    }

    #[test]
    fn a_note_writes_only_inside_its_project() {
        let h = Host::Native;
        let notes: [(&str, &str); 6] = [
            ("fuera", r#"{"format":1,"files":[{"path":"../fuera.txt","text":"x"}]}"#),
            ("raiz", r#"{"format":1,"files":[{"path":"/tmp/forge_fuera.txt","text":"x"}]}"#),
            ("otra", r#"{"formato":1,"archivos":[{"path":"otro.txt","text":"x"}]}"#),
            ("dos", r#"{"format":1,"files":[{"path":"otro.txt","text":"x","hex":"00"}]}"#),
            ("hex", r#"{"format":1,"files":[{"path":"otro.txt","hex":"0g"}]}"#),
            ("cortada", r#"{"format":1,"files":[{"path":"otro.txt","text":"x"}"#),
        ];
        for (tag, note) in notes {
            let (dir, root) = project(&format!("nota_{tag}"));
            fs::create_dir_all(dir.join("forge")).unwrap();
            fs::write(dir.join(NOTE), note).unwrap();
            // not a note Forge wrote whole: nothing of it is written, and it goes
            let now = finish(&h, &root);
            assert_eq!((now.finished, now.stuck.is_none()), (0, true), "{tag}");
            assert_eq!(fs::read(dir.join("otro.txt")).unwrap(), b"igual", "{tag}");
            assert!(!dir.join(NOTE).exists() && !dir.parent().unwrap().join("fuera.txt").exists(), "{tag}");
            restart(&h, &root);
            fs::remove_dir_all(dir).unwrap();
        }
        // A whole note of a newer Forge is not this one's to throw away: it stays, and nothing is changed meanwhile.
        let (dir, root) = project("nota_version");
        let newer = r#"{"format":3,"files":[{"path":"otro.txt","text":"x"}],"algo":true}"#;
        fs::create_dir_all(dir.join("forge")).unwrap();
        fs::write(dir.join(NOTE), newer).unwrap();
        let now = finish(&h, &root);
        assert_eq!((now.finished, now.stuck.map(|e| e.code)), (0, Some("save_newer")));
        assert_eq!(code(together(&h, &root, || Ok(write(dir.join("otro.txt"), b"despues")?))), "save_newer");
        // nor is it the person's to throw away from this Forge
        for how in [Resolve::Finish, Resolve::Leave] {
            assert_eq!(code(resolve(&h, &root, how)), "save_newer");
        }
        assert_eq!(fs::read(dir.join("otro.txt")).unwrap(), b"igual");
        assert_eq!(fs::read_to_string(dir.join(NOTE)).unwrap(), newer);
        restart(&h, &root);
        fs::remove_dir_all(dir).unwrap();
        // and one that is whole is written as it says, text and bytes
        let (dir, root) = project("nota_buena");
        let files =
            vec![Noted::of("otro.txt", Some(b"x"), Some(print(b"igual"))), Noted::of("z/b.bin", Some(NEW_B), None)];
        let whole = Note { format: NOTE_FORMAT, files };
        fs::create_dir_all(dir.join("forge")).unwrap();
        fs::write(dir.join(NOTE), serde_json::to_vec(&whole).unwrap()).unwrap();
        assert_eq!(code(together(&h, &root, || Ok(()))), "save_recovered");
        assert_eq!(
            (fs::read(dir.join("otro.txt")).unwrap(), fs::read(dir.join("z/b.bin")).unwrap()),
            (b"x".to_vec(), NEW_B.to_vec())
        );
        assert!(!dir.join(NOTE).exists());
        restart(&h, &root);
        fs::remove_dir_all(dir).unwrap();
        // One that does not say what a file held before does not write over what it holds: it was not written
        // by a Forge that was changing this project.
        let (dir, root) = project("nota_ajena");
        let foreign = r#"{"format":1,"files":[{"path":"nuevo.txt","text":"x"},{"path":"otro.txt","text":"x"}]}"#;
        fs::create_dir_all(dir.join("forge")).unwrap();
        fs::write(dir.join(NOTE), foreign).unwrap();
        let refused = together(&h, &root, || Ok(())).unwrap_err();
        assert_eq!((refused.code, refused.detail.as_str()), ("save_changed", "otro.txt"));
        assert_eq!(fs::read(dir.join("otro.txt")).unwrap(), b"igual");
        assert!(!dir.join("nuevo.txt").exists() && dir.join(NOTE).exists());
        restart(&h, &root);
        fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_note_does_not_write_through_a_link() {
        let h = Host::Native;
        // A project that came from somewhere else, with a link that leads out of it and a note that names it:
        // as a file, and as a folder on the way to one.
        for (tag, path) in [("archivo", "enlace.txt"), ("carpeta", "salida/dentro.txt")] {
            let (dir, root) = project(&format!("enlace_{tag}"));
            let outside = dir.with_extension("fuera");
            let _ = fs::remove_dir_all(&outside);
            fs::create_dir_all(&outside).unwrap();
            fs::write(outside.join("suyo.txt"), b"de otro").unwrap();
            std::os::unix::fs::symlink(outside.join("suyo.txt"), dir.join("enlace.txt")).unwrap();
            std::os::unix::fs::symlink(&outside, dir.join("salida")).unwrap();
            let files =
                vec![Noted::of("otro.txt", Some(b"x"), Some(print(b"igual"))), Noted::of(path, Some(b"x"), None)];
            let note = Note { format: NOTE_FORMAT, files };
            fs::create_dir_all(dir.join("forge")).unwrap();
            fs::write(dir.join(NOTE), serde_json::to_vec(&note).unwrap()).unwrap();
            let now = finish(&h, &root);
            assert_eq!((now.finished, now.stuck.map(|e| (e.code, e.detail))), (0, Some(("save_link", path.into()))));
            let refused = together(&h, &root, || Ok(())).unwrap_err();
            assert_eq!((refused.code, refused.detail.as_str()), ("save_link", path), "{tag}");
            // not even when the person says that the change is the one that stays
            assert_eq!(code(resolve(&h, &root, Resolve::Finish)), "save_link", "{tag}");
            // nothing of the note is written, not even what stays inside, and nothing outside is touched
            assert_eq!(fs::read(dir.join("otro.txt")).unwrap(), b"igual", "{tag}");
            assert_eq!(fs::read(outside.join("suyo.txt")).unwrap(), b"de otro", "{tag}");
            assert!(!outside.join("dentro.txt").exists() && dir.join(NOTE).exists(), "{tag}");
            // What they can say is that the project stays as it is: the note is set aside, inside the project.
            resolve(&h, &root, Resolve::Leave).unwrap();
            assert!(!dir.join(NOTE).exists() && dir.join(SET_ASIDE).exists(), "{tag}");
            assert_eq!(fs::read(outside.join("suyo.txt")).unwrap(), b"de otro", "{tag}");
            together(&h, &root, || Ok(write(dir.join("otro.txt"), b"despues")?)).unwrap();
            restart(&h, &root);
            fs::remove_dir_all(dir).unwrap();
            fs::remove_dir_all(outside).unwrap();
        }
    }

    #[test]
    fn a_change_that_is_cut_short_is_finished_by_whatever_is_asked_next() {
        let (dir, root) = project("solo");
        let h = Host::Native;
        // Only this project: the other tests have their own changes cut short at this very moment.
        let mend = || mend_those(|place| place == dir);
        together(&h, &root, || Ok(write(dir.join("otro.txt"), b"antes")?)).unwrap();
        // while nothing is waiting it does not go to the files
        assert_eq!(cost(mend).1, 0);
        cut_after(Some(2));
        assert_eq!(code(together(&h, &root, || change(&dir))), "save_unfinished");
        // the files still do not answer: it is left as it was, for later
        cut_after(Some(0));
        mend();
        assert_eq!((on_disk(&dir)[2].clone(), dir.join(NOTE).exists()), (None, true));
        // They answer again: whatever is asked next finishes it first...
        cut_after(None);
        mend();
        assert_eq!((on_disk(&dir), dir.join(NOTE).exists()), (after(), false));
        // ...and when that is a change it is not made, because it was asked for without having seen this
        let next = together(&h, &root, || Ok(write(dir.join("otro.txt"), b"despues")?));
        assert_eq!((code(next), fs::read(dir.join("otro.txt")).unwrap()), ("save_recovered", b"antes".to_vec()));
        // Nor is what they ask after that, whatever else is asked in between: it all comes from a screen
        // that shows the project as it was. Until the project is opened again in front of them.
        mend();
        let again = together(&h, &root, || Ok(write(dir.join("otro.txt"), b"despues")?));
        assert_eq!((code(again), fs::read(dir.join("otro.txt")).unwrap()), ("save_recovered", b"antes".to_vec()));
        assert_eq!(told(&h, &root).finished, 2);
        together(&h, &root, || Ok(write(dir.join("otro.txt"), b"despues")?)).unwrap();
        assert_eq!(fs::read(dir.join("otro.txt")).unwrap(), b"despues");

        // Opening the project for the person is one of the things that can be asked next: it says what was
        // finished, and once they have it in front of them what they change is changed.
        cut_after(Some(1));
        assert_eq!(code(together(&h, &root, || Ok(write(dir.join("data/a.json"), b"{}")?))), "save_unfinished");
        cut_after(None);
        mend();
        assert_eq!((finish(&h, &root).finished, saving(&h, &root).finished), (1, 1));
        assert_eq!(told(&h, &root).finished, 1);
        assert_eq!((finish(&h, &root).finished, told(&h, &root).finished), (0, 0));
        together(&h, &root, || Ok(write(dir.join("otro.txt"), b"al abrir")?)).unwrap();
        assert_eq!(
            (fs::read(dir.join("data/a.json")).unwrap(), fs::read(dir.join("otro.txt")).unwrap()),
            (b"{}".to_vec(), b"al abrir".to_vec())
        );

        // A note that only had to go (the files stopped answering once everything was written) goes too.
        cut_after(Some(2));
        together(&h, &root, || Ok(write(dir.join("data/a.json"), b"[]")?)).unwrap();
        cut_after(None);
        assert!(dir.join(NOTE).exists());
        // a change that writes nothing does not make it be forgotten
        assert_eq!(together(&h, &root, || Ok(read(dir.join("otro.txt"))?.len())).unwrap(), 8);
        assert!(dir.join(NOTE).exists());
        mend();
        assert!(!dir.join(NOTE).exists());
        assert_eq!(code(together(&h, &root, || Ok(write(dir.join("otro.txt"), b"fin")?))), "");
        restart(&h, &root);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn one_change_at_a_time_in_a_project() {
        let (dir, root) = project("turno");
        let (go, wait) = std::sync::mpsc::channel::<()>();
        let (inside, entered) = std::sync::mpsc::channel::<()>();
        let order = Arc::new(Mutex::new(Vec::new()));
        let first = {
            let (dir, root, order) = (dir.clone(), root.clone(), order.clone());
            std::thread::spawn(move || {
                together(&Host::Native, &root, || {
                    inside.send(()).unwrap();
                    wait.recv().unwrap();
                    order.lock().unwrap().push("primero");
                    Ok(write(dir.join("otro.txt"), b"primero")?)
                })
                .unwrap();
            })
        };
        entered.recv().unwrap();
        // opening the project meanwhile does not wait for it
        assert_eq!(finish(&Host::Native, &root).finished, 0);
        let second = {
            let (dir, root, order) = (dir.clone(), root.clone(), order.clone());
            std::thread::spawn(move || {
                together(&Host::Native, &root, || {
                    order.lock().unwrap().push("segundo");
                    // what the first one wrote is already there
                    assert_eq!(read(dir.join("otro.txt"))?, b"primero");
                    Ok(write(dir.join("otro.txt"), b"segundo")?)
                })
                .unwrap();
            })
        };
        std::thread::sleep(Duration::from_millis(100));
        assert!(order.lock().unwrap().is_empty());
        go.send(()).unwrap();
        first.join().unwrap();
        second.join().unwrap();
        assert_eq!(*order.lock().unwrap(), ["primero", "segundo"]);
        assert_eq!(fs::read(dir.join("otro.txt")).unwrap(), b"segundo");
        restart(&Host::Native, &root);
        fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn what_was_read_ahead_gives_way_to_a_change() {
        let files = forty();
        let (dir, root) = folder("golpe_cambio", &borrowed(&files));
        let h = Host::Native;
        anywhere(true);
        let rels: Vec<&str> = files.iter().map(|(n, _)| n.as_str()).collect();
        let kept = warm(&h, &root, &rels);
        together(&h, &root, || {
            write(dir.join("n/5.txt"), b"cambiado")?;
            // asking again for the files brings nothing over what the change has written
            let again = warm(&h, &root, &rels);
            assert_eq!(read(dir.join("n/5.txt"))?, b"cambiado");
            assert_eq!(read(dir.join("n/6.txt"))?, b"soy el 6");
            drop(again);
            Ok(())
        })
        .unwrap();
        assert_eq!(read(dir.join("n/5.txt")).unwrap(), b"cambiado");
        drop(kept);
        anywhere(false);
        restart(&h, &root);
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn a_wsl_that_does_not_answer_is_not_a_missing_file() {
        use io::ErrorKind::{NotFound, Other, PermissionDenied, TimedOut};
        // What Rust makes of the Windows errors 2 and 3, the file or its folder that is not there.
        assert!(gone(NotFound, Some(2)) && gone(NotFound, Some(3)) && gone(NotFound, None));
        // It gives the same kind to 53 and 67, the machine or the share that is not found: that is WSL not
        // answering, and it says nothing of the file.
        for code in [53, 67] {
            assert!(lost(NotFound, Some(code)) && !gone(NotFound, Some(code)), "{code}");
        }
        for code in LOST {
            assert!(lost(Other, Some(code)) && !gone(NotFound, Some(code)), "{code}");
        }
        assert!(lost(TimedOut, None) && !gone(TimedOut, None) && !gone(PermissionDenied, Some(5)));
        // and on this system
        assert!(absent(&io::Error::from(NotFound)) && !transient(&io::Error::from(NotFound)));
        assert!(!absent(&lost_now()) && transient(&lost_now()));
    }

    #[test]
    fn a_change_cut_short_waits_while_the_files_do_not_answer() {
        let (dir, root) = project("mudo");
        let h = Host::Native;
        let mend = || mend_those(|place| place == dir);
        let next = || code(together(&h, &root, || Ok(write(dir.join("otro.txt"), b"despues")?)));
        cut_after(Some(2));
        assert_eq!(code(together(&h, &root, || change(&dir))), "save_unfinished");
        let left = [after()[0].clone(), Some(NEW_B[..3].to_vec()), None];
        // Nothing answers, not even whether the note is there: that is not a project with nothing waiting.
        silence();
        mend();
        let stuck = finish(&h, &root).stuck.expect("it says what keeps it");
        assert_eq!(stuck.code, "save_pending");
        assert!(stuck.detail.starts_with("forge/pendiente.json: ") && lost_wsl_text(&stuck.detail), "{}", stuck.detail);
        assert_eq!(next(), "save_pending");
        // Nor is it for an app that has just started and knows nothing of it.
        restart(&h, &root);
        assert_eq!(finish(&h, &root).stuck.map(|e| e.code), Some("save_pending"));
        assert_eq!(next(), "save_pending");
        assert_eq!((on_disk(&dir), dir.join(NOTE).exists()), (left, true));
        assert_eq!(fs::read(dir.join("otro.txt")).unwrap(), b"igual");
        // They answer again: it is finished, and the change asked next is not made.
        cut_after(None);
        assert_eq!(next(), "save_recovered");
        assert_eq!((on_disk(&dir), dir.join(NOTE).exists()), (after(), false));
        told(&h, &root);
        assert_eq!(next(), "");

        // The same for a note that only had to go: while it cannot be reached it is still there to take away.
        cut_after(Some(2));
        together(&h, &root, || Ok(write(dir.join("data/a.json"), b"[]")?)).unwrap();
        silence();
        mend();
        cut_after(None);
        assert!(dir.join(NOTE).exists());
        mend();
        assert!(!dir.join(NOTE).exists());

        // And a folder that does not answer is not one that the change under way has made and nobody else.
        // A change that goes on after that, with whatever it made of it, is not written: not even if the
        // files answer again before its end.
        let listed = Cell::new(None);
        let went_on = together(&h, &root, || {
            write(dir.join("data/z.json"), b"{}")?;
            silence();
            listed.set(Some(names(dir.join("data")).map_err(|e| e.raw_os_error())));
            cut_after(None);
            Ok(())
        })
        .unwrap_err();
        assert_eq!(listed.take(), Some(Err(Some(121))));
        assert!(went_on.code == "save_failed" && lost_wsl_text(&went_on.detail), "{went_on:?}");
        assert!(!dir.join("data/z.json").exists() && !dir.join(NOTE).exists());
        // One that only reads has nothing to lose, and the next change is made as ever.
        let read_only = together(&h, &root, || {
            silence();
            let listed = names(dir.join("data")).is_err();
            cut_after(None);
            Ok(listed)
        });
        assert!(read_only.unwrap());
        assert_eq!(next(), "");
        restart(&h, &root);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn what_is_asked_next_does_not_wait_for_files_that_do_not_answer() {
        // One try, without waking WSL and without the waits between tries (seven seconds of them).
        let tries = Cell::new(0);
        let started = Instant::now();
        {
            let _once = Quick::on();
            let asked = retry(&wsl(), Trip::Ask, || {
                tries.set(tries.get() + 1);
                Err::<(), _>(lost_now())
            });
            assert_eq!((asked.unwrap_err().raw_os_error(), tries.get()), (Some(121), 1));
        }
        assert!(started.elapsed() < Duration::from_millis(200) && !QUICK.with(Cell::get));

        // That is how a change that was cut short is gone back to before whatever is asked next: its project
        // may still not answer, and what was asked may have nothing to do with it. Whoever opens the project
        // or asks how its saving stands does wait for it, as for anything else.
        let (dir, root) = cut_short("sin_esperar", 2, false);
        let h = Host::Native;
        let patient = || PATIENT.with(Cell::get);
        silence();
        let so_far = patient();
        mend_those(|place| place == dir);
        assert_eq!(patient(), so_far, "one try at each thing, with no waking and no waiting");
        assert_eq!(finish(&h, &root).stuck.map(|e| e.code), Some("save_pending"));
        assert!(patient() > so_far);
        cut_after(None);
        let so_far = patient();
        mend_those(|place| place == dir);
        assert_eq!((patient(), on_disk(&dir), dir.join(NOTE).exists()), (so_far, after(), false));
        restart(&h, &root);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_change_finished_behind_their_back_stops_the_next_one_whoever_finished_it() {
        let (dir, root) = project("avisado");
        let h = Host::Native;
        let mend = || mend_those(|place| place == dir);
        let cut_one = || {
            cut_after(Some(2));
            let out = code(together(&h, &root, || change(&dir)));
            cut_after(None);
            out
        };
        let next = || code(together(&h, &root, || Ok(write(dir.join("otro.txt"), b"despues")?)));
        // What is asked next finishes it. Reading what the project is, as most things the app is asked begin by
        // doing, is not telling the person: the change they then ask for is not made.
        assert_eq!(cut_one(), "save_unfinished");
        mend();
        assert_eq!((finish(&h, &root).finished, finish(&h, &root).finished), (2, 2));
        assert_eq!((next(), fs::read(dir.join("otro.txt")).unwrap()), ("save_recovered", b"igual".to_vec()));
        // Nor is the one after it, nor any other: being told so is not seeing the project as it now is, and
        // whatever they ask next comes from the same screen. Having it opened again in front of them is.
        assert_eq!((finish(&h, &root).finished, next(), next()), (2, "save_recovered", "save_recovered"));
        assert_eq!((told(&h, &root).finished, finish(&h, &root).finished, next()), (2, 0, ""));

        // Whichever thread asks for the next change.
        fs::write(dir.join("data/a.json"), b"{\"a\": 1}\n").unwrap();
        assert_eq!(cut_one(), "save_unfinished");
        mend();
        let other = {
            let (dir, root) = (dir.clone(), root.clone());
            std::thread::spawn(move || {
                code(together(&Host::Native, &root, || Ok(write(dir.join("otro.txt"), b"de otro hilo")?)))
            })
        };
        assert_eq!(other.join().unwrap(), "save_recovered");
        told(&h, &root);
        assert_eq!((fs::read(dir.join("otro.txt")).unwrap(), next()), (b"despues".to_vec(), ""));

        // And also when the last file had landed whole and only the note was left: they were told that it was
        // unfinished, and asking for the same again would make it twice.
        fs::write(dir.join("data/a.json"), b"{\"a\": 1}\n").unwrap();
        assert_eq!(cut_one(), "save_unfinished");
        fs::write(dir.join("data/b.bin"), NEW_B).unwrap();
        fs::create_dir_all(dir.join("data/nuevo/dentro")).unwrap();
        fs::write(dir.join("data/nuevo/dentro/c.txt"), NEW_C).unwrap();
        mend();
        assert!(!dir.join(NOTE).exists());
        assert_eq!((next(), told(&h, &root).finished, next()), ("save_recovered", 1, ""));
        restart(&h, &root);
        fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_change_that_could_not_be_finished_is_not_started() {
        let h = Host::Native;
        // One of its files is behind a link: as a file, and as a folder on the way to it.
        for (tag, path) in [("archivo", "enlace.txt"), ("carpeta", "salida/dentro.txt")] {
            let (dir, root) = project(&format!("sin_empezar_{tag}"));
            let outside = dir.with_extension("fuera");
            let _ = fs::remove_dir_all(&outside);
            fs::create_dir_all(&outside).unwrap();
            fs::write(outside.join("suyo.txt"), b"de otro").unwrap();
            std::os::unix::fs::symlink(outside.join("suyo.txt"), dir.join("enlace.txt")).unwrap();
            std::os::unix::fs::symlink(&outside, dir.join("salida")).unwrap();
            let refused = together(&h, &root, || {
                write(dir.join("otro.txt"), b"x")?;
                Ok(write(dir.join(path), b"x")?)
            })
            .unwrap_err();
            assert_eq!((refused.code, refused.detail.as_str()), ("save_through_link", path), "{tag}");
            // nothing is written: not the file that came first, not the note, nothing outside
            assert_eq!(fs::read(dir.join("otro.txt")).unwrap(), b"igual", "{tag}");
            assert_eq!(fs::read(outside.join("suyo.txt")).unwrap(), b"de otro", "{tag}");
            assert!(!outside.join("dentro.txt").exists() && !dir.join("forge").exists(), "{tag}");
            // and the project is changed as ever
            together(&h, &root, || Ok(write(dir.join("otro.txt"), b"despues")?)).unwrap();
            assert_eq!(fs::read(dir.join("otro.txt")).unwrap(), b"despues", "{tag}");
            restart(&h, &root);
            fs::remove_dir_all(dir).unwrap();
            fs::remove_dir_all(outside).unwrap();
        }
        // One of its files cannot be written: here, because a folder is where the file goes.
        let (dir, root) = project("sin_empezar_carpeta");
        fs::create_dir_all(dir.join("data/c.json")).unwrap();
        let refused = together(&h, &root, || {
            write(dir.join("data/a.json"), NEW_A)?;
            Ok(write(dir.join("data/c.json"), b"{}")?)
        })
        .unwrap_err();
        assert!(refused.code == "save_failed" && refused.detail.starts_with("data/c.json: "), "{refused:?}");
        assert!(on_disk(&dir) == before() && !dir.join("forge").exists());
        together(&h, &root, || Ok(write(dir.join("data/a.json"), NEW_A)?)).unwrap();
        assert_eq!(on_disk(&dir)[0], after()[0]);
        // Or because a file is where one of its folders goes: it is told from a folder that is new by looking
        // at the way down to it, not by what the system says when the file is asked for.
        let refused = together(&h, &root, || {
            write(dir.join("data/b.bin"), NEW_B)?;
            Ok(write(dir.join("otro.txt/dentro/c.json"), b"{}")?)
        })
        .unwrap_err();
        let told = (refused.code, refused.detail.as_str());
        assert_eq!(told, ("save_failed", "otro.txt/dentro/c.json: not a directory"));
        assert!(on_disk(&dir)[1] == before()[1] && !dir.join(NOTE).exists());
        restart(&h, &root);
        fs::remove_dir_all(dir).unwrap();
        // Or because it can be read and not written, as the file of another user inside WSL. Whoever runs
        // these tests may be allowed to write it all the same (root is): then there is nothing to tell here.
        let (dir, root) = project("sin_empezar_ajeno");
        let theirs = dir.join("data/b.bin");
        let mut only_read = fs::metadata(&theirs).unwrap().permissions();
        only_read.set_readonly(true);
        fs::set_permissions(&theirs, only_read).unwrap();
        if fs::OpenOptions::new().write(true).open(&theirs).is_err() {
            let refused = together(&h, &root, || change(&dir)).unwrap_err();
            assert!(refused.code == "save_failed" && refused.detail.starts_with("data/b.bin: "), "{refused:?}");
            assert!(on_disk(&dir) == before() && !dir.join("forge").exists());
        }
        restart(&h, &root);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn each_step_of_a_change_is_on_the_disk_before_the_next() {
        use io::ErrorKind::{InvalidInput, Other, StorageFull, Unsupported};
        let h = Host::Native;
        let kept = || SYNCED.with(Cell::get);
        let disk_fails = |after: Option<usize>, kind| SYNC_FAILS.with(|s| s.set(after.map(|n| (n, kind))));

        // A whole change has the disk keep its note and each of its three files.
        let (dir, root) = project("disco");
        let so_far = kept();
        together(&h, &root, || change(&dir)).unwrap();
        assert_eq!(kept() - so_far, 4);
        restart(&h, &root);
        fs::remove_dir_all(dir).unwrap();

        // Where a disk cannot be asked to keep a file at all, the change is saved like before.
        for (tag, kind) in [("disco_sin_eso", Unsupported), ("disco_ni_eso", InvalidInput)] {
            assert!(no_such_thing(&io::Error::from(kind)), "{kind:?}");
            let (dir, root) = project(tag);
            disk_fails(Some(0), kind);
            let out = together(&h, &root, || change(&dir));
            disk_fails(None, kind);
            assert_eq!((code(out), on_disk(&dir), dir.join(NOTE).exists()), ("", after(), false), "{kind:?}");
            restart(&h, &root);
            fs::remove_dir_all(dir).unwrap();
        }
        // A disk that is full or failing, or files that have stopped answering, are another matter.
        for e in [io::Error::from(Other), io::Error::from(StorageFull), lost_now()] {
            assert!(!no_such_thing(&e), "{e}");
        }

        // The disk does not keep the note: no file of the project has been touched, and the note that was
        // written is not left to be taken for a change that was cut short.
        let (dir, root) = project("disco_falla_0");
        disk_fails(Some(0), StorageFull);
        let out = together(&h, &root, || change(&dir));
        disk_fails(None, StorageFull);
        assert_eq!((code(out), on_disk(&dir), dir.join(NOTE).exists()), ("save_failed", before(), false));
        assert_eq!(code(together(&h, &root, || change(&dir))), "");
        restart(&h, &root);
        fs::remove_dir_all(dir).unwrap();

        // The disk keeps the note and the files before this one, and not this one: the change stops there,
        // with no file after it touched. Which is how it is known that each one waits for the one before.
        for failed in 0..3 {
            let (dir, root) = project(&format!("disco_falla_{}", failed + 1));
            let mend = || mend_those(|place| place == dir);
            disk_fails(Some(1 + failed), Other);
            let out = together(&h, &root, || change(&dir)).unwrap_err();
            let rel = ["data/a.json", "data/b.bin", "data/nuevo/dentro/c.txt"][failed];
            assert_eq!(out.code, "save_unfinished");
            assert!(out.detail.starts_with(&format!("{rel}: ")), "{}", out.detail);
            let mut left = before();
            left[..=failed].clone_from_slice(&after()[..=failed]);
            assert_eq!((on_disk(&dir), dir.join(NOTE).exists()), (left.clone(), true), "{rel}");
            // While the disk does not keep them the change is not whole, and its note stays: the file that
            // was written and not kept is the first thing that is still to be done.
            mend();
            let stuck = finish(&h, &root).stuck.expect("it says what keeps it");
            assert_eq!(stuck.code, "save_pending");
            assert!(stuck.detail.starts_with("data/a.json: "), "{}", stuck.detail);
            assert_eq!((on_disk(&dir), dir.join(NOTE).exists()), (left, true), "{rel}");
            // Once it does, whatever is asked next finishes it: the files that were written are kept, that
            // one among them, and the rest are written and kept.
            disk_fails(None, Other);
            let so_far = kept();
            mend();
            assert_eq!((on_disk(&dir), dir.join(NOTE).exists()), (after(), false), "{rel}");
            assert_eq!(kept() - so_far, 3, "{rel}");
            restart(&h, &root);
            fs::remove_dir_all(&dir).unwrap();
        }

        // A file that is as the change leaves it and cannot be opened to have it kept does not hold the
        // change back: there is no more to do about it. (Whoever runs this as root can open anything.)
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let (dir, root) = cut_short("disco_no_deja", 2, true);
            let a = dir.join("data/a.json");
            fs::set_permissions(&a, fs::Permissions::from_mode(0o444)).unwrap();
            let now = finish(&h, &root);
            assert_eq!((now.stuck.map(|e| e.code), on_disk(&dir), dir.join(NOTE).exists()), (None, after(), false));
            fs::set_permissions(&a, fs::Permissions::from_mode(0o644)).unwrap();
            restart(&h, &root);
            fs::remove_dir_all(dir).unwrap();
        }
    }

    #[test]
    fn what_is_asked_is_not_answered_from_files_that_did_not_answer() {
        let (dir, root) = project("pedido");
        let h = Host::Native;
        let there = || Ok(exists(dir.join("otro.txt")));
        assert_eq!(whole(there).unwrap(), true);
        // «Is it there?» says no while the files do not answer, and so would whatever was asked: it fails
        // instead, with the file and what the system said.
        silence();
        let lost = whole(there).unwrap_err();
        let place = format!("{}: ", dir.join("otro.txt").display());
        assert!(lost.code == "io" && lost.detail.starts_with(&place) && lost_wsl_text(&lost.detail), "{lost:?}");
        // The same when what was asked fails with something it may have worked out from that answer, such as
        // that the game has not been compiled yet: what happened is that the files did not answer.
        let failed = whole(|| there().and_then(|_| Err::<(), _>(ForgeError::new("rom_not_built", "x")))).unwrap_err();
        assert!(
            failed.code == "io" && failed.detail.starts_with(&place) && lost_wsl_text(&failed.detail),
            "{failed:?}"
        );
        // What fails by itself for the files, or tells how a change was left, keeps its own words.
        for own in ["io", "save_failed", "save_unfinished", "save_pending"] {
            let failed = whole(|| there().and_then(|_| Err::<(), _>(ForgeError::new(own, "x")))).unwrap_err();
            assert_eq!((failed.code, failed.detail.as_str()), (own, "x"));
        }
        cut_after(None);
        // And one that fails with the files answering fails with its own.
        let failed = whole(|| there().and_then(|_| Err::<(), _>(ForgeError::new("rom_not_built", "x")))).unwrap_err();
        assert_eq!((failed.code, failed.detail.as_str()), ("rom_not_built", "x"));
        // And it is over with what was asked: the next thing is answered.
        assert_eq!((unanswered(None), whole(there).unwrap()), (None, true));

        // One thing asked as part of another answers for itself, and not for what came before it. The one it
        // is part of answers for both, whatever it makes of how the first ended.
        let inside = |fails: bool| {
            move || {
                silence();
                let part =
                    whole(|| there().and_then(|_| if fails { Err(ForgeError::new("json", "x")) } else { Ok(()) }));
                cut_after(None);
                Ok(code(part))
            }
        };
        assert_eq!((code(whole(inside(false))), code(whole(inside(true)))), ("io", "io"));
        assert_eq!((inside(false)().unwrap(), inside(true)().unwrap(), unanswered(None)), ("io", "io", None));
        let second = Cell::new("?");
        let after_it = || {
            silence();
            let before = exists(dir.join("otro.txt"));
            cut_after(None);
            second.set(code(whole(there)));
            Ok(before)
        };
        assert_eq!((code(whole(after_it)), second.get()), ("io", ""));

        // A change that is part of what was asked is not written from what was made of the files before it
        // began either. (By itself, a change answers for what happens while it is worked out and no more.)
        let from_nothing = || {
            silence();
            let there = exists(dir.join("otro.txt"));
            cut_after(None);
            together(&h, &root, || Ok(write(dir.join("data/a.json"), if there { NEW_A } else { b"[]" })?))
        };
        let refused = whole(from_nothing).unwrap_err();
        assert!(refused.code == "save_failed" && refused.detail.starts_with(&place), "{refused:?}");
        assert!(on_disk(&dir) == before() && !dir.join("forge").exists());
        // Nor is one that only reads an answer.
        let read_only = || {
            silence();
            let there = exists(dir.join("otro.txt"));
            cut_after(None);
            together(&h, &root, || Ok(there))
        };
        assert_eq!(code(whole(read_only)), "io");
        assert_eq!(whole(|| together(&h, &root, || there())).unwrap(), true);
        // Nor does a change that fails for a reason of its own make what did not answer forgotten.
        let went_on = || {
            silence();
            let there = exists(dir.join("otro.txt"));
            cut_after(None);
            let failed: Result<()> = together(&h, &root, || Err(ForgeError::new("json", "")));
            Ok((there, code(failed)))
        };
        assert_eq!(code(whole(went_on)), "io");

        // What says by itself that it could not is no failure of what was asked. Opening a project whose
        // change cannot be finished yet shows the project, with what keeps the change.
        cut_after(Some(2));
        assert_eq!(code(together(&h, &root, || change(&dir))), "save_unfinished");
        silence();
        let now = whole(|| Ok(finish(&h, &root))).unwrap();
        assert_eq!(now.stuck.map(|e| e.code), Some("save_pending"));
        // Nor does a change of before that still cannot be finished fail whatever is asked next.
        mend_those(|place| place == dir);
        assert_eq!(unanswered(None), None);
        cut_after(None);
        let now = whole(|| Ok(finish(&h, &root))).unwrap();
        assert_eq!((now.finished, now.stuck.is_none(), on_disk(&dir)), (2, true, after()));
        told(&h, &root);

        // And a change that was written whole is saved, even if its note could not be taken away.
        cut_after(Some(2));
        let saved = whole(|| together(&h, &root, || Ok(write(dir.join("otro.txt"), b"despues")?)));
        cut_after(None);
        assert_eq!(code(saved), "");
        assert!(fs::read(dir.join("otro.txt")).unwrap() == b"despues" && dir.join(NOTE).exists());
        mend_those(|place| place == dir);
        assert!(!dir.join(NOTE).exists());
        restart(&h, &root);
        fs::remove_dir_all(dir).unwrap();
    }

    /// The project of the tests with its change cut short after `writes` writes, and the app started again
    /// if `again` says so.
    fn cut_short(tag: &str, writes: usize, again: bool) -> (PathBuf, String) {
        let (dir, root) = project(tag);
        cut_after(Some(writes));
        let out = code(together(&Host::Native, &root, || change(&dir)));
        cut_after(None);
        assert_eq!(out, if writes >= 4 { "" } else { "save_unfinished" }, "{tag}");
        if again {
            restart(&Host::Native, &root);
        }
        (dir, root)
    }

    #[test]
    fn what_somebody_changed_after_a_cut_is_not_written_over() {
        let h = Host::Native;
        let by_hand = || Some(b"a mano".to_vec());
        // The change of the tests writes a.json, b.bin and c.txt, in that order.

        // Everything was written and only the note was left, the app was closed and a file was then changed
        // by hand: nothing was waiting. The note goes, the file stays as they left it and there is nothing to say.
        let (dir, root) = cut_short("mano_al_final", 4, true);
        fs::write(dir.join("data/a.json"), b"a mano").unwrap();
        let now = finish(&h, &root);
        assert_eq!((now.finished, now.stuck.is_none(), dir.join(NOTE).exists()), (0, true, false));
        assert_eq!(on_disk(&dir), [by_hand(), after()[1].clone(), after()[2].clone()]);
        restart(&h, &root);
        fs::remove_dir_all(dir).unwrap();

        // Cut in the middle of b.bin, so a.json was written: changed by hand after that, it is theirs. What
        // was left of the change is finished, in the same run of the app or in another.
        for again in [false, true] {
            let (dir, root) = cut_short(&format!("mano_escrito{again}"), 2, again);
            fs::write(dir.join("data/a.json"), b"a mano").unwrap();
            let now = finish(&h, &root);
            assert_eq!((now.finished, now.stuck.is_none(), dir.join(NOTE).exists()), (2, true, false), "{again}");
            assert_eq!(on_disk(&dir), [by_hand(), after()[1].clone(), after()[2].clone()], "{again}");
            restart(&h, &root);
            fs::remove_dir_all(dir).unwrap();
        }

        // Cut in the middle of a.json, so b.bin had not been written: changed by hand, only the person can say
        // which one stays. Nothing is touched meanwhile and nothing else is changed.
        let half = Some(NEW_A[..NEW_A.len() / 2].to_vec());
        for (tag, how) in [("terminar", Resolve::Finish), ("dejar", Resolve::Leave)] {
            let (dir, root) = cut_short(&format!("mano_{tag}"), 1, false);
            fs::write(dir.join("data/b.bin"), b"a mano").unwrap();
            let note = fs::read(dir.join(NOTE)).unwrap();
            for again in [false, true] {
                if again {
                    restart(&h, &root);
                }
                let now = finish(&h, &root);
                assert_eq!(now.stuck.map(|e| (e.code, e.detail)), Some(("save_changed", "data/b.bin".into())), "{tag}");
                assert_eq!(now.finished, 0, "{tag}");
                let next = together(&h, &root, || Ok(write(dir.join("otro.txt"), b"despues")?));
                assert_eq!(code(next), "save_changed", "{tag}");
            }
            assert_eq!(on_disk(&dir), [half.clone(), by_hand(), None], "{tag}");
            assert_eq!(
                (fs::read(dir.join(NOTE)).unwrap(), fs::read(dir.join("otro.txt")).unwrap()),
                (note.clone(), b"igual".to_vec())
            );
            resolve(&h, &root, how).unwrap();
            if how == Resolve::Finish {
                // the change stays: what was left of it is written, over their file too
                assert_eq!((on_disk(&dir), dir.join(SET_ASIDE).exists()), (after(), false));
            } else {
                // the project stays as it is, and what the note held is kept in case it is wanted
                assert_eq!(on_disk(&dir), [half.clone(), by_hand(), None]);
                assert_eq!(fs::read(dir.join(SET_ASIDE)).unwrap(), note);
            }
            // either way the note is gone, and the next change is made: they have just said what they want
            assert!(!dir.join(NOTE).exists(), "{tag}");
            let now = finish(&h, &root);
            assert_eq!((now.finished, now.stuck.is_none()), (0, true), "{tag}");
            together(&h, &root, || Ok(write(dir.join("otro.txt"), b"despues")?)).unwrap();
            restart(&h, &root);
            fs::remove_dir_all(dir).unwrap();
        }

        // The same when the file that had not been written is gone, or when somebody has made a file where the
        // change was going to make a new one.
        let (dir, root) = cut_short("mano_quitado", 1, true);
        fs::remove_file(dir.join("data/b.bin")).unwrap();
        fs::create_dir_all(dir.join("data/nuevo/dentro")).unwrap();
        fs::write(dir.join("data/nuevo/dentro/c.txt"), b"a mano").unwrap();
        let stuck = finish(&h, &root).stuck.unwrap();
        assert_eq!((stuck.code, stuck.detail.as_str()), ("save_changed", "data/b.bin, data/nuevo/dentro/c.txt"));
        assert_eq!(on_disk(&dir), [half, None, by_hand()]);
        restart(&h, &root);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn whoever_tells_the_person_waits_for_whoever_is_at_the_project() {
        let h = Host::Native;
        // A change is being made, and it is going to be cut short. Whoever reads the project meanwhile does
        // not wait and has nothing to say. Whoever is going to tell the person how the saving stands waits,
        // and what it says is what there is: here, that the asking itself has finished the change.
        let (dir, root) = project("espera");
        let (go, wait) = std::sync::mpsc::channel::<()>();
        let (inside, entered) = std::sync::mpsc::channel::<()>();
        let changing_it = {
            let (dir, root) = (dir.clone(), root.clone());
            std::thread::spawn(move || {
                cut_after(Some(2));
                code(together(&Host::Native, &root, || {
                    inside.send(()).unwrap();
                    wait.recv().unwrap();
                    change(&dir)
                }))
            })
        };
        entered.recv().unwrap();
        let read = finish(&h, &root);
        assert_eq!((read.finished, read.stuck.is_none()), (0, true));
        let asking = {
            let root = root.clone();
            std::thread::spawn(move || saving(&Host::Native, &root))
        };
        std::thread::sleep(Duration::from_millis(100));
        assert!(!asking.is_finished(), "it waits for the change that is being made");
        go.send(()).unwrap();
        assert_eq!(changing_it.join().unwrap(), "save_unfinished");
        let now = asking.join().unwrap();
        assert_eq!((now.finished, now.stuck.is_none(), on_disk(&dir)), (2, true, after()));
        restart(&h, &root);
        fs::remove_dir_all(dir).unwrap();

        // Of a change that cannot be finished it says what keeps it, however many ask at once, as the screen
        // of a project does when it opens, one of them opening it for the person: none is told that nothing
        // is waiting because another one was looking just then.
        let (dir, root) = cut_short("espera_atascado", 1, true);
        fs::write(dir.join("data/b.bin"), b"a mano").unwrap();
        for round in 0..40 {
            let together_now = Arc::new(std::sync::Barrier::new(4));
            let asking: Vec<_> = (0..4)
                .map(|i| {
                    let (root, together_now) = (root.clone(), together_now.clone());
                    std::thread::spawn(move || {
                        together_now.wait();
                        let h = Host::Native;
                        let now = match i {
                            0 => told(&h, &root),
                            1 => saving(&h, &root),
                            _ => {
                                finish(&h, &root);
                                saving(&h, &root)
                            }
                        };
                        now.stuck.map(|e| e.code)
                    })
                })
                .collect();
            for one in asking {
                assert_eq!(one.join().unwrap(), Some("save_changed"), "round {round}");
            }
        }
        restart(&h, &root);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn saying_to_leave_a_change_that_was_finished_meanwhile_is_not_having_left_it() {
        let h = Host::Native;
        let (dir, root) = cut_short("dejar_tarde", 2, false);
        let next = || code(together(&h, &root, || Ok(write(dir.join("otro.txt"), b"despues")?)));
        // The files do not answer: the person is told what keeps the change, and can say to leave it.
        silence();
        assert_eq!(saving(&h, &root).stuck.map(|e| e.code), Some("save_pending"));
        // They answer again, and something else that is asked finishes it with those words still on screen.
        cut_after(None);
        mend_those(|place| place == dir);
        assert_eq!((on_disk(&dir), dir.join(NOTE).exists()), (after(), false));
        // Saying to leave it now leaves nothing, and nothing is set aside: the change is whole. That it was
        // finished is still to be told, and until the project is opened again nothing they ask is made.
        resolve(&h, &root, Resolve::Leave).unwrap();
        assert!(!dir.join(SET_ASIDE).exists() && on_disk(&dir) == after());
        assert_eq!((saving(&h, &root).finished, next()), (2, "save_recovered"));
        assert_eq!((told(&h, &root).finished, next()), (2, ""));
        restart(&h, &root);
        fs::remove_dir_all(&dir).unwrap();

        // Said while it is still waiting, it is left as it is, with the files answering too: what the person
        // says is the one thing the app is asked that does not begin by finishing what was cut short.
        let (dir, root) = cut_short("dejar_a_tiempo", 2, false);
        let half = [after()[0].clone(), Some(NEW_B[..3].to_vec()), None];
        resolve(&h, &root, Resolve::Leave).unwrap();
        assert_eq!((on_disk(&dir), dir.join(NOTE).exists(), dir.join(SET_ASIDE).exists()), (half, false, true));
        // It is what they said, and it is done: there is nothing to tell, and what they ask next is made.
        let now = saving(&h, &root);
        assert_eq!((now.finished, now.stuck.is_none()), (0, true));
        together(&h, &root, || Ok(write(dir.join("otro.txt"), b"despues")?)).unwrap();
        restart(&h, &root);
        fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_change_with_a_new_file_where_none_can_be_made_is_not_started() {
        use std::os::unix::fs::PermissionsExt;
        let h = Host::Native;
        // The folder the new file goes into is there and belongs to somebody else, as one that root made
        // inside WSL: the file is not there, so there is nothing to open, and nothing says that it cannot be
        // made until it is tried. (Whoever runs these tests as root can write anywhere: then there is nothing
        // to tell here.)
        let (dir, root) = project("sin_sitio");
        let theirs = dir.join("data/nuevo");
        fs::create_dir_all(&theirs).unwrap();
        fs::set_permissions(&theirs, fs::Permissions::from_mode(0o555)).unwrap();
        if fs::File::create(theirs.join("x")).is_err() {
            let refused = together(&h, &root, || change(&dir)).unwrap_err();
            let at = "data/nuevo/dentro/c.txt: ";
            assert!(refused.code == "save_failed" && refused.detail.starts_with(at), "{refused:?}");
            assert!(on_disk(&dir) == before() && !dir.join("forge").exists());
            // and no change is left waiting: the next one is made
            together(&h, &root, || Ok(write(dir.join("otro.txt"), b"despues")?)).unwrap();
        } else {
            fs::remove_file(theirs.join("x")).unwrap();
        }
        fs::set_permissions(&theirs, fs::Permissions::from_mode(0o755)).unwrap();
        restart(&h, &root);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn what_was_written_before_it_could_not_go_on_counts_as_written() {
        let h = Host::Native;
        // The app was started again with a change cut short in the middle of its first file. Asking how the
        // saving stands writes the three files, and then the note cannot be taken away.
        let (dir, root) = cut_short("a_medias_escrito", 1, true);
        let next = || code(together(&h, &root, || Ok(write(dir.join("otro.txt"), b"despues")?)));
        cut_after(Some(3));
        let now = saving(&h, &root);
        cut_after(None);
        assert_eq!((now.finished, now.stuck.map(|e| e.code)), (3, Some("save_pending")));
        assert_eq!((on_disk(&dir), dir.join(NOTE).exists()), (after(), true));
        // The next time there is nothing left to write. Whoever had the project on screen read it before those
        // three files were written all the same: nothing they ask is made until it is opened again.
        let now = saving(&h, &root);
        assert_eq!((now.finished, now.stuck.is_none(), dir.join(NOTE).exists()), (3, true, false));
        assert_eq!((next(), told(&h, &root).finished, next()), ("save_recovered", 3, ""));
        restart(&h, &root);
        fs::remove_dir_all(&dir).unwrap();

        // The same when it is the person who says to finish it, over what somebody has changed, and it cannot
        // go on after the first file: that one is written, behind what they have on screen.
        let (dir, root) = cut_short("a_medias_dicho", 1, false);
        let next = || code(together(&h, &root, || Ok(write(dir.join("otro.txt"), b"despues")?)));
        fs::write(dir.join("data/b.bin"), b"a mano").unwrap();
        assert_eq!(saving(&h, &root).stuck.map(|e| (e.code, e.detail)), Some(("save_changed", "data/b.bin".into())));
        cut_after(Some(1));
        assert_eq!(code(resolve(&h, &root, Resolve::Finish)), "save_pending");
        cut_after(None);
        assert_eq!(on_disk(&dir), [after()[0].clone(), Some(NEW_B[..3].to_vec()), None]);
        // What is left is now plainly the change cut short in the middle of a file, and it is finished.
        let now = saving(&h, &root);
        assert_eq!((now.finished, now.stuck.is_none(), on_disk(&dir)), (3, true, after()));
        assert_eq!((next(), told(&h, &root).finished, next()), ("save_recovered", 3, ""));
        restart(&h, &root);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_note_is_missing_only_from_a_project_that_is_there() {
        let h = Host::Native;
        // Files that have stopped answering can look like files that are not there: the note, and with it
        // the whole project. A change that was cut short is not finished for that, whether this run of the
        // app saw it cut or a new one knows nothing of it.
        for again in [false, true] {
            let (dir, root) = cut_short(&format!("nada_{again}"), 2, again);
            let away = dir.with_extension("lejos");
            let _ = fs::remove_dir_all(&away);
            fs::rename(&dir, &away).unwrap();
            mend_those(|place| place == dir);
            let now = saving(&h, &root);
            let stuck = now.stuck.expect("it is not finished");
            assert_eq!((now.finished, stuck.code), (0, "save_pending"), "{again}");
            assert!(stuck.detail.starts_with("forge/pendiente.json: "), "{}", stuck.detail);
            assert_eq!(code(together(&h, &root, || Ok(()))), "save_pending", "{again}");
            assert_eq!(code(resolve(&h, &root, Resolve::Leave)), "save_pending", "{again}");
            // They are back: it is finished as ever.
            fs::rename(&away, &dir).unwrap();
            let now = saving(&h, &root);
            assert_eq!((now.finished, now.stuck.is_none(), on_disk(&dir)), (2, true, after()), "{again}");
            restart(&h, &root);
            fs::remove_dir_all(dir).unwrap();
        }
    }

    #[cfg(unix)]
    #[test]
    fn nothing_of_forge_is_written_through_a_link_either() {
        let h = Host::Native;
        let outside_of = |dir: &Path| {
            let outside = dir.with_extension("fuera");
            let _ = fs::remove_dir_all(&outside);
            fs::create_dir_all(&outside).unwrap();
            fs::write(outside.join("suyo.txt"), b"de otro").unwrap();
            outside
        };
        // The note: a link where it goes, or where its folder goes, in a project that came from somewhere
        // else or was given one while the app was open.
        for tag in ["nota", "carpeta"] {
            let (dir, root) = project(&format!("nota_enlace_{tag}"));
            let outside = outside_of(&dir);
            if tag == "nota" {
                // a change has been made, so the app is not going to look for a note left from before
                together(&h, &root, || Ok(write(dir.join("otro.txt"), b"antes")?)).unwrap();
                std::os::unix::fs::symlink(outside.join("suyo.txt"), dir.join(NOTE)).unwrap();
            } else {
                std::os::unix::fs::symlink(&outside, dir.join("forge")).unwrap();
            }
            let refused = together(&h, &root, || change(&dir)).unwrap_err();
            assert_eq!((refused.code, refused.detail.as_str()), ("save_through_link", NOTE), "{tag}");
            assert_eq!(on_disk(&dir), before(), "{tag}");
            let there: Vec<String> = cuts::files(&outside).into_keys().collect();
            assert_eq!(
                (there, fs::read(outside.join("suyo.txt")).unwrap()),
                (vec!["suyo.txt".into()], b"de otro".to_vec())
            );
            restart(&h, &root);
            fs::remove_dir_all(dir).unwrap();
            fs::remove_dir_all(outside).unwrap();
        }

        // What is set aside when the person says to leave a change: a link where it goes.
        let (dir, root) = cut_short("apartar_enlace", 1, false);
        fs::write(dir.join("data/b.bin"), b"a mano").unwrap();
        let outside = outside_of(&dir);
        std::os::unix::fs::symlink(outside.join("suyo.txt"), dir.join(SET_ASIDE)).unwrap();
        let refused = resolve(&h, &root, Resolve::Leave).unwrap_err();
        assert_eq!((refused.code, refused.detail.as_str()), ("save_link", SET_ASIDE));
        assert!(fs::read(outside.join("suyo.txt")).unwrap() == b"de otro" && dir.join(NOTE).exists());
        // with the link out of the way, it is set aside
        fs::remove_file(dir.join(SET_ASIDE)).unwrap();
        resolve(&h, &root, Resolve::Leave).unwrap();
        assert!(!dir.join(NOTE).exists() && fs::symlink_metadata(dir.join(SET_ASIDE)).unwrap().is_file());
        restart(&h, &root);
        fs::remove_dir_all(dir).unwrap();
        fs::remove_dir_all(outside).unwrap();

        // And a way that could not be looked at is not a way without links: one thing that is asked goes
        // unanswered, each of them in turn, with the files answering again at once.
        for miss in 0..12 {
            let (dir, root) = project(&format!("enlace_sordo_{miss}"));
            let outside = outside_of(&dir);
            std::os::unix::fs::symlink(&outside, dir.join("salida")).unwrap();
            miss_one_after(miss);
            let out = together(&h, &root, || {
                write(dir.join("otro.txt"), b"x")?;
                Ok(write(dir.join("salida/dentro.txt"), b"x")?)
            });
            let missed = MISS_AT.with(Cell::get).is_none();
            cut_after(None);
            let wanted: &[&str] = if missed { &["save_pending", "save_failed"] } else { &["save_through_link"] };
            let said = code(out);
            assert!(wanted.contains(&said), "{miss}: {said}");
            let there: Vec<String> = cuts::files(&outside).into_keys().collect();
            assert_eq!(there, ["suyo.txt"], "{miss}: nothing is written outside");
            assert_eq!(fs::read(dir.join("otro.txt")).unwrap(), b"igual", "{miss}");
            restart(&h, &root);
            fs::remove_dir_all(dir).unwrap();
            fs::remove_dir_all(outside).unwrap();
        }
    }

    #[test]
    fn files_that_stop_answering_while_they_are_looked_at_leave_nothing_half_done() {
        let h = Host::Native;
        let probes = |dir: &Path| cuts::files(dir).keys().filter(|name| name.ends_with(PROBE)).count();
        // A change, with the files ceasing to answer one answer later each time: whatever is asked and read
        // before anything is written. Nothing of the project is touched until all of it has answered.
        let mut cuts_made = 0;
        for asks in 0.. {
            let (dir, root) = project(&format!("sordo_{asks}"));
            deaf_after(asks);
            let out = together(&h, &root, || change(&dir));
            cut_after(None);
            let whole = out.is_ok();
            if whole {
                assert_eq!((on_disk(&dir), dir.join(NOTE).exists(), probes(&dir)), (after(), false, 0), "{asks}");
            } else {
                let said = code(out);
                assert!(matches!(said, "save_pending" | "save_failed"), "{asks}: {said}");
                assert!(on_disk(&dir) == before() && !dir.join("forge").exists() && probes(&dir) == 0, "{asks}");
                // and it is made as ever once they answer
                assert_eq!((code(together(&h, &root, || change(&dir))), on_disk(&dir)), ("", after()), "{asks}");
                cuts_made += 1;
            }
            restart(&h, &root);
            fs::remove_dir_all(dir).unwrap();
            if whole {
                break;
            }
        }
        assert!(cuts_made >= 8, "{cuts_made}");

        // The finishing of a change that was cut short, in an app that has just started: with files still to
        // write (cut in the middle of the second), and with all of them written and only the note left. It
        // waits, and the note does not go until every file is written and the disk has been made to keep it.
        for writes in [2, 4] {
            let mut cuts_made = 0;
            for asks in 0.. {
                let (dir, root) = cut_short(&format!("sordo_fin_{writes}_{asks}"), writes, true);
                let so_far = SYNCED.with(Cell::get);
                deaf_after(asks);
                let now = saving(&h, &root);
                cut_after(None);
                let kept = SYNCED.with(Cell::get) - so_far;
                let done = now.stuck.is_none();
                if done {
                    assert_eq!((on_disk(&dir), dir.join(NOTE).exists(), kept), (after(), false, 3), "{writes} {asks}");
                } else {
                    assert_eq!(now.stuck.map(|e| e.code), Some("save_pending"), "{writes} {asks}");
                    assert!(dir.join(NOTE).exists(), "{writes} {asks}: the note stays");
                    let now = saving(&h, &root);
                    assert_eq!((now.stuck.is_none(), on_disk(&dir), dir.join(NOTE).exists()), (true, after(), false));
                    cuts_made += 1;
                }
                restart(&h, &root);
                fs::remove_dir_all(dir).unwrap();
                if done {
                    break;
                }
            }
            assert!(cuts_made >= 8, "{writes}: {cuts_made}");
        }
    }
}
