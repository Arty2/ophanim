//! Playing a sound made by `ophanim_core::sound`, by Windows' own `PlaySound`.

use std::sync::{Mutex, PoisonError};

use windows::Win32::Media::Audio::{
    PlaySoundW, SND_ASYNC, SND_FLAGS, SND_LOOP, SND_MEMORY, SND_NODEFAULT,
};
use windows::core::PCWSTR;

/// What plays now. Windows reads it while it does, so it's only let go of once that ended.
static PLAYING: Mutex<Option<Vec<u8>>> = Mutex::new(None);

/// Plays a WAV instead of the last one, once or over and over; `None` only stops that. `false`
/// if there's nothing to play it on.
pub fn play(wav: Option<Vec<u8>>, repeats: bool) -> bool {
    let mut playing = PLAYING.lock().unwrap_or_else(PoisonError::into_inner);
    // SAFETY: No name and no flags: it ends what plays, and waits until Windows is done with
    // its memory.
    let has_ended = unsafe { PlaySoundW(PCWSTR::null(), None, SND_FLAGS(0)) }.as_bool();
    if !has_ended && playing.is_some() {
        // Windows may still read it: better a few hundred kilobytes never freed.
        std::mem::forget(playing.take());
    }
    *playing = wav;
    let Some(wav) = playing.as_ref() else {
        return true;
    };
    let mut how = SND_MEMORY | SND_ASYNC | SND_NODEFAULT;
    if repeats {
        how |= SND_LOOP;
    }
    // SAFETY: With SND_MEMORY the name is the address of a whole WAV, whose header tells its
    // length. It stays where it is in `PLAYING`, unchanged, until the call above ended it.
    unsafe { PlaySoundW(PCWSTR(wav.as_ptr().cast()), None, how) }.as_bool()
}
