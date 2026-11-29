//! Bottom status bar widget displaying live parameter and orbit readouts.

use super::state::{AppState, GuiMode, OrbitCanvasView};
use egui::Ui;

/// Renders the bottom status bar with live parameter and orbit readouts.
pub fn show_status_bar(ui: &mut Ui, state: &AppState) {
    let (r, x0) = state.effective_r_and_x0();
    let max_f = state.max_frame();
    let tail = state.orbit_tail_summary();

    ui.horizontal_wrapped(|ui| {
        if state.mode == GuiMode::OrbitTrace {
            ui.strong(match state.orbit_canvas_view {
                OrbitCanvasView::Cobweb => "Cobweb Diagram",
                OrbitCanvasView::Bifurcation => "Bifurcation Diagram",
            });
        } else {
            ui.strong(state.mode.label());
        }
        ui.separator();
        ui.label(format!("r = {r:.4}"));
        ui.separator();
        if state.x0_locked && state.mode == GuiMode::OrbitTrace {
            ui.label(format!("x0 = {x0:.4} (fixed)"));
        } else {
            ui.label(format!("x0 = {x0:.4}"));
        }
        ui.separator();
        ui.label(format!("frame {}/{}", state.frame, max_f));
        ui.separator();
        ui.label(format!(
            "Orbit steps: {}..{}",
            state.params.skip_transient,
            state.params.skip_transient + state.params.iterations
        ));
        ui.separator();
        ui.label(format!("{} fps", state.fps));
        ui.separator();
        ui.label(format!("orbit tail: [{tail}]"));
        ui.separator();
        ui.weak(format!("v{}", crate::VERSION));
    });
}
