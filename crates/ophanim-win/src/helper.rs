//! Limits on a helper process: how much memory it may take, and that it ends with this one.

use std::ffi::c_void;
use std::io;
use std::os::windows::io::{AsRawHandle as _, FromRawHandle as _, OwnedHandle};
use std::process::Child;

use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::Diagnostics::Debug::{
    SEM_FAILCRITICALERRORS, SEM_NOGPFAULTERRORBOX, SetErrorMode,
};
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_ACTIVE_PROCESS,
    JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, JOB_OBJECT_LIMIT_PROCESS_MEMORY,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
    SetInformationJobObject,
};
use windows::core::PCWSTR;

/// Holds the limits: when it's dropped, the helper ends.
#[derive(Debug)]
pub struct Limits {
    _job: OwnedHandle,
}

/// Gives `child` at most `memory` bytes, and no processes of its own.
///
/// # Errors
/// Windows refused, or the helper is gone.
pub fn limit(child: &Child, memory: usize) -> io::Result<Limits> {
    // SAFETY: a new job with no name; it's owned from here on.
    let job = unsafe { CreateJobObjectW(None, PCWSTR::null()) }?;
    // SAFETY: the handle was just made and is nobody else's.
    let owned = unsafe { OwnedHandle::from_raw_handle(job.0) };
    let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
        | JOB_OBJECT_LIMIT_PROCESS_MEMORY
        | JOB_OBJECT_LIMIT_ACTIVE_PROCESS;
    limits.BasicLimitInformation.ActiveProcessLimit = 1;
    limits.ProcessMemoryLimit = memory;
    let size = size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32;
    // SAFETY: the structure this class asks for, with its size, alive during the call.
    unsafe {
        SetInformationJobObject(
            job,
            JobObjectExtendedLimitInformation,
            (&raw const limits).cast::<c_void>(),
            size,
        )
    }?;
    // SAFETY: both handles are open: `owned` and `child` hold them.
    unsafe { AssignProcessToJobObject(job, HANDLE(child.as_raw_handle())) }?;
    Ok(Limits { _job: owned })
}

/// Called by the helper itself: if it goes down, Windows doesn't show or report it.
pub fn fail_quietly() {
    // SAFETY: only sets flags of this process.
    unsafe { SetErrorMode(SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX) };
}
