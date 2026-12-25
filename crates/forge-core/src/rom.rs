//! Known clean ROMs the patch can be made against, and patch export.

use crate::error::{ForgeError, Result};
use crate::fsx as fs;
use crate::host::Host;
use crate::project::{Game, Project};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::path::Path;

/// CRC32 of the clean ROMs players are told to use.
pub fn expected_base_crc(game: Game) -> &'static [u32] {
    match game {
        Game::Emerald => &[0x1F1C_08FB],              // Pokémon Emerald (USA, Europe)
        Game::Firered => &[0xDD88_761C, 0x84EE_4776], // FireRed (USA) 1.0 and 1.1
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ExportResult {
    pub patch_path: String,
    pub base_crc32: String,
    pub rom_crc32: String,
    pub patch_sha256: String,
    pub patch_size: u64,
}

pub fn crc_hex(data: &[u8]) -> String {
    format!("{:08X}", crc32fast::hash(data))
}

/// Reads the person's own ROM, that the patch is made against, and sees that it is one of `game`. One of the right
/// game that is not the one players use (in another language, changed, trimmed) only serves if `allow_unknown`.
pub fn read_base(path: &Path, game: Game, allow_unknown: bool) -> Result<Vec<u8>> {
    let rom = fs::read(path).map_err(|e| ForgeError::new("base_rom_unreadable", e.to_string()))?;
    let crc = crc32fast::hash(&rom);
    if expected_base_crc(game).contains(&crc) {
        return Ok(rom);
    }
    // The name of the game and its code. The last letter of the code is the language.
    let header = rom.get(0xA0..0xB0).unwrap_or_default();
    let is = match header.get(12..15) {
        Some(b"BPE") => Some(Game::Emerald),
        Some(b"BPR") => Some(Game::Firered),
        _ => None,
    };
    let code = match is {
        Some(is) if is == game && allow_unknown => return Ok(rom),
        Some(is) if is == game => "base_rom_unexpected",
        Some(Game::Emerald) => "base_rom_is_emerald",
        Some(Game::Firered) => "base_rom_is_firered",
        None => "base_rom_other",
    };
    let name: String = header.iter().map(|&b| if b.is_ascii_graphic() { b as char } else { ' ' }).collect();
    Err(ForgeError::new(code, format!("{} (CRC32 {crc:08X}, {} bytes)", name.trim(), rom.len())))
}

/// Whether a patch can be left at `out`: a new file, or one that is a patch already. Anything else there is not for
/// Forge to write over: the person's own ROM, for one, that is needed again for the next patch.
pub fn check_out(out: &Path) -> Result<()> {
    let old = match fs::read(out) {
        Ok(old) => old,
        Err(e) if fs::absent(&e) => return Ok(()),
        Err(e) => return Err(e.into()),
    };
    if old.is_empty() || old.starts_with(b"BPS1") {
        return Ok(());
    }
    Err(ForgeError::new("patch_over_other", out.to_string_lossy()))
}

/// Writes `<out>` = BPS from the clean base ROM (see [`read_base`]) to the project's release ROM
/// (build it first with [`crate::build::Kind::Release`]).
/// The patch is verified by applying it before returning.
pub fn export_bps(host: &Host, project: &Project, base: &[u8], out: &Path) -> Result<ExportResult> {
    let rom = fs::read(host.host_path(&project.release_rom_path()))
        .map_err(|e| ForgeError::new("rom_not_built", e.to_string()))?;
    let patch = crate::bps::create(base, &rom, &format!("{} - SeCaVa Forge", project.manifest.name));
    if crate::bps::apply(base, &patch)? != rom {
        return Err(ForgeError::new("bps_corrupt", "verification"));
    }
    fs::write(out, &patch)?;
    Ok(ExportResult {
        patch_path: out.to_string_lossy().into_owned(),
        base_crc32: crc_hex(base),
        rom_crc32: crc_hex(&rom),
        patch_sha256: Sha256::digest(&patch).iter().map(|b| format!("{b:02x}")).collect(),
        patch_size: patch.len() as u64,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rom_of_another_game_is_told_from_one_in_another_language() {
        let path = std::env::temp_dir().join(format!("forge-base-{}.gba", std::process::id()));
        let read = |header: &[u8], game, allow| {
            let mut rom = vec![0u8; 0x200];
            rom[0xA0..0xA0 + header.len()].copy_from_slice(header);
            std::fs::write(&path, &rom).unwrap();
            read_base(&path, game, allow).map(|r| r.len()).map_err(|e| e.code)
        };
        let (spanish, firered) = (b"POKEMON EMERBPES", b"POKEMON FIREBPRE");
        assert_eq!(read(spanish, Game::Emerald, false), Err("base_rom_unexpected"));
        assert_eq!(read(spanish, Game::Emerald, true), Ok(0x200));
        // Whatever the person says, a patch over another game is no good to anybody.
        assert_eq!(read(firered, Game::Emerald, true), Err("base_rom_is_firered"));
        assert_eq!(read(spanish, Game::Firered, true), Err("base_rom_is_emerald"));
        assert_eq!(read(b"POKEMON RUBYAXVE", Game::Emerald, true), Err("base_rom_other"));
        std::fs::write(&path, b"PK").unwrap();
        assert_eq!(read_base(&path, Game::Emerald, true).unwrap_err().code, "base_rom_other");
        std::fs::remove_file(&path).unwrap();
        assert_eq!(read_base(&path, Game::Emerald, true).unwrap_err().code, "base_rom_unreadable");
    }
    #[test]
    fn a_patch_never_takes_the_place_of_another_kind_of_file() {
        let path = std::env::temp_dir().join(format!("forge-destino-{}.bps", std::process::id()));
        assert!(check_out(&path).is_ok());
        for (old, code) in [(&b"BPS1 uno de antes"[..], None), (b"", None), (b"una ROM", Some("patch_over_other"))] {
            std::fs::write(&path, old).unwrap();
            assert_eq!(check_out(&path).err().map(|e| e.code), code);
        }
        std::fs::remove_file(&path).unwrap();
    }
}
