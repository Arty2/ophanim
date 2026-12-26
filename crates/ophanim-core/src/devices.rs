//! The displays, mice, keyboards, gamepads and so on that are connected: naming what
//! Windows lists.
//!
//! What's said of a device never tells whose it is: Bluetooth devices are often named
//! after their owner, so of those only the known ones are named, and no serial numbers or
//! device paths are kept.

/// What a device is used as.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    WiiRemote,
    Mouse,
    Keyboard,
    Gamepad,
    Pen,
    TouchScreen,
    Touchpad,
}

/// One connected device.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Device {
    pub kind: Kind,
    /// The maker's name for it, if it gives one and may be said.
    pub name: Option<String>,
    /// USB vendor and product numbers.
    pub ids: Option<(u16, u16)>,
    pub bluetooth: bool,
    /// How many buttons a mouse has.
    pub buttons: Option<u32>,
}

/// A display, as Windows has it arranged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Display {
    /// What tells it from others after a restart, for its calibration; see [`display_key`].
    /// Empty if Windows doesn't say.
    pub key: String,
    /// Where its top-left corner is on the desktop, and its size, pixels.
    pub at: (i32, i32),
    pub size: (i32, i32),
    /// Pictures a second.
    pub hertz: Option<u32>,
    /// Windows' scale for it: 100, 125, 150 percent and so on.
    pub scale: Option<u32>,
    pub is_primary: bool,
}

/// A short name for a display by what Windows calls it. That may hold a serial number, so
/// it's kept only as a part of its hash.
pub fn display_key(windows_name: &str) -> String {
    use sha2::Digest as _;
    let hash = sha2::Sha256::digest(windows_name.as_bytes());
    hash.iter().take(8).map(|b| format!("{b:02x}")).collect()
}

impl std::fmt::Display for Display {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} × {}", self.size.0, self.size.1)?;
        if let Some(hertz) = self.hertz {
            write!(f, ", {hertz} Hz")?;
        }
        if let Some(scale) = self.scale {
            write!(f, ", scale {scale}%")?;
        }
        write!(f, ", at {}, {}", self.at.0, self.at.1)?;
        if self.is_primary {
            f.write_str(", primary")?;
        }
        Ok(())
    }
}

/// What a gamepad's sticks and buttons say.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Pad {
    /// The left stick or the cross, right and down, -1 to 1.
    pub steer: [f64; 2],
    pub jump: bool,
    pub run: bool,
    pub crouch: bool,
    /// Sit down, get in, and up or out again.
    pub act: bool,
    /// Join, or wave; held, leave.
    pub join: bool,
    /// Become the one before or after.
    pub change: [bool; 2],
}

/// Nintendo's Wii Remote, and the later Remote Plus.
const WII_REMOTE: (u16, u16) = (0x057e, 0x0306);
const WII_REMOTE_PLUS: (u16, u16) = (0x057e, 0x0330);

/// HID usage pages, and the usages on them, that say what a device is.
const PAGE_DESKTOP: u16 = 0x01;
const PAGE_DIGITIZER: u16 = 0x0d;

impl Kind {
    /// What a device other than a mouse or keyboard is, by its HID usage; `None` for what
    /// nobody would call a device of its own (volume keys, lights).
    pub fn of(ids: Option<(u16, u16)>, page: u16, usage: u16) -> Option<Self> {
        if is_wii_remote(ids) {
            return Some(Self::WiiRemote);
        }
        match (page, usage) {
            // Joystick, gamepad, multi-axis controller.
            (PAGE_DESKTOP, 0x04 | 0x05 | 0x08) => Some(Self::Gamepad),
            (PAGE_DIGITIZER, 0x01 | 0x02) => Some(Self::Pen),
            (PAGE_DIGITIZER, 0x04) => Some(Self::TouchScreen),
            (PAGE_DIGITIZER, 0x05) => Some(Self::Touchpad),
            _ => None,
        }
    }

    fn text(self) -> &'static str {
        match self {
            Self::WiiRemote => "Wii Remote",
            Self::Mouse => "Mouse",
            Self::Keyboard => "Keyboard",
            Self::Gamepad => "Gamepad",
            Self::Pen => "Pen",
            Self::TouchScreen => "Touch screen",
            Self::Touchpad => "Touchpad",
        }
    }
}

/// Whether these are a Wii Remote's numbers. A Mayflash DolphinBar's are the same.
pub fn is_wii_remote(ids: Option<(u16, u16)>) -> bool {
    matches!(ids, Some(WII_REMOTE | WII_REMOTE_PLUS))
}

/// A device's vendor and product numbers and whether it's on Bluetooth, by its Windows
/// device path.
///
/// `\\?\HID#VID_046D&PID_C52B&MI_01#…` over USB;
/// `\\?\HID#{00001124-0000-1000-8000-00805f9b34fb}_VID&0002057e_PID&0306#…` over Bluetooth.
pub fn read_path(path: &str) -> (Option<(u16, u16)>, bool) {
    // Bluetooth's own services: human interface device, and the same over Low Energy.
    const SERVICES: [&str; 2] = ["{00001124-", "{00001812-"];
    let path = path.to_ascii_lowercase();
    let bluetooth = SERVICES.iter().any(|s| path.contains(s));
    let number = |key: &str| {
        let rest = &path[path.find(key)? + key.len()..];
        let digits = rest
            .find(|c: char| !c.is_ascii_hexdigit())
            .map_or(rest, |end| &rest[..end]);
        // Bluetooth puts where the number is from before it: the last four are the number.
        let last = digits.len().checked_sub(4)?;
        u16::from_str_radix(&digits[last..], 16).ok()
    };
    let ids = number("vid_")
        .or_else(|| number("vid&"))
        .zip(number("pid_").or_else(|| number("pid&")));
    (ids, bluetooth)
}

/// Puts the list in order, leaves out names that may be someone's, and gives each device
/// once with how often it's there (one device often shows as several).
pub fn tidy(mut devices: Vec<Device>) -> Vec<(Device, usize)> {
    for d in &mut devices {
        if d.kind == Kind::WiiRemote {
            let is_plus = d.ids == Some(WII_REMOTE_PLUS);
            d.name = is_plus.then(|| "Remote Plus".to_owned());
        } else if d.bluetooth {
            d.name = None;
        }
    }
    devices.sort();
    let mut out: Vec<(Device, usize)> = Vec::new();
    for d in devices {
        match out.last_mut() {
            Some((last, times)) if *last == d => *times += 1,
            _ => out.push((d, 1)),
        }
    }
    out
}

impl std::fmt::Display for Device {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.kind.text())?;
        if let Some(name) = &self.name {
            write!(f, ": {name}")?;
        }
        if let Some(buttons) = self.buttons {
            write!(f, ", {buttons} buttons")?;
        }
        if self.bluetooth {
            f.write_str(", Bluetooth")?;
        }
        if let Some((vendor, product)) = self.ids {
            write!(f, " ({vendor:04x}:{product:04x})")?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_give_numbers_and_bluetooth() {
        let usb = r"\\?\HID#VID_046D&PID_C52B&MI_01&Col01#7&2a3b#{378de44c}";
        assert_eq!(read_path(usb), (Some((0x046d, 0xc52b)), false));
        let wii = r"\\?\HID#{00001124-0000-1000-8000-00805f9b34fb}_VID&0002057e_PID&0306#8&1#{4d}";
        assert_eq!(read_path(wii), (Some(WII_REMOTE), true));
        let low_energy =
            r"\\?\HID#{00001812-0000-1000-8000-00805f9b34fb}_Dev_VID&02046d_PID&b034_REV&0006#9&1";
        assert_eq!(read_path(low_energy), (Some((0x046d, 0xb034)), true));
        assert_eq!(read_path(r"\\?\ACPI#MSFT0001#4&1"), (None, false));
        assert_eq!(read_path("vid_1&pid_"), (None, false));
    }

    #[test]
    fn a_wii_remote_is_known_whatever_it_says_it_is() {
        assert_eq!(Kind::of(Some(WII_REMOTE), 1, 5), Some(Kind::WiiRemote));
        assert_eq!(Kind::of(None, 1, 5), Some(Kind::Gamepad));
        assert_eq!(Kind::of(None, 0x0c, 1), None);
    }

    #[test]
    fn nobody_is_named_and_repeats_are_counted() {
        let device = |kind, name: &str, ids, bluetooth| Device {
            kind,
            name: Some(name.to_owned()),
            ids: Some(ids),
            bluetooth,
            buttons: None,
        };
        let list = tidy(vec![
            device(Kind::Keyboard, "K120", (0x046d, 0xc31c), false),
            device(Kind::Mouse, "Ann's Mouse", (0x046d, 0xb034), true),
            device(Kind::Keyboard, "K120", (0x046d, 0xc31c), false),
            device(Kind::WiiRemote, "Nintendo", WII_REMOTE_PLUS, true),
        ]);
        let lines: Vec<String> = list.iter().map(|(d, n)| format!("{d} ×{n}")).collect();
        assert_eq!(
            lines,
            [
                "Wii Remote: Remote Plus, Bluetooth (057e:0330) ×1",
                "Mouse, Bluetooth (046d:b034) ×1",
                "Keyboard: K120 (046d:c31c) ×2",
            ]
        );
    }
}
