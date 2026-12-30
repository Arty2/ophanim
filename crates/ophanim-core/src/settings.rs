//! What Ophanim remembers between runs, as JSON in its data folder.

use std::path::Path;
use std::{fs, io};

use serde::{Deserialize, Serialize};

use crate::aim::Aim;
use crate::calibrate::Calibration;
use crate::dial::Palette;
use crate::drawing::Style;
use crate::eye::Perspective;
use crate::file::write_atomic;
use crate::units::{LONGEST, Unit};

/// The settings file's name.
pub const FILE: &str = "settings.json";
/// Raise it when an older Ophanim would misread the file.
///
/// 2 adds the calibrations, which 0.1 would leave out when it saves. 3 lets their pixels be
/// other than square, which an older one would draw as square.
const SCHEMA_VERSION: u32 = 3;
/// The displays calibrations are kept for; the one made longest ago goes first.
const MOST_DISPLAYS: usize = 32;

/// The smallest map that anything's to be seen on, and the largest, percent.
pub const MAP_LEAST: f64 = 60.0;
pub const MAP_MOST: f64 = 200.0;
/// How small and how large the dial and the menu can be made, percent: still read, and still
/// inside a window.
pub const UI_LEAST: f64 = 50.0;
pub const UI_MOST: f64 = 200.0;

/// The grid's dots until they're set: every 100 cm, and every 20 cm in between.
pub const GRID: [f64; 2] = [1000.0, 200.0];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    schema_version: u32,
    /// Whether to ask GitHub for a newer release at start.
    pub check_updates: bool,
    /// Whether updates to pre-releases are offered too; `None` for what this build's kind
    /// does.
    pub pre_releases: Option<bool>,
    /// What the computer spends on Ophanim is written in full screen and while it plays.
    pub stats: bool,
    /// No flashes or shaking.
    pub calm: bool,
    /// Rain, thunder and the like are heard.
    pub sounds: bool,
    /// The map of the room is shown.
    pub map: bool,
    /// How large it is, percent.
    pub map_size: f64,
    /// How large the dial and the menu of an object are, percent.
    pub ui_scale: f64,
    /// How depth is seen from the front, left, back and right.
    pub perspective: Perspective,
    /// Whether things are seen to rise from the floor, from above.
    pub plan_perspective: bool,
    /// Whether the eye is where the Wii Remote is, while it sees the sensor bar.
    pub remote_eye: bool,
    /// Without perspective, what's farther is darker.
    pub depth: bool,
    /// The edges and corners that things in the room are made of show.
    pub topology: bool,
    /// The lines that things in the room hide of themselves and of others show too, dashed.
    pub hidden_lines: bool,
    /// Whether the room is looked down on at a slant, and not from above.
    pub isometric: bool,
    /// The keys on the screen are Greek.
    pub greek_keys: bool,
    /// How strong gravity is in Play, of the Earth's.
    pub gravity: f64,
    /// The settings were shown once, at the first start.
    pub guide_seen: bool,
    pub unit: Unit,
    /// How far the floor is above the window's bottom edge, and the ceiling below its top
    /// edge, millimetres on the wall.
    pub floor: f64,
    pub ceiling: f64,
    /// How far apart the grid's large dots are, and the small ones between them, millimetres.
    pub grid: f64,
    pub fine_grid: f64,
    /// What new objects look like; `None` until it's changed.
    pub style: Option<Style>,
    pub palette: Palette,
    /// Where the puck rests, as parts of the window.
    pub puck: Option<[f32; 2]>,
    /// The size calibrations, one for each display and resolution.
    calibrations: Vec<Calibration>,
    /// The remote's, one for each display.
    aims: Vec<Aim>,
}

/// Where gravity is known from, and how strong it is there, of the Earth's: the slider holds
/// at each.
pub const GRAVITIES: [(&str, f64); 4] = [
    ("gravity-station", 0.0),
    ("gravity-moon", 0.17),
    ("gravity-earth", 1.0),
    ("gravity-jupiter", 2.53),
];
pub const GRAVITY_MOST: f64 = 3.0;

impl Default for Settings {
    fn default() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            check_updates: true,
            pre_releases: None,
            stats: false,
            calm: false,
            sounds: true,
            map: true,
            map_size: 100.0,
            ui_scale: 100.0,
            perspective: Perspective::Off,
            plan_perspective: false,
            remote_eye: false,
            depth: true,
            topology: false,
            hidden_lines: false,
            isometric: false,
            greek_keys: false,
            gravity: 1.0,
            guide_seen: false,
            unit: Unit::default(),
            floor: 0.0,
            ceiling: 0.0,
            grid: GRID[0],
            fine_grid: GRID[1],
            style: None,
            palette: Palette::default(),
            // Two who are easily told apart.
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
        // Up to 0.3 the one setting said both.
        settings.remote_eye |= text.contains(r#""perspective": "remote""#);
        // Whatever makes no sense is as if it was never set.
        settings.style = settings.style.filter(Style::is_valid);
        for edge in [&mut settings.floor, &mut settings.ceiling] {
            if !(0.0..=LONGEST).contains(edge) {
                *edge = 0.0;
            }
        }
        for (grid, usual) in [&mut settings.grid, &mut settings.fine_grid]
            .into_iter()
            .zip(GRID)
        {
            if !(1.0..=LONGEST).contains(grid) {
                *grid = usual;
            }
        }
        if !(MAP_LEAST..=MAP_MOST).contains(&settings.map_size) {
            settings.map_size = 100.0;
        }
        if !(0.0..=GRAVITY_MOST).contains(&settings.gravity) {
            settings.gravity = 1.0;
        }
        if !(UI_LEAST..=UI_MOST).contains(&settings.ui_scale) {
            settings.ui_scale = 100.0;
        }
        let is_part = |v: &f32| (0.0..=1.0).contains(v);
        settings.puck = settings.puck.filter(|p| p.iter().all(is_part));
        settings.calibrations.retain(Calibration::is_valid);
        settings.aims.retain(|a| a.warp().is_some());
        Ok(settings)
    }

    /// The calibration of a display, whatever the window's size there: the size of its pixels
    /// doesn't change with that. Up to 0.4.7 there could be several: one made on the whole
    /// display counts, as only its corners do in every window, or else the last one made.
    pub fn calibration(&self, display: &str, resolution: [u32; 2]) -> Option<&Calibration> {
        let is_here = |c: &&Calibration| c.display == display && c.resolution == resolution;
        let is_whole = |c: &&Calibration| is_here(c) && c.canvas == c.resolution;
        let whole = self.calibrations.iter().rfind(is_whole);
        whole.or_else(|| self.calibrations.iter().rfind(is_here))
    }

    /// Keeps a calibration, in place of the one it replaces.
    pub fn set_calibration(&mut self, new: Calibration) {
        self.calibrations
            .retain(|c| c.display != new.display || c.resolution != new.resolution);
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

    /// Writes what changed since `was` into the file: another Ophanim may have written there
    /// in the meantime. What that one calibrated is then known here too, and `was` is as this.
    ///
    /// # Errors
    /// The folder or file couldn't be written, or what's in it can't be read any more.
    pub fn save_since(&mut self, was: &mut Self, path: &Path) -> io::Result<()> {
        let mut file = if path.exists() {
            Self::load(path)?
        } else {
            was.clone()
        };
        let before = path.exists().then(|| file.clone());
        macro_rules! take {
            ($($field:ident)*) => {
                $(if self.$field != was.$field {
                    file.$field.clone_from(&self.$field);
                })*
            };
        }
        take!(check_updates pre_releases stats calm sounds map map_size ui_scale perspective plan_perspective remote_eye depth topology hidden_lines isometric greek_keys gravity guide_seen unit floor ceiling grid fine_grid style palette puck);
        take_changed(
            &self.calibrations,
            &was.calibrations,
            &mut file.calibrations,
            |c| &c.display,
        );
        take_changed(&self.aims, &was.aims, &mut file.aims, |a| &a.display);
        if before.as_ref() != Some(&file) {
            file.save(path)?;
        }
        self.calibrations = file.calibrations;
        self.aims = file.aims;
        was.clone_from(self);
        Ok(())
    }

    /// # Errors
    /// The folder or file couldn't be written.
    fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        write_atomic(path, &serde_json::to_vec_pretty(self)?)
    }
}

/// For each display whose entries changed from `was` to `ours`, puts ours into `file`.
fn take_changed<T: Clone + PartialEq>(
    ours: &[T],
    was: &[T],
    file: &mut Vec<T>,
    display: impl Fn(&T) -> &str,
) {
    let of = |all: &[T], key: &str| -> Vec<T> {
        all.iter().filter(|t| display(t) == key).cloned().collect()
    };
    let keys: std::collections::BTreeSet<&str> = ours.iter().chain(was).map(&display).collect();
    for key in keys {
        let mine = of(ours, key);
        if mine != of(was, key) {
            file.retain(|t| display(t) != key);
            file.extend(mine);
        }
    }
    file.drain(..file.len().saturating_sub(MOST_DISPLAYS));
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
        let calibration = |mm| Calibration {
            display: "d".to_owned(),
            resolution: [1920, 1080],
            canvas: [1920, 1080],
            corners: crate::calibrate::square_corners(),
            mm_down: None,
            mm,
        };
        calibrated.set_calibration(calibration(2.0));
        calibrated.set_calibration(calibration(3.0));
        assert_eq!(calibrated.calibrations, [calibration(3.0)], "replaced");
        calibrated.calibrations.push(calibration(-1.0));
        calibrated.save(&path).unwrap();
        let back = Settings::load(&path).unwrap();
        assert_eq!(back.calibrations, [calibration(3.0)]);
        let hd = [1920, 1080];
        assert!(back.calibration("d", hd).is_some());
        assert!(back.calibration("d", [3840, 2160]).is_none());
        assert!(back.calibration("other", hd).is_none());
        // Two of one display, as an earlier version kept them: the whole one, or else the last.
        let mut two = back;
        let mut smaller = calibration(5.0);
        smaller.canvas = [1280, 720];
        two.calibrations.push(smaller);
        assert_eq!(two.calibration("d", hd).map(|c| c.mm), Some(3.0));
        two.calibrations.remove(0);
        assert_eq!(two.calibration("d", hd).map(|c| c.mm), Some(5.0));
        two.set_calibration(calibration(2.0));
        assert_eq!(two.calibrations, [calibration(2.0)]);
        // Two at once: one calibrates, the other then only changes the unit.
        let (mut one, mut two) = (Settings::default(), Settings::default());
        one.save(&path).unwrap();
        let (mut was_one, mut was_two) = (one.clone(), two.clone());
        one.set_calibration(calibration(4.0));
        one.save_since(&mut was_one, &path).unwrap();
        two.unit = two.unit.next();
        two.map = !two.map;
        two.save_since(&mut was_two, &path).unwrap();
        let both = Settings::load(&path).unwrap();
        assert_eq!(both.calibrations, [calibration(4.0)]);
        assert_eq!(both, two);
        // The one setting that was two.
        fs::write(&path, r#"{"schema_version": 2, "perspective": "remote"}"#).unwrap();
        let old = Settings::load(&path).unwrap();
        assert!(old.remote_eye && old.perspective == Perspective::Flat);
        for bad in ["{", r#"{"schema_version": 99}"#] {
            fs::write(&path, bad).unwrap();
            Settings::load(&path).unwrap_err();
        }
        let _ = fs::remove_dir_all(folder);
    }
}
