//! Reusable canvas parameter guide lines, outlines, and drag-handle overlays.

use super::state::AppState;
use egui::Ui;

/// Draws the vertical `x0` guide line and optional `(x0, x0)` marker dot.
pub fn draw_x0_guide(
    painter: &egui::Painter,
    rect: egui::Rect,
    x0: f64,
    active: bool,
    with_dot: bool,
    stroke_w: f32,
    dot_r: f32,
) {
    let x0_clamped = x0.clamp(0.0, 1.0) as f32;
    let x0_px = rect.left() + x0_clamped * rect.width();
    let alpha = if active { 220 } else { 130 };
    let color = egui::Color32::from_rgba_unmultiplied(0, 220, 255, alpha);
    painter.line_segment(
        [
            egui::pos2(x0_px, rect.top()),
            egui::pos2(x0_px, rect.bottom()),
        ],
        egui::Stroke::new(stroke_w, color),
    );
    if with_dot {
        let x0_py = rect.bottom() - x0_clamped * rect.height();
        painter.circle_filled(egui::pos2(x0_px, x0_py), dot_r, color);
    }
}

/// Draws the horizontal `r` guide line on a bifurcation diagram rect.
pub fn draw_bifurcation_r_guide(
    painter: &egui::Painter,
    rect: egui::Rect,
    r: f64,
    r_start: f64,
    r_end: f64,
    active: bool,
    stroke_w: f32,
) {
    let r_span = r_end - r_start;
    if r_span.abs() <= 1e-9 {
        return;
    }
    let t = ((r - r_start) / r_span).clamp(0.0, 1.0) as f32;
    let y = rect.bottom() - t * rect.height();
    let alpha = if active { 210 } else { 130 };
    painter.line_segment(
        [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
        egui::Stroke::new(
            stroke_w,
            egui::Color32::from_rgba_unmultiplied(255, 255, 255, alpha),
        ),
    );
}

/// Draws the subtle resize-outline border around a main canvas rect.
pub fn draw_canvas_outline(painter: &egui::Painter, rect: egui::Rect, highlighted: bool) {
    painter.rect_stroke(
        rect,
        0.0,
        egui::Stroke::new(
            1.0_f32,
            egui::Color32::from_rgba_unmultiplied(
                180,
                180,
                180,
                if highlighted { 190 } else { 90 },
            ),
        ),
    );
}

/// Positions a canvas inside `avail` using normalized coordinates `pos_norm`.
pub fn show_positioned_canvas(
    ui: &mut Ui,
    avail: egui::Vec2,
    draw_size: egui::Vec2,
    pos_norm: [f32; 2],
    add_contents: impl FnOnce(&mut Ui) -> egui::Rect,
) -> egui::Rect {
    let travel_x = (avail.x - draw_size.x).max(0.0);
    let travel_y = (avail.y - draw_size.y).max(0.0);
    let pad_x = pos_norm[0].clamp(0.0, 1.0) * travel_x;
    let pad_y = pos_norm[1].clamp(0.0, 1.0) * travel_y;
    ui.horizontal(|ui| {
        if pad_x > 0.0 {
            ui.add_space(pad_x);
        }
        ui.vertical(|ui| {
            if pad_y > 0.0 {
                ui.add_space(pad_y);
            }
            add_contents(ui)
        })
        .inner
    })
    .inner
}

/// Renders the hover-revealed top drag handle used to reposition the main canvas.
pub fn show_main_drag_handle(
    ui: &mut Ui,
    main_rect: egui::Rect,
    draw_size: egui::Vec2,
    avail: egui::Vec2,
    state: &mut AppState,
) {
    let handle_size = egui::vec2(52.0_f32.min(main_rect.width() * 0.4), 14.0);
    if handle_size.x < 16.0 {
        return;
    }
    let handle_rect = egui::Rect::from_center_size(
        egui::pos2(main_rect.center().x, main_rect.top() + handle_size.y * 0.5),
        handle_size,
    );
    let handle_resp = ui.put(handle_rect, egui::Label::new("").sense(egui::Sense::drag()));

    let pointer_over_canvas = ui
        .ctx()
        .pointer_hover_pos()
        .is_some_and(|pos| main_rect.contains(pos));
    let visible = pointer_over_canvas || handle_resp.hovered() || handle_resp.dragged();

    if handle_resp.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        let delta = handle_resp.drag_delta();
        let travel_x = (avail.x - draw_size.x).max(0.0);
        let travel_y = (avail.y - draw_size.y).max(0.0);
        if travel_x > 0.0 {
            state.main_canvas_pos_norm[0] =
                (state.main_canvas_pos_norm[0] + delta.x / travel_x).clamp(0.0, 1.0);
        }
        if travel_y > 0.0 {
            state.main_canvas_pos_norm[1] =
                (state.main_canvas_pos_norm[1] + delta.y / travel_y).clamp(0.0, 1.0);
        }
    } else if handle_resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
    }

    if visible {
        let bg_alpha = if handle_resp.dragged() {
            220
        } else if handle_resp.hovered() {
            190
        } else {
            130
        };
        let fg_alpha = if handle_resp.hovered() || handle_resp.dragged() {
            240
        } else {
            180
        };
        ui.painter().rect(
            handle_rect,
            5.0,
            egui::Color32::from_rgba_unmultiplied(30, 34, 42, bg_alpha),
            egui::Stroke::new(
                1.0_f32,
                egui::Color32::from_rgba_unmultiplied(200, 210, 225, fg_alpha),
            ),
        );
        let center = handle_rect.center();
        for dx in [-8.0_f32, 0.0, 8.0] {
            ui.painter().circle_filled(
                egui::pos2(center.x + dx, center.y),
                1.5_f32,
                egui::Color32::from_rgba_unmultiplied(230, 235, 245, fg_alpha),
            );
        }
    }
}
