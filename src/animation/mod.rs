//! Scene rendering and parallel PPM sequence export.

pub mod export;
pub mod mode;
pub mod scene;

pub use export::{
    export_combined_orbit_trace, export_mode_sequence, ffmpeg_command, frame_path, ProgressFn,
};
pub use mode::{lerp, Mode, SceneParams};
pub use scene::{render_frame, render_frame_with, render_orbit_trace_pair};
