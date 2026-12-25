use serde::Serialize;

/// Error shown to the user. `code` is a translation key under `errors.*`;
/// `detail` is extra raw information (a path, a compiler line...).
#[derive(Debug, Clone, Serialize, thiserror::Error)]
#[error("{code}: {detail}")]
pub struct ForgeError {
    pub code: &'static str,
    pub detail: String,
}

impl ForgeError {
    pub fn new(code: &'static str, detail: impl Into<String>) -> Self {
        Self { code, detail: detail.into() }
    }
}

impl From<std::io::Error> for ForgeError {
    fn from(e: std::io::Error) -> Self {
        let outside = e.get_ref().is_some_and(|inner| inner.is::<crate::fsx::Outside>());
        Self::new(if outside { "outside_project" } else { "io" }, e.to_string())
    }
}

impl From<serde_json::Error> for ForgeError {
    fn from(e: serde_json::Error) -> Self {
        Self::new("json", e.to_string())
    }
}

/// Why something could not be done, going by what a program of the system said, when the reason is the computer's:
/// a translation key under `errors.*`.
pub fn cause(said: &str) -> Option<&'static str> {
    let says = |words: &[&str]| words.iter().any(|w| said.contains(w));
    if says(&["No space left on device", "Disk quota exceeded"]) {
        Some("disk_full")
    } else if says(&[
        "Could not resolve",
        "Temporary failure",
        "Failed to connect",
        "Could not connect",
        "Connection timed out",
        "Network is unreachable",
    ]) {
        Some("no_internet")
    } else {
        None
    }
}

pub type Result<T> = std::result::Result<T, ForgeError>;
