//! Pairing a Wii Remote over Bluetooth, which Windows' own settings can't: it asks for a
//! PIN that can't be typed, the PC's own Bluetooth address backwards.

use std::ffi::c_void;
use std::time::{Duration, Instant};

use windows::Win32::Devices::Bluetooth::{
    AUTHENTICATION_REQUIREMENTS, BLUETOOTH_ADDRESS, BLUETOOTH_AUTHENTICATE_RESPONSE,
    BLUETOOTH_AUTHENTICATE_RESPONSE_0, BLUETOOTH_AUTHENTICATION_CALLBACK_PARAMS,
    BLUETOOTH_AUTHENTICATION_METHOD_LEGACY, BLUETOOTH_DEVICE_INFO, BLUETOOTH_DEVICE_SEARCH_PARAMS,
    BLUETOOTH_FIND_RADIO_PARAMS, BLUETOOTH_OOB_DATA_INFO, BLUETOOTH_PIN_INFO, BLUETOOTH_RADIO_INFO,
    BLUETOOTH_SERVICE_ENABLE, HBLUETOOTH_DEVICE_FIND, HBLUETOOTH_RADIO_FIND,
    MITMProtectionNotRequiredBonding, PFN_AUTHENTICATION_CALLBACK_EX,
};
use windows::Win32::Foundation::{CloseHandle, ERROR_SUCCESS, HANDLE, HWND};
use windows::core::{BOOL, GUID, s, w};

use crate::library::Library;

/// What a remote calls itself: "Nintendo RVL-CNT-01", and later ones "-TR" after that.
const NAME: &str = "Nintendo RVL-CNT-01";
/// What an input device offers, by Bluetooth's own numbers.
const HID_SERVICE: GUID = GUID::from_u128(0x00001124_0000_1000_8000_00805f9b34fb);
/// How long each search takes, in 1.28 seconds.
const SEARCH: u8 = 4;
/// How long it goes on searching: a remote blinks for 20 seconds after Sync is pressed.
const PATIENCE: Duration = Duration::from_secs(25);

/// Why no remote was paired.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failed {
    /// This PC has no Bluetooth, or it's off.
    NoBluetooth,
    /// None that's blinking is near.
    NoneFound,
    /// One was found, and didn't connect.
    Refused,
    /// One connected, but will have to be paired again once it's switched off.
    NotKept,
}

/// Windows' Bluetooth functions, where it has them.
struct Bluetooth {
    find_first_radio: unsafe extern "system" fn(
        *const BLUETOOTH_FIND_RADIO_PARAMS,
        *mut HANDLE,
    ) -> HBLUETOOTH_RADIO_FIND,
    find_next_radio: unsafe extern "system" fn(HBLUETOOTH_RADIO_FIND, *mut HANDLE) -> BOOL,
    find_radio_close: unsafe extern "system" fn(HBLUETOOTH_RADIO_FIND) -> BOOL,
    get_radio_info: unsafe extern "system" fn(HANDLE, *mut BLUETOOTH_RADIO_INFO) -> u32,
    find_first_device: unsafe extern "system" fn(
        *const BLUETOOTH_DEVICE_SEARCH_PARAMS,
        *mut BLUETOOTH_DEVICE_INFO,
    ) -> HBLUETOOTH_DEVICE_FIND,
    find_next_device:
        unsafe extern "system" fn(HBLUETOOTH_DEVICE_FIND, *mut BLUETOOTH_DEVICE_INFO) -> BOOL,
    find_device_close: unsafe extern "system" fn(HBLUETOOTH_DEVICE_FIND) -> BOOL,
    register: unsafe extern "system" fn(
        *const BLUETOOTH_DEVICE_INFO,
        *mut isize,
        PFN_AUTHENTICATION_CALLBACK_EX,
        *const c_void,
    ) -> u32,
    unregister: unsafe extern "system" fn(isize) -> BOOL,
    respond: Respond,
    authenticate: unsafe extern "system" fn(
        HWND,
        HANDLE,
        *mut BLUETOOTH_DEVICE_INFO,
        *const BLUETOOTH_OOB_DATA_INFO,
        AUTHENTICATION_REQUIREMENTS,
    ) -> u32,
    set_service:
        unsafe extern "system" fn(HANDLE, *const BLUETOOTH_DEVICE_INFO, *const GUID, u32) -> u32,
    remove: unsafe extern "system" fn(*const BLUETOOTH_ADDRESS) -> u32,
}

type Respond = unsafe extern "system" fn(HANDLE, *const BLUETOOTH_AUTHENTICATE_RESPONSE) -> u32;

impl Bluetooth {
    fn load() -> Option<Self> {
        let api = Library::load(w!("bluetoothapis.dll"))?;
        // The one that pairs is only here.
        let control = Library::load(w!("bthprops.cpl"))?;
        // SAFETY: each field has the type of the function it's named after, as in the
        // `windows` crate and Microsoft's bluetoothapis.h.
        unsafe {
            Some(Self {
                find_first_radio: api.function(s!("BluetoothFindFirstRadio"))?,
                find_next_radio: api.function(s!("BluetoothFindNextRadio"))?,
                find_radio_close: api.function(s!("BluetoothFindRadioClose"))?,
                get_radio_info: api.function(s!("BluetoothGetRadioInfo"))?,
                find_first_device: api.function(s!("BluetoothFindFirstDevice"))?,
                find_next_device: api.function(s!("BluetoothFindNextDevice"))?,
                find_device_close: api.function(s!("BluetoothFindDeviceClose"))?,
                register: api.function(s!("BluetoothRegisterForAuthenticationEx"))?,
                unregister: api.function(s!("BluetoothUnregisterAuthentication"))?,
                respond: api.function(s!("BluetoothSendAuthenticationResponseEx"))?,
                authenticate: control.function(s!("BluetoothAuthenticateDeviceEx"))?,
                set_service: api.function(s!("BluetoothSetServiceState"))?,
                remove: api.function(s!("BluetoothRemoveDevice"))?,
            })
        }
    }

    /// The PC's Bluetooth radios.
    fn radios(&self) -> Vec<Radio> {
        let params = BLUETOOTH_FIND_RADIO_PARAMS {
            dwSize: size_of::<BLUETOOTH_FIND_RADIO_PARAMS>() as u32,
        };
        let mut handle = HANDLE::default();
        // SAFETY: the parameters say their size; a handle to fill in.
        let find = unsafe { (self.find_first_radio)(&params, &mut handle) };
        let mut radios = Vec::new();
        if find.is_invalid() {
            return radios;
        }
        loop {
            radios.push(Radio(handle));
            // SAFETY: the search is open.
            if !unsafe { (self.find_next_radio)(find, &mut handle) }.as_bool() {
                break;
            }
        }
        // SAFETY: the search is open, and closed once.
        let _ = unsafe { (self.find_radio_close)(find) };
        radios
    }

    fn address(&self, radio: &Radio) -> Option<BLUETOOTH_ADDRESS> {
        let mut info = BLUETOOTH_RADIO_INFO {
            dwSize: size_of::<BLUETOOTH_RADIO_INFO>() as u32,
            ..Default::default()
        };
        // SAFETY: the radio is open; the structure says its size.
        let got = unsafe { (self.get_radio_info)(radio.0, &mut info) };
        (got == ERROR_SUCCESS.0).then_some(info.address)
    }

    /// The remotes Windows remembers and, if it `looks`, those in reach. That takes a few
    /// seconds.
    fn remotes(&self, radio: &Radio, looks: bool) -> Vec<BLUETOOTH_DEVICE_INFO> {
        let params = BLUETOOTH_DEVICE_SEARCH_PARAMS {
            dwSize: size_of::<BLUETOOTH_DEVICE_SEARCH_PARAMS>() as u32,
            fReturnAuthenticated: true.into(),
            fReturnRemembered: true.into(),
            fReturnUnknown: true.into(),
            fReturnConnected: true.into(),
            fIssueInquiry: looks.into(),
            cTimeoutMultiplier: SEARCH,
            hRadio: radio.0,
        };
        let mut device = BLUETOOTH_DEVICE_INFO {
            dwSize: size_of::<BLUETOOTH_DEVICE_INFO>() as u32,
            ..Default::default()
        };
        let mut found = Vec::new();
        // SAFETY: both structures say their size.
        let find = unsafe { (self.find_first_device)(&params, &mut device) };
        if find.is_invalid() {
            return found;
        }
        loop {
            let end = device.szName.iter().position(|c| *c == 0).unwrap_or(0);
            if String::from_utf16_lossy(&device.szName[..end]).starts_with(NAME) {
                found.push(device);
            }
            // SAFETY: the search is open.
            if !unsafe { (self.find_next_device)(find, &mut device) }.as_bool() {
                break;
            }
        }
        // SAFETY: the search is open, and closed once.
        let _ = unsafe { (self.find_device_close)(find) };
        found
    }

    /// Pairs one remote for good, and has Windows use it as an input device.
    fn connect(&self, radio: &Radio, mut device: BLUETOOTH_DEVICE_INFO) -> Result<(), Failed> {
        let mut is_kept = false;
        if device.fRemembered.as_bool() {
            // Paired before, and it doesn't connect by that any more, or it wouldn't blink.
            // SAFETY: an address to read.
            unsafe { (self.remove)(&device.Address) };
        }
        if let Some(address) = self.address(radio) {
            // Never freed: Windows doesn't say when the last call of `give_pin` returned. It's
            // a few bytes for each remote that's paired.
            let answer: &'static Answer = Box::leak(Box::new(Answer {
                respond: self.respond,
                radio: radio.0,
                address,
            }));
            let mut registration = 0;
            // SAFETY: `answer` lives as long as the app; the device and the registration are
            // there for the length of each call.
            unsafe {
                let context = std::ptr::from_ref(answer).cast();
                let on = (self.register)(&device, &mut registration, Some(give_pin), context);
                if on == ERROR_SUCCESS.0 {
                    // If it fails, the remote may still connect, until it's switched off.
                    let paired = (self.authenticate)(
                        HWND::default(),
                        radio.0,
                        &mut device,
                        std::ptr::null(),
                        MITMProtectionNotRequiredBonding,
                    );
                    is_kept = paired == ERROR_SUCCESS.0;
                    let _ = (self.unregister)(registration);
                }
            }
        }
        // SAFETY: the radio is open, the device and the service are there to read.
        let set =
            unsafe { (self.set_service)(radio.0, &device, &HID_SERVICE, BLUETOOTH_SERVICE_ENABLE) };
        match (set == ERROR_SUCCESS.0, is_kept) {
            (true, true) => Ok(()),
            (true, false) => Err(Failed::NotKept),
            (false, _) => Err(Failed::Refused),
        }
    }
}

fn address_of(device: &BLUETOOTH_DEVICE_INFO) -> u64 {
    // SAFETY: an address is the same number, however it's looked at.
    unsafe { device.Address.Anonymous.ullLong }
}

struct Radio(HANDLE);

impl Drop for Radio {
    fn drop(&mut self) {
        // SAFETY: Windows opened it for the search, to be closed once.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

/// What's needed to answer when the remote asks for the PIN.
struct Answer {
    respond: Respond,
    radio: HANDLE,
    address: BLUETOOTH_ADDRESS,
}

unsafe extern "system" fn give_pin(
    context: *const c_void,
    asked: *const BLUETOOTH_AUTHENTICATION_CALLBACK_PARAMS,
) -> BOOL {
    // SAFETY: `connect` gave its own `Answer`, which is never freed;
    // Windows gives what's asked for the length of the call.
    let (Some(answer), Some(asked)) =
        (unsafe { (context.cast::<Answer>().as_ref(), asked.as_ref()) })
    else {
        return false.into();
    };
    if asked.authenticationMethod != BLUETOOTH_AUTHENTICATION_METHOD_LEGACY {
        return false.into();
    }
    let mut pin = BLUETOOTH_PIN_INFO::default();
    // The lowest byte first, which is backwards from how it's written.
    // SAFETY: an address is the same six bytes, however it's looked at.
    let address = unsafe { answer.address.Anonymous.rgBytes };
    pin.pin[..address.len()].copy_from_slice(&address);
    pin.pinLength = address.len() as u8;
    let response = BLUETOOTH_AUTHENTICATE_RESPONSE {
        bthAddressRemote: asked.deviceInfo.Address,
        authMethod: BLUETOOTH_AUTHENTICATION_METHOD_LEGACY,
        Anonymous: BLUETOOTH_AUTHENTICATE_RESPONSE_0 { pinInfo: pin },
        negativeResponse: 0,
    };
    // SAFETY: the radio stays open while `connect` waits; the response is complete.
    let sent = unsafe { (answer.respond)(answer.radio, &response) };
    (sent == ERROR_SUCCESS.0).into()
}

/// Pairs the remotes in reach whose Sync button was just pressed. Takes up to half a minute:
/// not for the UI's thread.
///
/// # Errors
/// See [`Failed`].
pub fn pair() -> Result<(), Failed> {
    let bluetooth = Bluetooth::load().ok_or(Failed::NoBluetooth)?;
    let radios = bluetooth.radios();
    if radios.is_empty() {
        return Err(Failed::NoBluetooth);
    }
    // Windows also lists remotes it only remembers, and pairing one of those anew would lose
    // it. One that's there now was seen since.
    let known: Vec<_> = radios
        .iter()
        .flat_map(|radio| bluetooth.remotes(radio, false))
        .collect();
    let is_away = |now: &BLUETOOTH_DEVICE_INFO| {
        known
            .iter()
            .any(|k| address_of(k) == address_of(now) && k.stLastSeen == now.stLastSeen)
    };
    let since = Instant::now();
    let mut was_found = false;
    while since.elapsed() < PATIENCE {
        for radio in &radios {
            for remote in bluetooth.remotes(radio, true) {
                if remote.fConnected.as_bool() {
                    return Ok(());
                }
                if remote.fRemembered.as_bool() && is_away(&remote) {
                    continue;
                }
                was_found = true;
                match bluetooth.connect(radio, remote) {
                    Err(Failed::Refused) => {}
                    end => return end,
                }
            }
        }
    }
    Err(if was_found {
        Failed::Refused
    } else {
        Failed::NoneFound
    })
}
