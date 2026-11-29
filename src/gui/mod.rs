//! Interactive `eframe`/`egui` GUI for exploring and exporting Logistic Map visualizations.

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gui::state::GuiMode;
    use crate::gui::viewport::{
        bifurcation_r_from_cursor, cobweb_x_from_cursor, is_near_bifurcation_r,
        is_near_initial_point, is_near_logistic_curve,
    };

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
                let bif = app
                    .viewport
                    .bifurcation_canvas()
                    .expect("bifurcation canvas should be rendered in OrbitTrace mode");
                assert_eq!(bif.width(), 120);
                assert_eq!(bif.height(), 120);
            } else {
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

        // For r=3.2 at x=0.5 (x=200), y = 3.2 * 0.25 = 0.8 -> py = 250 - 0.8 * 200 = 90.
        assert!(is_near_logistic_curve(egui::pos2(200.0, 90.0), rect, 3.2));
        assert!(!is_near_logistic_curve(egui::pos2(200.0, 150.0), rect, 3.2));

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
    fn canvas_single_click_toggles_playback_in_egui() {
        let mut state = AppState::default();
        state.toggle_playback();
        assert!(state.playing);
        assert_eq!(state.frame, 0);

        state.toggle_playback();
        assert!(!state.playing);

        let ctx = egui::Context::default();
        let mut app = ChaosApp::default();
        app.state.params.width = 200;
        app.state.params.height = 200;
        app.state.params.iterations = 10;

        let mut input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(900.0, 600.0),
            )),
            ..Default::default()
        };
        let _ = ctx.run(input.clone(), |ctx| app.render_ui(ctx));
        assert!(!app.state.playing);

        // Click on the centered Cobweb canvas (away from x0=0.5 center at ~450).
        let click_pos = egui::pos2(360.0, 300.0);
        input.events = vec![
            egui::Event::PointerMoved(click_pos),
            egui::Event::PointerButton {
                pos: click_pos,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ];
        let _ = ctx.run(input.clone(), |ctx| app.render_ui(ctx));

        input.events = vec![egui::Event::PointerButton {
            pos: click_pos,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }];
        let _ = ctx.run(input, |ctx| app.render_ui(ctx));
        assert!(app.state.playing);
    }

    #[test]
    fn canvas_right_click_toggles_settings_in_egui() {
        let ctx = egui::Context::default();
        let mut app = ChaosApp::default();
        app.state.params.width = 200;
        app.state.params.height = 200;
        app.state.params.iterations = 10;

        let mut input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(900.0, 600.0),
            )),
            ..Default::default()
        };
        let _ = ctx.run(input.clone(), |ctx| app.render_ui(ctx));
        assert!(!app.state.settings_open);

        let click_pos = egui::pos2(360.0, 300.0);
        input.events = vec![
            egui::Event::PointerMoved(click_pos),
            egui::Event::PointerButton {
                pos: click_pos,
                button: egui::PointerButton::Secondary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ];
        let _ = ctx.run(input.clone(), |ctx| app.render_ui(ctx));

        input.events = vec![egui::Event::PointerButton {
            pos: click_pos,
            button: egui::PointerButton::Secondary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }];
        let _ = ctx.run(input, |ctx| app.render_ui(ctx));
        assert!(app.state.settings_open);
    }

    #[test]
    fn pip_canvas_click_toggles_orbit_canvas_view_in_egui() {
        use crate::gui::state::OrbitCanvasView;

        let ctx = egui::Context::default();
        let mut app = ChaosApp::default();
        app.state.params.width = 200;
        app.state.params.height = 200;
        app.state.params.iterations = 10;

        let mut input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(900.0, 600.0),
            )),
            ..Default::default()
        };
        let _ = ctx.run(input.clone(), |ctx| app.render_ui(ctx));
        assert_eq!(app.state.orbit_canvas_view, OrbitCanvasView::Cobweb);

        // Click on the bottom-right PiP thumbnail in the viewport.
        let pip_pos = egui::pos2(810.0, 490.0);
        input.events = vec![
            egui::Event::PointerMoved(pip_pos),
            egui::Event::PointerButton {
                pos: pip_pos,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ];
        let _ = ctx.run(input.clone(), |ctx| app.render_ui(ctx));

        input.events = vec![egui::Event::PointerButton {
            pos: pip_pos,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }];
        let _ = ctx.run(input.clone(), |ctx| app.render_ui(ctx));
        assert_eq!(app.state.orbit_canvas_view, OrbitCanvasView::Bifurcation);
    }

    #[test]
    fn parameter_drag_outside_main_canvas_does_not_change_params() {
        use crate::gui::state::OrbitCanvasView;

        let ctx = egui::Context::default();
        let mut app = ChaosApp::default();
        app.state.params.width = 200;
        app.state.params.height = 200;
        app.state.params.iterations = 10;
        app.state.set_x0_from_cursor(0.5);
        app.state.set_r_from_cursor(3.5);
        app.state.orbit_canvas_view = OrbitCanvasView::Bifurcation;

        let mut input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(900.0, 600.0),
            )),
            ..Default::default()
        };
        let _ = ctx.run(input.clone(), |ctx| app.render_ui(ctx));

        let initial_x0 = app.state.params.x0;
        let initial_r = app.state.params.r;

        // Click and drag in the empty margin to the left of the centered ~562x562 canvas.
        let outside_start = egui::pos2(40.0, 300.0);
        let outside_end = egui::pos2(80.0, 200.0);
        input.events = vec![
            egui::Event::PointerMoved(outside_start),
            egui::Event::PointerButton {
                pos: outside_start,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ];
        let _ = ctx.run(input.clone(), |ctx| app.render_ui(ctx));

        input.events = vec![
            egui::Event::PointerMoved(outside_end),
            egui::Event::PointerButton {
                pos: outside_end,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            },
        ];
        let _ = ctx.run(input, |ctx| app.render_ui(ctx));

        assert!((app.state.params.x0 - initial_x0).abs() < 1e-12);
        assert!((app.state.params.r - initial_r).abs() < 1e-12);
    }

    #[test]
    fn pip_canvas_disabled_ignores_click_in_egui() {
        use crate::gui::state::OrbitCanvasView;

        let ctx = egui::Context::default();
        let mut app = ChaosApp::default();
        app.state.params.width = 200;
        app.state.params.height = 200;
        app.state.params.iterations = 10;
        app.state.show_pip_canvas = false;

        let mut input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(900.0, 600.0),
            )),
            ..Default::default()
        };
        let _ = ctx.run(input.clone(), |ctx| app.render_ui(ctx));
        assert_eq!(app.state.orbit_canvas_view, OrbitCanvasView::Cobweb);

        let pip_pos = egui::pos2(810.0, 490.0);
        input.events = vec![
            egui::Event::PointerMoved(pip_pos),
            egui::Event::PointerButton {
                pos: pip_pos,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ];
        let _ = ctx.run(input.clone(), |ctx| app.render_ui(ctx));

        input.events = vec![egui::Event::PointerButton {
            pos: pip_pos,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }];
        let _ = ctx.run(input, |ctx| app.render_ui(ctx));
        assert_eq!(app.state.orbit_canvas_view, OrbitCanvasView::Cobweb);
    }

    #[test]
    fn pip_canvas_drag_moves_position_without_toggling_view() {
        use crate::gui::state::OrbitCanvasView;

        let ctx = egui::Context::default();
        let mut app = ChaosApp::default();
        app.state.params.width = 200;
        app.state.params.height = 200;
        app.state.params.iterations = 10;

        let mut input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(900.0, 600.0),
            )),
            ..Default::default()
        };
        let _ = ctx.run(input.clone(), |ctx| app.render_ui(ctx));
        assert_eq!(app.state.pip_pos_norm, [1.0, 1.0]);

        let start = egui::pos2(810.0, 490.0);
        let moved = egui::pos2(80.0, 300.0);
        input.events = vec![
            egui::Event::PointerMoved(start),
            egui::Event::PointerButton {
                pos: start,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ];
        let _ = ctx.run(input.clone(), |ctx| app.render_ui(ctx));

        input.events = vec![egui::Event::PointerMoved(moved)];
        let _ = ctx.run(input.clone(), |ctx| app.render_ui(ctx));

        input.events = vec![egui::Event::PointerButton {
            pos: moved,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }];
        let _ = ctx.run(input, |ctx| app.render_ui(ctx));

        assert!(app.state.pip_pos_norm[0] < 1.0);
        assert!(app.state.pip_pos_norm[1] < 1.0);
        assert_eq!(app.state.orbit_canvas_view, OrbitCanvasView::Cobweb);
    }

    #[test]
    fn pip_canvas_edge_drag_resizes_without_toggling_view() {
        use crate::gui::state::OrbitCanvasView;

        let ctx = egui::Context::default();
        let mut app = ChaosApp::default();
        app.state.params.width = 200;
        app.state.params.height = 200;
        app.state.params.iterations = 10;

        let mut input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(900.0, 600.0),
            )),
            ..Default::default()
        };
        let _ = ctx.run(input.clone(), |ctx| app.render_ui(ctx));
        let initial_scale = app.state.pip_scale_frac;

        // Top-left edge of the bottom-right PiP (~745, 423) dragged outward to (700, 380).
        let edge_start = egui::pos2(747.0, 425.0);
        let edge_end = egui::pos2(700.0, 380.0);
        input.events = vec![
            egui::Event::PointerMoved(edge_start),
            egui::Event::PointerButton {
                pos: edge_start,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ];
        let _ = ctx.run(input.clone(), |ctx| app.render_ui(ctx));

        input.events = vec![egui::Event::PointerMoved(edge_end)];
        let _ = ctx.run(input.clone(), |ctx| app.render_ui(ctx));

        input.events = vec![egui::Event::PointerButton {
            pos: edge_end,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }];
        let _ = ctx.run(input, |ctx| app.render_ui(ctx));

        assert!(app.state.pip_scale_frac > initial_scale);
        assert_eq!(app.state.orbit_canvas_view, OrbitCanvasView::Cobweb);
    }

    #[test]
    fn reset_canvas_sizes_restores_main_and_pip_defaults() {
        let mut state = AppState::default();
        let default_w = state.params.width;
        let default_h = state.params.height;
        let default_pip_scale = state.pip_scale_frac;

        state.params.width = 480;
        state.params.height = 360;
        state.pip_scale_frac = 0.42;
        state.main_canvas_scale = [0.7, 0.8];
        state.main_canvas_pos_norm = [0.2, 0.9];
        state.dirty = false;

        state.reset_canvas_sizes();
        assert_eq!(state.params.width, default_w);
        assert_eq!(state.params.height, default_h);
        assert!((state.pip_scale_frac - default_pip_scale).abs() < 1e-6);
        assert_eq!(state.main_canvas_scale, [1.0, 1.0]);
        assert_eq!(state.main_canvas_pos_norm, [0.5, 0.5]);
        assert!(state.dirty);
    }

    #[test]
    fn main_canvas_top_handle_drag_repositions_without_resizing_or_playing() {
        let ctx = egui::Context::default();
        let mut app = ChaosApp::default();
        app.state.params.width = 200;
        app.state.params.height = 200;
        app.state.params.iterations = 10;
        app.state.main_canvas_scale = [0.7, 0.7];

        let mut input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(900.0, 600.0),
            )),
            ..Default::default()
        };
        let _ = ctx.run(input.clone(), |ctx| app.render_ui(ctx));
        assert_eq!(app.state.main_canvas_pos_norm, [0.5, 0.5]);

        // At 0.7 scale on 884x562 avail, draw_size ~393x393, centered at x=450, top ~92.5.
        let handle_start = egui::pos2(450.0, 98.0);
        let handle_end = egui::pos2(360.0, 138.0);
        input.events = vec![
            egui::Event::PointerMoved(handle_start),
            egui::Event::PointerButton {
                pos: handle_start,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ];
        let _ = ctx.run(input.clone(), |ctx| app.render_ui(ctx));

        input.events = vec![egui::Event::PointerMoved(handle_end)];
        let _ = ctx.run(input.clone(), |ctx| app.render_ui(ctx));

        input.events = vec![egui::Event::PointerButton {
            pos: handle_end,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }];
        let _ = ctx.run(input, |ctx| app.render_ui(ctx));

        assert!(app.state.main_canvas_pos_norm[0] < 0.5);
        assert!(app.state.main_canvas_pos_norm[1] > 0.5);
        assert_eq!(app.state.main_canvas_scale, [0.7, 0.7]);
        assert!(!app.state.playing);
    }

    #[test]
    fn pip_canvas_renders_parameter_guide_lines() {
        use crate::gui::state::OrbitCanvasView;

        let ctx = egui::Context::default();
        let mut app = ChaosApp::default();
        app.state.params.width = 200;
        app.state.params.height = 200;
        app.state.params.iterations = 10;
        app.state.set_x0_from_cursor(0.4);
        app.state.set_r_from_cursor(3.2);

        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(900.0, 600.0),
            )),
            ..Default::default()
        };

        // Main = Cobweb => PiP = Bifurcation (should paint cyan x0 vertical + white r horizontal inside PiP).
        app.state.orbit_canvas_view = OrbitCanvasView::Cobweb;
        let out_cobweb = ctx.run(input.clone(), |ctx| app.render_ui(ctx));
        let pip_rect = egui::Rect::from_min_max(egui::pos2(745.0, 423.0), egui::pos2(880.0, 558.0));
        let has_pip_shapes = |out: &egui::FullOutput| -> usize {
            out.shapes
                .iter()
                .filter(|cs| {
                    let b = cs.shape.visual_bounding_rect();
                    pip_rect.intersects(b)
                        && (b.width() <= 4.0 || b.height() <= 4.0)
                })
                .count()
        };
        assert!(has_pip_shapes(&out_cobweb) >= 2);

        // Main = Bifurcation => PiP = Cobweb (should paint cyan x0 vertical + dot inside PiP).
        app.state.orbit_canvas_view = OrbitCanvasView::Bifurcation;
        let out_bif = ctx.run(input, |ctx| app.render_ui(ctx));
        assert!(has_pip_shapes(&out_bif) >= 1);
    }

    #[test]
    fn main_canvas_outline_drag_resizes_without_toggling_playback() {
        let ctx = egui::Context::default();
        let mut app = ChaosApp::default();
        app.state.params.width = 200;
        app.state.params.height = 200;
        app.state.params.iterations = 10;

        let mut input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(900.0, 600.0),
            )),
            ..Default::default()
        };
        let _ = ctx.run(input.clone(), |ctx| app.render_ui(ctx));
        assert_eq!(app.state.main_canvas_scale, [1.0, 1.0]);

        // Centered ~562x562 main canvas has right outline around x=731.
        let edge_start = egui::pos2(730.0, 300.0);
        let edge_end = egui::pos2(650.0, 300.0);
        input.events = vec![
            egui::Event::PointerMoved(edge_start),
            egui::Event::PointerButton {
                pos: edge_start,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ];
        let _ = ctx.run(input.clone(), |ctx| app.render_ui(ctx));

        input.events = vec![egui::Event::PointerMoved(edge_end)];
        let _ = ctx.run(input.clone(), |ctx| app.render_ui(ctx));

        input.events = vec![egui::Event::PointerButton {
            pos: edge_end,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }];
        let _ = ctx.run(input, |ctx| app.render_ui(ctx));

        assert!(app.state.main_canvas_scale[0] < 1.0);
        assert!(!app.state.playing);
    }

    #[test]
    fn bifurcation_cursor_maps_y_to_r() {
        let rect = egui::Rect::from_min_size(egui::pos2(0.0, 100.0), egui::vec2(200.0, 300.0));
        assert!((bifurcation_r_from_cursor(400.0, rect, 1.0, 4.0) - 1.0).abs() < 1e-6);
        assert!((bifurcation_r_from_cursor(250.0, rect, 1.0, 4.0) - 2.5).abs() < 1e-6);
        assert!((bifurcation_r_from_cursor(100.0, rect, 1.0, 4.0) - 4.0).abs() < 1e-6);
        assert!(is_near_bifurcation_r(250.0, rect, 2.5, 1.0, 4.0));
        assert!(!is_near_bifurcation_r(200.0, rect, 2.5, 1.0, 4.0));

        let mut state = AppState::default();
        state.set_r_from_cursor(3.25);
        assert!((state.params.r - 3.25).abs() < 1e-12);
        assert!(state.selected_preset.is_none());
        assert!(state.dirty);
    }
}
