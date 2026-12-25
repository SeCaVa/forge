//! Where the build tools run.
//!
//! On Linux and macOS the tools run natively. On Windows they run inside a WSL2
//! distribution, and projects live in the Linux file system (building on
//! `/mnt/c` is many times slower). Paths handled by Forge are always Linux
//! paths; [`Host::host_path`] turns them into a path the desktop app can open.

use crate::error::{ForgeError, Result};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Host {
    Native,
    Wsl { distro: String },
}

pub const DEFAULT_WSL_DISTRO: &str = "Ubuntu";

/// Where the names that lead out of a project end (see [`Host::file`]): nothing is there and nothing is saved there.
pub(crate) const NOWHERE: &str = "forge/fuera-del-proyecto";

/// What keeps a distribution awake, and which one (see [`Host::keep_awake`]).
static AWAKE: Mutex<Option<(String, Child)>> = Mutex::new(None);

impl Host {
    /// The host that fits the current operating system.
    pub fn detect(wsl_distro: Option<&str>) -> Self {
        if cfg!(windows) {
            Host::Wsl { distro: wsl_distro.unwrap_or(DEFAULT_WSL_DISTRO).to_string() }
        } else {
            Host::Native
        }
    }

    /// Builds a command that runs `program` inside the host, in `cwd` (a Linux path).
    pub fn command(&self, program: &str, args: &[&str], cwd: Option<&str>) -> Command {
        // It would not see the files of a change that are still waiting to be written (`fsx::together`).
        debug_assert!(!crate::fsx::changing(), "{program}: no program runs in the middle of a change");
        // It may change any file of the project: what was read ahead of them is no longer what is there.
        crate::fsx::forget_all();
        self.reader(program, args, cwd)
    }

    /// Like [`Host::command`], for a program that changes no file of a project.
    pub(crate) fn reader(&self, program: &str, args: &[&str], cwd: Option<&str>) -> Command {
        match self {
            Host::Native => {
                let mut c = Command::new(program);
                c.args(args).stdin(std::process::Stdio::null());
                if let Some(dir) = cwd {
                    c.current_dir(dir);
                }
                c
            }
            Host::Wsl { distro } => {
                let mut c = wsl();
                c.args(["-d", distro.as_str()]);
                if let Some(dir) = cwd {
                    c.args(["--cd", dir]);
                }
                // --exec: argv goes straight to the program, with no extra shell
                // in between re-reading quotes and `$` (plain `--` does that).
                c.arg("--exec").arg(program).args(args);
                // A GUI app has no console input; never let a tool wait on it.
                c.stdin(std::process::Stdio::null());
                c
            }
        }
    }

    /// Keeps the distribution awake for as long as Forge is open. WSL puts it to sleep a few seconds after the last
    /// program in it ends, and whatever is done next waits two or three seconds for it to start again. The program
    /// left there does nothing but wait for its input: it ends when that closes, however Forge does.
    pub fn keep_awake(&self) {
        let Host::Wsl { distro } = self else { return };
        let Ok(mut awake) = AWAKE.lock() else { return };
        if awake.as_mut().is_some_and(|(of, c)| of == distro && matches!(c.try_wait(), Ok(None))) {
            return;
        }
        let mut c = self.reader("cat", &[], None);
        c.stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null());
        *awake = c.spawn().ok().map(|c| (distro.clone(), c));
    }

    /// Runs a shell snippet inside the host (`sh -c`).
    pub fn shell(&self, script: &str, cwd: Option<&str>) -> Command {
        self.command("sh", &["-c", script], cwd)
    }

    /// The folder of the person's user, where the tools run.
    pub fn home(&self) -> Result<String> {
        let out = self.reader("sh", &["-c", "printf %s \"$HOME\""], None).output()?;
        let home = String::from_utf8_lossy(&out.stdout).trim().trim_end_matches('/').to_string();
        if !out.status.success() || !home.starts_with('/') {
            return Err(ForgeError::new("no_home", String::from_utf8_lossy(&out.stderr).trim()));
        }
        Ok(home)
    }

    /// The Linux path of a folder, however the person gives it: typed, pasted with its quotes, as the Windows
    /// explorer writes the folders of WSL, or from `~`.
    pub fn folder(&self, said: &str) -> Result<String> {
        let said = said.trim().trim_matches('"').trim();
        let path = match self {
            Host::Native => said.to_string(),
            Host::Wsl { distro } => {
                let slashes = said.replace('\\', "/");
                let shared = ["//wsl.localhost/", "//wsl$/"]
                    .iter()
                    .find_map(|share| slashes.get(..share.len())?.eq_ignore_ascii_case(share).then_some(share.len()));
                match shared {
                    Some(at) => {
                        let (theirs, rest) = slashes[at..].split_once('/').unwrap_or((&slashes[at..], ""));
                        if !theirs.eq_ignore_ascii_case(distro) {
                            return Err(ForgeError::new("folder_other_linux", said));
                        }
                        format!("/{rest}")
                    }
                    None if slashes.starts_with("//") || slashes.get(1..2) == Some(":") => {
                        return Err(ForgeError::new("folder_windows", said));
                    }
                    None => said.to_string(),
                }
            }
        };
        let path = match path.strip_prefix('~') {
            Some(rest) if rest.is_empty() || rest.starts_with('/') => format!("{}{rest}", self.home()?),
            _ => path,
        };
        if !path.starts_with('/') {
            return Err(ForgeError::new("folder_not_whole", said));
        }
        Ok(match path.trim_end_matches('/') {
            "" => "/".into(),
            path => path.into(),
        })
    }

    /// The path of a file of a project, from the name the project gives it. Those names come from the project's
    /// own files, which somebody else may have made: one that would lead out of the folder stays in it, at a
    /// place where nothing ever is.
    pub fn file(&self, root: &str, rel: &str) -> PathBuf {
        let rel = if rel.split(['/', '\\']).any(|part| part == "..") { NOWHERE } else { rel };
        self.host_path(&format!("{}/{rel}", root.trim_end_matches('/')))
    }

    /// Path the desktop app uses to read a file that lives in the host.
    pub fn host_path(&self, linux_path: &str) -> PathBuf {
        match self {
            Host::Native => PathBuf::from(linux_path),
            Host::Wsl { distro } => {
                let rest = linux_path.trim_start_matches('/').replace('/', "\\");
                PathBuf::from(format!("\\\\wsl.localhost\\{distro}\\{rest}"))
            }
        }
    }
}

/// `wsl.exe`, without the black window that Windows opens for it.
pub(crate) fn wsl() -> Command {
    let mut c = Command::new("wsl.exe");
    // What it says itself, and not the program it runs, comes in UTF-16 unless told otherwise.
    c.env("WSL_UTF8", "1");
    hide_console(&mut c);
    c
}

#[cfg(windows)]
pub(crate) fn hide_console(c: &mut Command) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    c.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
pub(crate) fn hide_console(_c: &mut Command) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wsl_paths_become_unc() {
        let h = Host::Wsl { distro: "Ubuntu".into() };
        assert_eq!(
            h.host_path("/home/ana/forge/mi-juego/pokeemerald.gba"),
            PathBuf::from("\\\\wsl.localhost\\Ubuntu\\home\\ana\\forge\\mi-juego\\pokeemerald.gba")
        );
    }

    #[test]
    fn a_folder_is_understood_however_it_is_given() {
        let wsl = Host::Wsl { distro: "Ubuntu".into() };
        let game = "/home/ana/forge/mi juego";
        for said in [
            game,
            " /home/ana/forge/mi juego/ ",
            "\\\\wsl.localhost\\Ubuntu\\home\\ana\\forge\\mi juego",
            "\"\\\\wsl.localhost\\Ubuntu\\home\\ana\\forge\\mi juego\"",
            "\\\\wsl$\\ubuntu\\home\\ana\\forge\\mi juego\\",
            "//WSL.localhost/Ubuntu/home/ana/forge/mi juego",
        ] {
            assert_eq!(wsl.folder(said).unwrap(), game, "{said}");
        }
        assert_eq!(wsl.folder("\\\\wsl.localhost\\Ubuntu").unwrap(), "/");
        // What the desktop app is given for a folder is understood back.
        assert_eq!(wsl.folder(&wsl.host_path(game).to_string_lossy()).unwrap(), game);
        for (said, code) in [
            ("C:\\Users\\Ana\\mi-juego", "folder_windows"),
            ("d:/juegos", "folder_windows"),
            ("\\\\servidor\\juegos", "folder_windows"),
            ("\\\\wsl.localhost\\Debian\\home\\ana", "folder_other_linux"),
            ("mi-juego", "folder_not_whole"),
            ("ñu", "folder_not_whole"),
            ("", "folder_not_whole"),
        ] {
            assert_eq!(wsl.folder(said).unwrap_err().code, code, "{said}");
        }
        let home = Host::Native.home().unwrap();
        assert_eq!(Host::Native.folder("~").unwrap(), home);
        assert_eq!(Host::Native.folder("~/forge-proyectos/").unwrap(), format!("{home}/forge-proyectos"));
        assert_eq!(Host::Native.folder("~ana/juego").unwrap_err().code, "folder_not_whole");
        assert_eq!(Host::Native.folder("/casa/con\\barra").unwrap(), "/casa/con\\barra");
    }

    #[test]
    fn a_name_of_a_project_never_leads_out_of_it() {
        let (h, wsl) = (Host::Native, Host::Wsl { distro: "Ubuntu".into() });
        assert_eq!(
            h.file("/casa/juego/", "data/maps/Pueblo/map.json"),
            h.host_path("/casa/juego/data/maps/Pueblo/map.json")
        );
        assert_eq!(h.file("/casa/juego", "a..b/c...d"), h.host_path("/casa/juego/a..b/c...d"));
        assert!(h.file("/casa/juego", "/etc/passwd").starts_with("/casa/juego"));
        for out in ["../otro", "data/../../otro", "data/maps/..", "..\\otro", "data\\..\\..\\otro"] {
            assert_eq!(h.file("/casa/juego", out), h.host_path("/casa/juego/forge/fuera-del-proyecto"), "{out}");
            assert!(!wsl.file("/casa/juego", out).to_string_lossy().contains(".."), "{out}");
        }
    }

    #[test]
    fn wsl_command_shape() {
        let h = Host::Wsl { distro: "Ubuntu".into() };
        let c = h.command("make", &["-j4"], Some("/home/ana/p"));
        let args: Vec<_> = c.get_args().map(|a| a.to_string_lossy().into_owned()).collect();
        assert_eq!(c.get_program(), "wsl.exe");
        assert_eq!(args, ["-d", "Ubuntu", "--cd", "/home/ana/p", "--exec", "make", "-j4"]);
    }
}
