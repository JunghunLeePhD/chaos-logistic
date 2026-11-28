//! Interactive `eframe`/`egui` GUI for exploring and exporting Logistic Map visualizations.

pub mod controls;
pub mod settings;
pub mod state;
pub mod viewport;

use controls::show_controls;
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

        egui::TopBottomPanel::top("controls_panel").show(ctx, |ui| {
            egui::ScrollArea::horizontal().show(ui, |ui| {
                show_controls(ui, &mut self.state);
            });
        });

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gui::state::GuiMode;
    use crate::gui::viewport::{bifurcation_r_from_cursor, cobweb_x_from_cursor, is_near_initial_point};

    #[test]
    fn headless_gui_renders_all_modes() {
        let ctx = egui::Context::default();
        let mut app = ChaosApp::default();
        app.state.params.width = 120;
        app.state.params.height = 120;
        app.state.params.strip_height = 24;
        app.state.params.iterations = 10;
        app.state.params.total_frames = 5;

        for mode in GuiMode::ALL {
            app.state.set_mode(mode);
            let _ = ctx.run(egui::RawInput::default(), |ctx| {
                app.render_ui(ctx);
            });
            let canvas = app.viewport.canvas().expect("canvas should be rendered");
            assert_eq!(canvas.width(), 120);
            assert_eq!(canvas.height(), 120);
            if mode == GuiMode::OrbitTrace {
                let strip = app
                    .viewport
                    .strip_canvas()
                    .expect("strip canvas should be rendered in OrbitTrace mode");
                assert_eq!(strip.width(), 120);
                assert_eq!(strip.height(), 24);
                let bif = app
                    .viewport
                    .bifurcation_canvas()
                    .expect("bifurcation canvas should be rendered in OrbitTrace mode");
                assert_eq!(bif.width(), 120);
                assert_eq!(bif.height(), 120);
            } else {
                assert!(app.viewport.strip_canvas().is_none());
                assert!(app.viewport.bifurcation_canvas().is_none());
            }
            assert!(!app.state.dirty);
        }
    }

    #[test]
    fn cobweb_initial_point_hit_test_and_cursor_mapping() {
        let rect = egui::Rect::from_min_size(egui::pos2(100.0, 50.0), egui::vec2(200.0, 200.0));
        assert!((cobweb_x_from_cursor(100.0, rect) - 0.0).abs() < 1e-6);
        assert!((cobweb_x_from_cursor(200.0, rect) - 0.5).abs() < 1e-6);
        assert!((cobweb_x_from_cursor(300.0, rect) - 1.0).abs() < 1e-6);
        assert!((cobweb_x_from_cursor(50.0, rect) - 0.0).abs() < 1e-6);

        assert!(is_near_initial_point(200.0, rect, 0.5));
        assert!(is_near_initial_point(210.0, rect, 0.5));
        assert!(!is_near_initial_point(230.0, rect, 0.5));

        let mut state = AppState::default();
        state.set_x0_from_cursor(0.35);
        assert!((state.params.x0 - 0.35).abs() < 1e-12);
        assert!(state.selected_preset.is_none());
        assert!(state.dirty);
    }

    #[test]
    fn settings_window_renders_when_open() {
        let ctx = egui::Context::default();
        let mut app = ChaosApp::default();
        app.state.params.width = 100;
        app.state.params.height = 100;
        app.state.params.strip_height = 20;
        app.state.params.iterations = 5;
        app.state.settings_open = true;

        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            app.render_ui(ctx);
        });
        assert!(app.state.settings_open);
    }

    #[test]
    fn canvas_click_locks_x0_and_hold_plays() {
        let mut state = AppState::default();
        assert!(!state.playing);
        assert!(!state.x0_locked);

        state.set_x0_from_cursor(0.25);
        assert!((state.params.x0 - 0.25).abs() < 1e-12);

        // Single click toggles x0_locked without starting playback.
        state.toggle_x0_lock();
        assert!(state.x0_locked);
        assert!(!state.playing);

        // Dragging the initial point still updates x0 explicitly.
        state.set_x0_from_cursor(0.75);
        assert!((state.params.x0 - 0.75).abs() < 1e-12);

        state.toggle_x0_lock();
        assert!(!state.x0_locked);
    }

    #[test]
    fn bifurcation_cursor_maps_y_to_r() {
        let rect = egui::Rect::from_min_size(egui::pos2(0.0, 100.0), egui::vec2(200.0, 300.0));
        assert!((bifurcation_r_from_cursor(400.0, rect, 1.0, 4.0) - 1.0).abs() < 1e-6);
        assert!((bifurcation_r_from_cursor(250.0, rect, 1.0, 4.0) - 2.5).abs() < 1e-6);
        assert!((bifurcation_r_from_cursor(100.0, rect, 1.0, 4.0) - 4.0).abs() < 1e-6);

        let mut state = AppState::default();
        state.set_r_from_cursor(3.25);
        assert!((state.params.r - 3.25).abs() < 1e-12);
        assert!(state.selected_preset.is_none());
        assert!(state.dirty);
    }
}
