//! Background PPM snapshot and sequence export runner for the GUI.

use super::types::GuiMode;
use crate::animation::{
    export_combined_orbit_trace, export_mode_sequence, ffmpeg_command, Mode, ProgressFn,
    SceneParams,
};
use crate::cli::{run_all_batches, BatchConfig};
use crate::render::{Canvas, Palette};
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;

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

/// Manages background PPM exports and thread-safe status reporting.
#[derive(Clone)]
pub struct ExportRunner {
    status: Arc<Mutex<ExportStatus>>,
}

impl Default for ExportRunner {
    fn default() -> Self {
        Self {
            status: Arc::new(Mutex::new(ExportStatus::Idle)),
        }
    }
}

impl ExportRunner {
    /// Returns a snapshot of the background export status.
    #[must_use]
    pub fn snapshot(&self) -> ExportStatus {
        self.status
            .lock()
            .map(|g| g.clone())
            .unwrap_or(ExportStatus::Idle)
    }

    /// Returns true if an export job is currently running.
    #[must_use]
    pub fn is_running(&self) -> bool {
        matches!(self.snapshot(), ExportStatus::Running { .. })
    }

    /// Saves a single PPM snapshot into `output_dir`.
    pub fn save_snapshot_ppm(&self, output_dir: &str, mode: GuiMode, canvas: &Canvas) {
        let dir = PathBuf::from(output_dir);
        let path = dir.join(format!("snapshot_{}.ppm", mode.default_folder()));
        let result = fs::create_dir_all(&dir).and_then(|()| canvas.save_ppm(&path));
        if let Ok(mut guard) = self.status.lock() {
            *guard = match result {
                Ok(()) => ExportStatus::Done {
                    message: format!("Saved {}", path.display()),
                    ffmpeg: String::new(),
                },
                Err(e) => ExportStatus::Failed(format!("Snapshot failed: {e}")),
            };
        }
    }

    /// Spawns a background thread exporting all frames for `mode`.
    pub fn start_sequence(
        &self,
        output_dir: &str,
        mode: GuiMode,
        params: SceneParams,
        palette: Palette,
        total_frames: usize,
    ) {
        if self.is_running() {
            return;
        }
        let base_dir = PathBuf::from(output_dir);
        let folder = base_dir.join(mode.default_folder());
        let mp4 = base_dir.join(mode.default_mp4());
        let cmd = ffmpeg_command(&folder, mode.default_fps(), &mp4);
        let status = Arc::clone(&self.status);

        if let Ok(mut guard) = status.lock() {
            *guard = ExportStatus::Running {
                label: mode.label().to_string(),
                done: 0,
                total: total_frames,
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
    pub fn start_all_sequences(&self, config: BatchConfig, palette: Palette) {
        if self.is_running() {
            return;
        }
        let status = Arc::clone(&self.status);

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
                        message: format!(
                            "Exported all 7 sequences to {}",
                            config.output_dir.display()
                        ),
                        ffmpeg: cmds.join("\n"),
                    },
                    Err(e) => ExportStatus::Failed(format!("Batch export failed: {e}")),
                };
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn export_runner_defaults_idle_and_saves_snapshot() {
        let runner = ExportRunner::default();
        assert!(!runner.is_running());
        assert!(matches!(runner.snapshot(), ExportStatus::Idle));

        let mut dir = std::env::temp_dir();
        dir.push(format!("chaos_logistic_exporter_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);

        let canvas = Canvas::new(8, 8);
        runner.save_snapshot_ppm(
            dir.to_str().expect("temp dir should be utf8"),
            GuiMode::OrbitTrace,
            &canvas,
        );
        assert!(matches!(runner.snapshot(), ExportStatus::Done { .. }));
        assert!(dir
            .join(format!("snapshot_{}.ppm", GuiMode::OrbitTrace.default_folder()))
            .exists());
        let _ = fs::remove_dir_all(&dir);
    }
}
