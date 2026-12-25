//! What Ophanim remembers between runs, as JSON in its data folder.

use std::path::Path;
use std::{fs, io};

use serde::{Deserialize, Serialize};

use crate::aim::Aim;
use crate::calibrate::Calibration;
use crate::dial::Palette;
use crate::drawing::Style;
use crate::file::write_atomic;
use crate::units::Unit;

/// The settings file's name.
pub const FILE: &str = "settings.json";
/// Raise it when an older Ophanim would misread the file.
///
/// 2 adds the calibrations, which 0.1 would leave out when it saves.
const SCHEMA_VERSION: u32 = 2;
/// The displays calibrations are kept for; the one made longest ago goes first.
const MOST_DISPLAYS: usize = 32;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    schema_version: u32,
    /// Whether to ask GitHub for a newer release at start.
    pub check_updates: bool,
    /// No flashes or shaking.
    pub calm: bool,
    /// The guide was shown once.
    pub guide_seen: bool,
    pub unit: Unit,
    /// What new objects look like; `None` until it's changed.
    pub style: Option<Style>,
    pub palette: Palette,
    /// Where the puck rests, as parts of the window.
    pub puck: Option<[f32; 2]>,
    /// The size calibrations, one for each display and size of canvas.
    calibrations: Vec<Calibration>,
    /// The remote's, one for each display.
    aims: Vec<Aim>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            check_updates: true,
            calm: false,
            guide_seen: false,
            unit: Unit::default(),
            style: None,
            palette: Palette::default(),
            puck: None,
            calibrations: Vec::new(),
            aims: Vec::new(),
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
        let mut settings: Self = serde_json::from_str(&text)?;
        if settings.schema_version > SCHEMA_VERSION {
            return Err(io::Error::other("made by a newer version"));
        }
        settings.schema_version = SCHEMA_VERSION;
        // Whatever makes no sense is as if it was never set.
        settings.style = settings.style.filter(Style::is_valid);
        let is_part = |v: &f32| (0.0..=1.0).contains(v);
        settings.puck = settings.puck.filter(|p| p.iter().all(is_part));
        settings.calibrations.retain(Calibration::is_valid);
        settings.aims.retain(|a| a.warp().is_some());
        Ok(settings)
    }

    /// The calibration for a canvas on a display. One made on another size of canvas there
    /// still tells how large its pixels are.
    pub fn calibration(&self, display: &str, canvas: [u32; 2]) -> Option<&Calibration> {
        let here = || self.calibrations.iter().filter(|c| c.display == display);
        let exact = here().find(|c| c.is_for(canvas));
        exact.or_else(|| here().next_back())
    }

    /// Keeps a calibration, in place of the one it replaces.
    pub fn set_calibration(&mut self, new: Calibration) {
        self.calibrations
            .retain(|c| c.display != new.display || !c.is_for(new.canvas));
        self.calibrations.push(new);
        let extra = self.calibrations.len().saturating_sub(MOST_DISPLAYS);
        self.calibrations.drain(..extra);
    }

    /// Forgets every calibration of a display.
    pub fn forget_calibration(&mut self, display: &str) {
        self.calibrations.retain(|c| c.display != display);
    }

    /// Where the remote pointed when it was aimed on a display.
    pub fn aim(&self, display: &str) -> Option<&Aim> {
        self.aims.iter().find(|a| a.display == display)
    }

    /// Keeps where the remote points on a display.
    pub fn set_aim(&mut self, new: Aim) {
        self.aims.retain(|a| a.display != new.display);
        self.aims.push(new);
        let extra = self.aims.len().saturating_sub(MOST_DISPLAYS);
        self.aims.drain(..extra);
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
        // A calibration that makes no sense goes; the others stay.
        let mut calibrated = Settings::default();
        let calibration = |width| Calibration {
            display: "d".to_owned(),
            canvas: [1920, 1080],
            corners: crate::calibrate::square_corners(),
            measured: crate::calibrate::Measured {
                width,
                height: width * 9.0 / 16.0,
                diagonals: None,
            },
        };
        calibrated.set_calibration(calibration(4000.0));
        calibrated.set_calibration(calibration(5000.0));
        assert_eq!(calibrated.calibrations, [calibration(5000.0)], "replaced");
        calibrated.calibrations.push(calibration(-1.0));
        calibrated.save(&path).unwrap();
        let back = Settings::load(&path).unwrap();
        assert_eq!(back.calibrations, [calibration(5000.0)]);
        assert!(back.calibration("d", [1280, 720]).is_some());
        assert!(back.calibration("other", [1920, 1080]).is_none());
        for bad in ["{", r#"{"schema_version": 99}"#] {
            fs::write(&path, bad).unwrap();
            Settings::load(&path).unwrap_err();
        }
        let _ = fs::remove_dir_all(folder);
    }
}
