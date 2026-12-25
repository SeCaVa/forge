//! App settings, saved as JSON in the user's config folder.

use crate::error::Result;
use crate::fsx as fs;
use crate::host::Host;
use crate::project::Game;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Emulator the "Probar" button opens after the boot check.
    pub emulator_path: Option<String>,
    /// The user's own clean ROMs, used only to make patches.
    pub base_rom_emerald: Option<String>,
    pub base_rom_firered: Option<String>,
    /// WSL distribution (Windows only).
    pub wsl_distro: Option<String>,
    /// Folder (inside the host) where new projects go.
    pub projects_dir: Option<String>,
    pub recent: Vec<Recent>,
    /// The person does not want Forge to look for a newer version of itself each time it opens.
    pub no_look_for_versions: bool,
    /// The language of Forge, `es` or `en`. None: that of the person's system.
    pub language: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Recent {
    pub name: String,
    pub root: String,
}

pub const FILE: &str = "ajustes.json";
/// Where a settings file that cannot be understood is left, for whoever wants to rescue something from it.
const BROKEN: &str = "ajustes-ilegibles.json";
const MAX_RECENT: usize = 8;

impl Settings {
    /// The settings in `dir`, or new ones if there are none. A file that is there and cannot be read is an error, and
    /// not new settings: whoever saves them would write over the person's.
    pub fn read(dir: &Path) -> Result<Settings> {
        let bytes = match fs::read(dir.join(FILE)) {
            Ok(bytes) => bytes,
            Err(e) if fs::absent(&e) => return Ok(Settings::default()),
            Err(e) => return Err(e.into()),
        };
        serde_json::from_slice(&bytes).or_else(|_| {
            match std::fs::rename(dir.join(FILE), dir.join(BROKEN)) {
                // Somebody else reading them at the same time has already put it aside.
                Err(e) if !fs::absent(&e) => Err(e.into()),
                _ => Ok(Settings::default()),
            }
        })
    }

    /// Saved whole or not at all, whatever cuts it short.
    pub fn save(&self, dir: &Path) -> Result<()> {
        fs::create_dir_all(dir)?;
        let new = dir.join(format!("{FILE}.nuevo"));
        fs::write(&new, serde_json::to_string_pretty(self)? + "\n")?;
        std::fs::rename(&new, dir.join(FILE))?;
        Ok(())
    }

    /// The folder new projects go to, as a Linux path.
    pub fn projects_folder(&self, host: &Host) -> Result<String> {
        match &self.projects_dir {
            Some(folder) => host.folder(folder),
            None => Ok(format!("{}/forge-proyectos", host.home()?)),
        }
    }

    pub fn base_rom(&self, game: Game) -> Option<&str> {
        match game {
            Game::Emerald => self.base_rom_emerald.as_deref(),
            Game::Firered => self.base_rom_firered.as_deref(),
        }
    }

    /// Moves a project to the top of the recent list.
    pub fn touch_recent(&mut self, name: &str, root: &str) {
        self.recent.retain(|r| r.root != root);
        self.recent.insert(0, Recent { name: name.into(), root: root.into() });
        self.recent.truncate(MAX_RECENT);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recent_list_is_unique_and_capped() {
        let mut s = Settings::default();
        for i in 0..10 {
            s.touch_recent(&format!("p{i}"), &format!("/r/{i}"));
        }
        s.touch_recent("p3", "/r/3");
        assert_eq!(s.recent.len(), MAX_RECENT);
        assert_eq!(s.recent[0].root, "/r/3");
        assert_eq!(s.recent.iter().filter(|r| r.root == "/r/3").count(), 1);
    }

    #[test]
    fn projects_go_to_the_folder_of_the_person_unless_told_otherwise() {
        let host = Host::Native;
        let mut s = Settings::default();
        assert_eq!(s.projects_folder(&host).unwrap(), format!("{}/forge-proyectos", host.home().unwrap()));
        s.projects_dir = Some("/juegos/".into());
        assert_eq!(s.projects_folder(&host).unwrap(), "/juegos");
    }

    #[test]
    fn missing_file_gives_defaults() {
        let s = Settings::read(Path::new("/nonexistent/forge")).unwrap();
        assert!(s.recent.is_empty());
    }

    #[test]
    fn a_broken_file_is_put_aside_and_one_that_cannot_be_read_is_left_alone() {
        let dir = std::env::temp_dir().join(format!("forge-ajustes-{}", std::process::id()));
        let mut s = Settings { emulator_path: Some("C:\\mGBA\\mGBA.exe".into()), ..Default::default() };
        s.save(&dir).unwrap();
        assert_eq!(Settings::read(&dir).unwrap().emulator_path, s.emulator_path);
        // Cut short by something that is not Forge.
        let whole = std::fs::read_to_string(dir.join(FILE)).unwrap();
        std::fs::write(dir.join(FILE), &whole[..40]).unwrap();
        s = Settings::read(&dir).unwrap();
        assert!(s.emulator_path.is_none());
        s.touch_recent("Uno", "/casa/uno");
        s.save(&dir).unwrap();
        assert_eq!(std::fs::read_to_string(dir.join(BROKEN)).unwrap(), whole[..40]);
        assert_eq!(Settings::read(&dir).unwrap().recent.len(), 1);
        // There is something there that does not let itself be read.
        std::fs::remove_file(dir.join(FILE)).unwrap();
        std::fs::create_dir(dir.join(FILE)).unwrap();
        assert!(Settings::read(&dir).is_err());
        fs::remove_dir_all(&dir).unwrap();
    }
}
