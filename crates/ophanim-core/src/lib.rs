//! Ophanim's logic, without a UI or any system calls: builds and tests on any OS.
//!
//! All lengths and positions are millimetres in the real world, x to the right and y down.
//! `y = 0` is the floor, so what stands above it has a negative y.

pub mod board;
pub mod crash;
pub mod dash;
pub mod devices;
pub mod dial;
pub mod drawing;
pub mod erase;
pub mod file;
pub mod geom;
pub mod history;
pub mod picture;
pub mod recognize;
pub mod session;
pub mod settings;
pub mod size;
pub mod snap;
pub mod symbol;
pub mod units;
pub mod update;
pub mod view;

/// The version, "0.2.0".
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
