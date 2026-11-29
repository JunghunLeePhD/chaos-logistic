//! Pure GUI state, presets, playback timing, and background export orchestration.

use crate::animation::{
    export_combined_orbit_trace, export_mode_sequence, ffmpeg_command, Mode, ProgressFn,
    SceneParams,
};
use crate::cli::{run_all_batches, BatchConfig};
use crate::math::{make_logistic_map, orbit};
use crate::render::{Canvas, Palette};
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Instant;

/// Visualization modes exposed in the interactive GUI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuiMode {
    OrbitTrace,
    BifurcationGrowth,
}

/// Active single-canvas view shown in [`GuiMode::OrbitTrace`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OrbitCanvasView {
    #[default]
    Cobweb,
    Bifurcation,
}

impl GuiMode {
    pub const ALL: [Self; 2] = [Self::OrbitTrace, Self::BifurcationGrowth];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::OrbitTrace => "Orbit Trace and Bifurcation Diagram",
            Self::BifurcationGrowth => "Bifurcation Diagram & Growth",
        }
    }

    #[must_use]
    pub const fn default_folder(self) -> &'static str {
        match self {
            Self::OrbitTrace => "frames_orbit_trace",
            Self::BifurcationGrowth => Mode::BifurcationGrowth.default_folder(),
        }
    }

    #[must_use]
    pub const fn default_mp4(self) -> &'static str {
        match self {
            Self::OrbitTrace => "orbit_trace.mp4",
            Self::BifurcationGrowth => Mode::BifurcationGrowth.default_mp4(),
        }
    }

    #[must_use]
    pub const fn default_fps(self) -> u32 {
        match self {
            Self::OrbitTrace => 10,
            Self::BifurcationGrowth => Mode::BifurcationGrowth.default_fps(),
        }
    }
}

/// Discrete playback frame-rate presets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FpsOption {
    Fps30,
    Fps60,
    Fps120,
}

impl FpsOption {
    pub const ALL: [Self; 3] = [Self::Fps30, Self::Fps60, Self::Fps120];

    #[must_use]
    pub const fn as_u32(self) -> u32 {
        match self {
            Self::Fps30 => 30,
            Self::Fps60 => 60,
            Self::Fps120 => 120,
        }
    }

    #[must_use]
    pub const fn as_f64(self) -> f64 {
        self.as_u32() as f64
    }

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Fps30 => "30",
            Self::Fps60 => "60",
            Self::Fps120 => "120",
        }
    }
}

/// Named dynamical regime preset.
#[derive(Debug, Clone, Copy)]
pub struct Preset {
    pub name: &'static str,
    pub r: f64,
    pub x0: f64,
}

pub const PRESETS: [Preset; 5] = [
    Preset { name: "Fixed Point (r=2.5)", r: 2.5, x0: 0.2 },
    Preset { name: "Period-2 (r=3.2)", r: 3.2, x0: 0.5 },
    Preset { name: "Period-4 (r=3.5)", r: 3.5, x0: 0.5 },
    Preset { name: "Period-3 Window (r=3.83)", r: 3.83, x0: 0.5 },
    Preset { name: "Chaotic (r=3.9)", r: 3.9, x0: 0.5 },
];

/// Background PPM export status.
#[derive(Debug, Clone)]
pub enum ExportStatus {
    Idle,
    Running {
        label: String,
        done: usize,
        total: usize,
    },
    Done {
        message: String,
        ffmpeg: String,
    },
    Failed(String),
}

/// Complete state of the interactive Chaos Logistic GUI.
pub struct AppState {
    pub mode: GuiMode,
    pub orbit_canvas_view: OrbitCanvasView,
    pub selected_preset: Option<usize>,
    pub params: SceneParams,
    pub max_orbit_steps: usize,
    pub palette: Palette,
    pub playing: bool,
    pub x0_locked: bool,
    pub looping: bool,
    pub frame: usize,
    pub fps: u32,
    pub last_tick: Option<Instant>,
    pub output_dir: String,
    pub dirty: bool,
    pub settings_open: bool,
    pub show_pip_canvas: bool,
    pub pip_pos_norm: [f32; 2],
    pub pip_scale_frac: f32,
    pub main_canvas_scale: [f32; 2],
    pub main_canvas_pos_norm: [f32; 2],
    pub export_status: Arc<Mutex<ExportStatus>>,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            mode: GuiMode::OrbitTrace,
            orbit_canvas_view: OrbitCanvasView::Cobweb,
            selected_preset: Some(4),
            params: SceneParams {
                iterations: 1000,
                ..SceneParams::default()
            },
            max_orbit_steps: 10_000,
            palette: Palette::default(),
            playing: false,
            x0_locked: false,
            looping: true,
            frame: 999,
            fps: FpsOption::Fps30.as_u32(),
            last_tick: None,
            output_dir: String::from("output"),
            dirty: true,
            settings_open: false,
            show_pip_canvas: true,
            pip_pos_norm: [1.0, 1.0],
            pip_scale_frac: 0.24,
            main_canvas_scale: [1.0, 1.0],
            main_canvas_pos_norm: [0.5, 0.5],
            export_status: Arc::new(Mutex::new(ExportStatus::Idle)),
        }
    }
}

impl AppState {
    /// Switches visualization mode and clamps the active frame index.
    pub fn set_mode(&mut self, mode: GuiMode) {
        if self.mode != mode {
            self.mode = mode;
            self.playing = false;
            self.x0_locked = false;
            self.last_tick = None;
            self.frame = self.max_frame();
            self.dirty = true;
        }
    }

    /// Toggles between Cobweb and Bifurcation views in [`GuiMode::OrbitTrace`].
    pub fn toggle_orbit_canvas_view(&mut self) {
        self.orbit_canvas_view = match self.orbit_canvas_view {
            OrbitCanvasView::Cobweb => OrbitCanvasView::Bifurcation,
            OrbitCanvasView::Bifurcation => OrbitCanvasView::Cobweb,
        };
    }

    /// Resets main canvas dimensions, main canvas display scale, and small PiP canvas scale to their defaults.
    pub fn reset_canvas_sizes(&mut self) {
        let defaults = Self::default();
        self.params.width = defaults.params.width;
        self.params.height = defaults.params.height;
        self.pip_scale_frac = defaults.pip_scale_frac;
        self.main_canvas_scale = defaults.main_canvas_scale;
        self.main_canvas_pos_norm = defaults.main_canvas_pos_norm;
        self.dirty = true;
    }

    /// Applies a dynamical preset to `(r, x0)` by index.
    pub fn apply_preset_index(&mut self, index: usize) {
        if let Some(preset) = PRESETS.get(index) {
            self.params.r = preset.r;
            self.params.x0 = preset.x0;
            self.selected_preset = Some(index);
            self.dirty = true;
        }
    }

    /// Applies a dynamical preset to `(r, x0)`.
    pub fn apply_preset(&mut self, preset: Preset) {
        self.params.r = preset.r;
        self.params.x0 = preset.x0;
        self.selected_preset = PRESETS.iter().position(|p| p.name == preset.name);
        self.dirty = true;
    }

    /// Updates `x0` from dragging the initial point on the Cobweb canvas.
    pub fn set_x0_from_cursor(&mut self, x0: f64) {
        let clamped = x0.clamp(0.0, 1.0);
        if (clamped - self.params.x0).abs() > 1e-6 {
            self.params.x0 = clamped;
            self.selected_preset = None;
            self.dirty = true;
        }
    }

    /// Updates `r` from clicking/dragging on the Bifurcation diagram canvas.
    pub fn set_r_from_cursor(&mut self, r: f64) {
        let clamped = r.clamp(0.0, 4.0);
        if (clamped - self.params.r).abs() > 1e-6 {
            self.params.r = clamped;
            self.selected_preset = None;
            self.dirty = true;
        }
    }

    /// Maximum valid frame index for the current mode.
    #[must_use]
    pub fn max_frame(&self) -> usize {
        match self.mode {
            GuiMode::OrbitTrace => self.params.iterations.saturating_sub(1),
            GuiMode::BifurcationGrowth => self.params.total_frames.saturating_sub(1),
        }
    }

    /// Returns the active `(r, x0)` values for the current GUI mode and frame.
    #[must_use]
    pub fn effective_r_and_x0(&self) -> (f64, f64) {
        match self.mode {
            GuiMode::OrbitTrace => (self.params.r, self.params.x0),
            GuiMode::BifurcationGrowth => self
                .params
                .effective_r_and_x0(Mode::BifurcationGrowth, self.frame),
        }
    }

    /// Clamps `frame` into `0..=max_frame()`.
    pub fn clamp_frame(&mut self) {
        self.frame = self.frame.min(self.max_frame());
    }

    /// Clamps `skip_transient` and `iterations` within `1..=max_orbit_steps`.
    pub fn clamp_orbit_steps(&mut self) {
        let max_steps = self.max_orbit_steps.max(1);
        self.params.skip_transient = self.params.skip_transient.min(max_steps - 1);
        let max_iter = max_steps - self.params.skip_transient;
        self.params.iterations = self.params.iterations.clamp(1, max_iter);
        self.clamp_frame();
    }

    /// Toggles fixing the initial point `x0` (disabling/enabling cursor hover updates).
    pub fn toggle_x0_lock(&mut self) {
        self.x0_locked = !self.x0_locked;
    }

    /// Toggles animation playback on click, resetting to frame 0 if at the end.
    pub fn toggle_playback(&mut self) {
        self.playing = !self.playing;
        if self.playing {
            if self.frame >= self.max_frame() {
                self.frame = 0;
                self.dirty = true;
            }
            self.x0_locked = true;
        }
        self.last_tick = None;
    }

    /// Restarts animation playback from frame 0 with `x0` locked.
    pub fn restart_playback(&mut self) {
        self.frame = 0;
        self.playing = true;
        self.x0_locked = true;
        self.last_tick = None;
        self.dirty = true;
    }

    /// Scrubs the current frame by `delta` (clamped to `0..=max_frame()`).
    pub fn scrub_frame(&mut self, delta: isize) {
        let max_f = self.max_frame() as isize;
        let next = (self.frame as isize + delta).clamp(0, max_f) as usize;
        if next != self.frame {
            self.frame = next;
            self.dirty = true;
        }
    }

    /// Adjusts playback FPS by `delta`, clamped to `1..=300`.
    pub fn adjust_fps(&mut self, delta: i32) {
        self.fps = (self.fps as i32 + delta).clamp(1, 300) as u32;
    }

    /// Adjusts `params.iterations` by `delta` within `1..=(max_orbit_steps - skip_transient)`.
    pub fn adjust_orbit_iterations(&mut self, delta: i32) {
        let was_at_end = self.frame >= self.max_frame();
        let max_steps = self.max_orbit_steps.max(1);
        let skip = self.params.skip_transient.min(max_steps - 1);
        let max_iter = (max_steps - skip) as i32;
        let next = (self.params.iterations as i32 + delta).clamp(1, max_iter) as usize;
        if next != self.params.iterations {
            self.params.iterations = next;
            if was_at_end {
                self.frame = self.max_frame();
            } else {
                self.clamp_frame();
            }
            self.dirty = true;
        }
    }

    /// Steps the current frame by `delta` (wrapping if `looping` is enabled).
    pub fn step_frame(&mut self, delta: isize) {
        let max_f = self.max_frame();
        if max_f == 0 {
            self.frame = 0;
            return;
        }
        let next = self.frame as isize + delta;
        self.frame = if next < 0 {
            if self.looping { max_f } else { 0 }
        } else if next as usize > max_f {
            if self.looping { 0 } else { max_f }
        } else {
            next as usize
        };
        self.dirty = true;
    }

    /// Advances animation playback based on elapsed wall-clock time.
    pub fn advance_playback(&mut self, now: Instant) {
        if !self.playing {
            self.last_tick = None;
            return;
        }
        let frame_secs = 1.0 / f64::from(self.fps.clamp(1, 300));
        let Some(prev) = self.last_tick else {
            self.last_tick = Some(now);
            return;
        };
        let elapsed = now.duration_since(prev).as_secs_f64();
        if elapsed >= frame_secs {
            let steps = (elapsed / frame_secs).floor() as isize;
            self.last_tick = Some(now);
            let max_f = self.max_frame();
            if !self.looping && self.frame >= max_f {
                self.playing = false;
            } else {
                self.step_frame(steps.max(1));
            }
        }
    }

    /// Returns a snapshot of the background export status.
    #[must_use]
    pub fn export_status_snapshot(&self) -> ExportStatus {
        self.export_status
            .lock()
            .map(|g| g.clone())
            .unwrap_or(ExportStatus::Idle)
    }

    /// Returns true if an export job is currently running.
    #[must_use]
    pub fn is_exporting(&self) -> bool {
        matches!(self.export_status_snapshot(), ExportStatus::Running { .. })
    }

    /// Saves the currently displayed canvas as a single PPM snapshot.
    pub fn save_snapshot_ppm(&self, canvas: &Canvas) {
        let dir = PathBuf::from(&self.output_dir);
        let path = dir.join(format!("snapshot_{}.ppm", self.mode.default_folder()));
        let result = fs::create_dir_all(&dir).and_then(|()| canvas.save_ppm(&path));
        if let Ok(mut guard) = self.export_status.lock() {
            *guard = match result {
                Ok(()) => ExportStatus::Done {
                    message: format!("Saved {}", path.display()),
                    ffmpeg: String::new(),
                },
                Err(e) => ExportStatus::Failed(format!("Snapshot failed: {e}")),
            };
        }
    }

    /// Spawns a background thread exporting all frames for the active mode.
    pub fn start_export_current_sequence(&self) {
        if self.is_exporting() {
            return;
        }
        let mode = self.mode;
        let params = self.params.clone();
        let palette = self.palette;
        let base_dir = PathBuf::from(&self.output_dir);
        let folder = base_dir.join(mode.default_folder());
        let mp4 = base_dir.join(mode.default_mp4());
        let cmd = ffmpeg_command(&folder, mode.default_fps(), &mp4);
        let status = Arc::clone(&self.export_status);

        if let Ok(mut guard) = status.lock() {
            *guard = ExportStatus::Running {
                label: mode.label().to_string(),
                done: 0,
                total: self.max_frame() + 1,
            };
        }

        thread::spawn(move || {
            let status_cb = Arc::clone(&status);
            let label = mode.label().to_string();
            let progress: ProgressFn = Arc::new(move |done, total| {
                if let Ok(mut guard) = status_cb.lock() {
                    *guard = ExportStatus::Running {
                        label: label.clone(),
                        done,
                        total,
                    };
                }
            });
            let res = match mode {
                GuiMode::OrbitTrace => {
                    export_combined_orbit_trace(&params, &palette, &folder, Some(progress))
                }
                GuiMode::BifurcationGrowth => export_mode_sequence(
                    Mode::BifurcationGrowth,
                    &params,
                    &palette,
                    &folder,
                    Some(progress),
                ),
            };
            if let Ok(mut guard) = status.lock() {
                *guard = match res {
                    Ok(()) => ExportStatus::Done {
                        message: format!("Exported {} to {}", mode.label(), folder.display()),
                        ffmpeg: cmd,
                    },
                    Err(e) => ExportStatus::Failed(format!("Export failed: {e}")),
                };
            }
        });
    }

    /// Spawns a background thread exporting all 7 standard sequences.
    pub fn start_export_all_sequences(&self) {
        if self.is_exporting() {
            return;
        }
        let config = BatchConfig {
            output_dir: PathBuf::from(&self.output_dir),
            trace_iterations: 100,
            sweep_iterations: self.params.iterations,
            sweep_frames: self.params.total_frames,
            width: self.params.width,
            height: self.params.height,
            strip_height: self.params.strip_height,
        };
        let palette = self.palette;
        let status = Arc::clone(&self.export_status);

        if let Ok(mut guard) = status.lock() {
            *guard = ExportStatus::Running {
                label: String::from("All 7 sequences"),
                done: 0,
                total: 700,
            };
        }

        thread::spawn(move || {
            let status_cb = Arc::clone(&status);
            let progress: ProgressFn = Arc::new(move |done, total| {
                if let Ok(mut guard) = status_cb.lock() {
                    *guard = ExportStatus::Running {
                        label: String::from("All 7 sequences"),
                        done,
                        total,
                    };
                }
            });
            let res = run_all_batches(&config, &palette, Some(progress));
            if let Ok(mut guard) = status.lock() {
                *guard = match res {
                    Ok(cmds) => ExportStatus::Done {
                        message: format!("Exported all 7 sequences to {}", config.output_dir.display()),
                        ffmpeg: cmds.join("\n"),
                    },
                    Err(e) => ExportStatus::Failed(format!("Batch export failed: {e}")),
                };
            }
        });
    }

    /// Formats the last 3 orbit values for display in the status bar.
    #[must_use]
    pub fn orbit_tail_summary(&self) -> String {
        let (r, x0) = self.effective_r_and_x0();
        let map = make_logistic_map(r);
        let orb = orbit(&map, x0, self.params.iterations.min(200), self.params.skip_transient);
        let start = orb.len().saturating_sub(4);
        let tail: Vec<String> = orb[start..].iter().map(|v| format!("{v:.4}")).collect();
        tail.join(", ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preset_and_frame_stepping_update_state() {
        let mut state = AppState::default();
        assert_eq!(state.selected_preset, Some(4));
        state.apply_preset_index(1);
        assert_eq!(state.selected_preset, Some(1));
        assert!((state.params.r - 3.2).abs() < 1e-12);
        assert!(state.dirty);

        state.set_mode(GuiMode::BifurcationGrowth);
        assert_eq!(state.frame, state.max_frame());
        state.frame = 0;
        state.step_frame(-1);
        assert_eq!(state.frame, state.max_frame());
    }

    #[test]
    fn fps_option_values_and_playback_advance() {
        assert_eq!(
            FpsOption::ALL.map(FpsOption::as_f64),
            [30.0, 60.0, 120.0]
        );
        let mut state = AppState::default();
        state.fps = FpsOption::Fps60.as_u32();
        state.playing = true;
        state.frame = 0;
        let t0 = Instant::now();
        state.advance_playback(t0);
        state.advance_playback(t0 + std::time::Duration::from_millis(20));
        assert_eq!(state.frame, 1);

        state.adjust_fps(500);
        assert_eq!(state.fps, 300);
        state.adjust_fps(-500);
        assert_eq!(state.fps, 1);
    }

    #[test]
    fn adjust_orbit_iterations_clamps_and_updates_frame() {
        let mut state = AppState::default();
        assert_eq!(state.params.iterations, 1000);
        assert_eq!(state.frame, 999);

        state.adjust_orbit_iterations(250);
        assert_eq!(state.params.iterations, 1250);
        assert_eq!(state.frame, 1249);
        assert!(state.dirty);

        state.adjust_orbit_iterations(-5000);
        assert_eq!(state.params.iterations, 1);
        assert_eq!(state.frame, 0);
    }

    #[test]
    fn clamp_orbit_steps_respects_upper_limit() {
        let mut state = AppState::default();
        state.params.skip_transient = 300;
        state.params.iterations = 500;
        state.max_orbit_steps = 200;
        state.clamp_orbit_steps();
        assert_eq!(state.params.skip_transient, 199);
        assert_eq!(state.params.iterations, 1);
        assert_eq!(state.frame, 0);
    }

    #[test]
    fn scrub_frame_moves_forward_and_backward_clamped() {
        let mut state = AppState::default();
        state.frame = 10;
        state.dirty = false;
        state.scrub_frame(5);
        assert_eq!(state.frame, 15);
        assert!(state.dirty);

        state.scrub_frame(-20);
        assert_eq!(state.frame, 0);

        state.scrub_frame(5000);
        assert_eq!(state.frame, state.max_frame());
    }

    #[test]
    fn orbit_tail_summary_shows_four_values() {
        let state = AppState::default();
        let summary = state.orbit_tail_summary();
        assert_eq!(summary.split(", ").count(), 4);
    }
}
