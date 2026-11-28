//! Texture upload cache, aspect-preserving canvas display, and bottom status bar.

use super::state::AppState;
use crate::animation::render_frame;
use crate::render::Canvas;
use egui::{ColorImage, Context, Image, TextureHandle, TextureOptions, Ui};

/// Manages the offscreen [`Canvas`] and its GPU [`TextureHandle`].
#[derive(Default)]
pub struct CanvasViewport {
    texture: Option<TextureHandle>,
    canvas: Option<Canvas>,
}

impl CanvasViewport {
    /// Re-renders the canvas and uploads the texture when `state.dirty` is set.
    pub fn ensure_updated(&mut self, ctx: &Context, state: &mut AppState) {
        if !state.dirty && self.texture.is_some() {
            return;
        }
        let canvas = render_frame(state.mode, &state.params, &state.palette, state.frame);
        let image = ColorImage::from_rgb([canvas.width(), canvas.height()], canvas.pixels());
        match &mut self.texture {
            Some(tex) => tex.set(image, TextureOptions::NEAREST),
            None => {
                self.texture = Some(ctx.load_texture(
                    "chaos_canvas",
                    image,
                    TextureOptions::NEAREST,
                ));
            }
        }
        self.canvas = Some(canvas);
        state.dirty = false;
    }

    /// Returns the most recently rendered [`Canvas`].
    #[must_use]
    pub fn canvas(&self) -> Option<&Canvas> {
        self.canvas.as_ref()
    }

    /// Draws the cached texture centered inside `ui`, preserving aspect ratio.
    pub fn show_canvas(&self, ui: &mut Ui) {
        let Some(tex) = &self.texture else {
            return;
        };
        let avail = ui.available_size();
        let tex_size = tex.size_vec2();
        if tex_size.x <= 0.0 || tex_size.y <= 0.0 {
            return;
        }
        let scale = (avail.x / tex_size.x).min(avail.y / tex_size.y).max(0.01);
        let draw_size = tex_size * scale;

        ui.centered_and_justified(|ui| {
            ui.add(Image::new((tex.id(), draw_size)));
        });
    }
}

/// Renders the bottom status bar with live parameter and orbit readouts.
pub fn show_status_bar(ui: &mut Ui, state: &AppState) {
    let (r, x0) = state.params.effective_r_and_x0(state.mode, state.frame);
    let max_f = state.max_frame();
    let tail = state.orbit_tail_summary();

    ui.horizontal_wrapped(|ui| {
        ui.strong(state.mode.label());
        ui.separator();
        ui.label(format!("r = {r:.4}"));
        ui.separator();
        ui.label(format!("x0 = {x0:.4}"));
        ui.separator();
        ui.label(format!("frame {}/{}", state.frame, max_f));
        ui.separator();
        ui.label(format!("orbit tail: [{tail}]"));
        ui.separator();
        ui.weak(format!("v{}", crate::VERSION));
    });
}
