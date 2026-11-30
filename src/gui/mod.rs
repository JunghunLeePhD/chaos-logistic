//! Interactive `eframe`/`egui` GUI for exploring and exporting Logistic Map visualizations.

pub mod canvas_views;
pub mod controls;
pub mod exporter;
pub mod geometry;
pub mod overlays;
pub mod pip;
pub mod settings;
pub mod state;
pub mod status_bar;
pub mod types;
pub mod viewport;

#[cfg(test)]
mod tests;

use eframe::egui;
use settings::show_settings_window;
use state::AppState;
use std::time::Instant;
use viewport::{show_status_bar, CanvasViewport};

/// Top-level `eframe::App` implementation composing [`AppState`] and [`CanvasViewport`].
#[derive(Default)]
pub struct ChaosApp {
    pub state: AppState,
    pub viewport: CanvasViewport,
}

impl ChaosApp {
    /// Executes one UI frame against `ctx`.
    pub fn render_ui(&mut self, ctx: &egui::Context) {
        self.state.advance_playback(Instant::now());
        self.viewport.ensure_updated(ctx, &mut self.state);

        egui::TopBottomPanel::bottom("status_bar").show(ctx, |ui| {
            show_status_bar(ui, &self.state);
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            self.viewport.show_canvas(ui, &mut self.state);
        });

        show_settings_window(ctx, &mut self.state, &self.viewport);

        if self.state.playing || self.state.is_exporting() || self.state.dirty {
            ctx.request_repaint();
        }
    }
}

impl eframe::App for ChaosApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.render_ui(ctx);
    }
}

/// Launches the native desktop GUI window.
pub fn launch() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1200.0, 860.0])
            .with_min_inner_size([800.0, 600.0]),
        ..Default::default()
    };

    eframe::run_native(
        &format!("Chaos Logistic Map v{}", crate::VERSION),
        options,
        Box::new(|_cc| Ok(Box::new(ChaosApp::default()))),
    )
}
