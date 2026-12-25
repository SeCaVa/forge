//! Checks that the computer can build a project, and prepares it if not.

use crate::error::{cause, ForgeError, Result};
use crate::host::{hide_console, wsl, Host};
use crate::progress::{self, Apt, Progress, Stage, APT_SAYS};
use serde::Serialize;
use std::process::{Command, Stdio};

/// Packages the engine's install guide asks for on Ubuntu/Debian (also inside WSL).
pub const UBUNTU_PACKAGES: &[&str] = &[
    "build-essential",
    "binutils-arm-none-eabi",
    "gcc-arm-none-eabi",
    "libnewlib-arm-none-eabi",
    "git",
    "libpng-dev",
    "python3",
    "libmgba-dev",
];

#[derive(Debug, Clone, Serialize)]
pub struct Check {
    /// Translation key under `env.checks.*`.
    pub id: &'static str,
    pub ok: bool,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct EnvReport {
    pub host: Host,
    pub ready: bool,
    pub checks: Vec<Check>,
}

/// One step of "Preparar mi PC".
#[derive(Debug, Clone, Serialize)]
pub struct SetupStep {
    /// Translation key under `env.steps.*`.
    pub id: &'static str,
    /// Needs administrator rights (Windows UAC prompt).
    pub admin: bool,
    /// The computer must restart after this step.
    pub reboot: bool,
    pub program: String,
    pub args: Vec<String>,
}

fn quiet(mut c: Command) -> Option<String> {
    let out = c.stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    if !out.status.success() {
        return None;
    }
    // wsl.exe prints UTF-16 for its own messages; strip NULs so both read alike.
    Some(String::from_utf8_lossy(&out.stdout).replace('\0', "").trim().to_string())
}

fn tool_check(host: &Host, id: &'static str, probe: &str) -> Check {
    match quiet(host.shell(probe, None)) {
        Some(s) => Check { id, ok: true, detail: s.lines().next().unwrap_or("").to_string() },
        None => Check { id, ok: false, detail: String::new() },
    }
}

/// Inspects the computer. Never changes anything.
pub fn check(host: &Host) -> EnvReport {
    let mut checks = Vec::new();
    if let Host::Wsl { distro } = host {
        let mut c = wsl();
        c.args(["-l", "-q"]);
        let list = quiet(c);
        checks.push(Check { id: "wsl", ok: list.is_some(), detail: String::new() });
        let has_distro =
            list.as_deref().map(|l| l.lines().any(|d| d.trim().eq_ignore_ascii_case(distro))).unwrap_or(false);
        checks.push(Check { id: "distro", ok: has_distro, detail: distro.clone() });
        if !has_distro {
            return EnvReport { host: host.clone(), ready: false, checks };
        }
    }
    checks.push(tool_check(host, "git", "git --version"));
    checks.push(tool_check(host, "make", "make --version"));
    checks.push(tool_check(host, "gcc", "gcc --version"));
    checks.push(tool_check(host, "arm_gcc", "arm-none-eabi-gcc --version"));
    checks.push(tool_check(host, "libpng", "pkg-config --modversion libpng || test -f /usr/include/png.h && echo ok"));
    checks.push(tool_check(host, "python", "python3 --version"));
    checks.push(tool_check(host, "mgba", "test -f /usr/include/mgba/core/core.h && echo ok"));
    let ready = checks.iter().all(|c| c.ok);
    EnvReport { host: host.clone(), ready, checks }
}

/// Installs the packages. An installation that was cut short has to be finished first, or no other is let begin;
/// and a new Ubuntu may be updating itself, which is waited for.
fn install_script() -> String {
    format!(
        "export DEBIAN_FRONTEND=noninteractive LC_ALL=C; dpkg --configure -a; \
         apt-get update {APT_SAYS} && apt-get install {APT_SAYS} -y -o DPkg::Lock::Timeout=300 {}",
        UBUNTU_PACKAGES.join(" ")
    )
}

/// The steps that would make `report` ready, in order.
pub fn setup_plan(report: &EnvReport) -> Vec<SetupStep> {
    let failed = |id: &str| report.checks.iter().any(|c| c.id == id && !c.ok);
    let mut steps = Vec::new();
    match &report.host {
        Host::Wsl { distro } => {
            if failed("wsl") || failed("distro") {
                steps.push(SetupStep {
                    id: "install_wsl",
                    admin: true,
                    reboot: true,
                    program: "wsl.exe".into(),
                    args: vec!["--install".into(), "-d".into(), distro.clone()],
                });
                return steps;
            }
            if report.checks.iter().skip(2).any(|c| !c.ok) {
                // root inside WSL needs no password, so no UAC prompt either.
                steps.push(SetupStep {
                    id: "install_packages",
                    admin: false,
                    reboot: false,
                    program: "wsl.exe".into(),
                    args: vec![
                        "-d".into(),
                        distro.clone(),
                        "-u".into(),
                        "root".into(),
                        "--exec".into(),
                        "sh".into(),
                        "-c".into(),
                        install_script(),
                    ],
                });
            }
        }
        Host::Native => {
            if report.checks.iter().any(|c| !c.ok) {
                steps.push(SetupStep {
                    id: "install_packages_native",
                    admin: true,
                    reboot: false,
                    program: "pkexec".into(),
                    args: vec!["sh".into(), "-c".into(), install_script()],
                });
            }
        }
    }
    steps
}

/// What takes a step. With Windows asking for permission, if it needs it.
fn program(host: &Host, step: &SetupStep) -> Command {
    if step.admin && matches!(host, Host::Wsl { .. }) {
        let quoted = |a: &String| {
            // PowerShell puts them together with spaces and no quotes of its own.
            let a = if a.contains(' ') { format!("\"{a}\"") } else { a.clone() };
            format!("'{}'", a.replace('\'', "''"))
        };
        let args = step.args.iter().map(quoted).collect::<Vec<_>>().join(",");
        // How it ends is how the program ended: PowerShell on its own says it is fine as soon as it has run. When the
        // person does not give permission it stops there, with an error.
        let script = format!(
            "$ErrorActionPreference = 'Stop'; \
             $p = Start-Process -FilePath '{}' -ArgumentList {args} -Verb RunAs -PassThru -Wait; exit $p.ExitCode",
            step.program
        );
        let mut c = Command::new("powershell.exe");
        c.args(["-NoProfile", "-Command", &script]);
        hide_console(&mut c);
        return c;
    }
    let mut c = if step.program == "wsl.exe" { wsl() } else { Command::new(&step.program) };
    c.args(&step.args);
    c
}

/// Takes the steps that are missing one after another, looking at the computer again after each. `true` when it
/// has to restart to go on. Every line goes to `on_line`.
pub fn prepare(host: &Host, on_line: &mut impl FnMut(&str)) -> Result<bool> {
    // The step taken last, whether it said it went well, and all it said.
    let mut last: Option<(&'static str, bool, Vec<String>)> = None;
    loop {
        // What there is now decides, more than how the step says it ended: installing Ubuntu ends as the person
        // leaves the window it opens, and it also goes well when all it did was to ask for a restart.
        let Some(step) = setup_plan(&check(host)).into_iter().next() else { return Ok(false) };
        match &last {
            Some((id, true, _)) if *id == step.id && step.reboot => return Ok(true),
            Some((id, _, said)) if *id == step.id => return Err(failed(&step, said)),
            _ => {}
        }
        on_line(&format!("== {}", step.id));
        progress::tell(Some(Progress::at(if step.id == "install_wsl" { Stage::Wsl } else { Stage::Ask })));
        let mut said = Vec::new();
        let mut apt = Apt::default();
        let ended = crate::build::follow(program(host, &step), &mut |line| {
            progress::tell(apt.hear(line));
            if Apt::ours(line) {
                return;
            }
            on_line(line);
            said.push(line.to_string());
        })?;
        last = Some((step.id, ended.success(), said));
    }
}

/// Why a step did not do what it had to, with the line that tells the most.
fn failed(step: &SetupStep, said: &[String]) -> ForgeError {
    let detail = said.iter().rev().find(|l| l.starts_with("E: ")).or(said.last()).cloned().unwrap_or_default();
    match cause(&said.join("\n")) {
        Some(code) => ForgeError::new(code, detail),
        None if step.id == "install_wsl" => ForgeError::new("setup_wsl", detail),
        None => ForgeError::new("setup_failed", detail),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(host: Host, failing: &[&'static str]) -> EnvReport {
        let ids: &[&'static str] = match host {
            Host::Wsl { .. } => &["wsl", "distro", "git", "make", "gcc", "arm_gcc", "libpng", "python", "mgba"],
            Host::Native => &["git", "make", "gcc", "arm_gcc", "libpng", "python", "mgba"],
        };
        let checks =
            ids.iter().map(|id| Check { id, ok: !failing.contains(id), detail: String::new() }).collect::<Vec<_>>();
        EnvReport { host, ready: failing.is_empty(), checks }
    }

    #[test]
    fn no_wsl_means_install_wsl_only() {
        let r = report(Host::Wsl { distro: "Ubuntu".into() }, &["wsl", "distro"]);
        let plan = setup_plan(&r);
        assert_eq!(plan.len(), 1);
        assert_eq!(plan[0].id, "install_wsl");
        assert!(plan[0].admin && plan[0].reboot);
    }

    #[test]
    fn missing_compiler_installs_packages_as_root() {
        let r = report(Host::Wsl { distro: "Ubuntu".into() }, &["arm_gcc"]);
        let plan = setup_plan(&r);
        assert_eq!(plan.len(), 1);
        assert_eq!(plan[0].id, "install_packages");
        assert!(plan[0].args.iter().any(|a| a.contains("gcc-arm-none-eabi")));
    }

    #[test]
    fn ready_needs_nothing() {
        assert!(setup_plan(&report(Host::Native, &[])).is_empty());
    }
}
