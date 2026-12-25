//! What keeps WSL awake while Forge is open, with a stand-in for `wsl.exe`. One test only: it changes where this
//! process looks for its programs.
#![cfg(unix)]

use forge_core::host::Host;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::time::{Duration, Instant};

#[test]
fn one_program_waits_in_the_distribution_until_it_is_let_go() {
    let dir = std::env::temp_dir().join(format!("forge-despierto-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    std::env::set_var("PATH", format!("{}:{}", dir.display(), std::env::var("PATH").unwrap()));
    // -d <distro> --exec <program>
    let script = "#!/bin/sh\necho \"+$2\" >> \"${0%/*}/said\"\n\"$4\"\necho \"-$2\" >> \"${0%/*}/said\"\n";
    let path = dir.join("wsl.exe");
    fs::write(&path, script).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    let said = || {
        let mut lines: Vec<String> =
            fs::read_to_string(dir.join("said")).unwrap_or_default().lines().map(str::to_string).collect();
        lines.sort();
        lines
    };
    let until = |want: &[&str]| {
        let start = Instant::now();
        while said() != want {
            assert!(start.elapsed() < Duration::from_secs(20), "{:?}", said());
            std::thread::sleep(Duration::from_millis(20));
        }
    };

    let host = |distro: &str| Host::Wsl { distro: distro.into() };
    Host::Native.keep_awake();
    host("Ubuntu").keep_awake();
    until(&["+Ubuntu"]);
    // It is there already: another one is not needed.
    host("Ubuntu").keep_awake();
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(said(), ["+Ubuntu"]);
    // The person chooses another in Settings: the first is let go.
    host("Debian").keep_awake();
    until(&["+Debian", "+Ubuntu", "-Ubuntu"]);
    let _ = fs::remove_dir_all(&dir);
}
