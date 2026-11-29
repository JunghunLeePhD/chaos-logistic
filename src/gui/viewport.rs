//! Texture upload cache, aspect-preserving canvas display, and bottom status bar.

pub use super::geometry::{
    bifurcation_r_from_cursor, cobweb_x_from_cursor, is_near_bifurcation_r,
    is_near_initial_point, is_near_logistic_curve,
};
use super::geometry::{
    apply_main_canvas_resize, compute_main_draw_size, hit_rect_edges, resize_cursor_for_edges,
    RectEdges,
};
use super::overlays::{
    draw_bifurcation_r_guide, draw_canvas_outline, draw_x0_guide, show_main_drag_handle,
    show_positioned_canvas,
};
use super::pip::show_pip_canvas;
use super::state::{AppState, GuiMode, OrbitCanvasView};
pub use super::status_bar::show_status_bar;
use crate::animation::scene::{render_bifurcation, render_cobweb};
use crate::animation::{render_frame, Mode};
use crate::math::make_logistic_map;
use crate::render::{Canvas, Palette};
use egui::{ColorImage, Context, Image, TextureHandle, TextureOptions, Ui};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CanvasDragMode {
    Resize(RectEdges),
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

fn handle_canvas_interaction(
    ui: &Ui,
    resp: &egui::Response,
    state: &mut AppState,
    allow_initial_point_drag: bool,
    fit_size: egui::Vec2,
    avail: egui::Vec2,
) {
    if resp.secondary_clicked() {
        state.settings_open = !state.settings_open;
    }

    let drag_id = resp.id.with("canvas_drag_state");

    if resp.drag_started() {
        let origin = ui
            .input(|i| i.pointer.press_origin())
            .or_else(|| resp.interact_pointer_pos());
        let edge_hit = origin.and_then(|pos| hit_rect_edges(pos, resp.rect, 8.0));
        let near_x0 = allow_initial_point_drag
            && edge_hit.is_none()
            && origin.is_some_and(|pos| is_near_initial_point(pos.x, resp.rect, state.params.x0));
        let near_curve = allow_initial_point_drag
            && edge_hit.is_none()
            && !near_x0
            && origin.is_some_and(|pos| is_near_logistic_curve(pos, resp.rect, state.params.r));

        let mode = if let Some(edges) = edge_hit {
            CanvasDragMode::Resize(edges)
        } else if near_x0 {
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
                CanvasDragMode::Resize(edges) => {
                    ui.ctx().set_cursor_icon(resize_cursor_for_edges(edges));
                    apply_main_canvas_resize(
                        edges,
                        resp.drag_delta(),
                        fit_size,
                        avail,
                        &mut state.main_canvas_scale,
                    );
                }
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BifDragMode {
    Resize(RectEdges),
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
                    let (fit_size, draw_size) =
                        compute_main_draw_size(primary_size, avail, state.main_canvas_scale);
                    let main_rect = show_positioned_canvas(
                        ui,
                        avail,
                        draw_size,
                        state.main_canvas_pos_norm,
                        |ui| show_cobweb_canvas(ui, primary_tex, draw_size, fit_size, avail, state),
                    );
                    show_main_drag_handle(ui, main_rect, draw_size, avail, state);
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
                            let (fit_size, draw_size) =
                                compute_main_draw_size(bif_size, avail, state.main_canvas_scale);
                            let main_rect = show_positioned_canvas(
                                ui,
                                avail,
                                draw_size,
                                state.main_canvas_pos_norm,
                                |ui| {
                                    show_bifurcation_canvas(
                                        ui, bif_tex, draw_size, fit_size, avail, state,
                                    )
                                },
                            );
                            show_main_drag_handle(ui, main_rect, draw_size, avail, state);
                            if state.show_pip_canvas {
                                show_pip_canvas(ui, primary_tex, main_rect, ui.max_rect(), state);
                            }
                        }
                    }
                }
            },
            GuiMode::BifurcationGrowth => {
                let (fit_size, draw_size) =
                    compute_main_draw_size(primary_size, avail, state.main_canvas_scale);

                let main_rect = show_positioned_canvas(
                    ui,
                    avail,
                    draw_size,
                    state.main_canvas_pos_norm,
                    |ui| {
                        let resp = ui.add(
                            Image::new((primary_tex.id(), draw_size))
                                .sense(egui::Sense::click_and_drag()),
                        );
                        if let Some(edges) = resp
                            .hover_pos()
                            .and_then(|pos| hit_rect_edges(pos, resp.rect, 8.0))
                        {
                            ui.ctx().set_cursor_icon(resize_cursor_for_edges(edges));
                        }
                        handle_canvas_interaction(ui, &resp, state, false, fit_size, avail);
                        draw_canvas_outline(ui.painter(), resp.rect, false);
                        resp.rect
                    },
                );
                show_main_drag_handle(ui, main_rect, draw_size, avail, state);
            }
        }
    }
}

fn show_cobweb_canvas(
    ui: &mut Ui,
    primary_tex: &TextureHandle,
    draw_size: egui::Vec2,
    fit_size: egui::Vec2,
    avail: egui::Vec2,
    state: &mut AppState,
) -> egui::Rect {
    let cobweb_resp = ui.add(
        Image::new((primary_tex.id(), draw_size)).sense(egui::Sense::click_and_drag()),
    );
    let edge_hover = cobweb_resp
        .hover_pos()
        .and_then(|pos| hit_rect_edges(pos, cobweb_resp.rect, 8.0));
    let near_x0 = edge_hover.is_none()
        && cobweb_resp
            .hover_pos()
            .is_some_and(|pos| is_near_initial_point(pos.x, cobweb_resp.rect, state.params.x0));
    let near_curve = edge_hover.is_none()
        && !near_x0
        && cobweb_resp
            .hover_pos()
            .is_some_and(|pos| is_near_logistic_curve(pos, cobweb_resp.rect, state.params.r));
    if let Some(edges) = edge_hover {
        ui.ctx().set_cursor_icon(resize_cursor_for_edges(edges));
    } else if near_x0 {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
    } else if near_curve {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
    }
    handle_canvas_interaction(ui, &cobweb_resp, state, true, fit_size, avail);
    draw_canvas_outline(ui.painter(), cobweb_resp.rect, edge_hover.is_some());

    draw_x0_guide(
        ui.painter(),
        cobweb_resp.rect,
        state.params.x0,
        near_x0,
        true,
        if near_x0 { 1.5_f32 } else { 1.0_f32 },
        if near_x0 { 5.0_f32 } else { 4.0_f32 },
    );
    cobweb_resp.rect
}

fn show_bifurcation_canvas(
    ui: &mut Ui,
    bif_tex: &TextureHandle,
    draw_size: egui::Vec2,
    fit_size: egui::Vec2,
    avail: egui::Vec2,
    state: &mut AppState,
) -> egui::Rect {
    let bif_resp =
        ui.add(Image::new((bif_tex.id(), draw_size)).sense(egui::Sense::click_and_drag()));
    let bif_drag_id = bif_resp.id.with("bif_drag_mode");
    let edge_hover = bif_resp
        .hover_pos()
        .and_then(|pos| hit_rect_edges(pos, bif_resp.rect, 8.0));
    let near_x0_bif = edge_hover.is_none()
        && bif_resp
            .hover_pos()
            .is_some_and(|pos| is_near_initial_point(pos.x, bif_resp.rect, state.params.x0));

    if bif_resp.drag_started() {
        let origin = ui
            .input(|i| i.pointer.press_origin())
            .or_else(|| bif_resp.interact_pointer_pos());
        let mode = origin.map_or(BifDragMode::ParameterR, |pos| {
            if let Some(edges) = hit_rect_edges(pos, bif_resp.rect, 8.0) {
                BifDragMode::Resize(edges)
            } else {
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
            }
        });
        ui.data_mut(|d| d.insert_temp(bif_drag_id, mode));
    }

    let active_bif_mode = ui
        .data(|d| d.get_temp::<BifDragMode>(bif_drag_id))
        .unwrap_or_else(|| {
            if let Some(edges) = edge_hover {
                BifDragMode::Resize(edges)
            } else if near_x0_bif {
                BifDragMode::InitialPoint
            } else {
                BifDragMode::ParameterR
            }
        });

    if bif_resp.hovered() || bif_resp.dragged() {
        let icon = match active_bif_mode {
            BifDragMode::Resize(edges) => resize_cursor_for_edges(edges),
            BifDragMode::InitialPoint => egui::CursorIcon::ResizeHorizontal,
            BifDragMode::ParameterR => egui::CursorIcon::ResizeVertical,
        };
        ui.ctx().set_cursor_icon(icon);
    }

    if bif_resp.secondary_clicked() {
        state.settings_open = !state.settings_open;
    }

    if bif_resp.dragged() {
        match active_bif_mode {
            BifDragMode::Resize(edges) => {
                apply_main_canvas_resize(
                    edges,
                    bif_resp.drag_delta(),
                    fit_size,
                    avail,
                    &mut state.main_canvas_scale,
                );
            }
            BifDragMode::InitialPoint | BifDragMode::ParameterR => {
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
                            BifDragMode::Resize(_) => {}
                        }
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

    let x0_active =
        (bif_resp.hovered() || bif_resp.dragged()) && active_bif_mode == BifDragMode::InitialPoint;
    draw_x0_guide(
        ui.painter(),
        bif_resp.rect,
        state.params.x0,
        x0_active,
        false,
        if x0_active { 1.5_f32 } else { 1.0_f32 },
        0.0,
    );

    let r_active =
        (bif_resp.hovered() || bif_resp.dragged()) && active_bif_mode == BifDragMode::ParameterR;
    draw_bifurcation_r_guide(
        ui.painter(),
        bif_resp.rect,
        state.params.r,
        state.params.r_start,
        state.params.r_end,
        r_active,
        if r_active { 1.5_f32 } else { 1.0_f32 },
    );
    draw_canvas_outline(ui.painter(), bif_resp.rect, edge_hover.is_some());
    bif_resp.rect
}
