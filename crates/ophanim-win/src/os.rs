//! The Windows version, the displays and the pointer.

use ophanim_core::devices::Display;
use windows::Wdk::System::SystemServices::RtlGetVersion;
use windows::Win32::Foundation::{LPARAM, POINT, RECT};
use windows::Win32::Graphics::Gdi::{
    DEVMODEW, ENUM_CURRENT_SETTINGS, EnumDisplayMonitors, EnumDisplaySettingsW, GetMonitorInfoW,
    HDC, HMONITOR, MONITORINFOEXW,
};
use windows::Win32::System::SystemInformation::OSVERSIONINFOW;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, MONITORINFOF_PRIMARY};
use windows::core::{BOOL, PCWSTR};

/// Dots per inch at 100 % scale.
const DPI_AT_100: u32 = 96;

/// The running Windows build number, e.g. 26100.
pub fn windows_build() -> Option<u32> {
    let mut info = OSVERSIONINFOW {
        dwOSVersionInfoSize: size_of::<OSVERSIONINFOW>() as u32,
        ..Default::default()
    };
    // SAFETY: `info` is a valid, correctly sized OSVERSIONINFOW. RtlGetVersion is used
    // instead of GetVersionEx because it isn't subject to manifest-based version lies.
    let status = unsafe { RtlGetVersion(&mut info) };
    status.is_ok().then_some(info.dwBuildNumber)
}

/// The displays in use, from left to right.
pub fn displays() -> Vec<Display> {
    let mut found: Vec<HMONITOR> = Vec::new();
    // SAFETY: `collect` gets the pointer to `found` back as its last argument, only during
    // this call.
    let _ = unsafe {
        EnumDisplayMonitors(
            None,
            None,
            Some(collect),
            LPARAM((&raw mut found).expose_provenance() as isize),
        )
    };
    let mut displays: Vec<Display> = found.into_iter().filter_map(display).collect();
    displays.sort_by_key(|d| d.at);
    displays
}

unsafe extern "system" fn collect(
    monitor: HMONITOR,
    _dc: HDC,
    _area: *mut RECT,
    found: LPARAM,
) -> BOOL {
    let found = std::ptr::with_exposed_provenance_mut::<Vec<HMONITOR>>(found.0 as usize);
    // SAFETY: `displays` passes a pointer to its own list, which nothing else uses meanwhile.
    if let Some(found) = unsafe { found.as_mut() } {
        found.push(monitor);
    }
    true.into()
}

fn display(monitor: HMONITOR) -> Option<Display> {
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    // SAFETY: a MONITORINFOEXW starts with a MONITORINFO, and its size says it's the longer.
    unsafe { GetMonitorInfoW(monitor, (&raw mut info).cast()) }
        .ok()
        .ok()?;
    let mut mode = DEVMODEW {
        dmSize: size_of::<DEVMODEW>() as u16,
        ..Default::default()
    };
    // SAFETY: the name is the zero-ended one Windows just gave; `mode` says its own size.
    let has_mode = unsafe {
        EnumDisplaySettingsW(
            PCWSTR(info.szDevice.as_ptr()),
            ENUM_CURRENT_SETTINGS,
            &mut mode,
        )
    }
    .as_bool();
    let (mut dpi, mut dpi_y) = (0, 0);
    // SAFETY: a monitor from the list, and two numbers to fill in.
    let has_dpi =
        unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut dpi_y) }.is_ok();
    let r = info.monitorInfo.rcMonitor;
    Some(Display {
        at: (r.left, r.top),
        size: (r.right - r.left, r.bottom - r.top),
        // 0 and 1 mean "the hardware's default".
        hertz: Some(mode.dmDisplayFrequency).filter(|hz| has_mode && *hz > 1),
        scale: has_dpi.then_some(dpi * 100 / DPI_AT_100),
        is_primary: info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0,
    })
}

/// Where the pointer is on the desktop, pixels: a file dropped on a window doesn't say.
pub fn pointer() -> Option<(i32, i32)> {
    let mut at = POINT::default();
    // SAFETY: a point to fill in.
    unsafe { GetCursorPos(&mut at) }.ok()?;
    Some((at.x, at.y))
}
