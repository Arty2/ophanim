//! The connected mice, keyboards, gamepads and other input devices, as Windows' raw input
//! lists them. Nothing is read from the devices but their names.

use ophanim_core::devices::{Device, Kind, read_path};
use windows::Win32::Devices::HumanInterfaceDevice::HidD_GetProductString;
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows::Win32::UI::Input::{
    GetRawInputDeviceInfoW, GetRawInputDeviceList, RAWINPUTDEVICELIST, RID_DEVICE_INFO,
    RIDI_DEVICEINFO, RIDI_DEVICENAME, RIM_TYPEHID, RIM_TYPEKEYBOARD, RIM_TYPEMOUSE,
};
use windows::core::PCWSTR;

/// What the raw input functions give when they fail.
const FAILED: u32 = u32::MAX;
/// Room for more devices than were counted, as one may be plugged in meanwhile.
const SPARE: u32 = 8;
/// The longest product name a USB device can give, characters.
const NAME_LEN: usize = 127;

/// Every device Windows takes input from. May wait for a device to answer: not for the UI's
/// thread.
pub fn connected() -> Vec<Device> {
    list().into_iter().filter_map(device).collect()
}

fn list() -> Vec<RAWINPUTDEVICELIST> {
    let each = size_of::<RAWINPUTDEVICELIST>() as u32;
    let mut count = 0;
    // SAFETY: without a list it only counts.
    if unsafe { GetRawInputDeviceList(None, &mut count, each) } == FAILED {
        return Vec::new();
    }
    count += SPARE;
    let mut list = vec![RAWINPUTDEVICELIST::default(); count as usize];
    // SAFETY: `list` has room for `count` of them.
    let got = unsafe { GetRawInputDeviceList(Some(list.as_mut_ptr()), &mut count, each) };
    list.truncate(if got == FAILED { 0 } else { got as usize });
    list
}

fn device(listed: RAWINPUTDEVICELIST) -> Option<Device> {
    let handle = listed.hDevice;
    let path = path(handle)?;
    let (ids, bluetooth) = read_path(&String::from_utf16_lossy(&path[..path.len() - 1]));
    let mut buttons = None;
    let kind = match listed.dwType {
        RIM_TYPEMOUSE => {
            // SAFETY: a mouse's details are the mouse part of the union.
            buttons = details(handle).map(|i| unsafe { i.Anonymous.mouse }.dwNumberOfButtons);
            Kind::Mouse
        }
        RIM_TYPEKEYBOARD => Kind::Keyboard,
        RIM_TYPEHID => {
            // SAFETY: any other device's details are the HID part of the union.
            let hid = unsafe { details(handle)?.Anonymous.hid };
            Kind::of(ids, hid.usUsagePage, hid.usUsage)?
        }
        _ => return None,
    };
    // Remote desktop's own mouse and keyboard, and the laptop's built in, have no numbers.
    let name = ids.and_then(|_| product_name(&path));
    Some(Device {
        kind,
        name,
        ids,
        bluetooth,
        buttons,
    })
}

/// The device's path, ending in a zero.
fn path(device: HANDLE) -> Option<Vec<u16>> {
    let mut len = 0;
    // SAFETY: without room to write to it only counts, in characters.
    let asked = unsafe { GetRawInputDeviceInfoW(Some(device), RIDI_DEVICENAME, None, &mut len) };
    if asked != 0 || len == 0 {
        return None;
    }
    let mut path = vec![0u16; len as usize + 1];
    // SAFETY: `path` has room for `len` characters.
    let got = unsafe {
        GetRawInputDeviceInfoW(
            Some(device),
            RIDI_DEVICENAME,
            Some(path.as_mut_ptr().cast()),
            &mut len,
        )
    };
    if got == FAILED {
        return None;
    }
    let end = path.iter().position(|c| *c == 0)?;
    path.truncate(end + 1);
    Some(path)
}

fn details(device: HANDLE) -> Option<RID_DEVICE_INFO> {
    let mut len = size_of::<RID_DEVICE_INFO>() as u32;
    let mut info = RID_DEVICE_INFO {
        cbSize: len,
        ..Default::default()
    };
    // SAFETY: `info` is as large as `len` says.
    let got = unsafe {
        GetRawInputDeviceInfoW(
            Some(device),
            RIDI_DEVICEINFO,
            Some((&raw mut info).cast()),
            &mut len,
        )
    };
    (got != FAILED && got != 0).then_some(info)
}

/// What the device at `path` (ending in a zero) calls itself.
fn product_name(path: &[u16]) -> Option<String> {
    // Only to ask its name: neither to read nor to write, which Windows would refuse for the
    // mice and keyboards it uses itself.
    // SAFETY: `path` ends in a zero.
    let device = unsafe {
        CreateFileW(
            PCWSTR(path.as_ptr()),
            0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_FLAGS_AND_ATTRIBUTES(0),
            None,
        )
    }
    .ok()?;
    let mut name = [0u16; NAME_LEN];
    // SAFETY: an open device, and room for as many bytes as said.
    let found = unsafe {
        HidD_GetProductString(device, name.as_mut_ptr().cast(), size_of_val(&name) as u32)
    };
    // SAFETY: opened above, closed once.
    let _ = unsafe { CloseHandle(device) };
    if !found {
        return None;
    }
    let end = name.iter().position(|c| *c == 0).unwrap_or(name.len());
    // A device can call itself anything: one line, no control characters.
    let name: String = String::from_utf16_lossy(&name[..end])
        .chars()
        .filter(|c| !c.is_control())
        .collect();
    Some(name.trim().to_owned()).filter(|n| !n.is_empty())
}
