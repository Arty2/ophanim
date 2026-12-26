//! Gamepads, as Windows' XInput reads them.

use std::sync::OnceLock;

use ophanim_core::devices::Pad;
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::UI::Input::XboxController::{
    XINPUT_GAMEPAD, XINPUT_GAMEPAD_A, XINPUT_GAMEPAD_B, XINPUT_GAMEPAD_BUTTON_FLAGS,
    XINPUT_GAMEPAD_DPAD_DOWN, XINPUT_GAMEPAD_DPAD_LEFT, XINPUT_GAMEPAD_DPAD_RIGHT,
    XINPUT_GAMEPAD_DPAD_UP, XINPUT_GAMEPAD_LEFT_SHOULDER, XINPUT_GAMEPAD_LEFT_THUMB_DEADZONE,
    XINPUT_GAMEPAD_RIGHT_SHOULDER, XINPUT_GAMEPAD_START, XINPUT_GAMEPAD_TRIGGER_THRESHOLD,
    XINPUT_GAMEPAD_X, XINPUT_STATE,
};
use windows::core::{s, w};

use crate::library::Library;

type GetState = unsafe extern "system" fn(u32, *mut XINPUT_STATE) -> u32;

/// How far down the stick is to crouch, of 1.
const CROUCHES: f64 = 0.6;

/// One of the [`PADS`](ophanim_core::seats::PADS) gamepads, if it's connected.
///
/// Looking for one that isn't takes Windows a while: not for every frame.
pub fn read(which: usize) -> Option<Pad> {
    static GET_STATE: OnceLock<Option<GetState>> = OnceLock::new();
    let get_state = (*GET_STATE.get_or_init(|| {
        let library = Library::load(w!("xinput1_4.dll"))?;
        // SAFETY: the type is XInputGetState's.
        unsafe { library.function(s!("XInputGetState")) }
    }))?;
    let which = u32::try_from(which).ok()?;
    let mut state = XINPUT_STATE::default();
    // SAFETY: a state to fill in.
    let got = unsafe { get_state(which, &mut state) };
    (got == ERROR_SUCCESS.0).then(|| pad(&state.Gamepad))
}

fn pad(g: &XINPUT_GAMEPAD) -> Pad {
    let has = |b: XINPUT_GAMEPAD_BUTTON_FLAGS| g.wButtons.0 & b.0 != 0;
    let stick = |v: i16| {
        let dead = f64::from(XINPUT_GAMEPAD_LEFT_THUMB_DEADZONE.0);
        let v = f64::from(v);
        let past = (v.abs() - dead).max(0.0) / (f64::from(i16::MAX) - dead);
        past.min(1.0).copysign(v)
    };
    let cross = |less: bool, more: bool| f64::from(i8::from(more) - i8::from(less));
    let across = cross(
        has(XINPUT_GAMEPAD_DPAD_LEFT),
        has(XINPUT_GAMEPAD_DPAD_RIGHT),
    );
    let down = cross(has(XINPUT_GAMEPAD_DPAD_UP), has(XINPUT_GAMEPAD_DPAD_DOWN));
    let either = |stick: f64, cross: f64| if cross == 0.0 { stick } else { cross };
    // The stick's up is positive.
    let steer = [
        either(stick(g.sThumbLX), across),
        either(-stick(g.sThumbLY), down),
    ];
    Pad {
        steer,
        jump: has(XINPUT_GAMEPAD_A),
        run: has(XINPUT_GAMEPAD_X),
        crouch: g.bLeftTrigger > XINPUT_GAMEPAD_TRIGGER_THRESHOLD.0 as u8 || steer[1] > CROUCHES,
        act: has(XINPUT_GAMEPAD_B),
        join: has(XINPUT_GAMEPAD_START),
        change: [XINPUT_GAMEPAD_LEFT_SHOULDER, XINPUT_GAMEPAD_RIGHT_SHOULDER].map(has),
    }
}
