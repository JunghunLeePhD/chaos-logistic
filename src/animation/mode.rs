//! Simulation mode metadata and stateless scene parameter definitions.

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lerp_and_scene_params_frame_mapping_work() {
        assert!((lerp(1.0, 4.0, 0.5) - 2.5).abs() < 1e-12);

        let params = SceneParams {
            iterations: 100,
            total_frames: 11,
            r: 3.2,
            x0: 0.4,
            r_start: 1.0,
            r_end: 4.0,
            x_start: 0.0,
            x_end: 1.0,
            ..SceneParams::default()
        };

        assert_eq!(params.max_frame(Mode::CobwebTrace), 99);
        assert_eq!(params.max_frame(Mode::StripTrace), 100);
        assert_eq!(params.max_frame(Mode::BifurcationGrowth), 10);

        let (r_mid, x0_mid) = params.effective_r_and_x0(Mode::CobwebParameterSweep, 5);
        assert!((r_mid - 2.5).abs() < 1e-12);
        assert!((x0_mid - 0.4).abs() < 1e-12);

        let (r_init, x0_init) = params.effective_r_and_x0(Mode::StripInitialSweep, 5);
        assert!((r_init - 3.2).abs() < 1e-12);
        assert!((x0_init - 0.5).abs() < 1e-12);
    }
}
