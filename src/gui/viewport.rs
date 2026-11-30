//! Texture upload cache and aspect-preserving viewport orchestration.

use super::canvas_views::{show_bifurcation_canvas, show_cobweb_canvas, show_growth_canvas};
pub use super::geometry::{
    bifurcation_r_from_cursor, cobweb_x_from_cursor, is_near_bifurcation_r,
    is_near_initial_point, is_near_logistic_curve,
};
use super::geometry::compute_main_draw_size;
use super::overlays::{show_main_drag_handle, show_positioned_canvas};
use super::pip::show_pip_canvas;
use super::state::{AppState, GuiMode, OrbitCanvasView};
pub use super::status_bar::show_status_bar;
use crate::animation::scene::{render_bifurcation, render_cobweb};
use crate::animation::{render_frame, Mode};
use crate::math::make_logistic_map;
use crate::render::{Canvas, Palette};
use egui::{ColorImage, Context, TextureHandle, TextureOptions, Ui};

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
                if self.bifurcation_key.as_ref() != Some(&bif_key)
                    || self.bifurcation_texture.is_none()
                {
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
                    upload_texture(
                        ctx,
                        &mut self.bifurcation_texture,
                        "chaos_bifurcation_canvas",
                        &bif,
                    );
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

    /// Draws the active canvas, drag handle, and optional PiP overlay inside `ui`.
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
                    |ui| show_growth_canvas(ui, primary_tex, draw_size, fit_size, avail, state),
                );
                show_main_drag_handle(ui, main_rect, draw_size, avail, state);
            }
        }
    }
}
