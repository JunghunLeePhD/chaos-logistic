//! Chaos Logistic Map simulation, PPM frame renderer, and interactive GUI.

pub mod animation;
pub mod cli;
#[cfg(feature = "gui")]
pub mod gui;
pub mod math;
pub mod render;
