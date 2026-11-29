//! Stateless scene definitions and single-frame renderers.

pub use super::mode::{lerp, Mode, SceneParams};
use crate::math::{make_logistic_map, orbit, DynamicalMap};
use crate::render::{
    draw_baseline, draw_cobweb, draw_diagonal, draw_function, draw_row_at, draw_strip, Canvas,
    Color, Palette,
};
use rayon::prelude::*;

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

/// Dispatches a single frame render for any [`Mode`] using the Logistic Map.
#[must_use]
pub fn render_frame(mode: Mode, params: &SceneParams, palette: &Palette, frame: usize) -> Canvas {
    render_frame_with(mode, params, palette, frame, make_logistic_map)
}

/// Dispatches a single frame render for any [`Mode`] with a custom dynamical map factory.
#[must_use]
pub fn render_frame_with<F, M>(
    mode: Mode,
    params: &SceneParams,
    palette: &Palette,
    frame: usize,
    make_map: F,
) -> Canvas
where
    F: Fn(f64) -> M + Send + Sync,
    M: DynamicalMap,
{
    let (r, x0) = params.effective_r_and_x0(mode, frame);
    let map = make_map(r);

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
                make_map,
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
