//! The files of a project, and the engine's own kept aside while Forge has something of the person's in their place.
//!
//! A file of the engine is copied under `forge/original/` the first time Forge writes over it, so «como el juego
//! original» always brings it back, byte for byte.

use crate::error::{ForgeError, Result};
use crate::fsx as fs;
use crate::host::Host;
use serde::{de::DeserializeOwned, Serialize};
use std::path::PathBuf;

/// The engine's own files, kept the first time Forge writes over one.
pub(crate) const KEPT: &str = "forge/original";

/// What a part of Forge reads and writes. `code` is what goes wrong with it when a file does.
#[derive(Clone, Copy)]
pub(crate) struct Files<'a> {
    pub(crate) host: &'a Host,
    pub(crate) root: &'a str,
    code: &'static str,
}

impl<'a> Files<'a> {
    pub(crate) fn new(host: &'a Host, root: &'a str, code: &'static str) -> Files<'a> {
        Files { host, root, code }
    }

    pub(crate) fn path(&self, rel: &str) -> PathBuf {
        self.host.file(self.root, rel)
    }

    pub(crate) fn bad(&self, what: impl Into<String>) -> ForgeError {
        ForgeError::new(self.code, what)
    }

    /// `None` only if the file is not there: one that cannot be read is an error.
    pub(crate) fn maybe(&self, rel: &str) -> Result<Option<Vec<u8>>> {
        match fs::read(self.path(rel)) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(e) if fs::absent(&e) => Ok(None),
            Err(e) => Err(self.bad(format!("{rel}: {e}"))),
        }
    }

    pub(crate) fn bytes(&self, rel: &str) -> Result<Vec<u8>> {
        self.maybe(rel)?.ok_or_else(|| self.bad(rel))
    }

    pub(crate) fn text(&self, rel: &str) -> Result<String> {
        String::from_utf8(self.bytes(rel)?).map_err(|_| self.bad(rel))
    }

    /// A file of Forge's own as it is, or `None` if it has not been written yet. An empty one is not there either: it
    /// is what [`Files::retire`] leaves of one that another program had open.
    pub(crate) fn own_bytes(&self, rel: &str) -> Result<Option<Vec<u8>>> {
        Ok(self.maybe(rel)?.filter(|bytes| !bytes.is_empty()))
    }

    /// What a file of Forge's own says, or `None` if there is none.
    pub(crate) fn own<T: DeserializeOwned>(&self, rel: &str) -> Result<Option<T>> {
        self.own_bytes(rel)?.map(|bytes| Ok(serde_json::from_slice(&bytes)?)).transpose()
    }

    /// An unchanged file keeps its date, and `make` does not rebuild what uses it.
    pub(crate) fn write(&self, rel: &str, contents: &[u8]) -> Result<()> {
        if self.maybe(rel)?.as_deref() == Some(contents) {
            return Ok(());
        }
        let p = self.path(rel);
        if let Some(dir) = p.parent() {
            fs::create_dir_all(dir)?;
        }
        fs::write(&p, contents).map_err(|e| self.bad(format!("{rel}: {e}")))
    }

    pub(crate) fn write_json<T: Serialize>(&self, rel: &str, v: &T) -> Result<()> {
        self.write(rel, (serde_json::to_string_pretty(v)? + "\n").as_bytes())
    }

    /// Takes away a file that only Forge made (see [`fs::retire`]).
    pub(crate) fn retire(&self, rel: &str) -> Result<()> {
        if self.maybe(rel)?.is_some() {
            fs::retire(self.path(rel), b"").map_err(|e| self.bad(format!("{rel}: {e}")))?;
        }
        Ok(())
    }

    /// A file of the engine as the game came with it.
    pub(crate) fn original(&self, rel: &str) -> Result<Vec<u8>> {
        self.original_if(rel)?.ok_or_else(|| self.bad(rel))
    }

    /// The same, if it is there.
    pub(crate) fn original_if(&self, rel: &str) -> Result<Option<Vec<u8>>> {
        match self.kept(rel)? {
            Some(kept) => Ok(Some(kept)),
            None => self.maybe(rel),
        }
    }

    /// The game's own file, if Forge has one of the person's in its place. The copy of a file that was given back is
    /// empty.
    pub(crate) fn kept(&self, rel: &str) -> Result<Option<Vec<u8>>> {
        Ok(self.maybe(&format!("{KEPT}/{rel}"))?.filter(|kept| !kept.is_empty()))
    }

    /// Leaves a file of the engine with the wanted contents: the person's (`Some`) or the game's own (`None`). The
    /// game's own is kept first, and only until it is given back: from then on the file is the person's to change
    /// with any other program.
    pub(crate) fn put(&self, rel: &str, wanted: Option<&[u8]>) -> Result<()> {
        let copy = format!("{KEPT}/{rel}");
        match wanted {
            Some(wanted) => {
                let now = self.bytes(rel)?;
                if now != wanted {
                    if self.kept(rel)?.is_none() {
                        self.write(&copy, &now)?;
                    }
                    self.write(rel, wanted)?;
                }
            }
            None => {
                if let Some(original) = self.kept(rel)? {
                    self.write(rel, &original)?;
                    self.write(&copy, b"")?;
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    #[test]
    fn a_file_that_could_not_go_is_as_good_as_none() {
        let dir = std::env::temp_dir().join(format!("forge-kept-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("forge")).unwrap();
        let (host, root) = (Host::Native, dir.to_string_lossy().to_string());
        let f = Files::new(&host, &root, "bad");
        let read = || f.own::<Value>("forge/cosas.json");
        assert_eq!(read().unwrap(), None);
        f.write_json("forge/cosas.json", &json!({"a": 1})).unwrap();
        assert_eq!(read().unwrap(), Some(json!({"a": 1})));
        // Outside a change nothing is taken away, as when another program does not let it go.
        f.retire("forge/cosas.json").unwrap();
        assert!(dir.join("forge/cosas.json").exists());
        assert_eq!(read().unwrap(), None);
        // One with something in it that cannot be understood is still a failure.
        std::fs::write(dir.join("forge/cosas.json"), "{").unwrap();
        assert_eq!(read().unwrap_err().code, "json");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
