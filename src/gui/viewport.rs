//! Texture upload cache, aspect-preserving canvas display, and bottom status bar.

use super::state::{AppState, GuiMode, OrbitCanvasView};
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

/// Returns `true` if `cursor_x` is within the grab radius of the `x0` vertical guide on `rect`.
#[must_use]
pub fn is_near_initial_point(cursor_x: f32, rect: egui::Rect, x0: f64) -> bool {
    let x0_px = rect.left() + (x0.clamp(0.0, 1.0) as f32) * rect.width();
    (cursor_x - x0_px).abs() <= 12.0
}

/// Returns `true` if `pos` is within the grab radius of the logistic curve `y = r * x * (1 - x)` on `rect`.
#[must_use]
pub fn is_near_logistic_curve(pos: egui::Pos2, rect: egui::Rect, r: f64) -> bool {
    if rect.width() <= 0.0 || rect.height() <= 0.0 {
        return false;
    }
    let x = f64::from((pos.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
    if !(0.05..=0.95).contains(&x) {
        return false;
    }
    let y = r * x * (1.0 - x);
    if !(0.0..=1.0).contains(&y) {
        return false;
    }
    let curve_py = rect.bottom() - (y as f32) * rect.height();
    (pos.y - curve_py).abs() <= 12.0
}

fn handle_canvas_interaction(
    ui: &Ui,
    resp: &egui::Response,
    state: &mut AppState,
    allow_initial_point_drag: bool,
) {
    if resp.secondary_clicked() {
        state.settings_open = !state.settings_open;
    }

    let drag_id = resp.id.with("canvas_drag_state");

    if resp.drag_started() {
        let pointer_pos = resp.interact_pointer_pos();
        let near_x0 = allow_initial_point_drag
            && pointer_pos.is_some_and(|pos| is_near_initial_point(pos.x, resp.rect, state.params.x0));
        let near_curve = allow_initial_point_drag
            && !near_x0
            && pointer_pos.is_some_and(|pos| is_near_logistic_curve(pos, resp.rect, state.params.r));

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
                        if resp.rect.contains(pos) {
                            let x0 = cobweb_x_from_cursor(pos.x, resp.rect);
                            state.set_x0_from_cursor(x0);
                        }
                    }
                }
                CanvasDragMode::LogisticCurve => {
                    if let Some(pos) = resp.interact_pointer_pos() {
                        if resp.rect.contains(pos) {
                            let dy = resp.drag_delta().y;
                            if dy.abs() > 0.0 && resp.rect.height() > 0.0 {
                                s.did_drag = true;
                                let r_delta = f64::from(-dy / resp.rect.height()) * 4.0;
                                state.set_r_from_cursor(state.params.r + r_delta);
                                ui.data_mut(|d| d.insert_temp(drag_id, s));
                            }
                        }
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
) -> bool {
    let r_span = r_end - r_start;
    if r_span.abs() <= 1e-9 {
        return false;
    }
    let t = ((r - r_start) / r_span).clamp(0.0, 1.0) as f32;
    let r_py = rect.bottom() - t * rect.height();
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
        let bg_resp = ui.interact(
            ui.max_rect(),
            ui.id().with("viewport_bg"),
            egui::Sense::click(),
        );
        if bg_resp.secondary_clicked() {
            state.settings_open = !state.settings_open;
        }

        let Some(primary_tex) = &self.primary_texture else {
            return;
        };
        let avail = ui.available_size();
        let primary_size = primary_tex.size_vec2();
        if primary_size.x <= 0.0 || primary_size.y <= 0.0 {
            return;
        }

        match state.mode {
            GuiMode::OrbitTrace => match state.orbit_canvas_view {
                OrbitCanvasView::Cobweb => {
                    let scale = (avail.x / primary_size.x)
                        .min(avail.y / primary_size.y)
                        .max(0.01);
                    let draw_size = primary_size * scale;
                    let main_rect = show_centered_canvas(ui, avail, draw_size, |ui| {
                        show_cobweb_canvas(ui, primary_tex, draw_size, state)
                    });
                    if state.show_pip_canvas {
                        if let Some(bif_tex) = &self.bifurcation_texture {
                            show_pip_canvas(ui, bif_tex, main_rect, ui.max_rect(), state);
                        }
                    }
                }
                OrbitCanvasView::Bifurcation => {
                    if let Some(bif_tex) = &self.bifurcation_texture {
                        let bif_size = bif_tex.size_vec2();
                        if bif_size.x > 0.0 && bif_size.y > 0.0 {
                            let scale = (avail.x / bif_size.x)
                                .min(avail.y / bif_size.y)
                                .max(0.01);
                            let draw_size = bif_size * scale;
                            let main_rect = show_centered_canvas(ui, avail, draw_size, |ui| {
                                show_bifurcation_canvas(ui, bif_tex, draw_size, state)
                            });
                            if state.show_pip_canvas {
                                show_pip_canvas(ui, primary_tex, main_rect, ui.max_rect(), state);
                            }
                        }
                    }
                }
            },
            GuiMode::BifurcationGrowth => {
                let scale = (avail.x / primary_size.x)
                    .min(avail.y / primary_size.y)
                    .max(0.01);
                let draw_size = primary_size * scale;

                show_centered_canvas(ui, avail, draw_size, |ui| {
                    let resp = ui.add(
                        Image::new((primary_tex.id(), draw_size))
                            .sense(egui::Sense::click_and_drag()),
                    );
                    handle_canvas_interaction(ui, &resp, state, false);
                    resp.rect
                });
            }
        }
    }
}

fn show_centered_canvas(
    ui: &mut Ui,
    avail: egui::Vec2,
    draw_size: egui::Vec2,
    add_contents: impl FnOnce(&mut Ui) -> egui::Rect,
) -> egui::Rect {
    let pad_x = ((avail.x - draw_size.x) * 0.5).max(0.0);
    let pad_y = ((avail.y - draw_size.y) * 0.5).max(0.0);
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

fn show_cobweb_canvas(
    ui: &mut Ui,
    primary_tex: &TextureHandle,
    draw_size: egui::Vec2,
    state: &mut AppState,
) -> egui::Rect {
    let cobweb_resp = ui.add(
        Image::new((primary_tex.id(), draw_size)).sense(egui::Sense::click_and_drag()),
    );
    let near_x0 = cobweb_resp
        .hover_pos()
        .is_some_and(|pos| is_near_initial_point(pos.x, cobweb_resp.rect, state.params.x0));
    let near_curve = !near_x0
        && cobweb_resp
            .hover_pos()
            .is_some_and(|pos| is_near_logistic_curve(pos, cobweb_resp.rect, state.params.r));
    if near_x0 {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
    } else if near_curve {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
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
    cobweb_resp.rect
}

fn show_bifurcation_canvas(
    ui: &mut Ui,
    bif_tex: &TextureHandle,
    draw_size: egui::Vec2,
    state: &mut AppState,
) -> egui::Rect {
    let bif_resp =
        ui.add(Image::new((bif_tex.id(), draw_size)).sense(egui::Sense::click_and_drag()));
    let bif_drag_id = bif_resp.id.with("bif_drag_mode");
    let near_x0_bif = bif_resp
        .hover_pos()
        .is_some_and(|pos| is_near_initial_point(pos.x, bif_resp.rect, state.params.x0));

    if bif_resp.drag_started() {
        let mode = bif_resp
            .interact_pointer_pos()
            .map_or(BifDragMode::ParameterR, |pos| {
                let near_x = is_near_initial_point(pos.x, bif_resp.rect, state.params.x0);
                let near_r = is_near_bifurcation_r(
                    pos.y,
                    bif_resp.rect,
                    state.params.r,
                    state.params.r_start,
                    state.params.r_end,
                );
                if near_x && !near_r {
                    BifDragMode::InitialPoint
                } else if near_x && near_r {
                    let x0_px = bif_resp.rect.left()
                        + (state.params.x0.clamp(0.0, 1.0) as f32) * bif_resp.rect.width();
                    let r_span = state.params.r_end - state.params.r_start;
                    let t = ((state.params.r - state.params.r_start) / r_span.max(1e-9))
                        .clamp(0.0, 1.0) as f32;
                    let r_py = bif_resp.rect.bottom() - t * bif_resp.rect.height();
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

    if bif_resp.secondary_clicked() {
        state.settings_open = !state.settings_open;
    }

    if bif_resp.dragged() {
        if let Some(pos) = bif_resp.interact_pointer_pos() {
            if bif_resp.rect.contains(pos) {
                match active_bif_mode {
                    BifDragMode::InitialPoint => {
                        let x0 = cobweb_x_from_cursor(pos.x, bif_resp.rect);
                        state.set_x0_from_cursor(x0);
                    }
                    BifDragMode::ParameterR => {
                        let r = bifurcation_r_from_cursor(
                            pos.y,
                            bif_resp.rect,
                            state.params.r_start,
                            state.params.r_end,
                        );
                        state.set_r_from_cursor(r);
                    }
                }
            }
        }
    } else if bif_resp.clicked() {
        if let Some(pos) = bif_resp.interact_pointer_pos() {
            if bif_resp.rect.contains(pos) {
                if is_near_initial_point(pos.x, bif_resp.rect, state.params.x0) {
                    let x0 = cobweb_x_from_cursor(pos.x, bif_resp.rect);
                    state.set_x0_from_cursor(x0);
                } else {
                    let r = bifurcation_r_from_cursor(
                        pos.y,
                        bif_resp.rect,
                        state.params.r_start,
                        state.params.r_end,
                    );
                    state.set_r_from_cursor(r);
                }
            }
        }
    }

    if bif_resp.drag_stopped() {
        ui.data_mut(|d| d.remove::<BifDragMode>(bif_drag_id));
    }

    let x0_clamped = state.params.x0.clamp(0.0, 1.0) as f32;
    let x0_px = bif_resp.rect.left() + x0_clamped * bif_resp.rect.width();
    let x0_active =
        (bif_resp.hovered() || bif_resp.dragged()) && active_bif_mode == BifDragMode::InitialPoint;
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

    let r_span = state.params.r_end - state.params.r_start;
    if r_span.abs() > 1e-9 {
        let t = ((state.params.r - state.params.r_start) / r_span).clamp(0.0, 1.0) as f32;
        let y = bif_resp.rect.bottom() - t * bif_resp.rect.height();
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
                egui::Color32::from_rgba_unmultiplied(255, 255, 255, alpha),
            ),
        );
    }
    bif_resp.rect
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PipDragMode {
    Move,
    Resize {
        left: bool,
        right: bool,
        top: bool,
        bottom: bool,
    },
}

fn pip_hit_edges(pos: egui::Pos2, rect: egui::Rect) -> Option<PipDragMode> {
    let grab = 8.0_f32;
    let left = (pos.x - rect.left()).abs() <= grab;
    let right = (pos.x - rect.right()).abs() <= grab;
    let top = (pos.y - rect.top()).abs() <= grab;
    let bottom = (pos.y - rect.bottom()).abs() <= grab;
    if left || right || top || bottom {
        Some(PipDragMode::Resize {
            left,
            right,
            top,
            bottom,
        })
    } else {
        None
    }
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
        PipDragMode::Resize {
            left,
            right,
            top,
            bottom,
        } => match (left || right, top || bottom) {
            (true, true) => {
                if (left && top) || (right && bottom) {
                    egui::CursorIcon::ResizeNwSe
                } else {
                    egui::CursorIcon::ResizeNeSw
                }
            }
            (true, false) => egui::CursorIcon::ResizeHorizontal,
            (false, true) => egui::CursorIcon::ResizeVertical,
            (false, false) => egui::CursorIcon::Grab,
        },
    }
}

fn show_pip_canvas(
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
    let max_pip = main_rect.size() * frac;
    let scale = (max_pip.x / pip_tex_size.x)
        .min(max_pip.y / pip_tex_size.y)
        .max(0.01);
    let pip_size = pip_tex_size * scale;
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
            .and_then(|pos| pip_hit_edges(pos, pip_rect))
            .unwrap_or(PipDragMode::Move);
        ui.data_mut(|d| d.insert_temp(pip_drag_id, mode));
    }

    let active_mode = ui
        .data(|d| d.get_temp::<PipDragMode>(pip_drag_id))
        .unwrap_or_else(|| {
            pip_resp
                .hover_pos()
                .and_then(|pos| pip_hit_edges(pos, pip_rect))
                .unwrap_or(PipDragMode::Move)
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
            PipDragMode::Resize {
                left,
                right,
                top,
                bottom,
            } => {
                let dx = if left {
                    -delta.x
                } else if right {
                    delta.x
                } else {
                    0.0
                };
                let dy = if top {
                    -delta.y
                } else if bottom {
                    delta.y
                } else {
                    0.0
                };
                let size_delta = if (left || right) && (top || bottom) {
                    0.5 * (dx + dy)
                } else if left || right {
                    dx
                } else {
                    dy
                };
                let base_dim = main_rect.width().min(main_rect.height()).max(1.0);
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

/// Renders the bottom status bar with live parameter and orbit readouts.
pub fn show_status_bar(ui: &mut Ui, state: &AppState) {
    let (r, x0) = state.effective_r_and_x0();
    let max_f = state.max_frame();
    let tail = state.orbit_tail_summary();

    ui.horizontal_wrapped(|ui| {
        if state.mode == GuiMode::OrbitTrace {
            ui.strong(match state.orbit_canvas_view {
                OrbitCanvasView::Cobweb => "Cobweb Diagram",
                OrbitCanvasView::Bifurcation => "Bifurcation Diagram",
            });
        } else {
            ui.strong(state.mode.label());
        }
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
