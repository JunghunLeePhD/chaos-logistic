//! Left control panel widgets for the interactive GUI.

use super::state::{AppState, ExportStatus, FpsOption, GuiMode, PRESETS};
use crate::render::{Canvas, Color, Palette};
use egui::{CollapsingHeader, ComboBox, ProgressBar, Slider, Ui};

/// Renders the left control panel.
pub fn show_controls(ui: &mut Ui, state: &mut AppState, snapshot_canvas: Option<Canvas>) {
    ui.horizontal(|ui| {
        ui.heading("Logistic Chaos");
        ui.weak(format!("v{}", crate::VERSION));
    });
    ui.separator();

    show_mode_section(ui, state);
    ui.add_space(6.0);
    show_presets_section(ui, state);
    ui.add_space(6.0);
    show_params_section(ui, state);
    ui.add_space(6.0);
    show_playback_section(ui, state);
    ui.add_space(6.0);
    show_palette_section(ui, state);
    ui.add_space(6.0);
    show_export_section(ui, state, snapshot_canvas);
}

fn show_mode_section(ui: &mut Ui, state: &mut AppState) {
    ui.label("Visualization Mode");
    let mut selected = state.mode;
    ComboBox::from_id_salt("mode_selector")
        .selected_text(selected.label())
        .width(240.0)
        .show_ui(ui, |ui| {
            for mode in GuiMode::ALL {
                ui.selectable_value(&mut selected, mode, mode.label());
            }
        });
    if selected != state.mode {
        state.set_mode(selected);
    }
}

fn show_presets_section(ui: &mut Ui, state: &mut AppState) {
    ui.label("Behavior Presets");
    let current_text = state
        .selected_preset
        .and_then(|i| PRESETS.get(i))
        .map_or("Custom", |p| p.name);
    let mut selected = state.selected_preset;
    ComboBox::from_id_salt("preset_selector")
        .selected_text(current_text)
        .width(240.0)
        .show_ui(ui, |ui| {
            for (idx, preset) in PRESETS.iter().enumerate() {
                ui.selectable_value(&mut selected, Some(idx), preset.name);
            }
        });
    if selected != state.selected_preset {
        if let Some(idx) = selected {
            state.apply_preset_index(idx);
        }
    }
}

fn show_params_section(ui: &mut Ui, state: &mut AppState) {
    ui.label("Simulation Parameters");
    let mut changed = false;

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
        }
    }

    ui.horizontal(|ui| {
        ui.label(format!("x0 (initial): {:.4}", state.params.x0));
        if state.mode == GuiMode::OrbitTrace {
            ui.weak("(hover Cobweb)");
        }
    });

    changed |= orbit_range_slider(
        ui,
        &mut state.params.skip_transient,
        &mut state.params.iterations,
    );

    if state.mode == GuiMode::BifurcationGrowth {
        changed |= ui
            .add(Slider::new(&mut state.params.total_frames, 10..=2400).text("total frames"))
            .changed();
    }

    ui.horizontal(|ui| {
        ui.label("Canvas:");
        changed |= ui
            .add(egui::DragValue::new(&mut state.params.width).range(100..=1600).prefix("W "))
            .changed();
        changed |= ui
            .add(egui::DragValue::new(&mut state.params.height).range(100..=1600).prefix("H "))
            .changed();
        if state.mode == GuiMode::OrbitTrace {
            changed |= ui
                .add(
                    egui::DragValue::new(&mut state.params.strip_height)
                        .range(20..=400)
                        .prefix("Strip "),
                )
                .changed();
        }
    });

    if changed {
        state.clamp_frame();
        state.dirty = true;
    }
}

fn show_playback_section(ui: &mut Ui, state: &mut AppState) {
    ui.label("Playback");
    ui.horizontal(|ui| {
        let play_label = if state.playing { "Pause" } else { "Play" };
        if ui.button(play_label).clicked() {
            state.playing = !state.playing;
            state.last_tick = None;
        }
        if ui.button("-1").clicked() {
            state.playing = false;
            state.step_frame(-1);
        }
        if ui.button("+1").clicked() {
            state.playing = false;
            state.step_frame(1);
        }
        if ui.button("Start").clicked() {
            state.playing = false;
            state.frame = 0;
            state.dirty = true;
        }
        if ui.button("End").clicked() {
            state.playing = false;
            state.frame = state.max_frame();
            state.dirty = true;
        }
    });

    let max_f = state.max_frame();
    if ui
        .add(Slider::new(&mut state.frame, 0..=max_f).text("frame"))
        .changed()
    {
        state.playing = false;
        state.dirty = true;
    }

    ui.horizontal(|ui| {
        ui.checkbox(&mut state.looping, "Loop");
        ui.separator();
        ui.label("FPS:");
        for opt in FpsOption::ALL {
            ui.selectable_value(&mut state.fps, opt, opt.label());
        }
    });
}

fn color_picker(ui: &mut Ui, label: &str, color: &mut Color) -> bool {
    let mut rgb = color.to_rgb();
    let changed = ui
        .horizontal(|ui| {
            let res = ui.color_edit_button_srgb(&mut rgb);
            ui.label(label);
            res.changed()
        })
        .inner;
    if changed {
        *color = Color::from_rgb(rgb);
    }
    changed
}

fn show_palette_section(ui: &mut Ui, state: &mut AppState) {
    CollapsingHeader::new("Colors").default_open(false).show(ui, |ui| {
        let mut changed = false;
        changed |= color_picker(ui, "Background", &mut state.palette.background);
        changed |= color_picker(ui, "Guide / Baseline", &mut state.palette.guide);
        changed |= color_picker(ui, "Function Curve", &mut state.palette.curve);
        changed |= color_picker(ui, "Orbit Start", &mut state.palette.orbit_start);
        changed |= color_picker(ui, "Orbit End", &mut state.palette.orbit_end);
        if ui.button("Reset Default Colors").clicked() {
            state.palette = Palette::default();
            changed = true;
        }
        if changed {
            state.dirty = true;
        }
    });
}

fn show_export_section(ui: &mut Ui, state: &mut AppState, snapshot_canvas: Option<Canvas>) {
    CollapsingHeader::new("Export (.ppm)").default_open(false).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label("Dir:");
            ui.text_edit_singleline(&mut state.output_dir);
        });

        let busy = state.is_exporting();
        ui.add_enabled_ui(!busy, |ui| {
            if let Some(canvas) = snapshot_canvas {
                if ui.button("Save Current Frame (.ppm)").clicked() {
                    state.save_snapshot_ppm(&canvas);
                }
            }
            if ui.button("Export Active Sequence").clicked() {
                state.start_export_current_sequence();
            }
            if ui.button("Export All 7 Sequences").clicked() {
                state.start_export_all_sequences();
            }
        });

        match state.export_status_snapshot() {
            ExportStatus::Idle => {}
            ExportStatus::Running { label, done, total } => {
                let frac = done as f32 / total.max(1) as f32;
                ui.add(ProgressBar::new(frac).text(format!("{label}: {done}/{total}")));
            }
            ExportStatus::Done { message, mut ffmpeg } => {
                ui.colored_label(egui::Color32::LIGHT_GREEN, message);
                if !ffmpeg.is_empty() {
                    ui.label("FFmpeg command:");
                    ui.add(egui::TextEdit::multiline(&mut ffmpeg).desired_rows(2));
                }
            }
            ExportStatus::Failed(err) => {
                ui.colored_label(egui::Color32::LIGHT_RED, err);
            }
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
) -> bool {
    let start = (*skip_transient).min(MAX_ORBIT_STEPS - 1);
    let end = (start + (*iterations).max(1)).clamp(start + 1, MAX_ORBIT_STEPS);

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
        track_left + (v as f32 / MAX_ORBIT_STEPS as f32) * track_w
    };
    let to_val = |px: f32| -> usize {
        let frac = ((px - track_left) / track_w).clamp(0.0, 1.0);
        (frac * MAX_ORBIT_STEPS as f32).round() as usize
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
                MAX_ORBIT_STEPS,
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
