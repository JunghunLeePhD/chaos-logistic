//! 2D RGB pixel buffer, raster primitives, and P6 PPM writer.

use super::color::Color;
use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::path::Path;

/// In-memory RGB24 canvas.
#[derive(Debug, Clone)]
pub struct Canvas {
    width: usize,
    height: usize,
    pixels: Vec<u8>,
}

impl Canvas {
    /// Allocates a black canvas of `width x height` pixels.
    #[must_use]
    pub fn new(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            pixels: vec![0; width * height * 3],
        }
    }

    #[must_use]
    pub const fn width(&self) -> usize {
        self.width
    }

    #[must_use]
    pub const fn height(&self) -> usize {
        self.height
    }

    /// Raw packed RGB byte slice (`width * height * 3`).
    #[must_use]
    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    /// Returns the pixel at `(x, y)` if within bounds.
    #[must_use]
    pub fn get_pixel(&self, x: usize, y: usize) -> Option<Color> {
        if x < self.width && y < self.height {
            let idx = (y * self.width + x) * 3;
            Some(Color::new(
                self.pixels[idx],
                self.pixels[idx + 1],
                self.pixels[idx + 2],
            ))
        } else {
            None
        }
    }

    /// Sets pixel `(x, y)` if within bounds (signed coordinates are clipped).
    pub fn set_pixel(&mut self, x: i32, y: i32, c: Color) {
        if x >= 0 && y >= 0 {
            let (ux, uy) = (x as usize, y as usize);
            if ux < self.width && uy < self.height {
                let idx = (uy * self.width + ux) * 3;
                self.pixels[idx] = c.r;
                self.pixels[idx + 1] = c.g;
                self.pixels[idx + 2] = c.b;
            }
        }
    }

    /// Fills the entire canvas with `c`.
    pub fn fill(&mut self, c: Color) -> &mut Self {
        for chunk in self.pixels.chunks_exact_mut(3) {
            chunk[0] = c.r;
            chunk[1] = c.g;
            chunk[2] = c.b;
        }
        self
    }

    /// Maps a normalized `[0, 1]` x-value to pixel x-coordinate.
    #[must_use]
    pub fn to_screen_x(&self, val: f64) -> i32 {
        (val * self.width.saturating_sub(1) as f64) as i32
    }

    /// Maps a normalized `[0, 1]` y-value to pixel y-coordinate (origin at bottom-left).
    #[must_use]
    pub fn to_screen_y(&self, val: f64) -> i32 {
        let max_y = self.height.saturating_sub(1) as f64;
        (max_y as i32) - (val * max_y) as i32
    }

    /// Draws a Bresenham line between `(x0, y0)` and `(x1, y1)`.
    pub fn draw_line(&mut self, mut x0: i32, mut y0: i32, x1: i32, y1: i32, c: Color) {
        let dx = (x1 - x0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let dy = -(y1 - y0).abs();
        let sy = if y0 < y1 { 1 } else { -1 };
        let mut err = dx + dy;

        loop {
            self.set_pixel(x0, y0, c);
            if x0 == x1 && y0 == y1 {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x0 += sx;
            }
            if e2 <= dx {
                err += dx;
                y0 += sy;
            }
        }
    }

    /// Draws a filled block centered at `(cx, cy)` with approximate size `w x h`.
    pub fn draw_block(&mut self, cx: i32, cy: i32, w: i32, h: i32, c: Color) {
        let half_w = w / 2;
        let half_h = h / 2;
        for dx in -half_w..=half_w {
            for dy in -half_h..=half_h {
                self.set_pixel(cx + dx, cy + dy, c);
            }
        }
    }

    /// Writes the canvas as a binary P6 `.ppm` image file.
    pub fn save_ppm<P: AsRef<Path>>(&self, path: P) -> io::Result<()> {
        let file = File::create(path)?;
        let mut writer = BufWriter::new(file);
        writeln!(writer, "P6\n{} {}\n255", self.width, self.height)?;
        writer.write_all(&self.pixels)?;
        writer.flush()
    }

    /// Vertically stacks `top` above `bottom` separated by a `gap`-pixel band filled with `gap_color`.
    #[must_use]
    pub fn vstack(top: &Self, bottom: &Self, gap: usize, gap_color: Color) -> Self {
        let width = top.width.max(bottom.width);
        let height = top.height + gap + bottom.height;
        let mut out = Self::new(width, height);
        out.fill(gap_color);

        for y in 0..top.height {
            let src_start = y * top.width * 3;
            let dst_start = y * width * 3;
            out.pixels[dst_start..dst_start + top.width * 3]
                .copy_from_slice(&top.pixels[src_start..src_start + top.width * 3]);
        }

        let bottom_y_offset = top.height + gap;
        for y in 0..bottom.height {
            let src_start = y * bottom.width * 3;
            let dst_start = (bottom_y_offset + y) * width * 3;
            out.pixels[dst_start..dst_start + bottom.width * 3]
                .copy_from_slice(&bottom.pixels[src_start..src_start + bottom.width * 3]);
        }

        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn fill_and_bounds_safety() {
        let mut c = Canvas::new(10, 8);
        c.fill(Color::BLUE);
        assert_eq!(c.get_pixel(0, 0), Some(Color::BLUE));
        assert_eq!(c.get_pixel(9, 7), Some(Color::BLUE));
        assert_eq!(c.get_pixel(10, 0), None);
        c.set_pixel(-1, -1, Color::red_for_test());
        c.set_pixel(100, 100, Color::WHITE);
    }

    #[test]
    fn draw_line_and_save_ppm() {
        let mut c = Canvas::new(16, 16);
        c.fill(Color::BLACK);
        c.draw_line(0, 0, 15, 15, Color::WHITE);
        assert_eq!(c.get_pixel(0, 0), Some(Color::WHITE));
        assert_eq!(c.get_pixel(8, 8), Some(Color::WHITE));
        assert_eq!(c.get_pixel(15, 15), Some(Color::WHITE));

        let mut path = std::env::temp_dir();
        path.push(format!("chaos_logistic_canvas_test_{}.ppm", std::process::id()));
        c.save_ppm(&path).expect("save_ppm should succeed");

        let bytes = fs::read(&path).expect("should read saved ppm");
        let _ = fs::remove_file(&path);
        let header = b"P6\n16 16\n255\n";
        assert!(bytes.starts_with(header));
        assert_eq!(bytes.len(), header.len() + 16 * 16 * 3);
    }

    #[test]
    fn vstack_combines_canvases_with_gap() {
        let mut top = Canvas::new(4, 2);
        top.fill(Color::WHITE);
        let mut bottom = Canvas::new(4, 3);
        bottom.fill(Color::BLUE);

        let stacked = Canvas::vstack(&top, &bottom, 2, Color::GRAY);
        assert_eq!(stacked.width(), 4);
        assert_eq!(stacked.height(), 7);
        assert_eq!(stacked.get_pixel(0, 0), Some(Color::WHITE));
        assert_eq!(stacked.get_pixel(0, 2), Some(Color::GRAY));
        assert_eq!(stacked.get_pixel(0, 4), Some(Color::BLUE));
        assert_eq!(stacked.get_pixel(3, 6), Some(Color::BLUE));
    }
}

#[cfg(test)]
impl Color {
    const fn red_for_test() -> Self {
        Self::new(255, 0, 0)
    }
}
