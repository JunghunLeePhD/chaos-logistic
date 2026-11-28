//! Horizontal top control panel widgets for the interactive GUI.

use super::state::{AppState, FpsOption, GuiMode, PRESETS};
use egui::{ComboBox, Slider, Ui};

/// Renders the horizontal top control panel.
pub fn show_controls(ui: &mut Ui, state: &mut AppState) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                ui.heading("Logistic Chaos");
                ui.weak(format!("v{}", crate::VERSION));
                let settings_resp = icon_button(
                    ui,
                    egui::vec2(24.0, 24.0),
                    "Settings",
                    |painter, rect, color| {
                        let center = rect.center();
                        let outer_r = 6.5_f32;
                        let inner_r = 2.6_f32;
                        for i in 0..8 {
                            let angle = (i as f32) * std::f32::consts::FRAC_PI_4;
                            let dir = egui::vec2(angle.cos(), angle.sin());
                            painter.line_segment(
                                [center + dir * 4.5, center + dir * (outer_r + 1.5)],
                                egui::Stroke::new(2.0_f32, color),
                            );
                        }
                        painter.circle_stroke(center, 4.8, egui::Stroke::new(1.8_f32, color));
                        painter.circle_filled(center, inner_r * 0.5, color);
                    },
                );
                if settings_resp.clicked() {
                    state.settings_open = !state.settings_open;
                }
            });
            ui.add_space(4.0);
            show_mode_section(ui, state);
        });

        ui.separator();

        ui.vertical(|ui| {
            show_params_and_presets_section(ui, state);
        });

        ui.separator();

        ui.vertical(|ui| {
            show_playback_section(ui, state);
        });
    });
}

fn show_mode_section(ui: &mut Ui, state: &mut AppState) {
    ui.label("Visualization Mode");
    let mut selected = state.mode;
    ComboBox::from_id_salt("mode_selector")
        .selected_text(selected.label())
        .width(210.0)
        .show_ui(ui, |ui| {
            for mode in GuiMode::ALL {
                ui.selectable_value(&mut selected, mode, mode.label());
            }
        });
    if selected != state.mode {
        state.set_mode(selected);
    }
}

fn show_params_and_presets_section(ui: &mut Ui, state: &mut AppState) {
    ui.label("Presets & Simulation Parameters");
    ui.horizontal_wrapped(|ui| {
        for (idx, preset) in PRESETS.iter().enumerate() {
            if ui
                .selectable_label(state.selected_preset == Some(idx), preset.name)
                .clicked()
            {
                state.apply_preset_index(idx);
            }
        }
    });

    let mut changed = false;

    ui.horizontal(|ui| {
        match state.mode {
            GuiMode::OrbitTrace => {
                if ui
                    .add(Slider::new(&mut state.params.r, 0.0..=4.0).text("r (growth)"))
                    .changed()
                {
                    state.selected_preset = None;
                    changed = true;
                }
            }
            GuiMode::BifurcationGrowth => {
                changed |= ui
                    .add(Slider::new(&mut state.params.r_start, 0.0..=4.0).text("r start"))
                    .changed();
                changed |= ui
                    .add(Slider::new(&mut state.params.r_end, 0.0..=4.0).text("r end"))
                    .changed();
                changed |= ui
                    .add(Slider::new(&mut state.params.total_frames, 10..=2400).text("frames"))
                    .changed();
            }
        }

        ui.add_space(6.0);
        ui.vertical(|ui| {
            changed |= orbit_range_slider(
                ui,
                &mut state.params.skip_transient,
                &mut state.params.iterations,
                state.max_orbit_steps,
            );
        });
    });

    if changed {
        state.clamp_frame();
        state.dirty = true;
    }
}

fn icon_button(
    ui: &mut Ui,
    size: egui::Vec2,
    tooltip: &str,
    draw: impl FnOnce(&egui::Painter, egui::Rect, egui::Color32),
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let visuals = ui.style().interact(&response);
        ui.painter().rect(
            rect,
            visuals.rounding,
            visuals.bg_fill,
            visuals.bg_stroke,
        );
        draw(ui.painter(), rect, visuals.text_color());
    }
    response.on_hover_text(tooltip)
}

fn show_playback_section(ui: &mut Ui, state: &mut AppState) {
    ui.label("Playback");
    let btn_size = egui::vec2(28.0, 24.0);
    ui.horizontal(|ui| {
        let play_tooltip = if state.playing { "Pause" } else { "Play" };
        let playing = state.playing;
        let play_resp = icon_button(ui, btn_size, play_tooltip, |painter, rect, color| {
            let inner = rect.shrink2(egui::vec2(8.0, 6.0));
            if playing {
                let bar_w = (inner.width() * 0.3).max(2.0);
                painter.rect_filled(
                    egui::Rect::from_min_max(
                        inner.min,
                        egui::pos2(inner.left() + bar_w, inner.bottom()),
                    ),
                    0.0,
                    color,
                );
                painter.rect_filled(
                    egui::Rect::from_min_max(
                        egui::pos2(inner.right() - bar_w, inner.top()),
                        inner.max,
                    ),
                    0.0,
                    color,
                );
            } else {
                painter.add(egui::Shape::convex_polygon(
                    vec![
                        inner.left_top(),
                        inner.left_bottom(),
                        egui::pos2(inner.right(), inner.center().y),
                    ],
                    color,
                    egui::Stroke::NONE,
                ));
            }
        });
        if play_resp.clicked() {
            state.playing = !state.playing;
            state.last_tick = None;
        }

        let start_resp = icon_button(ui, btn_size, "Start", |painter, rect, color| {
            let inner = rect.shrink2(egui::vec2(7.0, 6.0));
            let bar_w = 2.0_f32;
            painter.rect_filled(
                egui::Rect::from_min_max(
                    inner.min,
                    egui::pos2(inner.left() + bar_w, inner.bottom()),
                ),
                0.0,
                color,
            );
            let tri_left = inner.left() + bar_w + 1.5;
            painter.add(egui::Shape::convex_polygon(
                vec![
                    egui::pos2(tri_left, inner.center().y),
                    inner.right_bottom(),
                    inner.right_top(),
                ],
                color,
                egui::Stroke::NONE,
            ));
        });
        if start_resp.clicked() {
            state.playing = false;
            state.frame = 0;
            state.dirty = true;
        }

        let max_f = state.max_frame();
        ui.spacing_mut().slider_width = (ui.available_width() - 52.0).max(60.0);
        if ui
            .add(Slider::new(&mut state.frame, 0..=max_f))
            .on_hover_text("Frame")
            .changed()
        {
            state.playing = false;
            state.dirty = true;
        }
    });

    ui.horizontal(|ui| {
        ui.checkbox(&mut state.looping, "Loop");
        ui.separator();
        ui.label("FPS:");
        for opt in FpsOption::ALL {
            ui.selectable_value(&mut state.fps, opt, opt.label());
        }
    });
}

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

fn orbit_range_slider(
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
