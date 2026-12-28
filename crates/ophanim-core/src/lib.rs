//! Ophanim's logic, without a UI or any system calls: builds and tests on any OS.
//!
//! All lengths and positions are millimetres in the real world, x to the right and y down.
//! `y = 0` is the floor, so what stands above it has a negative y.

pub mod about;
pub mod aim;
pub mod area;
mod beast;
pub mod board;
pub mod body;
pub mod build;
pub mod calibrate;
pub mod catalog;
pub mod crash;
pub mod cutout;
pub mod dash;
pub mod devices;
pub mod dial;
pub mod drawing;
pub mod erase;
pub mod events;
pub mod export;
pub mod eye;
mod fear;
pub mod field;
pub mod file;
pub mod fire;
pub mod form;
mod front;
mod furniture;
pub mod geom;
mod greek;
pub mod grown;
pub mod hand;
pub mod heads;
pub mod history;
pub mod letters;
pub mod link;
pub mod mesh;
pub mod minimap;
pub mod model;
pub mod notes;
pub mod outline;
pub mod pad;
pub mod paint;
pub mod part;
pub mod pen;
pub mod picture;
pub mod plan;
pub mod play;
pub mod recognize;
pub mod remote;
pub mod ring;
pub mod scene;
pub mod seats;
pub mod session;
pub mod settings;
pub mod show;
mod sight;
pub mod size;
pub mod snap;
pub mod solid;
pub mod sound;
pub mod speech;
pub mod square;
pub mod start;
mod still;
pub mod sweep;
pub mod symbol;
pub mod tipping;
pub mod units;
pub mod update;
pub mod view;
mod water;
pub mod words;

/// The version, "0.2.0".
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
