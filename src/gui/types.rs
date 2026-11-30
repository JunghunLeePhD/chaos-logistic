//! Shared GUI enums and dynamical regime presets.

use crate::animation::Mode;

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
    Preset {
        name: "Fixed Point (r=2.5)",
        r: 2.5,
        x0: 0.2,
    },
    Preset {
        name: "Period-2 (r=3.2)",
        r: 3.2,
        x0: 0.5,
    },
    Preset {
        name: "Period-4 (r=3.5)",
        r: 3.5,
        x0: 0.5,
    },
    Preset {
        name: "Period-3 Window (r=3.83)",
        r: 3.83,
        x0: 0.5,
    },
    Preset {
        name: "Chaotic (r=3.9)",
        r: 3.9,
        x0: 0.5,
    },
];
