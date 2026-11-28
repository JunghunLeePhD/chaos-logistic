//! Texture upload cache, aspect-preserving canvas display, and bottom status bar.

use super::state::{AppState, GuiMode};
use crate::animation::scene::render_bifurcation;
use crate::animation::{render_frame, render_orbit_trace_pair, Mode};
use crate::math::make_logistic_map;
use crate::render::{Canvas, Palette};
use egui::{ColorImage, Context, Image, TextureHandle, TextureOptions, Ui};
use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CanvasDragMode {
    InitialPoint,
    Playback,
}

#[derive(Debug, Clone, Copy)]
struct CanvasDragState {
    mode: CanvasDragMode,
    was_playing: bool,
    accum_dx: f32,
    did_drag: bool,
    pressed_at: Instant,
}

/// Returns `true` if `cursor_x` is within the grab radius of the `x0` vertical guide on `rect`.
#[must_use]
pub fn is_near_initial_point(cursor_x: f32, rect: egui::Rect, x0: f64) -> bool {
    let x0_px = rect.left() + (x0.clamp(0.0, 1.0) as f32) * rect.width();
    (cursor_x - x0_px).abs() <= 12.0
}

fn handle_canvas_interaction(
    ui: &Ui,
    resp: &egui::Response,
    state: &mut AppState,
    allow_initial_point_drag: bool,
) {
    let drag_id = resp.id.with("canvas_drag_state");

    if resp.drag_started() {
        let near_x0 = allow_initial_point_drag
            && resp
                .interact_pointer_pos()
                .is_some_and(|pos| is_near_initial_point(pos.x, resp.rect, state.params.x0));

        let mode = if near_x0 {
            CanvasDragMode::InitialPoint
        } else {
            CanvasDragMode::Playback
        };

        let drag_state = CanvasDragState {
            mode,
            was_playing: state.playing,
            accum_dx: 0.0,
            did_drag: false,
            pressed_at: Instant::now(),
        };
        ui.data_mut(|d| d.insert_temp(drag_id, drag_state));

        if mode == CanvasDragMode::Playback {
            if state.frame >= state.max_frame() {
                state.frame = 0;
                state.dirty = true;
            }
            state.playing = true;
            state.x0_locked = true;
            state.last_tick = None;
        }
    }

    if resp.dragged() {
        let drag_state = ui.data(|d| d.get_temp::<CanvasDragState>(drag_id));
        if let Some(mut s) = drag_state {
            match s.mode {
                CanvasDragMode::InitialPoint => {
                    if let Some(pos) = resp.interact_pointer_pos() {
                        let x0 = cobweb_x_from_cursor(pos.x, resp.rect);
                        state.set_x0_from_cursor(x0);
                    }
                }
                CanvasDragMode::Playback => {
                    let dx = resp.drag_delta().x;
                    if dx.abs() > 0.0 {
                        s.did_drag = true;
                        state.playing = false;
                        state.last_tick = None;
                        s.accum_dx += dx;

                        let max_f = state.max_frame().max(1) as f32;
                        let px_per_frame = (resp.rect.width() / max_f).clamp(1.0, 8.0);
                        let steps = (s.accum_dx / px_per_frame).trunc() as isize;
                        if steps != 0 {
                            s.accum_dx -= (steps as f32) * px_per_frame;
                            state.scrub_frame(steps);
                        }
                        ui.data_mut(|d| d.insert_temp(drag_id, s));
                    }
                }
            }
        }
    }

    if resp.clicked() {
        let drag_state = ui.data(|d| d.get_temp::<CanvasDragState>(drag_id));
        ui.data_mut(|d| d.remove::<CanvasDragState>(drag_id));
        if let Some(s) = drag_state {
            if s.mode == CanvasDragMode::Playback {
                let is_short_click = !s.did_drag && s.pressed_at.elapsed().as_secs_f32() < 0.25;
                if is_short_click {
                    state.playing = s.was_playing;
                    state.toggle_x0_lock();
                } else {
                    state.playing = false;
                    state.last_tick = None;
                }
            }
        }
    } else if resp.drag_stopped() {
        let drag_state = ui.data(|d| d.get_temp::<CanvasDragState>(drag_id));
        ui.data_mut(|d| d.remove::<CanvasDragState>(drag_id));
        if let Some(s) = drag_state {
            if s.mode == CanvasDragMode::Playback {
                state.playing = false;
                state.last_tick = None;
            }
        }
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

/// Converts a vertical pointer coordinate inside `rect` to parameter `r` in `r_start..=r_end`.
#[must_use]
pub fn bifurcation_r_from_cursor(
    cursor_y: f32,
    rect: egui::Rect,
    r_start: f64,
    r_end: f64,
) -> f64 {
    let height = rect.height();
    if height <= 0.0 {
        return r_start;
    }
    let t = f64::from((rect.bottom() - cursor_y) / height).clamp(0.0, 1.0);
    r_start + t * (r_end - r_start)
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct BifurcationCacheKey {
    width: usize,
    height: usize,
    x0_bits: u64,
    r_start_bits: u64,
    r_end_bits: u64,
    iterations: usize,
    skip_transient: usize,
    palette: Palette,
}

impl BifurcationCacheKey {
    fn from_state(state: &AppState) -> Self {
        Self {
            width: state.params.width,
            height: state.params.height,
            x0_bits: state.params.x0.to_bits(),
            r_start_bits: state.params.r_start.to_bits(),
            r_end_bits: state.params.r_end.to_bits(),
            iterations: state.params.iterations,
            skip_transient: state.params.skip_transient,
            palette: state.palette,
        }
    }
}

/// Manages the offscreen [`Canvas`] instances and their GPU [`TextureHandle`]s.
#[derive(Default)]
pub struct CanvasViewport {
    primary_texture: Option<TextureHandle>,
    primary_canvas: Option<Canvas>,
    strip_texture: Option<TextureHandle>,
    strip_canvas: Option<Canvas>,
    bifurcation_texture: Option<TextureHandle>,
    bifurcation_canvas: Option<Canvas>,
    bifurcation_key: Option<BifurcationCacheKey>,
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

                let bif_key = BifurcationCacheKey::from_state(state);
                if self.bifurcation_key.as_ref() != Some(&bif_key) || self.bifurcation_texture.is_none() {
                    let bif = render_bifurcation(
                        state.params.width,
                        state.params.height,
                        make_logistic_map,
                        state.params.x0,
                        state.params.r_start,
                        state.params.r_end,
                        state.params.height,
                        state.params.iterations,
                        state.params.skip_transient,
                        &state.palette,
                    );
                    upload_texture(ctx, &mut self.bifurcation_texture, "chaos_bifurcation_canvas", &bif);
                    self.bifurcation_canvas = Some(bif);
                    self.bifurcation_key = Some(bif_key);
                }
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
                self.bifurcation_canvas = None;
                self.bifurcation_key = None;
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

    /// Returns the right-side Bifurcation [`Canvas`] rendered in `OrbitTrace` mode.
    #[must_use]
    pub fn bifurcation_canvas(&self) -> Option<&Canvas> {
        self.bifurcation_canvas.as_ref()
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
                        handle_canvas_interaction(ui, &resp, state, true);
                    });
                    return;
                };
                let strip_size = strip_tex.size_vec2();
                let bif_size = self
                    .bifurcation_texture
                    .as_ref()
                    .map_or(egui::Vec2::ZERO, |t| t.size_vec2());
                let h_gap = if self.bifurcation_texture.is_some() { 12.0_f32 } else { 0.0_f32 };
                let v_gap = 8.0_f32;
                let total_w = primary_size.x.max(strip_size.x) + bif_size.x;
                let total_h = (primary_size.y + strip_size.y).max(bif_size.y);
                let avail_w = (avail.x - h_gap).max(1.0);
                let avail_h = (avail.y - v_gap).max(1.0);
                let scale = (avail_w / total_w).min(avail_h / total_h).max(0.01);

                let cobweb_draw = primary_size * scale;
                let strip_draw = egui::vec2(cobweb_draw.x, strip_size.y * scale);
                let bif_draw = bif_size * scale;

                let left_h = cobweb_draw.y + v_gap + strip_draw.y;
                let block_w = cobweb_draw.x + h_gap + bif_draw.x;
                let left_pad = ((avail.x - block_w) * 0.5).max(0.0);
                let left_top_pad = ((avail.y - left_h) * 0.5).max(0.0);
                let right_top_pad = ((avail.y - bif_draw.y) * 0.5).max(0.0);

                ui.horizontal(|ui| {
                    if left_pad > 0.0 {
                        ui.add_space(left_pad);
                    }
                    ui.vertical(|ui| {
                        if left_top_pad > 0.0 {
                            ui.add_space(left_top_pad);
                        }
                        let cobweb_resp = ui.add(
                            Image::new((primary_tex.id(), cobweb_draw))
                                .sense(egui::Sense::click_and_drag()),
                        );
                        let near_x0 = cobweb_resp
                            .hover_pos()
                            .is_some_and(|pos| {
                                is_near_initial_point(pos.x, cobweb_resp.rect, state.params.x0)
                            });
                        if near_x0 {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                        }
                        handle_canvas_interaction(ui, &cobweb_resp, state, true);

                        let x0_clamped = state.params.x0.clamp(0.0, 1.0) as f32;
                        let x0_px = cobweb_resp.rect.left() + x0_clamped * cobweb_resp.rect.width();
                        let x0_py = cobweb_resp.rect.bottom() - x0_clamped * cobweb_resp.rect.height();
                        let marker_alpha = if near_x0 { 220 } else { 130 };
                        ui.painter().line_segment(
                            [
                                egui::pos2(x0_px, cobweb_resp.rect.top()),
                                egui::pos2(x0_px, cobweb_resp.rect.bottom()),
                            ],
                            egui::Stroke::new(
                                if near_x0 { 1.5_f32 } else { 1.0_f32 },
                                egui::Color32::from_rgba_unmultiplied(0, 220, 255, marker_alpha),
                            ),
                        );
                        ui.painter().circle_filled(
                            egui::pos2(x0_px, x0_py),
                            if near_x0 { 5.0_f32 } else { 4.0_f32 },
                            egui::Color32::from_rgba_unmultiplied(0, 220, 255, marker_alpha),
                        );

                        ui.add_space(v_gap);
                        let strip_resp = ui.add(
                            Image::new((strip_tex.id(), strip_draw))
                                .sense(egui::Sense::click_and_drag()),
                        );
                        handle_canvas_interaction(ui, &strip_resp, state, false);
                    });

                    if let Some(bif_tex) = &self.bifurcation_texture {
                        ui.add_space(h_gap);
                        ui.vertical(|ui| {
                            if right_top_pad > 0.0 {
                                ui.add_space(right_top_pad);
                            }
                            let bif_resp = ui.add(
                                Image::new((bif_tex.id(), bif_draw))
                                    .sense(egui::Sense::click_and_drag()),
                            );
                            if bif_resp.hovered() || bif_resp.dragged() {
                                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
                            }
                            if bif_resp.clicked() || bif_resp.dragged() {
                                if let Some(pos) = bif_resp.interact_pointer_pos() {
                                    let r = bifurcation_r_from_cursor(
                                        pos.y,
                                        bif_resp.rect,
                                        state.params.r_start,
                                        state.params.r_end,
                                    );
                                    state.set_r_from_cursor(r);
                                }
                            }
                            let r_span = state.params.r_end - state.params.r_start;
                            if r_span.abs() > 1e-9 {
                                let t = ((state.params.r - state.params.r_start) / r_span)
                                    .clamp(0.0, 1.0) as f32;
                                let y = bif_resp.rect.bottom() - t * bif_resp.rect.height();
                                let active = bif_resp.hovered() || bif_resp.dragged();
                                let stroke_w = if active { 1.5_f32 } else { 1.0_f32 };
                                let alpha = if active { 210 } else { 130 };
                                ui.painter().line_segment(
                                    [
                                        egui::pos2(bif_resp.rect.left(), y),
                                        egui::pos2(bif_resp.rect.right(), y),
                                    ],
                                    egui::Stroke::new(
                                        stroke_w,
                                        egui::Color32::from_rgba_unmultiplied(255, 255, 255, alpha),
                                    ),
                                );
                            }
                        });
                    }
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
                    handle_canvas_interaction(ui, &resp, state, false);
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
