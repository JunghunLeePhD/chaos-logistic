//! RGB color representation, interpolation, and theme palette.

/// 24-bit RGB color.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Color {
    pub const BLACK: Self = Self::new(0, 0, 0);
    pub const GRAY: Self = Self::new(100, 100, 100);
    pub const WHITE: Self = Self::new(255, 255, 255);
    pub const BLUE: Self = Self::new(170, 220, 255);
    pub const GOLD: Self = Self::new(255, 215, 0);

    /// Creates a new RGB color.
    #[must_use]
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    /// Converts to a 3-byte `[r, g, b]` array.
    #[must_use]
    pub const fn to_rgb(self) -> [u8; 3] {
        [self.r, self.g, self.b]
    }

    /// Creates a [`Color`] from a `[r, g, b]` array.
    #[must_use]
    pub const fn from_rgb(rgb: [u8; 3]) -> Self {
        Self::new(rgb[0], rgb[1], rgb[2])
    }

    /// Linearly interpolates between `start` and `end`, clamping `t` to `0.0..=1.0`.
    #[must_use]
    pub fn lerp(start: Self, end: Self, t: f64) -> Self {
        let t = t.clamp(0.0, 1.0);
        let lerp_ch = |a: u8, b: u8| -> u8 {
            let a = f64::from(a);
            let b = f64::from(b);
            (a + t * (b - a)).round().clamp(0.0, 255.0) as u8
        };
        Self::new(
            lerp_ch(start.r, end.r),
            lerp_ch(start.g, end.g),
            lerp_ch(start.b, end.b),
        )
    }
}

/// Color theme shared by plots, animations, and the GUI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    pub background: Color,
    pub guide: Color,
    pub curve: Color,
    pub orbit_start: Color,
    pub orbit_end: Color,
}

impl Default for Palette {
    fn default() -> Self {
        Self {
            background: Color::BLACK,
            guide: Color::GRAY,
            curve: Color::WHITE,
            orbit_start: Color::new(50, 110, 220),
            orbit_end: Color::new(255, 180, 40),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn color_lerp_endpoints_and_midpoint() {
        let a = Color::new(0, 100, 200);
        let b = Color::new(100, 200, 100);
        assert_eq!(Color::lerp(a, b, 0.0), a);
        assert_eq!(Color::lerp(a, b, 1.0), b);
        assert_eq!(Color::lerp(a, b, 0.5), Color::new(50, 150, 150));
        assert_eq!(Color::lerp(a, b, -0.5), a);
        assert_eq!(Color::lerp(a, b, 2.0), b);
    }

    #[test]
    fn palette_default_uses_cool_to_warm_orbit_gradient() {
        let p = Palette::default();
        assert_eq!(p.background, Color::BLACK);
        assert_eq!(p.guide, Color::GRAY);
        assert_eq!(p.curve, Color::WHITE);
        assert_eq!(p.orbit_start, Color::new(50, 110, 220));
        assert_eq!(p.orbit_end, Color::new(255, 180, 40));
    }
}
