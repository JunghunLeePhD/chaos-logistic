//! Scene rendering and parallel PPM sequence export.

pub mod export;
pub mod scene;

pub use export::{
    export_combined_orbit_trace, export_mode_sequence, ffmpeg_command, frame_path, ProgressFn,
};
pub use scene::{lerp, render_frame, render_orbit_trace_pair, Mode, SceneParams};
