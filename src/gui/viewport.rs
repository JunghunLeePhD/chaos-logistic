//! Texture upload cache, aspect-preserving canvas display, and bottom status bar.

use super::state::{AppState, GuiMode};
use crate::animation::scene::{render_bifurcation, render_cobweb};
use crate::animation::{render_frame, Mode};
use crate::math::make_logistic_map;
use crate::render::{Canvas, Palette};
use egui::{ColorImage, Context, Image, TextureHandle, TextureOptions, Ui};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CanvasDragMode {
    InitialPoint,
    LogisticCurve,
    Playback,
}

#[derive(Debug, Clone, Copy)]
struct CanvasDragState {
    mode: CanvasDragMode,
    was_playing: bool,
    accum_dx: f32,
    accum_dy: f32,
    did_drag: bool,
}

/// Full unzoomed UV rect `[0, 1] x [0, 1]`.
pub const FULL_UV: egui::Rect = egui::Rect {
    min: egui::pos2(0.0, 0.0),
    max: egui::pos2(1.0, 1.0),
};

/// Zooms `uv` in or out by `scroll_y` centered at `pos` inside `rect`.
#[must_use]
pub fn zoom_uv_at_cursor(
    uv: egui::Rect,
    pos: egui::Pos2,
    rect: egui::Rect,
    scroll_y: f32,
) -> egui::Rect {
    if rect.width() <= 0.0 || rect.height() <= 0.0 || scroll_y.abs() <= 1e-6 {
        return uv;
    }
    let factor = 1.0025_f32.powf(scroll_y).clamp(0.5, 2.0);
    let rel_x = ((pos.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
    let rel_y = ((pos.y - rect.top()) / rect.height()).clamp(0.0, 1.0);

    let uv_x = uv.left() + rel_x * uv.width();
    let uv_y = uv.top() + rel_y * uv.height();

    let new_w = (uv.width() / factor).clamp(0.02, 1.0);
    let new_h = (uv.height() / factor).clamp(0.02, 1.0);

    let new_left = (uv_x - rel_x * new_w).clamp(0.0, 1.0 - new_w);
    let new_top = (uv_y - rel_y * new_h).clamp(0.0, 1.0 - new_h);

    egui::Rect::from_min_size(egui::pos2(new_left, new_top), egui::vec2(new_w, new_h))
}

/// Maps a screen `pos` inside `rect` (displaying `uv`) to normalized domain `(x, y)` in `[0, 1]^2`.
#[must_use]
pub fn screen_to_domain(pos: egui::Pos2, rect: egui::Rect, uv: egui::Rect) -> (f64, f64) {
    if rect.width() <= 0.0 || rect.height() <= 0.0 {
        return (0.5, 0.5);
    }
    let rel_x = f64::from((pos.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
    let rel_y = f64::from((pos.y - rect.top()) / rect.height()).clamp(0.0, 1.0);
    let uv_x = f64::from(uv.left()) + rel_x * f64::from(uv.width());
    let uv_y = f64::from(uv.top()) + rel_y * f64::from(uv.height());
    (uv_x.clamp(0.0, 1.0), (1.0 - uv_y).clamp(0.0, 1.0))
}

/// Maps a normalized domain `x` in `[0, 1]` to screen x inside `rect` for `uv`.
#[must_use]
pub fn domain_x_to_screen(x: f64, rect: egui::Rect, uv: egui::Rect) -> f32 {
    let rel_x = ((x.clamp(0.0, 1.0) as f32) - uv.left()) / uv.width().max(1e-6);
    rect.left() + rel_x * rect.width()
}

/// Maps a normalized domain `y` in `[0, 1]` to screen y inside `rect` for `uv`.
#[must_use]
pub fn domain_y_to_screen(y: f64, rect: egui::Rect, uv: egui::Rect) -> f32 {
    let uv_y = 1.0 - (y.clamp(0.0, 1.0) as f32);
    let rel_y = (uv_y - uv.top()) / uv.height().max(1e-6);
    rect.top() + rel_y * rect.height()
}

fn handle_wheel_zoom(ui: &Ui, resp: &egui::Response, uv: &mut egui::Rect) {
    if resp.hovered() {
        let scroll_y = ui.input(|i| i.smooth_scroll_delta.y);
        if scroll_y.abs() > 0.0 {
            if let Some(pos) = resp.hover_pos() {
                *uv = zoom_uv_at_cursor(*uv, pos, resp.rect, scroll_y);
            }
        }
    }
    if resp.secondary_clicked() {
        *uv = FULL_UV;
    }
}

/// Returns `true` if `cursor_x` is within the grab radius of the `x0` vertical guide on `rect`.
#[must_use]
pub fn is_near_initial_point(cursor_x: f32, rect: egui::Rect, x0: f64, uv: egui::Rect) -> bool {
    let x0_px = domain_x_to_screen(x0, rect, uv);
    (cursor_x - x0_px).abs() <= 12.0
}

/// Returns `true` if `pos` is within the grab radius of the logistic curve `y = r * x * (1 - x)` on `rect`.
#[must_use]
pub fn is_near_logistic_curve(pos: egui::Pos2, rect: egui::Rect, r: f64, uv: egui::Rect) -> bool {
    if rect.width() <= 0.0 || rect.height() <= 0.0 {
        return false;
    }
    let (x, _) = screen_to_domain(pos, rect, uv);
    if !(0.05..=0.95).contains(&x) {
        return false;
    }
    let y = r * x * (1.0 - x);
    if !(0.0..=1.0).contains(&y) {
        return false;
    }
    let curve_py = domain_y_to_screen(y, rect, uv);
    (pos.y - curve_py).abs() <= 12.0
}

fn handle_canvas_interaction(
    ui: &Ui,
    resp: &egui::Response,
    state: &mut AppState,
    allow_initial_point_drag: bool,
) {
    let drag_id = resp.id.with("canvas_drag_state");

    if resp.drag_started() {
        let pointer_pos = resp.interact_pointer_pos();
        let near_x0 = allow_initial_point_drag
            && pointer_pos.is_some_and(|pos| {
                is_near_initial_point(pos.x, resp.rect, state.params.x0, state.cobweb_uv)
            });
        let near_curve = allow_initial_point_drag
            && !near_x0
            && pointer_pos.is_some_and(|pos| {
                is_near_logistic_curve(pos, resp.rect, state.params.r, state.cobweb_uv)
            });

        let mode = if near_x0 {
            CanvasDragMode::InitialPoint
        } else if near_curve {
            CanvasDragMode::LogisticCurve
        } else {
            CanvasDragMode::Playback
        };

        let drag_state = CanvasDragState {
            mode,
            was_playing: state.playing,
            accum_dx: 0.0,
            accum_dy: 0.0,
            did_drag: false,
        };
        ui.data_mut(|d| d.insert_temp(drag_id, drag_state));

        if mode == CanvasDragMode::Playback {
            state.playing = false;
            state.last_tick = None;
        }
    }

    if resp.dragged() {
        let drag_state = ui.data(|d| d.get_temp::<CanvasDragState>(drag_id));
        if let Some(mut s) = drag_state {
            match s.mode {
                CanvasDragMode::InitialPoint => {
                    if let Some(pos) = resp.interact_pointer_pos() {
                        let (x0, _) = screen_to_domain(pos, resp.rect, state.cobweb_uv);
                        state.set_x0_from_cursor(x0);
                    }
                }
                CanvasDragMode::LogisticCurve => {
                    let dy = resp.drag_delta().y;
                    if dy.abs() > 0.0 && resp.rect.height() > 0.0 {
                        s.did_drag = true;
                        let r_delta =
                            f64::from(-dy / resp.rect.height()) * 4.0 * f64::from(state.cobweb_uv.height());
                        state.set_r_from_cursor(state.params.r + r_delta);
                        ui.data_mut(|d| d.insert_temp(drag_id, s));
                    }
                }
                CanvasDragMode::Playback => {
                    let delta = resp.drag_delta();
                    let mut updated = false;
                    if delta.x.abs() > 0.0 {
                        s.did_drag = true;
                        s.accum_dx += delta.x;

                        let max_f = state.max_frame().max(1) as f32;
                        let px_per_frame = (resp.rect.width() / max_f).clamp(1.0, 8.0);
                        let steps = (s.accum_dx / px_per_frame).trunc() as isize;
                        if steps != 0 {
                            s.accum_dx -= (steps as f32) * px_per_frame;
                            state.scrub_frame(steps);
                        }
                        updated = true;
                    }
                    if delta.y.abs() > 0.0 {
                        s.did_drag = true;
                        // Screen y increases downward: dragging up (-delta.y > 0) increases orbit steps.
                        s.accum_dy += -delta.y;

                        let px_per_step = 0.5_f32;
                        let iter_delta = (s.accum_dy / px_per_step).trunc() as i32;
                        if iter_delta != 0 {
                            s.accum_dy -= (iter_delta as f32) * px_per_step;
                            state.adjust_orbit_iterations(iter_delta);
                        }
                        updated = true;
                    }
                    if updated {
                        ui.data_mut(|d| d.insert_temp(drag_id, s));
                    }
                }
            }
        }
    }

    if resp.clicked() {
        let drag_state = ui.data(|d| d.get_temp::<CanvasDragState>(drag_id));
        ui.data_mut(|d| d.remove::<CanvasDragState>(drag_id));
        let is_playback = drag_state.is_none_or(|s| s.mode == CanvasDragMode::Playback);
        let did_drag = drag_state.is_some_and(|s| s.did_drag);
        if is_playback {
            if let Some(s) = drag_state {
                state.playing = s.was_playing;
            }
            if did_drag {
                state.last_tick = None;
            } else {
                state.toggle_playback();
            }
        }
    } else if resp.drag_stopped() {
        let drag_state = ui.data(|d| d.get_temp::<CanvasDragState>(drag_id));
        ui.data_mut(|d| d.remove::<CanvasDragState>(drag_id));
        if let Some(s) = drag_state {
            if s.mode == CanvasDragMode::Playback {
                state.playing = s.was_playing;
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

/// Returns `true` if `cursor_y` is within the grab radius of the horizontal `r` line on `rect`.
#[must_use]
pub fn is_near_bifurcation_r(
    cursor_y: f32,
    rect: egui::Rect,
    r: f64,
    r_start: f64,
    r_end: f64,
    uv: egui::Rect,
) -> bool {
    let r_span = r_end - r_start;
    if r_span.abs() <= 1e-9 {
        return false;
    }
    let t = ((r - r_start) / r_span).clamp(0.0, 1.0);
    let r_py = domain_y_to_screen(t, rect, uv);
    (cursor_y - r_py).abs() <= 12.0
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BifDragMode {
    InitialPoint,
    ParameterR,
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
                let map = make_logistic_map(state.params.r);
                let cobweb = render_cobweb(
                    state.params.width,
                    state.params.height,
                    &map,
                    state.params.x0,
                    state.params.iterations,
                    state.params.skip_transient,
                    state.frame + 1,
                    &state.palette,
                );
                upload_texture(ctx, &mut self.primary_texture, "chaos_canvas", &cobweb);
                self.primary_canvas = Some(cobweb);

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

    /// Returns the right-side Bifurcation [`Canvas`] rendered in `OrbitTrace` mode.
    #[must_use]
    pub fn bifurcation_canvas(&self) -> Option<&Canvas> {
        self.bifurcation_canvas.as_ref()
    }

    /// Returns a snapshot [`Canvas`] suitable for saving as `.ppm`.
    #[must_use]
    pub fn snapshot_canvas(&self, _mode: GuiMode, _palette: &Palette) -> Option<Canvas> {
        self.primary_canvas.clone()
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
                let bif_size = self
                    .bifurcation_texture
                    .as_ref()
                    .map_or(egui::Vec2::ZERO, |t| t.size_vec2());
                let h_gap = if self.bifurcation_texture.is_some() { 12.0_f32 } else { 0.0_f32 };
                let total_w = primary_size.x + bif_size.x;
                let total_h = primary_size.y.max(bif_size.y);
                let avail_w = (avail.x - h_gap).max(1.0);
                let avail_h = avail.y.max(1.0);
                let scale = (avail_w / total_w).min(avail_h / total_h).max(0.01);

                let cobweb_draw = primary_size * scale;
                let bif_draw = bif_size * scale;

                let block_w = cobweb_draw.x + h_gap + bif_draw.x;
                let left_pad = ((avail.x - block_w) * 0.5).max(0.0);
                let left_top_pad = ((avail.y - cobweb_draw.y) * 0.5).max(0.0);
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
                                .uv(state.cobweb_uv)
                                .sense(egui::Sense::click_and_drag()),
                        );
                        handle_wheel_zoom(ui, &cobweb_resp, &mut state.cobweb_uv);
                        let near_x0 = cobweb_resp.hover_pos().is_some_and(|pos| {
                            is_near_initial_point(
                                pos.x,
                                cobweb_resp.rect,
                                state.params.x0,
                                state.cobweb_uv,
                            )
                        });
                        let near_curve = !near_x0
                            && cobweb_resp.hover_pos().is_some_and(|pos| {
                                is_near_logistic_curve(
                                    pos,
                                    cobweb_resp.rect,
                                    state.params.r,
                                    state.cobweb_uv,
                                )
                            });
                        if near_x0 {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                        } else if near_curve {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
                        }
                        handle_canvas_interaction(ui, &cobweb_resp, state, true);

                        let x0_px =
                            domain_x_to_screen(state.params.x0, cobweb_resp.rect, state.cobweb_uv);
                        let x0_py =
                            domain_y_to_screen(state.params.x0, cobweb_resp.rect, state.cobweb_uv);
                        let marker_alpha = if near_x0 { 220 } else { 130 };
                        if cobweb_resp.rect.x_range().contains(x0_px) {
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
                            if cobweb_resp.rect.y_range().contains(x0_py) {
                                ui.painter().circle_filled(
                                    egui::pos2(x0_px, x0_py),
                                    if near_x0 { 5.0_f32 } else { 4.0_f32 },
                                    egui::Color32::from_rgba_unmultiplied(0, 220, 255, marker_alpha),
                                );
                            }
                        }
                    });

                    if let Some(bif_tex) = &self.bifurcation_texture {
                        ui.add_space(h_gap);
                        ui.vertical(|ui| {
                            if right_top_pad > 0.0 {
                                ui.add_space(right_top_pad);
                            }
                            let bif_resp = ui.add(
                                Image::new((bif_tex.id(), bif_draw))
                                    .uv(state.bif_uv)
                                    .sense(egui::Sense::click_and_drag()),
                            );
                            handle_wheel_zoom(ui, &bif_resp, &mut state.bif_uv);
                            let bif_drag_id = bif_resp.id.with("bif_drag_mode");
                            let near_x0_bif = bif_resp.hover_pos().is_some_and(|pos| {
                                is_near_initial_point(
                                    pos.x,
                                    bif_resp.rect,
                                    state.params.x0,
                                    state.bif_uv,
                                )
                            });

                            if bif_resp.drag_started() {
                                let mode = bif_resp
                                    .interact_pointer_pos()
                                    .map_or(BifDragMode::ParameterR, |pos| {
                                        let near_x = is_near_initial_point(
                                            pos.x,
                                            bif_resp.rect,
                                            state.params.x0,
                                            state.bif_uv,
                                        );
                                        let near_r = is_near_bifurcation_r(
                                            pos.y,
                                            bif_resp.rect,
                                            state.params.r,
                                            state.params.r_start,
                                            state.params.r_end,
                                            state.bif_uv,
                                        );
                                        if near_x && !near_r {
                                            BifDragMode::InitialPoint
                                        } else if near_x && near_r {
                                            let x0_px = domain_x_to_screen(
                                                state.params.x0,
                                                bif_resp.rect,
                                                state.bif_uv,
                                            );
                                            let r_span = state.params.r_end - state.params.r_start;
                                            let t = ((state.params.r - state.params.r_start)
                                                / r_span.max(1e-9))
                                            .clamp(0.0, 1.0);
                                            let r_py = domain_y_to_screen(
                                                t,
                                                bif_resp.rect,
                                                state.bif_uv,
                                            );
                                            if (pos.x - x0_px).abs() <= (pos.y - r_py).abs() {
                                                BifDragMode::InitialPoint
                                            } else {
                                                BifDragMode::ParameterR
                                            }
                                        } else {
                                            BifDragMode::ParameterR
                                        }
                                    });
                                ui.data_mut(|d| d.insert_temp(bif_drag_id, mode));
                            }

                            let active_bif_mode = ui
                                .data(|d| d.get_temp::<BifDragMode>(bif_drag_id))
                                .unwrap_or(if near_x0_bif {
                                    BifDragMode::InitialPoint
                                } else {
                                    BifDragMode::ParameterR
                                });

                            if bif_resp.hovered() || bif_resp.dragged() {
                                let icon = match active_bif_mode {
                                    BifDragMode::InitialPoint => egui::CursorIcon::ResizeHorizontal,
                                    BifDragMode::ParameterR => egui::CursorIcon::ResizeVertical,
                                };
                                ui.ctx().set_cursor_icon(icon);
                            }

                            if bif_resp.dragged() {
                                if let Some(pos) = bif_resp.interact_pointer_pos() {
                                    let (dom_x, dom_y) =
                                        screen_to_domain(pos, bif_resp.rect, state.bif_uv);
                                    match active_bif_mode {
                                        BifDragMode::InitialPoint => {
                                            state.set_x0_from_cursor(dom_x);
                                        }
                                        BifDragMode::ParameterR => {
                                            let r = state.params.r_start
                                                + dom_y * (state.params.r_end - state.params.r_start);
                                            state.set_r_from_cursor(r);
                                        }
                                    }
                                }
                            } else if bif_resp.clicked() {
                                if let Some(pos) = bif_resp.interact_pointer_pos() {
                                    let (dom_x, dom_y) =
                                        screen_to_domain(pos, bif_resp.rect, state.bif_uv);
                                    if is_near_initial_point(
                                        pos.x,
                                        bif_resp.rect,
                                        state.params.x0,
                                        state.bif_uv,
                                    ) {
                                        state.set_x0_from_cursor(dom_x);
                                    } else {
                                        let r = state.params.r_start
                                            + dom_y * (state.params.r_end - state.params.r_start);
                                        state.set_r_from_cursor(r);
                                    }
                                }
                            }

                            if bif_resp.drag_stopped() {
                                ui.data_mut(|d| d.remove::<BifDragMode>(bif_drag_id));
                            }

                            let x0_px =
                                domain_x_to_screen(state.params.x0, bif_resp.rect, state.bif_uv);
                            let x0_active = (bif_resp.hovered() || bif_resp.dragged())
                                && active_bif_mode == BifDragMode::InitialPoint;
                            if bif_resp.rect.x_range().contains(x0_px) {
                                ui.painter().line_segment(
                                    [
                                        egui::pos2(x0_px, bif_resp.rect.top()),
                                        egui::pos2(x0_px, bif_resp.rect.bottom()),
                                    ],
                                    egui::Stroke::new(
                                        if x0_active { 1.5_f32 } else { 1.0_f32 },
                                        egui::Color32::from_rgba_unmultiplied(
                                            0,
                                            220,
                                            255,
                                            if x0_active { 220 } else { 130 },
                                        ),
                                    ),
                                );
                            }

                            let r_span = state.params.r_end - state.params.r_start;
                            if r_span.abs() > 1e-9 {
                                let t = ((state.params.r - state.params.r_start) / r_span)
                                    .clamp(0.0, 1.0);
                                let y = domain_y_to_screen(t, bif_resp.rect, state.bif_uv);
                                if bif_resp.rect.y_range().contains(y) {
                                    let r_active = (bif_resp.hovered() || bif_resp.dragged())
                                        && active_bif_mode == BifDragMode::ParameterR;
                                    let stroke_w = if r_active { 1.5_f32 } else { 1.0_f32 };
                                    let alpha = if r_active { 210 } else { 130 };
                                    ui.painter().line_segment(
                                        [
                                            egui::pos2(bif_resp.rect.left(), y),
                                            egui::pos2(bif_resp.rect.right(), y),
                                        ],
                                        egui::Stroke::new(
                                            stroke_w,
                                            egui::Color32::from_rgba_unmultiplied(
                                                255, 255, 255, alpha,
                                            ),
                                        ),
                                    );
                                }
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
