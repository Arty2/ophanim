//! Reading from and writing to Wii Remotes, connected by Bluetooth or a DolphinBar: both are
//! ordinary HID devices to Windows, and need no driver.

use std::cell::UnsafeCell;
use std::io;
use std::os::windows::io::{AsRawHandle as _, FromRawHandle as _, OwnedHandle};
use std::time::Duration;

use ophanim_core::devices::{is_wii_remote, read_path};
use ophanim_core::remote::MESSAGE;
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    CM_GET_DEVICE_INTERFACE_LIST_PRESENT, CM_Get_Device_Interface_List_SizeW,
    CM_Get_Device_Interface_ListW, CR_SUCCESS,
};
use windows::Win32::Devices::HumanInterfaceDevice::HidD_GetHidGuid;
use windows::Win32::Foundation::{
    ERROR_IO_PENDING, GENERIC_READ, GENERIC_WRITE, HANDLE, WAIT_OBJECT_0, WAIT_TIMEOUT,
};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAG_OVERLAPPED, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING, ReadFile,
    WriteFile,
};
use windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
use windows::Win32::System::Threading::{CreateEventW, ResetEvent, WaitForSingleObject};
use windows::core::PCWSTR;

/// The longest a remote is waited for to take a message: one that's gone takes none.
const TAKES: Duration = Duration::from_secs(1);
/// Room for more devices than were counted, as one may be plugged in meanwhile, characters.
const SPARE: usize = 1024;

/// A remote that may be there: a DolphinBar always shows four, whether or not they are.
#[derive(Debug)]
pub struct Remote {
    device: OwnedHandle,
    reading: Transfer,
    is_reading: bool,
    writing: Transfer,
}

/// What Windows works on by itself: where the bytes are, and how it says that it's done.
/// Boxed, as neither may move meanwhile.
#[derive(Debug)]
struct Transfer {
    event: OwnedHandle,
    shared: Box<UnsafeCell<Shared>>,
}

struct Shared {
    overlapped: OVERLAPPED,
    bytes: [u8; MESSAGE],
}

// SAFETY: the pointers in it are to what the transfer itself owns, or to nothing; no thread
// has a part in it.
unsafe impl Send for Transfer {}

impl Transfer {
    fn new() -> io::Result<Self> {
        // SAFETY: a new event with no name, reset by hand; it's owned from here on.
        let event = unsafe {
            let event = CreateEventW(None, true, false, PCWSTR::null())?;
            OwnedHandle::from_raw_handle(event.0)
        };
        let shared = Shared {
            overlapped: OVERLAPPED {
                hEvent: HANDLE(event.as_raw_handle()),
                ..Default::default()
            },
            bytes: [0; MESSAGE],
        };
        Ok(Self {
            event,
            shared: Box::new(UnsafeCell::new(shared)),
        })
    }

    /// Waits for what was started to end; `None` if it takes longer.
    fn finish(&self, device: HANDLE, wait: Duration) -> io::Result<Option<usize>> {
        let millis = u32::try_from(wait.as_millis()).unwrap_or(u32::MAX - 1);
        // SAFETY: the event is open.
        let waited = unsafe { WaitForSingleObject(HANDLE(self.event.as_raw_handle()), millis) };
        if waited == WAIT_TIMEOUT {
            return Ok(None);
        }
        if waited != WAIT_OBJECT_0 {
            return Err(io::Error::last_os_error());
        }
        let mut len = 0;
        // SAFETY: the transfer was started with this device and this OVERLAPPED.
        unsafe {
            GetOverlappedResult(
                device,
                &raw const (*self.shared.get()).overlapped,
                &mut len,
                false,
            )
        }?;
        Ok(Some((len as usize).min(MESSAGE)))
    }

    /// Ends what was started, and waits until Windows let go of the bytes.
    fn cancel(&self, device: HANDLE) {
        let mut len = 0;
        // SAFETY: the same device and OVERLAPPED as it was started with. It fails if it's
        // just done, and then there's nothing to wait for.
        unsafe {
            let overlapped = &raw const (*self.shared.get()).overlapped;
            let _ = CancelIoEx(device, Some(overlapped));
            let _ = GetOverlappedResult(device, overlapped, &mut len, true);
        }
    }
}

/// Whether a transfer was started, or is done already.
fn started(result: windows::core::Result<()>) -> io::Result<()> {
    match result {
        Err(e) if e.code() != ERROR_IO_PENDING.to_hresult() => Err(e.into()),
        _ => Ok(()),
    }
}

impl Remote {
    /// Every one that can be opened. Whether it's really there shows when it answers.
    pub fn all() -> Vec<Self> {
        paths()
            .iter()
            .filter(|path| {
                let (ids, _) = read_path(&String::from_utf16_lossy(path));
                is_wii_remote(ids)
            })
            .filter_map(|path| Self::open(path).ok())
            .collect()
    }

    /// Opens the device at `path`, which ends in a zero.
    fn open(path: &[u16]) -> io::Result<Self> {
        // SAFETY: `path` ends in a zero; the handle is owned from here on.
        let device = unsafe {
            let device = CreateFileW(
                PCWSTR(path.as_ptr()),
                (GENERIC_READ | GENERIC_WRITE).0,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                None,
                OPEN_EXISTING,
                FILE_FLAG_OVERLAPPED,
                None,
            )?;
            OwnedHandle::from_raw_handle(device.0)
        };
        Ok(Self {
            device,
            reading: Transfer::new()?,
            is_reading: false,
            writing: Transfer::new()?,
        })
    }

    fn handle(&self) -> HANDLE {
        HANDLE(self.device.as_raw_handle())
    }

    /// Sends a message of up to [`MESSAGE`] bytes.
    ///
    /// # Errors
    /// It's gone, or doesn't take it.
    pub fn write(&mut self, message: &[u8]) -> io::Result<()> {
        let device = self.handle();
        let shared = self.writing.shared.get_mut();
        shared.bytes = [0; MESSAGE];
        let len = message.len().min(MESSAGE);
        shared.bytes[..len].copy_from_slice(&message[..len]);
        // SAFETY: nothing else is being written: each write ends before this returns. The
        // bytes and the OVERLAPPED stay in their box until then.
        let result = unsafe {
            let shared = self.writing.shared.get();
            ResetEvent((*shared).overlapped.hEvent)?;
            let bytes = &(*shared).bytes;
            WriteFile(
                device,
                Some(bytes),
                None,
                Some(&raw mut (*shared).overlapped),
            )
        };
        started(result)?;
        match self.writing.finish(device, TAKES) {
            Ok(Some(_)) => Ok(()),
            Ok(None) => {
                self.writing.cancel(device);
                Err(io::ErrorKind::TimedOut.into())
            }
            Err(e) => {
                self.writing.cancel(device);
                Err(e)
            }
        }
    }

    /// The next message, if there's one within `wait`.
    ///
    /// # Errors
    /// It's gone.
    pub fn read(&mut self, wait: Duration) -> io::Result<Option<&[u8]>> {
        let device = self.handle();
        if !self.is_reading {
            // SAFETY: nothing is being read now. The bytes and the OVERLAPPED stay in their
            // box, untouched, until it's done, or cancelled as this is dropped.
            let result = unsafe {
                let shared = self.reading.shared.get();
                ResetEvent((*shared).overlapped.hEvent)?;
                let bytes = &mut (*shared).bytes;
                ReadFile(
                    device,
                    Some(bytes),
                    None,
                    Some(&raw mut (*shared).overlapped),
                )
            };
            started(result)?;
            self.is_reading = true;
        }
        let Some(len) = self.reading.finish(device, wait)? else {
            return Ok(None);
        };
        self.is_reading = false;
        Ok(Some(&self.reading.shared.get_mut().bytes[..len]))
    }
}

impl Drop for Remote {
    fn drop(&mut self) {
        if self.is_reading {
            self.reading.cancel(self.handle());
        }
    }
}

impl std::fmt::Debug for Shared {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Shared").finish_non_exhaustive()
    }
}

/// The paths of the connected HID devices, each ending in a zero.
fn paths() -> Vec<Vec<u16>> {
    // SAFETY: only gives a constant.
    let hid = unsafe { HidD_GetHidGuid() };
    let present = CM_GET_DEVICE_INTERFACE_LIST_PRESENT;
    let mut len = 0;
    // SAFETY: a number to fill in, and no device to limit it to.
    let sized =
        unsafe { CM_Get_Device_Interface_List_SizeW(&mut len, &hid, PCWSTR::null(), present) };
    if sized != CR_SUCCESS {
        return Vec::new();
    }
    let mut list = vec![0; len as usize + SPARE];
    // SAFETY: `list` says its own length.
    let got = unsafe { CM_Get_Device_Interface_ListW(&hid, PCWSTR::null(), &mut list, present) };
    if got != CR_SUCCESS {
        return Vec::new();
    }
    list.split_inclusive(|c| *c == 0)
        .take_while(|path| path.len() > 1)
        .map(<[u16]>::to_vec)
        .collect()
}
