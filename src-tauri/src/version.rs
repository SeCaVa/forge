//! The version of Forge that is running, and putting the newest one in its place.
//!
//! Only the copies that were published can do it: `publicar.yml` builds them with the address where the versions are
//! and the key that says that one is really Forge's. Any other copy (the ones made to try a change) has neither, and
//! says that it does not renew itself.

use crate::{diag, Res};
use forge_core::ForgeError;
use serde::Serialize;
use tauri::{AppHandle, Emitter};
use tauri_plugin_updater::UpdaterExt;

#[derive(Serialize)]
pub struct Version {
    actual: String,
    /// Whether this copy can put a newer one in its place.
    se_actualiza: bool,
}

#[derive(Serialize)]
pub struct Newer {
    version: String,
    /// What it brings, in the words of whoever published it.
    novedades: String,
}

/// How much of the new version has been downloaded.
#[derive(Clone, Serialize)]
struct Progress {
    bytes: usize,
    total: Option<u64>,
}

/// Whether the configuration this copy was built with says where the versions are and whose they have to be.
fn published(config: Option<&serde_json::Value>) -> bool {
    let Some(c) = config else { return false };
    c["pubkey"].as_str().is_some_and(|k| !k.trim().is_empty())
        && c["endpoints"].as_array().is_some_and(|e| !e.is_empty())
}

fn renews(app: &AppHandle) -> bool {
    published(app.config().plugins.0.get("updater"))
}

fn failed(app: &AppHandle, code: &'static str, e: impl std::fmt::Display) -> ForgeError {
    diag(app, &format!("versión nueva: {code}: {e}"));
    ForgeError::new(code, e.to_string())
}

#[tauri::command]
pub fn version_ver(app: AppHandle) -> Version {
    Version { actual: app.package_info().version.to_string(), se_actualiza: renews(&app) }
}

async fn newest(app: &AppHandle) -> Res<Option<tauri_plugin_updater::Update>> {
    if !renews(app) {
        return Ok(None);
    }
    let updater = app.updater().map_err(|e| failed(app, "update_check", e))?;
    updater.check().await.map_err(|e| failed(app, "update_check", e))
}

/// The version that is newer than this one, if there is any.
#[tauri::command]
pub async fn version_buscar(app: AppHandle) -> Res<Option<Newer>> {
    let found = newest(&app).await?;
    Ok(found.map(|u| Newer { version: u.version, novedades: u.body.unwrap_or_default() }))
}

/// Downloads the newest version, checks that it is Forge's and puts it in place of this one. Forge closes and opens
/// again: on Windows its installer does it.
#[tauri::command]
pub async fn version_poner(app: AppHandle) -> Res<()> {
    let Some(update) = newest(&app).await? else { return Ok(()) };
    diag(&app, &format!("versión nueva: {} en lugar de {}", update.version, update.current_version));
    let (mut bytes, told) = (0, app.clone());
    let package = update
        .download(
            move |piece, total| {
                bytes += piece;
                let _ = told.emit("version_progreso", Progress { bytes, total });
            },
            || {},
        )
        .await
        .map_err(|e| failed(&app, "update_download", e))?;
    update.install(package).map_err(|e| failed(&app, "update_install", e))?;
    app.restart()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_a_published_copy_renews_itself() {
        assert!(!published(None));
        assert!(!published(Some(&json!({ "pubkey": "", "endpoints": [] }))));
        assert!(!published(Some(&json!({ "pubkey": "abc", "endpoints": [] }))));
        assert!(!published(Some(&json!({ "pubkey": " ", "endpoints": ["https://ejemplo.es/latest.json"] }))));
        assert!(published(Some(&json!({ "pubkey": "abc", "endpoints": ["https://ejemplo.es/latest.json"] }))));
    }

    /// The copies that anybody builds from here have neither the address nor the key.
    #[test]
    fn what_is_in_the_repository_is_not_a_published_copy() {
        let config: serde_json::Value = serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        assert!(config["plugins"]["updater"].is_object(), "the updater does not start without its part");
        assert!(!published(config["plugins"].get("updater")));
    }
}
