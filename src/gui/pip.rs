//! Picture-in-Picture (PiP) secondary canvas overlay widget.

use super::geometry::{hit_rect_edges, resize_cursor_for_edges, RectEdges};
use super::overlays::{draw_bifurcation_r_guide, draw_x0_guide};
use super::state::{AppState, OrbitCanvasView};
use egui::{Image, TextureHandle, Ui};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PipDragMode {
    Move,
    Resize(RectEdges),
}

fn pip_cursor_for_mode(mode: PipDragMode, dragging: bool) -> egui::CursorIcon {
    match mode {
        PipDragMode::Move => {
            if dragging {
                egui::CursorIcon::Grabbing
            } else {
                egui::CursorIcon::Grab
            }
        }
        PipDragMode::Resize(edges) => resize_cursor_for_edges(edges),
    }
}

/// Renders the movable, resizable PiP thumbnail and its parameter guide lines.
pub(super) fn show_pip_canvas(
    ui: &mut Ui,
    pip_tex: &TextureHandle,
    main_rect: egui::Rect,
    bounds_rect: egui::Rect,
    state: &mut AppState,
) {
    let pip_tex_size = pip_tex.size_vec2();
    if pip_tex_size.x <= 0.0 || pip_tex_size.y <= 0.0 {
        return;
    }
    if main_rect.width() < 120.0 || main_rect.height() < 120.0 {
        return;
    }

    let frac = state.pip_scale_frac.clamp(0.12, 0.50);
    let base_dim = bounds_rect.width().min(bounds_rect.height()).max(1.0);
    let side = (base_dim * frac).max(24.0);
    let pip_size = egui::vec2(side, side);
    let margin = 12.0_f32;
    let min_x = bounds_rect.left() + margin;
    let max_x = (bounds_rect.right() - pip_size.x - margin).max(min_x);
    let min_y = bounds_rect.top() + margin;
    let max_y = (bounds_rect.bottom() - pip_size.y - margin).max(min_y);
    let travel_x = max_x - min_x;
    let travel_y = max_y - min_y;

    let pip_min = egui::pos2(
        min_x + state.pip_pos_norm[0].clamp(0.0, 1.0) * travel_x,
        min_y + state.pip_pos_norm[1].clamp(0.0, 1.0) * travel_y,
    );
    let pip_rect = egui::Rect::from_min_size(pip_min, pip_size);

    let pip_resp = ui.put(
        pip_rect,
        Image::new((pip_tex.id(), pip_size)).sense(egui::Sense::click_and_drag()),
    );
    let pip_drag_id = pip_resp.id.with("pip_drag_mode");

    if pip_resp.drag_started() {
        let origin = ui
            .input(|i| i.pointer.press_origin())
            .or_else(|| pip_resp.interact_pointer_pos());
        let mode = origin
            .and_then(|pos| hit_rect_edges(pos, pip_rect, 8.0))
            .map_or(PipDragMode::Move, PipDragMode::Resize);
        ui.data_mut(|d| d.insert_temp(pip_drag_id, mode));
    }

    let active_mode = ui
        .data(|d| d.get_temp::<PipDragMode>(pip_drag_id))
        .unwrap_or_else(|| {
            pip_resp
                .hover_pos()
                .and_then(|pos| hit_rect_edges(pos, pip_rect, 8.0))
                .map_or(PipDragMode::Move, PipDragMode::Resize)
        });

    let border_color = if pip_resp.dragged() {
        ui.ctx()
            .set_cursor_icon(pip_cursor_for_mode(active_mode, true));
        egui::Color32::from_rgba_unmultiplied(255, 255, 255, 255)
    } else if pip_resp.hovered() {
        ui.ctx()
            .set_cursor_icon(pip_cursor_for_mode(active_mode, false));
        egui::Color32::from_rgba_unmultiplied(255, 255, 255, 230)
    } else {
        egui::Color32::from_rgba_unmultiplied(200, 200, 200, 170)
    };
    ui.painter().rect_stroke(
        pip_rect,
        2.0,
        egui::Stroke::new(1.5_f32, border_color),
    );

    match state.orbit_canvas_view {
        OrbitCanvasView::Cobweb => {
            draw_x0_guide(
                ui.painter(),
                pip_rect,
                state.params.x0,
                true,
                false,
                1.5_f32,
                0.0,
            );
            draw_bifurcation_r_guide(
                ui.painter(),
                pip_rect,
                state.params.r,
                state.params.r_start,
                state.params.r_end,
                true,
                1.5_f32,
            );
        }
        OrbitCanvasView::Bifurcation => {
            draw_x0_guide(
                ui.painter(),
                pip_rect,
                state.params.x0,
                true,
                true,
                1.5_f32,
                3.0_f32,
            );
        }
    }

    if pip_resp.secondary_clicked() {
        state.settings_open = !state.settings_open;
    } else if pip_resp.dragged() {
        let delta = pip_resp.drag_delta();
        match active_mode {
            PipDragMode::Move => {
                if travel_x > 0.0 {
                    state.pip_pos_norm[0] =
                        (state.pip_pos_norm[0] + delta.x / travel_x).clamp(0.0, 1.0);
                }
                if travel_y > 0.0 {
                    state.pip_pos_norm[1] =
                        (state.pip_pos_norm[1] + delta.y / travel_y).clamp(0.0, 1.0);
                }
            }
            PipDragMode::Resize(edges) => {
                let dx = if edges.left {
                    -delta.x
                } else if edges.right {
                    delta.x
                } else {
                    0.0
                };
                let dy = if edges.top {
                    -delta.y
                } else if edges.bottom {
                    delta.y
                } else {
                    0.0
                };
                let size_delta = if (edges.left || edges.right) && (edges.top || edges.bottom) {
                    0.5 * (dx + dy)
                } else if edges.left || edges.right {
                    dx
                } else {
                    dy
                };
                state.pip_scale_frac =
                    (state.pip_scale_frac + size_delta / base_dim).clamp(0.12, 0.50);
            }
        }
    } else if pip_resp.clicked() {
        ui.data_mut(|d| d.remove::<PipDragMode>(pip_drag_id));
        state.toggle_orbit_canvas_view();
    }

    if pip_resp.drag_stopped() {
        ui.data_mut(|d| d.remove::<PipDragMode>(pip_drag_id));
    }
}
