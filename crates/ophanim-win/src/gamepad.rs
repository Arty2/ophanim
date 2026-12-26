//! Gamepads, as Windows' XInput reads them.

use std::sync::OnceLock;

use ophanim_core::geom::pt;
use ophanim_core::pad::{Button, Buttons, Pad};
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::UI::Input::XboxController::{
    XINPUT_GAMEPAD, XINPUT_GAMEPAD_TRIGGER_THRESHOLD, XINPUT_STATE,
};
use windows::core::{s, w};

use crate::library::Library;

type GetState = unsafe extern "system" fn(u32, *mut XINPUT_STATE) -> u32;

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
    let part = |v: i16| f64::from(v) / f64::from(i16::MAX);
    let is_pulled = |v: u8| u16::from(v) > XINPUT_GAMEPAD_TRIGGER_THRESHOLD.0;
    // A stick's up is positive.
    Pad {
        buttons: Buttons(g.wButtons.0)
            .with(Button::LeftTrigger, is_pulled(g.bLeftTrigger))
            .with(Button::RightTrigger, is_pulled(g.bRightTrigger)),
        left: pt(part(g.sThumbLX), -part(g.sThumbLY)),
        right: pt(part(g.sThumbRX), -part(g.sThumbRY)),
    }
}
