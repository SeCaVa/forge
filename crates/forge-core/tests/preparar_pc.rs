//! «Preparar mi PC» as it goes on Windows, with a stand-in for `wsl.exe` and `powershell.exe` that says what the
//! real ones say. One test only: it changes where this process looks for its programs.
#![cfg(unix)]

use forge_core::{env, host::Host};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

fn program(dir: &Path, name: &str, script: &str) {
    let path = dir.join(name);
    fs::write(&path, format!("#!/bin/sh\ncd '{}'\n{script}", dir.display())).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
}

#[test]
fn what_is_missing_is_installed_and_what_fails_is_told() {
    let dir = std::env::temp_dir().join(format!("forge-preparar-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let path = std::env::var("PATH").unwrap();
    std::env::set_var("PATH", format!("{}:{path}", dir.display()));
    // `ubuntu`: the distribution is there; `tools`: so is everything inside it.
    program(
        &dir,
        "wsl.exe",
        r#"case "$*" in
"-l -q") [ -f ubuntu ] && { [ "$WSL_UTF8" = 1 ] && echo Ubuntu || echo Ubuntu | iconv -t UTF-16LE; } ;;
*apt-get*) echo "$*" >> asked; . ./apt ;;
*) [ -f tools ] ;;
esac"#,
    );
    program(&dir, "powershell.exe", "echo \"$*\" >> asked; . ./admin");
    let act = |file: &str, script: &str| fs::write(dir.join(file), script).unwrap();
    let forget = || {
        for file in ["ubuntu", "tools", "asked"] {
            let _ = fs::remove_file(dir.join(file));
        }
    };
    let run = || {
        let mut said = Vec::new();
        let host = Host::Wsl { distro: "Ubuntu".into() };
        let done = env::prepare(&host, &mut |l: &str| said.push(l.to_string())).map_err(|e| (e.code, e.detail));
        (done, said)
    };

    // Windows needs a restart before Ubuntu can be there.
    act("admin", "exit 0");
    assert_eq!(run().0, Ok(true));
    let asked = fs::read_to_string(dir.join("asked")).unwrap();
    assert!(asked.contains("Start-Process -FilePath 'wsl.exe' -ArgumentList '--install','-d','Ubuntu'"), "{asked}");
    assert!(asked.contains("-PassThru") && asked.contains("exit $p.ExitCode"), "{asked}");

    // The person says no, or it cannot be installed: nothing to restart for.
    act("admin", "echo 'The operation was canceled by the user.' >&2; exit 1");
    assert_eq!(run().0, Err(("setup_wsl", "The operation was canceled by the user.".into())));

    // Ubuntu is installed, and its window is left with an error of its own. The tools go next, without a restart.
    forget();
    act("admin", "touch ubuntu; exit 130");
    // What apt says to the bar is not for the person.
    act("apt", "echo 'pmstatus:git:50.0:Installing git'; echo 'Setting up git'; touch tools; exit 0");
    let (done, said) = run();
    assert_eq!(done, Ok(false));
    assert_eq!(said, ["== install_wsl", "== install_packages", "Setting up git"]);
    let asked = fs::read_to_string(dir.join("asked")).unwrap();
    let order = "dpkg --configure -a; apt-get update -o APT::Status-Fd=1 && apt-get install -o APT::Status-Fd=1 -y";
    assert!(asked.contains(order), "{asked}");
    // Nothing is missing: nothing is done.
    assert_eq!(run(), (Ok(false), vec![]));

    // What went wrong reaches the person, wherever it was said, and however much was said.
    let failing = |script: &str| {
        forget();
        act("ubuntu", "");
        act("apt", script);
        run().0.unwrap_err()
    };
    let lock = "E: Could not get lock /var/lib/dpkg/lock-frontend. It is held by process 77 (unattended-upgr)";
    let noise = "head -c 300000 /dev/zero | tr '\\0' x >&2; echo >&2";
    let locked = failing(&format!("{noise}; echo '{lock}' >&2; echo adios; exit 100"));
    assert_eq!(locked, ("setup_failed", lock.to_string()));
    let fetch = "Err:5 http://archive.ubuntu.com noble Temporary failure resolving 'archive.ubuntu.com'";
    assert_eq!(
        failing(&format!("echo \"{fetch}\"; echo 'E: Unable to fetch some archives'; exit 100")).0,
        "no_internet"
    );
    let full = "dpkg: error processing archive git.deb (--unpack): No space left on device";
    assert_eq!(failing(&format!("echo '{full}' >&2; exit 100")).0, "disk_full");
    // It says it went well and something is still missing.
    assert_eq!(failing("echo listo"), ("setup_failed", "listo".into()));

    fs::remove_dir_all(&dir).unwrap();
}
