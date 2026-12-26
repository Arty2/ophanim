//! Every Windows call Ophanim makes, and all of its `unsafe`, behind safe functions.
//!
//! On other systems, where only development runs, the same functions find nothing.

#[cfg(windows)]
pub mod crash;
#[cfg(windows)]
pub mod devices;
#[cfg(windows)]
pub mod gamepad;
#[cfg(windows)]
pub mod helper;
#[cfg(windows)]
pub mod http;
#[cfg(windows)]
mod library;
#[cfg(windows)]
pub mod link;
#[cfg(windows)]
pub mod os;
#[cfg(windows)]
pub mod pairing;
#[cfg(windows)]
pub mod remote;
#[cfg(windows)]
pub mod sound;
#[cfg(windows)]
pub mod speech;
#[cfg(windows)]
pub mod video;

#[cfg(not(windows))]
mod elsewhere;
#[cfg(not(windows))]
pub use elsewhere::{
    crash, devices, gamepad, helper, http, link, os, pairing, remote, sound, speech, video,
};
