//! Domain plotting functions operating on a [`Canvas`].

use super::canvas::Canvas;
use super::color::Color;

/// Draws the `y = x` diagonal across `[0, 1] x [0, 1]`.
pub fn draw_diagonal(canvas: &mut Canvas, color: Color) {
    canvas.draw_line(
        canvas.to_screen_x(0.0),
        canvas.to_screen_y(0.0),
        canvas.to_screen_x(1.0),
        canvas.to_screen_y(1.0),
        color,
    );
}

/// Plots `func` over `[0, 1]`, breaking line segments when `y` leaves `[0, 1]`.
pub fn draw_function<F: Fn(f64) -> f64>(canvas: &mut Canvas, func: F, color: Color) {
    let width = canvas.width();
    if width == 0 {
        return;
    }

    let mut prev: Option<(i32, i32)> = None;
    for i in 0..width {
        let x = i as f64 / width as f64;
        let y = func(x);
        if (0.0..=1.0).contains(&y) {
            let px = canvas.to_screen_x(x);
            let py = canvas.to_screen_y(y);
            if let Some((p_x, p_y)) = prev {
                canvas.draw_line(p_x, p_y, px, py, color);
            } else {
                canvas.set_pixel(px, py, color);
            }
            prev = Some((px, py));
        } else {
            prev = None;
        }
    }
}

/// Draws a horizontal baseline across the canvas at `y_pos`.
pub fn draw_baseline(canvas: &mut Canvas, y_pos: i32, color: Color) {
    for x in 0..canvas.width() as i32 {
        canvas.set_pixel(x, y_pos, color);
    }
}

/// Plots every orbit value in `[0, 1]` as a single pixel on `y_pixel`.
pub fn draw_row_at(canvas: &mut Canvas, y_pixel: i32, orbit: &[f64], color: Color) {
    if y_pixel < 0 || y_pixel as usize >= canvas.height() {
        return;
    }
    for &val in orbit {
        if (0.0..=1.0).contains(&val) {
            let x = canvas.to_screen_x(val);
            canvas.set_pixel(x, y_pixel, color);
        }
    }
}

/// Draws up to `count` orbit points as `3x3` blocks along the canvas midline.
pub fn draw_strip(canvas: &mut Canvas, orbit: &[f64], count: usize, start: Color, end: Color) {
    let center_y = (canvas.height() / 2) as i32;
    let total = orbit.len();
    let limit = count.min(total);

    for (i, &val) in orbit.iter().take(limit).enumerate() {
        if (0.0..=1.0).contains(&val) {
            let t = if total > 1 {
                i as f64 / (total - 1) as f64
            } else {
                0.0
            };
            let c = Color::lerp(start, end, t);
            let tx = canvas.to_screen_x(val);
            canvas.draw_block(tx, center_y, 3, 3, c);
        }
    }
}

/// Draws up to `steps` cobweb segments (`(x_i, x_i) -> (x_i, x_{i+1}) -> (x_{i+1}, x_{i+1})`).
pub fn draw_cobweb(canvas: &mut Canvas, orbit: &[f64], steps: usize, start: Color, end: Color) {
    if orbit.len() < 2 {
        return;
    }
    let total_segments = orbit.len() - 1;
    let limit = steps.min(total_segments);

    for i in 0..limit {
        let curr_x = orbit[i];
        let next_x = orbit[i + 1];
        let t = i as f64 / total_segments as f64;
        let c = Color::lerp(start, end, t);

        let ax = canvas.to_screen_x(curr_x);
        let ay = canvas.to_screen_y(curr_x);
        let bx = canvas.to_screen_x(curr_x);
        let by = canvas.to_screen_y(next_x);
        let cx = canvas.to_screen_x(next_x);
        let cy = canvas.to_screen_y(next_x);

        canvas.draw_line(ax, ay, bx, by, c);
        canvas.draw_line(bx, by, cx, cy, c);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diagonal_and_curve_draw_pixels() {
        let mut c = Canvas::new(40, 40);
        c.fill(Color::BLACK);
        draw_diagonal(&mut c, Color::GRAY);
        assert_eq!(c.get_pixel(0, 39), Some(Color::GRAY));
        assert_eq!(c.get_pixel(39, 0), Some(Color::GRAY));

        draw_function(&mut c, |x| 4.0 * x * (1.0 - x), Color::WHITE);
        let peak_y = c.to_screen_y(1.0) as usize;
        let mid_x = c.to_screen_x(0.5) as usize;
        assert_eq!(c.get_pixel(mid_x, peak_y), Some(Color::WHITE));
    }

    #[test]
    fn strip_and_cobweb_draw_expected_points() {
        let orbit = [0.2, 0.64, 0.9216];
        let mut strip = Canvas::new(100, 20);
        strip.fill(Color::BLACK);
        draw_strip(&mut strip, &orbit, 2, Color::BLUE, Color::GOLD);
        let x0 = strip.to_screen_x(0.2) as usize;
        let x2 = strip.to_screen_x(0.9216) as usize;
        assert_eq!(strip.get_pixel(x0, 10), Some(Color::BLUE));
        assert_eq!(strip.get_pixel(x2, 10), Some(Color::BLACK));

        let mut cobweb = Canvas::new(100, 100);
        cobweb.fill(Color::BLACK);
        draw_cobweb(&mut cobweb, &orbit, 1, Color::BLUE, Color::GOLD);
        let bx = cobweb.to_screen_x(0.2) as usize;
        let by = cobweb.to_screen_y(0.64) as usize;
        assert_eq!(cobweb.get_pixel(bx, by), Some(Color::BLUE));
    }
}
