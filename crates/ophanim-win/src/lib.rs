//! Every Windows call Ophanim makes, and all of its `unsafe`, behind safe functions.
//!
//! On other systems, where only development runs, the same functions find nothing.

#[cfg(windows)]
pub mod crash;
#[cfg(windows)]
pub mod devices;
#[cfg(windows)]
pub mod helper;
#[cfg(windows)]
pub mod http;
#[cfg(windows)]
pub mod os;

#[cfg(not(windows))]
mod elsewhere;
#[cfg(not(windows))]
pub use elsewhere::{crash, devices, helper, http, os};
