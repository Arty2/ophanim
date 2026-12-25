//! What Ophanim remembers between runs, as JSON in its data folder.

use std::path::Path;
use std::{fs, io};

use serde::{Deserialize, Serialize};

use crate::file::write_atomic;

/// The settings file's name.
pub const FILE: &str = "settings.json";
/// Raise it when an older Ophanim would misread the file.
const SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    schema_version: u32,
    /// Whether to ask GitHub for a newer release at start.
    pub check_updates: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            check_updates: true,
        }
    }
}

impl Settings {
    /// The settings in the file at `path`, and why not where they're the defaults
    /// instead. No file yet is no error.
    ///
    /// # Errors
    /// The file couldn't be read, or isn't settings this version knows. It mustn't be
    /// written over then.
    pub fn load(path: &Path) -> io::Result<Self> {
        let text = match fs::read_to_string(path) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            other => other?,
        };
        let settings: Self = serde_json::from_str(&text)?;
        if settings.schema_version > SCHEMA_VERSION {
            return Err(io::Error::other("made by a newer version"));
        }
        Ok(settings)
    }

    /// # Errors
    /// The folder or file couldn't be written.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        write_atomic(path, &serde_json::to_vec_pretty(self)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_are_kept_and_never_misread() {
        let folder = std::env::temp_dir().join(format!("ophanim-settings-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        let path = folder.join(FILE);
        assert_eq!(Settings::load(&path).unwrap(), Settings::default());
        let off = Settings {
            check_updates: false,
            ..Settings::default()
        };
        off.save(&path).unwrap();
        assert_eq!(Settings::load(&path).unwrap(), off);
        for bad in ["{", r#"{"schema_version": 99}"#] {
            fs::write(&path, bad).unwrap();
            Settings::load(&path).unwrap_err();
        }
        let _ = fs::remove_dir_all(folder);
    }
}
