//! Functions of Windows' libraries that not every Windows has: looked up as they're needed,
//! as Ophanim wouldn't start at all if it asked for a missing one.

use windows::Win32::Foundation::HMODULE;
use windows::Win32::System::LibraryLoader::{
    GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
};
use windows::core::{PCSTR, PCWSTR};

/// A library that stays loaded.
#[derive(Clone, Copy)]
pub struct Library(HMODULE);

impl Library {
    /// Loads it from Windows' own folder, and nowhere else.
    pub fn load(name: PCWSTR) -> Option<Self> {
        // SAFETY: callers give a zero-ended name, from `w!`.
        unsafe { LoadLibraryExW(name, None, LOAD_LIBRARY_SEARCH_SYSTEM32) }
            .ok()
            .map(Self)
    }

    /// The function `name`.
    ///
    /// # Safety
    /// `F` must be the type of a pointer to that very function.
    pub unsafe fn function<F: Copy>(self, name: PCSTR) -> Option<F> {
        const { assert!(size_of::<F>() == size_of::<usize>()) };
        // SAFETY: the library stays loaded, and the name is zero-ended, from `s!`.
        let found = unsafe { GetProcAddress(self.0, name) }?;
        // SAFETY: a function pointer into another of the same size, which the caller vouches
        // for.
        Some(unsafe { std::mem::transmute_copy::<_, F>(&found) })
    }
}
