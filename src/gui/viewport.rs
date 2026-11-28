//! Texture upload cache, aspect-preserving canvas display, and bottom status bar.

use super::state::{AppState, GuiMode};
use crate::animation::{render_frame, render_orbit_trace_pair, Mode};
use crate::render::{Canvas, Palette};
use egui::{ColorImage, Context, Image, TextureHandle, TextureOptions, Ui};

#[derive(Debug, Clone, Copy)]
struct CanvasDragState {
    was_playing: bool,
    accum_dx: f32,
    did_drag: bool,
}

fn handle_canvas_interaction(ui: &Ui, resp: &egui::Response, state: &mut AppState) {
    let drag_id = resp.id.with("canvas_drag_state");

    if resp.drag_started() {
        let drag_state = CanvasDragState {
            was_playing: state.playing,
            accum_dx: 0.0,
            did_drag: false,
        };
        ui.data_mut(|d| d.insert_temp(drag_id, drag_state));
        state.playing = false;
        state.last_tick = None;
    }

    if resp.dragged() {
        let dx = resp.drag_delta().x;
        if dx.abs() > 0.0 {
            let mut drag_state = ui
                .data(|d| d.get_temp::<CanvasDragState>(drag_id))
                .unwrap_or(CanvasDragState {
                    was_playing: false,
                    accum_dx: 0.0,
                    did_drag: false,
                });
            drag_state.did_drag = true;
            drag_state.accum_dx += dx;

            let max_f = state.max_frame().max(1) as f32;
            let px_per_frame = (resp.rect.width() / max_f).clamp(1.0, 8.0);
            let steps = (drag_state.accum_dx / px_per_frame).trunc() as isize;
            if steps != 0 {
                drag_state.accum_dx -= (steps as f32) * px_per_frame;
                state.scrub_frame(steps);
            }
            ui.data_mut(|d| d.insert_temp(drag_id, drag_state));
        }
    }

    if resp.double_clicked() {
        ui.data_mut(|d| d.remove::<CanvasDragState>(drag_id));
        state.restart_playback();
    } else if resp.clicked() {
        let drag_state = ui.data(|d| d.get_temp::<CanvasDragState>(drag_id));
        ui.data_mut(|d| d.remove::<CanvasDragState>(drag_id));
        let did_drag = drag_state.is_some_and(|s| s.did_drag);
        if !did_drag {
            if let Some(s) = drag_state {
                state.playing = s.was_playing;
            }
            state.toggle_playback();
        }
    } else if resp.drag_stopped() {
        ui.data_mut(|d| d.remove::<CanvasDragState>(drag_id));
    }
}

/// Converts a horizontal pointer coordinate inside `rect` to a normalized `x0` in `0.0..=1.0`.
#[must_use]
pub fn cobweb_x_from_cursor(cursor_x: f32, rect: egui::Rect) -> f64 {
    let width = rect.width();
    if width <= 0.0 {
        return 0.5;
    }
    f64::from((cursor_x - rect.left()) / width).clamp(0.0, 1.0)
}

/// Manages the offscreen [`Canvas`] instances and their GPU [`TextureHandle`]s.
#[derive(Default)]
pub struct CanvasViewport {
    primary_texture: Option<TextureHandle>,
    primary_canvas: Option<Canvas>,
    strip_texture: Option<TextureHandle>,
    strip_canvas: Option<Canvas>,
}

fn upload_texture(
    ctx: &Context,
    slot: &mut Option<TextureHandle>,
    name: &str,
    canvas: &Canvas,
) {
    let image = ColorImage::from_rgb([canvas.width(), canvas.height()], canvas.pixels());
    match slot {
        Some(tex) => tex.set(image, TextureOptions::NEAREST),
        None => {
            *slot = Some(ctx.load_texture(name, image, TextureOptions::NEAREST));
        }
    }
}

impl CanvasViewport {
    /// Re-renders the canvas and uploads the texture when `state.dirty` is set.
    pub fn ensure_updated(&mut self, ctx: &Context, state: &mut AppState) {
        if !state.dirty && self.primary_texture.is_some() {
            return;
        }
        match state.mode {
            GuiMode::OrbitTrace => {
                let (cobweb, strip) =
                    render_orbit_trace_pair(&state.params, &state.palette, state.frame);
                upload_texture(ctx, &mut self.primary_texture, "chaos_canvas", &cobweb);
                upload_texture(ctx, &mut self.strip_texture, "chaos_strip_canvas", &strip);
                self.primary_canvas = Some(cobweb);
                self.strip_canvas = Some(strip);
            }
            GuiMode::BifurcationGrowth => {
                let canvas = render_frame(
                    Mode::BifurcationGrowth,
                    &state.params,
                    &state.palette,
                    state.frame,
                );
                upload_texture(ctx, &mut self.primary_texture, "chaos_canvas", &canvas);
                self.primary_canvas = Some(canvas);
                self.strip_canvas = None;
            }
        }
        state.dirty = false;
    }

    /// Returns the most recently rendered primary [`Canvas`] (Cobweb or Bifurcation).
    #[must_use]
    pub fn canvas(&self) -> Option<&Canvas> {
        self.primary_canvas.as_ref()
    }

    /// Returns the most recently rendered Orbit Strip [`Canvas`], if in `OrbitTrace` mode.
    #[must_use]
    pub fn strip_canvas(&self) -> Option<&Canvas> {
        self.strip_canvas.as_ref()
    }

    /// Returns a composite snapshot [`Canvas`] suitable for saving as `.ppm`.
    #[must_use]
    pub fn snapshot_canvas(&self, mode: GuiMode, palette: &Palette) -> Option<Canvas> {
        match mode {
            GuiMode::OrbitTrace => match (&self.primary_canvas, &self.strip_canvas) {
                (Some(top), Some(bottom)) => Some(Canvas::vstack(top, bottom, 4, palette.guide)),
                (Some(top), None) => Some(top.clone()),
                _ => None,
            },
            GuiMode::BifurcationGrowth => self.primary_canvas.clone(),
        }
    }

    /// Draws the cached texture(s) centered inside `ui`, preserving aspect ratio.
    pub fn show_canvas(&self, ui: &mut Ui, state: &mut AppState) {
        let Some(primary_tex) = &self.primary_texture else {
            return;
        };
        let avail = ui.available_size();
        let primary_size = primary_tex.size_vec2();
        if primary_size.x <= 0.0 || primary_size.y <= 0.0 {
            return;
        }

        match state.mode {
            GuiMode::OrbitTrace => {
                let Some(strip_tex) = &self.strip_texture else {
                    let scale = (avail.x / primary_size.x)
                        .min(avail.y / primary_size.y)
                        .max(0.01);
                    let draw_size = primary_size * scale;
                    ui.centered_and_justified(|ui| {
                        let resp = ui.add(
                            Image::new((primary_tex.id(), draw_size))
                                .sense(egui::Sense::click_and_drag()),
                        );
                        handle_canvas_interaction(ui, &resp, state);
                    });
                    return;
                };
                let strip_size = strip_tex.size_vec2();
                let gap = 8.0_f32;
                let total_h = primary_size.y + strip_size.y;
                let avail_h = (avail.y - gap).max(1.0);
                let scale = (avail.x / primary_size.x.max(strip_size.x))
                    .min(avail_h / total_h)
                    .max(0.01);

                let cobweb_draw = primary_size * scale;
                let strip_draw = egui::vec2(cobweb_draw.x, strip_size.y * scale);
                let block_h = cobweb_draw.y + gap + strip_draw.y;
                let top_pad = ((avail.y - block_h) * 0.5).max(0.0);

                ui.vertical_centered(|ui| {
                    if top_pad > 0.0 {
                        ui.add_space(top_pad);
                    }
                    let cobweb_resp = ui.add(
                        Image::new((primary_tex.id(), cobweb_draw))
                            .sense(egui::Sense::click_and_drag()),
                    );
                    if !state.x0_locked {
                        let hover_pos = cobweb_resp
                            .hover_pos()
                            .filter(|_| cobweb_resp.hovered() && !cobweb_resp.is_pointer_button_down_on());
                        let click_pos = cobweb_resp
                            .interact_pointer_pos()
                            .filter(|_| cobweb_resp.clicked());
                        if let Some(pos) = hover_pos.or(click_pos) {
                            let x0 = cobweb_x_from_cursor(pos.x, cobweb_resp.rect);
                            state.set_x0_from_cursor(x0);
                            let line_x = cobweb_resp.rect.left()
                                + (x0 as f32) * cobweb_resp.rect.width();
                            ui.painter().line_segment(
                                [
                                    egui::pos2(line_x, cobweb_resp.rect.top()),
                                    egui::pos2(line_x, cobweb_resp.rect.bottom()),
                                ],
                                egui::Stroke::new(
                                    1.0_f32,
                                    egui::Color32::from_rgba_unmultiplied(255, 255, 255, 96),
                                ),
                            );
                        }
                    }
                    handle_canvas_interaction(ui, &cobweb_resp, state);
                    ui.add_space(gap);
                    let strip_resp = ui.add(
                        Image::new((strip_tex.id(), strip_draw))
                            .sense(egui::Sense::click_and_drag()),
                    );
                    handle_canvas_interaction(ui, &strip_resp, state);
                });
            }
            GuiMode::BifurcationGrowth => {
                let scale = (avail.x / primary_size.x)
                    .min(avail.y / primary_size.y)
                    .max(0.01);
                let draw_size = primary_size * scale;

                ui.centered_and_justified(|ui| {
                    let resp = ui.add(
                        Image::new((primary_tex.id(), draw_size))
                            .sense(egui::Sense::click_and_drag()),
                    );
                    handle_canvas_interaction(ui, &resp, state);
                });
            }
        }
    }
}

/// Renders the bottom status bar with live parameter and orbit readouts.
pub fn show_status_bar(ui: &mut Ui, state: &AppState) {
    let (r, x0) = state.effective_r_and_x0();
    let max_f = state.max_frame();
    let tail = state.orbit_tail_summary();

    ui.horizontal_wrapped(|ui| {
        ui.strong(state.mode.label());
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
        ui.label(format!("orbit tail: [{tail}]"));
        ui.separator();
        ui.weak(format!("v{}", crate::VERSION));
    });
}
