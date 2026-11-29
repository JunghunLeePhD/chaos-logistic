//! Orbit range slider widget for the interactive GUI.

use egui::Ui;

pub const MAX_ORBIT_STEPS: usize = 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActiveHandle {
    Start,
    End,
}

/// Applies a new step `value` to either the start (`skip_transient`) or end (`skip + iterations`)
/// of the orbit range, preserving `iterations >= 1` and `skip + iterations <= max_steps`.
#[must_use]
pub fn apply_range_slider_value(
    skip: usize,
    iterations: usize,
    max_steps: usize,
    move_start: bool,
    value: usize,
) -> (usize, usize) {
    let max_steps = max_steps.max(1);
    let start = skip.min(max_steps - 1);
    let end = (start + iterations.max(1)).clamp(start + 1, max_steps);

    if move_start {
        let new_start = value.min(end - 1);
        (new_start, end - new_start)
    } else {
        let new_end = value.clamp(start + 1, max_steps);
        (start, new_end - start)
    }
}

pub(super) fn orbit_range_slider(
    ui: &mut Ui,
    skip_transient: &mut usize,
    iterations: &mut usize,
    max_steps: usize,
) -> bool {
    let max_steps = max_steps.max(1);
    let start = (*skip_transient).min(max_steps - 1);
    let end = (start + (*iterations).max(1)).clamp(start + 1, max_steps);

    ui.label(format!(
        "Orbit steps: {start}..{end} (skip {start}, iter {})",
        end - start
    ));

    let width = ui.available_width().min(240.0).max(80.0);
    let height = 22.0;
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(width, height),
        egui::Sense::click_and_drag(),
    );

    let pad = 7.0_f32;
    let track_left = rect.left() + pad;
    let track_right = (rect.right() - pad).max(track_left + 1.0);
    let track_w = track_right - track_left;

    let to_x = |v: usize| -> f32 {
        track_left + (v as f32 / max_steps as f32) * track_w
    };
    let to_val = |px: f32| -> usize {
        let frac = ((px - track_left) / track_w).clamp(0.0, 1.0);
        (frac * max_steps as f32).round() as usize
    };

    let x_start = to_x(start);
    let x_end = to_x(end);

    let handle_id = response.id.with("active_handle");
    if response.drag_started() || response.clicked() {
        if let Some(pos) = response.interact_pointer_pos() {
            let chosen = if pos.x <= x_start {
                ActiveHandle::Start
            } else if pos.x >= x_end {
                ActiveHandle::End
            } else if (pos.x - x_start).abs() <= (pos.x - x_end).abs() {
                ActiveHandle::Start
            } else {
                ActiveHandle::End
            };
            ui.data_mut(|d| d.insert_temp(handle_id, chosen));
        }
    }

    let mut new_skip = start;
    let mut new_iter = end - start;
    if response.dragged() || response.clicked() {
        if let Some(pos) = response.interact_pointer_pos() {
            let active = ui
                .data(|d| d.get_temp::<ActiveHandle>(handle_id))
                .unwrap_or(ActiveHandle::End);
            let val = to_val(pos.x);
            (new_skip, new_iter) = apply_range_slider_value(
                start,
                end - start,
                max_steps,
                active == ActiveHandle::Start,
                val,
            );
        }
    }

    if response.drag_stopped() {
        ui.data_mut(|d| d.remove::<ActiveHandle>(handle_id));
    }

    let changed = new_skip != *skip_transient || new_iter != *iterations;
    *skip_transient = new_skip;
    *iterations = new_iter;

    let draw_start = to_x(new_skip);
    let draw_end = to_x(new_skip + new_iter);
    let center_y = rect.center().y;
    let painter = ui.painter();
    let visuals = ui.style().interact(&response);

    painter.rect_filled(
        egui::Rect::from_min_max(
            egui::pos2(track_left, center_y - 3.0),
            egui::pos2(track_right, center_y + 3.0),
        ),
        3.0,
        ui.visuals().widgets.inactive.bg_fill,
    );
    painter.rect_filled(
        egui::Rect::from_min_max(
            egui::pos2(draw_start, center_y - 3.0),
            egui::pos2(draw_end, center_y + 3.0),
        ),
        3.0,
        ui.visuals().selection.bg_fill,
    );

    for hx in [draw_start, draw_end] {
        painter.circle(
            egui::pos2(hx, center_y),
            6.5,
            visuals.bg_fill,
            visuals.fg_stroke,
        );
    }

    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn range_slider_math_preserves_invariants() {
        assert_eq!(apply_range_slider_value(10, 90, 1000, true, 50), (50, 50));
        assert_eq!(apply_range_slider_value(10, 90, 1000, true, 150), (99, 1));
        assert_eq!(apply_range_slider_value(10, 90, 1000, false, 200), (10, 190));
        assert_eq!(apply_range_slider_value(10, 90, 1000, false, 5), (10, 1));
        assert_eq!(apply_range_slider_value(10, 90, 1000, false, 1500), (10, 990));
    }
}
