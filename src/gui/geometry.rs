//! Pure viewport coordinate mapping, hit-testing, and resize geometry helpers.

/// Which edges of a rectangle are currently targeted by a pointer interaction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RectEdges {
    pub left: bool,
    pub right: bool,
    pub top: bool,
    pub bottom: bool,
}

/// Returns the edges of `rect` within `grab` pixels of `pos`, or `None` if interior/outside.
#[must_use]
pub fn hit_rect_edges(pos: egui::Pos2, rect: egui::Rect, grab: f32) -> Option<RectEdges> {
    let left = (pos.x - rect.left()).abs() <= grab;
    let right = (pos.x - rect.right()).abs() <= grab;
    let top = (pos.y - rect.top()).abs() <= grab;
    let bottom = (pos.y - rect.bottom()).abs() <= grab;
    if left || right || top || bottom {
        Some(RectEdges {
            left,
            right,
            top,
            bottom,
        })
    } else {
        None
    }
}

/// Maps a [`RectEdges`] selection to the matching `egui` resize cursor icon.
#[must_use]
pub fn resize_cursor_for_edges(edges: RectEdges) -> egui::CursorIcon {
    match (edges.left || edges.right, edges.top || edges.bottom) {
        (true, true) => {
            if (edges.left && edges.top) || (edges.right && edges.bottom) {
                egui::CursorIcon::ResizeNwSe
            } else {
                egui::CursorIcon::ResizeNeSw
            }
        }
        (true, false) => egui::CursorIcon::ResizeHorizontal,
        (false, true) => egui::CursorIcon::ResizeVertical,
        (false, false) => egui::CursorIcon::Grab,
    }
}

/// Computes `(fit_size, draw_size)` for a texture inside `avail` using `scale_xy`.
#[must_use]
pub fn compute_main_draw_size(
    tex_size: egui::Vec2,
    avail: egui::Vec2,
    scale_xy: [f32; 2],
) -> (egui::Vec2, egui::Vec2) {
    let fit_scale = (avail.x / tex_size.x).min(avail.y / tex_size.y).max(0.01);
    let fit_size = tex_size * fit_scale;
    let min_w = 120.0_f32.min(avail.x.max(1.0));
    let min_h = 120.0_f32.min(avail.y.max(1.0));
    let draw_size = egui::vec2(
        (fit_size.x * scale_xy[0]).clamp(min_w, avail.x.max(min_w)),
        (fit_size.y * scale_xy[1]).clamp(min_h, avail.y.max(min_h)),
    );
    (fit_size, draw_size)
}

/// Applies an edge/corner drag `delta` symmetrically to `scale_xy`, clamped within `avail`.
pub fn apply_main_canvas_resize(
    edges: RectEdges,
    delta: egui::Vec2,
    fit_size: egui::Vec2,
    avail: egui::Vec2,
    scale_xy: &mut [f32; 2],
) {
    let min_w = 120.0_f32.min(avail.x.max(1.0));
    let min_h = 120.0_f32.min(avail.y.max(1.0));
    if (edges.left || edges.right) && fit_size.x > 0.0 {
        let dx = if edges.left { -delta.x } else { delta.x };
        let new_w = (fit_size.x * scale_xy[0] + 2.0 * dx).clamp(min_w, avail.x.max(min_w));
        scale_xy[0] = new_w / fit_size.x;
    }
    if (edges.top || edges.bottom) && fit_size.y > 0.0 {
        let dy = if edges.top { -delta.y } else { delta.y };
        let new_h = (fit_size.y * scale_xy[1] + 2.0 * dy).clamp(min_h, avail.y.max(min_h));
        scale_xy[1] = new_h / fit_size.y;
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hit_rect_edges_and_cursors_work() {
        let rect = egui::Rect::from_min_size(egui::pos2(10.0, 20.0), egui::vec2(100.0, 100.0));

        let tl = hit_rect_edges(egui::pos2(12.0, 22.0), rect, 8.0).expect("top-left");
        assert!(tl.left && tl.top && !tl.right && !tl.bottom);
        assert_eq!(resize_cursor_for_edges(tl), egui::CursorIcon::ResizeNwSe);

        let tr = hit_rect_edges(egui::pos2(108.0, 22.0), rect, 8.0).expect("top-right");
        assert_eq!(resize_cursor_for_edges(tr), egui::CursorIcon::ResizeNeSw);

        let right = hit_rect_edges(egui::pos2(109.0, 70.0), rect, 8.0).expect("right");
        assert_eq!(
            resize_cursor_for_edges(right),
            egui::CursorIcon::ResizeHorizontal
        );

        let bottom = hit_rect_edges(egui::pos2(60.0, 118.0), rect, 8.0).expect("bottom");
        assert_eq!(
            resize_cursor_for_edges(bottom),
            egui::CursorIcon::ResizeVertical
        );

        assert!(hit_rect_edges(egui::pos2(60.0, 70.0), rect, 8.0).is_none());
    }

    #[test]
    fn compute_and_apply_main_canvas_resize_clamp_to_avail() {
        let tex = egui::vec2(200.0, 200.0);
        let avail = egui::vec2(800.0, 400.0);
        let mut scale_xy = [1.0_f32, 1.0_f32];
        let (fit, draw) = compute_main_draw_size(tex, avail, scale_xy);
        assert_eq!(fit, egui::vec2(400.0, 400.0));
        assert_eq!(draw, egui::vec2(400.0, 400.0));

        let right_edge = RectEdges {
            left: false,
            right: true,
            top: false,
            bottom: false,
        };
        apply_main_canvas_resize(right_edge, egui::vec2(-50.0, 0.0), fit, avail, &mut scale_xy);
        assert!((scale_xy[0] - 0.75).abs() < 1e-5);

        // Shrinking beyond 120px clamps at 120px.
        apply_main_canvas_resize(
            right_edge,
            egui::vec2(-500.0, 0.0),
            fit,
            avail,
            &mut scale_xy,
        );
        let (_, clamped_draw) = compute_main_draw_size(tex, avail, scale_xy);
        assert!((clamped_draw.x - 120.0).abs() < 1e-4);
    }
}
