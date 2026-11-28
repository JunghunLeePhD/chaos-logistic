//! Command-line argument parsing and 7-sequence batch runner.

use crate::animation::{export_mode_sequence, ffmpeg_command, Mode, ProgressFn, SceneParams};
use crate::render::Palette;
use std::io;
use std::path::PathBuf;
use std::sync::Arc;

/// Configuration for generating all 7 C++-equivalent PPM sequences.
#[derive(Debug, Clone)]
pub struct BatchConfig {
    pub output_dir: PathBuf,
    pub trace_iterations: usize,
    pub sweep_iterations: usize,
    pub sweep_frames: usize,
    pub width: usize,
    pub height: usize,
    pub strip_height: usize,
}

impl Default for BatchConfig {
    fn default() -> Self {
        Self {
            output_dir: PathBuf::from("output"),
            trace_iterations: 100,
            sweep_iterations: 300,
            sweep_frames: 1200,
            width: 800,
            height: 800,
            strip_height: 50,
        }
    }
}

/// Parsed CLI command.
#[derive(Debug, Clone)]
pub enum Command {
    Gui,
    Batch(BatchConfig),
    Version,
    Help,
}

/// Returns CLI help text.
#[must_use]
pub const fn usage() -> &'static str {
    "chaos-logistic - Logistic Map simulator, PPM exporter, and GUI\n\n\
     USAGE:\n\
       chaos-logistic [OPTIONS]\n\n\
     OPTIONS:\n\
       --batch, --all       Run the 7-sequence batch PPM export (headless)\n\
       --output <DIR>       Output directory for batch exports (default: output)\n\
       --frames <N>         Number of frames for sweep/growth sequences (default: 1200)\n\
       --iterations <N>     Iterations for sweep/growth sequences (default: 300)\n\
       -V, --version        Show application version\n\
       -h, --help           Show this help message\n\n\
     With no arguments, launches the interactive GUI (when built with the `gui` feature)."
}

/// Parses command-line arguments (excluding the program name, or starting from `args.skip(1)`).
pub fn parse_args<I>(args: I) -> Result<Command, String>
where
    I: IntoIterator<Item = String>,
{
    let mut iter = args.into_iter();
    let mut batch = false;
    let mut config = BatchConfig::default();

    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "-h" | "--help" => return Ok(Command::Help),
            "-V" | "--version" => return Ok(Command::Version),
            "--batch" | "--all" => batch = true,
            "--output" => {
                let val = iter
                    .next()
                    .ok_or_else(|| String::from("missing value for --output"))?;
                config.output_dir = PathBuf::from(val);
            }
            "--frames" => {
                let val = iter
                    .next()
                    .ok_or_else(|| String::from("missing value for --frames"))?;
                config.sweep_frames = val
                    .parse::<usize>()
                    .map_err(|_| format!("invalid --frames value: {val}"))?;
            }
            "--iterations" => {
                let val = iter
                    .next()
                    .ok_or_else(|| String::from("missing value for --iterations"))?;
                config.sweep_iterations = val
                    .parse::<usize>()
                    .map_err(|_| format!("invalid --iterations value: {val}"))?;
            }
            other => return Err(format!("unknown argument: {other}")),
        }
    }

    if batch {
        Ok(Command::Batch(config))
    } else {
        Ok(Command::Gui)
    }
}

/// Generates all 7 PPM sequences matching the original C++ pipeline and returns `ffmpeg` commands.
pub fn run_all_batches(
    config: &BatchConfig,
    palette: &Palette,
    progress: Option<ProgressFn>,
) -> io::Result<Vec<String>> {
    let jobs: [(Mode, SceneParams); 7] = [
        (
            Mode::StripTrace,
            SceneParams {
                width: config.width,
                height: config.height,
                strip_height: config.strip_height,
                r: 3.9,
                x0: 0.5,
                iterations: config.trace_iterations,
                ..SceneParams::default()
            },
        ),
        (
            Mode::CobwebTrace,
            SceneParams {
                width: config.width,
                height: config.height,
                strip_height: config.strip_height,
                r: 3.9,
                x0: 0.5,
                iterations: config.trace_iterations,
                ..SceneParams::default()
            },
        ),
        (
            Mode::CobwebParameterSweep,
            SceneParams {
                width: config.width,
                height: config.height,
                strip_height: config.strip_height,
                x0: 0.5,
                r_start: 1.0,
                r_end: 4.0,
                iterations: config.sweep_iterations,
                total_frames: config.sweep_frames,
                ..SceneParams::default()
            },
        ),
        (
            Mode::StripParameterSweep,
            SceneParams {
                width: config.width,
                height: config.height,
                strip_height: config.strip_height,
                x0: 0.5,
                r_start: 1.0,
                r_end: 4.0,
                iterations: config.sweep_iterations,
                total_frames: config.sweep_frames,
                ..SceneParams::default()
            },
        ),
        (
            Mode::BifurcationGrowth,
            SceneParams {
                width: config.width,
                height: config.height,
                strip_height: config.strip_height,
                x0: 0.5,
                r_start: 1.0,
                r_end: 4.0,
                iterations: config.sweep_iterations,
                total_frames: config.sweep_frames,
                ..SceneParams::default()
            },
        ),
        (
            Mode::CobwebInitialSweep,
            SceneParams {
                width: config.width,
                height: config.height,
                strip_height: config.strip_height,
                r: 3.2,
                x_start: 0.0,
                x_end: 1.0,
                iterations: config.sweep_iterations,
                total_frames: config.sweep_frames,
                ..SceneParams::default()
            },
        ),
        (
            Mode::StripInitialSweep,
            SceneParams {
                width: config.width,
                height: config.height,
                strip_height: config.strip_height,
                r: 3.2,
                x_start: 0.0,
                x_end: 1.0,
                iterations: config.sweep_iterations,
                total_frames: config.sweep_frames,
                ..SceneParams::default()
            },
        ),
    ];

    let total_jobs = jobs.len();
    let mut commands = Vec::with_capacity(total_jobs);

    for (idx, (mode, params)) in jobs.iter().enumerate() {
        let folder = config.output_dir.join(mode.default_folder());
        let mp4 = config.output_dir.join(mode.default_mp4());
        let sub_progress = progress.as_ref().map(|cb| {
            let cb = Arc::clone(cb);
            Arc::new(move |done: usize, total: usize| {
                let overall_done = idx * 100 + (done * 100) / total.max(1);
                cb(overall_done, total_jobs * 100);
            }) as ProgressFn
        });
        export_mode_sequence(*mode, params, palette, &folder, sub_progress)?;
        commands.push(ffmpeg_command(&folder, mode.default_fps(), &mp4));
    }

    Ok(commands)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn parse_args_supports_gui_help_and_batch_flags() {
        assert!(matches!(parse_args(Vec::<String>::new()), Ok(Command::Gui)));
        assert!(matches!(
            parse_args(["--help".to_string()]),
            Ok(Command::Help)
        ));
        assert!(matches!(
            parse_args(["--version".to_string()]),
            Ok(Command::Version)
        ));
        assert!(matches!(
            parse_args(["-V".to_string()]),
            Ok(Command::Version)
        ));

        let cmd = parse_args(
            [
                "--batch",
                "--output",
                "custom_out",
                "--frames",
                "25",
                "--iterations",
                "40",
            ]
            .into_iter()
            .map(String::from),
        )
        .expect("should parse batch flags");

        match cmd {
            Command::Batch(cfg) => {
                assert_eq!(cfg.output_dir, PathBuf::from("custom_out"));
                assert_eq!(cfg.sweep_frames, 25);
                assert_eq!(cfg.sweep_iterations, 40);
            }
            _ => panic!("expected Batch command"),
        }
    }

    #[test]
    fn run_all_batches_smoke_test() {
        let mut dir = std::env::temp_dir();
        dir.push(format!("chaos_logistic_batch_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);

        let cfg = BatchConfig {
            output_dir: dir.clone(),
            trace_iterations: 4,
            sweep_iterations: 4,
            sweep_frames: 2,
            width: 24,
            height: 24,
            strip_height: 8,
        };
        let cmds = run_all_batches(&cfg, &Palette::default(), None).expect("batch should succeed");
        assert_eq!(cmds.len(), 7);
        for mode in Mode::ALL {
            assert!(dir.join(mode.default_folder()).join("frame_0000.ppm").exists());
        }
        let _ = fs::remove_dir_all(&dir);
    }
}
