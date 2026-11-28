//! Parallel and incremental PPM frame sequence exporters.

use super::scene::{lerp, render_cobweb, render_strip, Mode, SceneParams};
use crate::math::{make_logistic_map, orbit};
use crate::render::{
    draw_baseline, draw_cobweb, draw_diagonal, draw_function, draw_row_at, draw_strip, Canvas,
    Color, Palette,
};
use rayon::prelude::*;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

/// Thread-safe progress callback `(completed_frames, total_frames)`.
pub type ProgressFn = Arc<dyn Fn(usize, usize) + Send + Sync>;

/// Returns `dir/frame_XXXX.ppm`.
#[must_use]
pub fn frame_path(dir: &Path, index: usize) -> PathBuf {
    dir.join(format!("frame_{index:04}.ppm"))
}

/// Formats an `ffmpeg` command to encode a PPM sequence into an MP4 video.
#[must_use]
pub fn ffmpeg_command(folder: &Path, fps: u32, output_mp4: &Path) -> String {
    format!(
        "ffmpeg -framerate {} -i {}/frame_%04d.ppm -c:v libx264 -pix_fmt yuv420p {}",
        fps,
        folder.display(),
        output_mp4.display()
    )
}

fn report_progress(progress: Option<&ProgressFn>, done: usize, total: usize) {
    if let Some(cb) = progress {
        cb(done, total);
    }
}

/// Renders and saves `total_frames` in parallel using `rayon`.
pub fn export_parallel_frames<F>(
    total_frames: usize,
    dir: &Path,
    progress: Option<ProgressFn>,
    render_fn: F,
) -> io::Result<()>
where
    F: Fn(usize) -> Canvas + Send + Sync,
{
    fs::create_dir_all(dir)?;
    let completed = AtomicUsize::new(0);

    (0..total_frames)
        .into_par_iter()
        .try_for_each(|i| -> io::Result<()> {
            let canvas = render_fn(i);
            canvas.save_ppm(frame_path(dir, i))?;
            let done = completed.fetch_add(1, Ordering::Relaxed) + 1;
            report_progress(progress.as_ref(), done, total_frames);
            Ok(())
        })
}

fn export_cobweb_trace(
    params: &SceneParams,
    palette: &Palette,
    dir: &Path,
    progress: Option<ProgressFn>,
) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let map = make_logistic_map(params.r);
    let orb = orbit(&map, params.x0, params.iterations, params.skip_transient);
    let mut canvas = Canvas::new(params.width, params.height);
    canvas.fill(palette.background);
    draw_diagonal(&mut canvas, palette.guide);
    draw_function(&mut canvas, |x| map.eval(x), palette.curve);

    let total = orb.len().saturating_sub(1);
    for i in 0..total {
        let segment = &orb[i..=i + 1];
        let t = i as f64 / total.max(1) as f64;
        let c = Color::lerp(palette.orbit_start, palette.orbit_end, t);
        draw_cobweb(&mut canvas, segment, 1, c, c);
        canvas.save_ppm(frame_path(dir, i))?;
        report_progress(progress.as_ref(), i + 1, total);
    }
    Ok(())
}

/// Exports combined Cobweb (top) + Strip (bottom) frames into `output_dir`.
pub fn export_combined_orbit_trace(
    params: &SceneParams,
    palette: &Palette,
    output_dir: &Path,
    progress: Option<ProgressFn>,
) -> io::Result<()> {
    fs::create_dir_all(output_dir)?;
    let map = make_logistic_map(params.r);
    let orb = orbit(&map, params.x0, params.iterations, params.skip_transient);

    let mut cobweb = Canvas::new(params.width, params.height);
    cobweb.fill(palette.background);
    draw_diagonal(&mut cobweb, palette.guide);
    draw_function(&mut cobweb, |x| map.eval(x), palette.curve);

    let mut strip = Canvas::new(params.width, params.strip_height);
    strip.fill(palette.background);
    draw_baseline(&mut strip, (params.strip_height / 2) as i32, palette.guide);

    let total = orb.len().saturating_sub(1);
    if total > 0 {
        draw_strip(&mut strip, &[orb[0]], 1, palette.orbit_start, palette.orbit_start);
    }
    for i in 0..total {
        let segment = &orb[i..=i + 1];
        let t = i as f64 / total.max(1) as f64;
        let c = Color::lerp(palette.orbit_start, palette.orbit_end, t);
        draw_cobweb(&mut cobweb, segment, 1, c, c);

        let strip_t = (i + 1) as f64 / total.max(1) as f64;
        let strip_c = Color::lerp(palette.orbit_start, palette.orbit_end, strip_t);
        draw_strip(&mut strip, &[orb[i + 1]], 1, strip_c, strip_c);

        let combined = Canvas::vstack(&cobweb, &strip, 4, palette.guide);
        combined.save_ppm(frame_path(output_dir, i))?;
        report_progress(progress.as_ref(), i + 1, total);
    }
    Ok(())
}

fn export_strip_trace(
    params: &SceneParams,
    palette: &Palette,
    dir: &Path,
    progress: Option<ProgressFn>,
) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let map = make_logistic_map(params.r);
    let orb = orbit(&map, params.x0, params.iterations, params.skip_transient);
    let mut canvas = Canvas::new(params.width, params.strip_height);
    canvas.fill(palette.background);
    draw_baseline(&mut canvas, (params.strip_height / 2) as i32, palette.guide);

    let total = orb.len();
    for i in 0..total {
        let t = if total > 1 {
            i as f64 / (total - 1) as f64
        } else {
            0.0
        };
        let c = Color::lerp(palette.orbit_start, palette.orbit_end, t);
        draw_strip(&mut canvas, &[orb[i]], 1, c, c);
        canvas.save_ppm(frame_path(dir, i))?;
        report_progress(progress.as_ref(), i + 1, total);
    }
    Ok(())
}

fn export_bifurcation_growth(
    params: &SceneParams,
    palette: &Palette,
    dir: &Path,
    progress: Option<ProgressFn>,
) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let mut canvas = Canvas::new(params.width, params.height);
    canvas.fill(palette.background);

    let mut rows_drawn = 0usize;
    let height = params.height;
    let denom_h = height.saturating_sub(1).max(1) as f64;

    for frame in 0..params.total_frames {
        let prog = (frame + 1) as f64 / params.total_frames.max(1) as f64;
        let target_rows = ((prog * height as f64) as usize).clamp(0, height);
        for row_idx in rows_drawn..target_rows {
            let t = row_idx as f64 / denom_h;
            let r = lerp(params.r_start, params.r_end, t);
            let map = make_logistic_map(r);
            let orb = orbit(&map, params.x0, params.iterations, params.skip_transient);
            let c = Color::lerp(palette.orbit_start, palette.orbit_end, t);
            let y_pixel = canvas.to_screen_y(t);
            draw_row_at(&mut canvas, y_pixel, &orb, c);
        }
        rows_drawn = target_rows;
        canvas.save_ppm(frame_path(dir, frame))?;
        report_progress(progress.as_ref(), frame + 1, params.total_frames);
    }
    Ok(())
}

/// Exports an entire PPM frame sequence for `mode` into `output_dir`.
pub fn export_mode_sequence(
    mode: Mode,
    params: &SceneParams,
    palette: &Palette,
    output_dir: &Path,
    progress: Option<ProgressFn>,
) -> io::Result<()> {
    match mode {
        Mode::CobwebTrace => export_cobweb_trace(params, palette, output_dir, progress),
        Mode::StripTrace => export_strip_trace(params, palette, output_dir, progress),
        Mode::BifurcationGrowth => export_bifurcation_growth(params, palette, output_dir, progress),
        Mode::CobwebParameterSweep
        | Mode::StripParameterSweep
        | Mode::CobwebInitialSweep
        | Mode::StripInitialSweep => {
            let total = params.total_frames;
            let denom = total.saturating_sub(1).max(1) as f64;
            export_parallel_frames(total, output_dir, progress, |i| {
                let t = i as f64 / denom;
                let (r, x0) = match mode {
                    Mode::CobwebParameterSweep | Mode::StripParameterSweep => {
                        (lerp(params.r_start, params.r_end, t), params.x0)
                    }
                    _ => (params.r, lerp(params.x_start, params.x_end, t)),
                };
                let map = make_logistic_map(r);
                if mode.is_strip() {
                    render_strip(
                        params.width,
                        params.strip_height,
                        &map,
                        x0,
                        params.iterations,
                        params.skip_transient,
                        params.iterations + 1,
                        palette,
                    )
                } else {
                    render_cobweb(
                        params.width,
                        params.height,
                        &map,
                        x0,
                        params.iterations,
                        params.skip_transient,
                        params.iterations,
                        palette,
                    )
                }
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let mut p = std::env::temp_dir();
        p.push(format!("chaos_logistic_export_{}_{}", name, std::process::id()));
        let _ = fs::remove_dir_all(&p);
        p
    }

    #[test]
    fn export_sequences_write_expected_frames() {
        let params = SceneParams {
            width: 32,
            height: 32,
            strip_height: 12,
            iterations: 3,
            total_frames: 3,
            ..SceneParams::default()
        };
        let palette = Palette::default();

        for (mode, expected_count) in [
            (Mode::CobwebTrace, 3),
            (Mode::StripTrace, 4),
            (Mode::CobwebParameterSweep, 3),
            (Mode::BifurcationGrowth, 3),
        ] {
            let dir = temp_dir(mode.default_folder());
            export_mode_sequence(mode, &params, &palette, &dir, None)
                .expect("export should succeed");
            for i in 0..expected_count {
                assert!(frame_path(&dir, i).exists());
            }
            let _ = fs::remove_dir_all(&dir);
        }

        let dir = temp_dir("combined_orbit_trace");
        export_combined_orbit_trace(&params, &palette, &dir, None)
            .expect("combined export should succeed");
        for i in 0..3 {
            let p = frame_path(&dir, i);
            assert!(p.exists());
            let bytes = fs::read(&p).expect("should read ppm");
            let header = format!("P6\n{} {}\n255\n", params.width, params.height + 4 + params.strip_height);
            assert!(bytes.starts_with(header.as_bytes()));
        }
        let _ = fs::remove_dir_all(&dir);
    }
}
