//! Left control panel widgets for the interactive GUI.

use super::state::{AppState, ExportStatus, PRESETS};
use crate::animation::Mode;
use crate::render::{Canvas, Color, Palette};
use egui::{CollapsingHeader, ComboBox, ProgressBar, Slider, Ui};

/// Renders the left control panel.
pub fn show_controls(ui: &mut Ui, state: &mut AppState, current_canvas: Option<&Canvas>) {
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
    show_export_section(ui, state, current_canvas);
}

fn show_mode_section(ui: &mut Ui, state: &mut AppState) {
    ui.label("Visualization Mode");
    let mut selected = state.mode;
    ComboBox::from_id_salt("mode_selector")
        .selected_text(selected.label())
        .width(240.0)
        .show_ui(ui, |ui| {
            for mode in Mode::ALL {
                ui.selectable_value(&mut selected, mode, mode.label());
            }
        });
    if selected != state.mode {
        state.set_mode(selected);
    }
}

fn show_presets_section(ui: &mut Ui, state: &mut AppState) {
    ui.label("Behavior Presets");
    ui.horizontal_wrapped(|ui| {
        for preset in PRESETS {
            if ui.button(preset.name).clicked() {
                state.apply_preset(preset);
            }
        }
    });
}

fn show_params_section(ui: &mut Ui, state: &mut AppState) {
    ui.label("Simulation Parameters");
    let mut changed = false;

    match state.mode {
        Mode::CobwebTrace | Mode::StripTrace => {
            changed |= ui
                .add(Slider::new(&mut state.params.r, 0.0..=4.0).text("r (growth)"))
                .changed();
            changed |= ui
                .add(Slider::new(&mut state.params.x0, 0.0..=1.0).text("x0 (initial)"))
                .changed();
        }
        Mode::CobwebParameterSweep | Mode::StripParameterSweep | Mode::BifurcationGrowth => {
            changed |= ui
                .add(Slider::new(&mut state.params.r_start, 0.0..=4.0).text("r start"))
                .changed();
            changed |= ui
                .add(Slider::new(&mut state.params.r_end, 0.0..=4.0).text("r end"))
                .changed();
            changed |= ui
                .add(Slider::new(&mut state.params.x0, 0.0..=1.0).text("x0"))
                .changed();
        }
        Mode::CobwebInitialSweep | Mode::StripInitialSweep => {
            changed |= ui
                .add(Slider::new(&mut state.params.r, 0.0..=4.0).text("r (fixed)"))
                .changed();
            changed |= ui
                .add(Slider::new(&mut state.params.x_start, 0.0..=1.0).text("x0 start"))
                .changed();
            changed |= ui
                .add(Slider::new(&mut state.params.x_end, 0.0..=1.0).text("x0 end"))
                .changed();
        }
    }

    changed |= ui
        .add(Slider::new(&mut state.params.iterations, 1..=1000).text("iterations"))
        .changed();
    changed |= ui
        .add(Slider::new(&mut state.params.skip_transient, 0..=1000).text("skip transient"))
        .changed();

    if !matches!(state.mode, Mode::CobwebTrace | Mode::StripTrace) {
        changed |= ui
            .add(Slider::new(&mut state.params.total_frames, 10..=2400).text("total frames"))
            .changed();
    }

    ui.horizontal(|ui| {
        ui.label("Canvas:");
        changed |= ui
            .add(egui::DragValue::new(&mut state.params.width).range(100..=1600).prefix("W "))
            .changed();
        if state.mode.is_strip() {
            changed |= ui
                .add(egui::DragValue::new(&mut state.params.strip_height).range(20..=400).prefix("H "))
                .changed();
        } else {
            changed |= ui
                .add(egui::DragValue::new(&mut state.params.height).range(100..=1600).prefix("H "))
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
        ui.add(Slider::new(&mut state.fps, 1.0..=120.0).text("FPS"));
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

fn show_export_section(ui: &mut Ui, state: &mut AppState, current_canvas: Option<&Canvas>) {
    CollapsingHeader::new("Export (.ppm)").default_open(false).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label("Dir:");
            ui.text_edit_singleline(&mut state.output_dir);
        });

        let busy = state.is_exporting();
        ui.add_enabled_ui(!busy, |ui| {
            if let Some(canvas) = current_canvas {
                if ui.button("Save Current Frame (.ppm)").clicked() {
                    state.save_snapshot_ppm(canvas);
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
