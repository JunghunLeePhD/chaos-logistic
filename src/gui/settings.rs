//! Dedicated Settings window containing Colors and PPM Export controls.

use super::controls::orbit_range_slider;
use super::state::{AppState, ExportStatus, FpsOption, GuiMode};
use super::viewport::CanvasViewport;
use crate::render::{Color, Palette};
use egui::{CollapsingHeader, ProgressBar, Slider, Ui};

/// Renders the floating Settings window when `state.settings_open` is `true`.
pub fn show_settings_window(
    ctx: &egui::Context,
    state: &mut AppState,
    viewport: &CanvasViewport,
) {
    if !state.settings_open {
        return;
    }

    let mut open = state.settings_open;
    egui::Window::new("Settings")
        .open(&mut open)
        .resizable(true)
        .default_width(340.0)
        .show(ctx, |ui| {
            show_simulation_section(ui, state);
            ui.separator();
            show_playback_section(ui, state);
            ui.separator();
            show_canvas_section(ui, state);
            ui.separator();
            show_palette_section(ui, state);
            ui.separator();
            show_export_section(ui, state, viewport);
            ui.separator();
            ui.weak(format!("chaos-logistic v{}", crate::VERSION));
        });
    state.settings_open = open;
}

fn show_simulation_section(ui: &mut Ui, state: &mut AppState) {
    CollapsingHeader::new("Simulation")
        .default_open(true)
        .show(ui, |ui| {
            let mut changed = false;
            if ui
                .horizontal(|ui| {
                    ui.label("Max iterations:");
                    ui.add(
                        egui::DragValue::new(&mut state.max_orbit_steps)
                            .range(10..=100_000)
                            .speed(10.0),
                    )
                    .changed()
                })
                .inner
            {
                state.clamp_orbit_steps();
                changed = true;
            }

            changed |= orbit_range_slider(
                ui,
                &mut state.params.skip_transient,
                &mut state.params.iterations,
                state.max_orbit_steps,
            );

            ui.horizontal(|ui| {
                ui.label("Orbit display:");
                if ui.selectable_label(state.orbit_tail_only, "Last").clicked() {
                    state.orbit_tail_only = true;
                    changed = true;
                }
                if state.orbit_tail_only {
                    changed |= ui
                        .add(
                            egui::DragValue::new(&mut state.orbit_tail_len)
                                .range(1..=100_000)
                                .speed(5.0),
                        )
                        .changed();
                }
                if ui.selectable_label(!state.orbit_tail_only, "Full").clicked() {
                    state.orbit_tail_only = false;
                    changed = true;
                }
            });

            if state.mode == GuiMode::BifurcationGrowth {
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

            if changed {
                state.clamp_frame();
                state.dirty = true;
            }
        });
}

fn show_playback_section(ui: &mut Ui, state: &mut AppState) {
    CollapsingHeader::new("Playback")
        .default_open(true)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.checkbox(&mut state.looping, "Loop");
                ui.separator();
                ui.label("FPS:");
                ui.add(egui::DragValue::new(&mut state.fps).range(1..=300).speed(1.0));
                for opt in FpsOption::ALL {
                    ui.selectable_value(&mut state.fps, opt.as_u32(), opt.label());
                }
            });
        });
}

fn show_canvas_section(ui: &mut Ui, state: &mut AppState) {
    CollapsingHeader::new("Canvas")
        .default_open(true)
        .show(ui, |ui| {
            let mut changed = false;
            ui.horizontal(|ui| {
                changed |= ui
                    .add(
                        egui::DragValue::new(&mut state.params.width)
                            .range(100..=1600)
                            .prefix("W "),
                    )
                    .changed();
                changed |= ui
                    .add(
                        egui::DragValue::new(&mut state.params.height)
                            .range(100..=1600)
                            .prefix("H "),
                    )
                    .changed();
            });
            if changed {
                state.dirty = true;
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
    CollapsingHeader::new("Colors")
        .default_open(true)
        .show(ui, |ui| {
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

fn show_export_section(ui: &mut Ui, state: &mut AppState, viewport: &CanvasViewport) {
    CollapsingHeader::new("Export (.ppm)")
        .default_open(true)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label("Dir:");
                ui.text_edit_singleline(&mut state.output_dir);
            });

            let busy = state.is_exporting();
            ui.add_enabled_ui(!busy, |ui| {
                if viewport.canvas().is_some()
                    && ui.button("Save Current Frame (.ppm)").clicked()
                {
                    if let Some(canvas) = viewport.snapshot_canvas(state.mode, &state.palette) {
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
                ExportStatus::Done {
                    message,
                    mut ffmpeg,
                } => {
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
