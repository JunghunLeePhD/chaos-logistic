//! Chaos Logistic Map simulation, PPM frame renderer, and interactive GUI.

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub mod animation;
pub mod cli;
#[cfg(feature = "gui")]
pub mod gui;
pub mod math;
pub mod render;
