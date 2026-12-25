//! What only one can do at a time: two builds of a project would write the same files at once, and what came out
//! would be neither of the two games.

use crate::host::Host;
use sha2::{Digest, Sha256};
use std::fs::{File, OpenOptions, TryLockError};
use std::path::Path;

/// Whoever has it is the only one doing it, in this window of Forge or in another. It ends when it is dropped, and
/// also if Forge is closed or killed in the middle: the lock of a file goes with the program that has it.
pub struct Turn(#[allow(dead_code)] Option<File>);

/// The turn for `what`, or `None` if somebody has it. `dir` is a folder of Forge's own on this computer: a project
/// inside WSL is reached through a file system that knows nothing of locks.
pub fn take(dir: &Path, what: &str) -> Option<Turn> {
    let dir = dir.join("turnos");
    // To be read too: Windows does not lock a file that is only for adding to it.
    let open = std::fs::create_dir_all(&dir)
        .and_then(|()| OpenOptions::new().read(true).append(true).create(true).open(dir.join(format!("{what}.lock"))));
    // Where files cannot be locked, going without it is better than not letting the person do anything.
    let Ok(file) = open else { return Some(Turn(None)) };
    match file.try_lock() {
        Ok(()) => Some(Turn(Some(file))),
        Err(TryLockError::WouldBlock) => None,
        Err(TryLockError::Error(_)) => Some(Turn(None)),
    }
}

/// The turn to make the game of the project at `root`.
pub fn building(dir: &Path, host: &Host, root: &str) -> Option<Turn> {
    let place = host.host_path(root.trim_end_matches('/'));
    let name: String =
        Sha256::digest(place.to_string_lossy().as_bytes())[..8].iter().map(|b| format!("{b:02x}")).collect();
    take(dir, &format!("compilar-{name}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_build_at_a_time_for_each_project() {
        let dir = std::env::temp_dir().join(format!("forge-turnos-{}", std::process::id()));
        let turn = |root: &str| building(&dir, &Host::Native, root);
        let first = turn("/casa/juego");
        assert!(first.is_some());
        assert!(turn("/casa/juego").is_none() && turn("/casa/juego/").is_none());
        assert!(turn("/casa/otro").is_some());
        drop(first);
        assert!(turn("/casa/juego").is_some());
        // Whoever has it dies without letting go of it, as when Forge is killed.
        let lock = std::fs::read_dir(dir.join("turnos")).unwrap().next().unwrap().unwrap().path();
        let mut other =
            std::process::Command::new("flock").arg("--no-fork").arg(&lock).args(["sleep", "60"]).spawn().unwrap();
        let what = lock.file_stem().unwrap().to_str().unwrap();
        let until = |free: bool| {
            (0..100).any(|_| {
                std::thread::sleep(std::time::Duration::from_millis(50));
                take(&dir, what).is_some() == free
            })
        };
        assert!(until(false));
        other.kill().unwrap();
        other.wait().unwrap();
        assert!(until(true));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
