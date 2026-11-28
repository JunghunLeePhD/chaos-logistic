//! Stateless scene definitions and single-frame renderers.

use crate::math::{make_logistic_map, orbit, DynamicalMap};
use crate::render::{
    draw_baseline, draw_cobweb, draw_diagonal, draw_function, draw_row_at, draw_strip, Canvas,
    Color, Palette,
};
use rayon::prelude::*;

/// Linear interpolation between `a` and `b`.
#[must_use]
pub fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + t * (b - a)
}

/// All supported simulation and visualization modes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    CobwebTrace,
    StripTrace,
    CobwebParameterSweep,
    StripParameterSweep,
    BifurcationGrowth,
    CobwebInitialSweep,
    StripInitialSweep,
}

impl Mode {
    pub const ALL: [Self; 7] = [
        Self::CobwebTrace,
        Self::StripTrace,
        Self::CobwebParameterSweep,
        Self::StripParameterSweep,
        Self::BifurcationGrowth,
        Self::CobwebInitialSweep,
        Self::StripInitialSweep,
    ];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::CobwebTrace => "Cobweb Orbit Trace",
            Self::StripTrace => "Orbit Strip Trace",
            Self::CobwebParameterSweep => "Cobweb Parameter Sweep (r)",
            Self::StripParameterSweep => "Strip Parameter Sweep (r)",
            Self::BifurcationGrowth => "Bifurcation Diagram & Growth",
            Self::CobwebInitialSweep => "Cobweb Initial Point Sweep (x0)",
            Self::StripInitialSweep => "Strip Initial Point Sweep (x0)",
        }
    }

    #[must_use]
    pub const fn is_strip(self) -> bool {
        matches!(
            self,
            Self::StripTrace | Self::StripParameterSweep | Self::StripInitialSweep
        )
    }

    #[must_use]
    pub const fn default_folder(self) -> &'static str {
        match self {
            Self::CobwebTrace => "frames_cobweb",
            Self::StripTrace => "frames_strip",
            Self::CobwebParameterSweep => "frames_cobweb_sweep_parameter",
            Self::StripParameterSweep => "frames_strip_sweep_parameter",
            Self::BifurcationGrowth => "frames_bifurcation_growth",
            Self::CobwebInitialSweep => "frame_cobweb_sweep_initial_point",
            Self::StripInitialSweep => "frame_strip_sweep_initial_point",
        }
    }

    #[must_use]
    pub const fn default_mp4(self) -> &'static str {
        match self {
            Self::CobwebTrace => "cobweb.mp4",
            Self::StripTrace => "strip.mp4",
            Self::CobwebParameterSweep => "cobweb_sweep_parameter.mp4",
            Self::StripParameterSweep => "strip_sweep_parameter.mp4",
            Self::BifurcationGrowth => "bifurcation_growth.mp4",
            Self::CobwebInitialSweep => "cobweb_sweep_initial_point.mp4",
            Self::StripInitialSweep => "strip_sweep_initial_point.mp4",
        }
    }

    #[must_use]
    pub const fn default_fps(self) -> u32 {
        match self {
            Self::CobwebTrace | Self::StripTrace => 10,
            _ => 60,
        }
    }
}

/// Parameters controlling frame dimensions, iteration counts, and parameter sweeps.
#[derive(Debug, Clone)]
pub struct SceneParams {
    pub width: usize,
    pub height: usize,
    pub strip_height: usize,
    pub r: f64,
    pub x0: f64,
    pub r_start: f64,
    pub r_end: f64,
    pub x_start: f64,
    pub x_end: f64,
    pub iterations: usize,
    pub skip_transient: usize,
    pub total_frames: usize,
}

impl Default for SceneParams {
    fn default() -> Self {
        Self {
            width: 800,
            height: 800,
            strip_height: 50,
            r: 3.9,
            x0: 0.5,
            r_start: 1.0,
            r_end: 4.0,
            x_start: 0.0,
            x_end: 1.0,
            iterations: 300,
            skip_transient: 0,
            total_frames: 1200,
        }
    }
}

impl SceneParams {
    /// Maximum zero-based frame index for `mode`.
    #[must_use]
    pub fn max_frame(&self, mode: Mode) -> usize {
        match mode {
            Mode::CobwebTrace => self.iterations.saturating_sub(1),
            Mode::StripTrace => self.iterations,
            _ => self.total_frames.saturating_sub(1),
        }
    }

    /// Returns the `(r, x0)` values active at `frame` for `mode`.
    #[must_use]
    pub fn effective_r_and_x0(&self, mode: Mode, frame: usize) -> (f64, f64) {
        let denom = self.total_frames.saturating_sub(1).max(1) as f64;
        let t = (frame as f64 / denom).clamp(0.0, 1.0);
        match mode {
            Mode::CobwebTrace | Mode::StripTrace => (self.r, self.x0),
            Mode::CobwebParameterSweep | Mode::StripParameterSweep | Mode::BifurcationGrowth => {
                (lerp(self.r_start, self.r_end, t), self.x0)
            }
            Mode::CobwebInitialSweep | Mode::StripInitialSweep => {
                (self.r, lerp(self.x_start, self.x_end, t))
            }
        }
    }
}

/// Renders a single cobweb diagram frame with `steps` cobweb segments.
#[must_use]
pub fn render_cobweb<M: DynamicalMap + ?Sized>(
    width: usize,
    height: usize,
    map: &M,
    x0: f64,
    iterations: usize,
    skip: usize,
    steps: usize,
    palette: &Palette,
) -> Canvas {
    let mut canvas = Canvas::new(width, height);
    canvas.fill(palette.background);
    draw_diagonal(&mut canvas, palette.guide);
    draw_function(&mut canvas, |x| map.eval(x), palette.curve);
    let orb = orbit(map, x0, iterations, skip);
    draw_cobweb(&mut canvas, &orb, steps, palette.orbit_start, palette.orbit_end);
    canvas
}

/// Renders both the Cobweb (top) and Strip (bottom) trace canvases for a single frame.
#[must_use]
pub fn render_orbit_trace_pair(
    params: &SceneParams,
    palette: &Palette,
    frame: usize,
) -> (Canvas, Canvas) {
    let map = make_logistic_map(params.r);
    let orb = orbit(&map, params.x0, params.iterations, params.skip_transient);

    let mut cobweb = Canvas::new(params.width, params.height);
    cobweb.fill(palette.background);
    draw_diagonal(&mut cobweb, palette.guide);
    draw_function(&mut cobweb, |x| map.eval(x), palette.curve);
    draw_cobweb(
        &mut cobweb,
        &orb,
        frame + 1,
        palette.orbit_start,
        palette.orbit_end,
    );

    let mut strip = Canvas::new(params.width, params.strip_height);
    strip.fill(palette.background);
    draw_baseline(&mut strip, (params.strip_height / 2) as i32, palette.guide);
    draw_strip(
        &mut strip,
        &orb,
        (frame + 2).min(orb.len()),
        palette.orbit_start,
        palette.orbit_end,
    );

    (cobweb, strip)
}

/// Renders a single orbit strip frame with `count` points.
#[must_use]
pub fn render_strip<M: DynamicalMap + ?Sized>(
    width: usize,
    height: usize,
    map: &M,
    x0: f64,
    iterations: usize,
    skip: usize,
    count: usize,
    palette: &Palette,
) -> Canvas {
    let mut canvas = Canvas::new(width, height);
    canvas.fill(palette.background);
    draw_baseline(&mut canvas, (height / 2) as i32, palette.guide);
    let orb = orbit(map, x0, iterations, skip);
    draw_strip(&mut canvas, &orb, count, palette.orbit_start, palette.orbit_end);
    canvas
}

/// Renders a bifurcation diagram with `rows_to_draw` rows computed in parallel.
#[must_use]
pub fn render_bifurcation<F, M>(
    width: usize,
    height: usize,
    make_map: F,
    x0: f64,
    r_start: f64,
    r_end: f64,
    rows_to_draw: usize,
    iterations: usize,
    skip: usize,
    palette: &Palette,
) -> Canvas
where
    F: Fn(f64) -> M + Send + Sync,
    M: DynamicalMap,
{
    let mut canvas = Canvas::new(width, height);
    canvas.fill(palette.background);

    let row_count = rows_to_draw.min(height);
    let denom = height.saturating_sub(1).max(1) as f64;
    let rows: Vec<(i32, Vec<f64>, Color)> = (0..row_count)
        .into_par_iter()
        .map(|row_idx| {
            let t = row_idx as f64 / denom;
            let r = lerp(r_start, r_end, t);
            let map = make_map(r);
            let orb = orbit(&map, x0, iterations, skip);
            let c = Color::lerp(palette.orbit_start, palette.orbit_end, t);
            let y_pixel = (height.saturating_sub(1) as i32) - (t * denom) as i32;
            (y_pixel, orb, c)
        })
        .collect();

    for (y_pixel, orb, c) in rows {
        draw_row_at(&mut canvas, y_pixel, &orb, c);
    }
    canvas
}

/// Dispatches a single frame render for any [`Mode`].
#[must_use]
pub fn render_frame(mode: Mode, params: &SceneParams, palette: &Palette, frame: usize) -> Canvas {
    let (r, x0) = params.effective_r_and_x0(mode, frame);
    let map = make_logistic_map(r);

    match mode {
        Mode::CobwebTrace => render_cobweb(
            params.width,
            params.height,
            &map,
            x0,
            params.iterations,
            params.skip_transient,
            frame + 1,
            palette,
        ),
        Mode::StripTrace => render_strip(
            params.width,
            params.strip_height,
            &map,
            x0,
            params.iterations,
            params.skip_transient,
            frame + 1,
            palette,
        ),
        Mode::CobwebParameterSweep | Mode::CobwebInitialSweep => render_cobweb(
            params.width,
            params.height,
            &map,
            x0,
            params.iterations,
            params.skip_transient,
            params.iterations,
            palette,
        ),
        Mode::StripParameterSweep | Mode::StripInitialSweep => render_strip(
            params.width,
            params.strip_height,
            &map,
            x0,
            params.iterations,
            params.skip_transient,
            params.iterations + 1,
            palette,
        ),
        Mode::BifurcationGrowth => {
            let progress = (frame + 1) as f64 / params.total_frames.max(1) as f64;
            let rows = ((progress * params.height as f64) as usize).clamp(0, params.height);
            render_bifurcation(
                params.width,
                params.height,
                make_logistic_map,
                params.x0,
                params.r_start,
                params.r_end,
                rows,
                params.iterations,
                params.skip_transient,
                palette,
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn render_frame_works_for_all_modes() {
        let params = SceneParams {
            width: 48,
            height: 48,
            strip_height: 16,
            iterations: 10,
            total_frames: 5,
            ..SceneParams::default()
        };
        let palette = Palette::default();

        for mode in Mode::ALL {
            let canvas = render_frame(mode, &params, &palette, 2);
            let expected_h = if mode.is_strip() { 16 } else { 48 };
            assert_eq!(canvas.width(), 48);
            assert_eq!(canvas.height(), expected_h);
            assert_eq!(canvas.pixels().len(), 48 * expected_h * 3);
        }
    }

    #[test]
    fn render_orbit_trace_pair_returns_expected_dimensions() {
        let params = SceneParams {
            width: 64,
            height: 64,
            strip_height: 20,
            iterations: 10,
            ..SceneParams::default()
        };
        let (cobweb, strip) = render_orbit_trace_pair(&params, &Palette::default(), 3);
        assert_eq!(cobweb.width(), 64);
        assert_eq!(cobweb.height(), 64);
        assert_eq!(strip.width(), 64);
        assert_eq!(strip.height(), 20);
    }
}
