//! Cairo painting for the scene-graph canvas.
//!
//! Each paint call returns a status. A failed stroke or fill leaves the
//! previous pixels, and the next draw replaces the frame, so the page
//! ignores that status.

use std::f64::consts::PI;

use gtk4::cairo::{Context, FontSlant, FontWeight};

use crate::domain::program::graph::EdgeStatus;
use crate::domain::program::role::SceneRole;
use crate::presentation::program;

use super::{GraphModel, GraphNode, GRID_STEP, NODE_HEIGHT, NODE_RADIUS, NODE_WIDTH};

pub(super) fn draw_canvas(ctx: &Context, width: i32, height: i32, model: &GraphModel) {
    let palette = Palette::for_current_theme();
    let width = width as f64;
    let height = height as f64;

    set_rgb(ctx, palette.background);
    ctx.rectangle(0.0, 0.0, width, height);
    let _ = ctx.fill();

    draw_grid(ctx, width, height, palette.grid);

    for edge in &model.edges {
        draw_edge(
            ctx,
            &model.nodes[edge.from],
            &model.nodes[edge.to],
            edge.status,
        );
    }

    let subtitles = program::RoleSubtitles::load();
    for node in &model.nodes {
        draw_node(ctx, node, &palette, subtitles.for_role(node.role));
    }
}

fn draw_grid(ctx: &Context, width: f64, height: f64, color: Color) {
    set_rgb(ctx, color);
    ctx.set_line_width(1.0);

    let left = 0.0;
    let top = 0.0;
    let right = width;
    let bottom = height;

    let mut x = (left / GRID_STEP).floor() * GRID_STEP;
    while x <= right {
        ctx.move_to(x, top);
        ctx.line_to(x, bottom);
        x += GRID_STEP;
    }

    let mut y = (top / GRID_STEP).floor() * GRID_STEP;
    while y <= bottom {
        ctx.move_to(left, y);
        ctx.line_to(right, y);
        y += GRID_STEP;
    }

    let _ = ctx.stroke();
}

fn draw_edge(ctx: &Context, from: &GraphNode, to: &GraphNode, status: EdgeStatus) {
    let (start, end) = edge_points(from, to);
    let color = match status {
        EdgeStatus::Ok => Color(0.20, 0.52, 0.89),
        EdgeStatus::Warning => Color(0.88, 0.58, 0.05),
        EdgeStatus::Forbidden => Color(0.75, 0.11, 0.16),
    };

    set_rgb(ctx, color);
    ctx.set_line_width(2.6);
    ctx.move_to(start.0, start.1);

    let mid_x = (start.0 + end.0) / 2.0;
    ctx.curve_to(mid_x, start.1, mid_x, end.1, end.0, end.1);
    let _ = ctx.stroke();

    draw_arrow(ctx, end, arrival_angle(start, end), color);
}

/// The arrow follows the cubic's horizontal end tangent. A vertical pair has
/// no tangent, so the straight chord is the direction there.
fn arrival_angle(start: (f64, f64), end: (f64, f64)) -> f64 {
    let tangent = end.0 - (start.0 + end.0) / 2.0;
    if tangent.abs() < f64::EPSILON {
        (end.1 - start.1).atan2(end.0 - start.0)
    } else {
        0.0_f64.atan2(tangent)
    }
}

fn draw_arrow(ctx: &Context, tip: (f64, f64), angle: f64, color: Color) {
    let size = 10.0;
    let left = (
        tip.0 - size * (angle - PI / 6.0).cos(),
        tip.1 - size * (angle - PI / 6.0).sin(),
    );
    let right = (
        tip.0 - size * (angle + PI / 6.0).cos(),
        tip.1 - size * (angle + PI / 6.0).sin(),
    );

    set_rgb(ctx, color);
    ctx.move_to(tip.0, tip.1);
    ctx.line_to(left.0, left.1);
    ctx.line_to(right.0, right.1);
    ctx.close_path();
    let _ = ctx.fill();
}

fn edge_points(from: &GraphNode, to: &GraphNode) -> ((f64, f64), (f64, f64)) {
    let (from_x, from_y) = from.center();
    let (to_x, to_y) = to.center();
    let dx = to_x - from_x;
    let dy = to_y - from_y;

    if dx.abs() < f64::EPSILON && dy.abs() < f64::EPSILON {
        return ((from_x, from_y), (to_x, to_y));
    }

    let start_scale = rect_edge_scale(dx, dy);
    let end_scale = rect_edge_scale(-dx, -dy);

    (
        (from_x + dx * start_scale, from_y + dy * start_scale),
        (to_x - dx * end_scale, to_y - dy * end_scale),
    )
}

fn rect_edge_scale(dx: f64, dy: f64) -> f64 {
    let x_scale = if dx.abs() < f64::EPSILON {
        f64::INFINITY
    } else {
        NODE_WIDTH / 2.0 / dx.abs()
    };
    let y_scale = if dy.abs() < f64::EPSILON {
        f64::INFINITY
    } else {
        NODE_HEIGHT / 2.0 / dy.abs()
    };
    x_scale.min(y_scale)
}

fn draw_node(ctx: &Context, node: &GraphNode, palette: &Palette, subtitle: &str) {
    rounded_rect(ctx, node.x, node.y, NODE_WIDTH, NODE_HEIGHT, NODE_RADIUS);
    set_rgb(ctx, palette.node_fill);
    let _ = ctx.fill_preserve();
    set_rgb(ctx, palette.node_border);
    ctx.set_line_width(1.2);
    let _ = ctx.stroke();

    let accent = role_color(node.role);
    rounded_rect(ctx, node.x, node.y, 7.0, NODE_HEIGHT, NODE_RADIUS);
    set_rgb(ctx, accent);
    let _ = ctx.fill();

    ctx.select_font_face("Sans", FontSlant::Normal, FontWeight::Bold);
    ctx.set_font_size(14.0);
    set_rgb(ctx, palette.text);
    let label = fitted_text(ctx, &node.label, NODE_WIDTH - 34.0);
    ctx.move_to(node.x + 20.0, node.y + 29.0);
    let _ = ctx.show_text(&label);

    ctx.select_font_face("Sans", FontSlant::Normal, FontWeight::Normal);
    ctx.set_font_size(12.0);
    set_rgb(ctx, palette.muted_text);
    ctx.move_to(node.x + 20.0, node.y + 52.0);
    let _ = ctx.show_text(subtitle);
}

fn rounded_rect(ctx: &Context, x: f64, y: f64, width: f64, height: f64, radius: f64) {
    let right = x + width;
    let bottom = y + height;

    ctx.new_sub_path();
    ctx.arc(right - radius, y + radius, radius, -PI / 2.0, 0.0);
    ctx.arc(right - radius, bottom - radius, radius, 0.0, PI / 2.0);
    ctx.arc(x + radius, bottom - radius, radius, PI / 2.0, PI);
    ctx.arc(x + radius, y + radius, radius, PI, PI * 1.5);
    ctx.close_path();
}

fn fitted_text(ctx: &Context, text: &str, max_width: f64) -> String {
    if text_width(ctx, text) <= max_width {
        return text.to_string();
    }

    // Truncate with the same ellipsis the rest of the UI's Fluent strings
    // use, rather than three ASCII dots.
    let mut trimmed = text.to_string();
    while !trimmed.is_empty() {
        trimmed.pop();
        let candidate = format!("{trimmed}…");
        if text_width(ctx, &candidate) <= max_width {
            return candidate;
        }
    }

    "…".to_string()
}

fn text_width(ctx: &Context, text: &str) -> f64 {
    ctx.text_extents(text)
        .map(|extents| extents.width())
        .unwrap_or(0.0)
}

fn role_color(role: Option<SceneRole>) -> Color {
    match role {
        Some(SceneRole::Primary) => Color(0.20, 0.52, 0.89),
        Some(SceneRole::Secondary) => Color(0.13, 0.55, 0.42),
        Some(SceneRole::Module) => Color(0.52, 0.37, 0.76),
        Some(SceneRole::Raw) => Color(0.88, 0.58, 0.05),
        Some(SceneRole::Debug) => Color(0.75, 0.11, 0.16),
        Some(SceneRole::Archive) => Color(0.44, 0.50, 0.56),
        None => Color(0.44, 0.50, 0.56),
    }
}

fn set_rgb(ctx: &Context, color: Color) {
    ctx.set_source_rgb(color.0, color.1, color.2);
}

#[derive(Clone, Copy)]
struct Color(f64, f64, f64);

struct Palette {
    background: Color,
    grid: Color,
    node_fill: Color,
    node_border: Color,
    text: Color,
    muted_text: Color,
}

impl Palette {
    fn for_current_theme() -> Self {
        if adw::StyleManager::default().is_dark() {
            Self {
                background: Color(0.10, 0.11, 0.13),
                grid: Color(0.17, 0.18, 0.21),
                node_fill: Color(0.15, 0.16, 0.19),
                node_border: Color(0.33, 0.36, 0.40),
                text: Color(0.93, 0.94, 0.96),
                muted_text: Color(0.66, 0.69, 0.74),
            }
        } else {
            Self {
                background: Color(0.96, 0.97, 0.98),
                grid: Color(0.86, 0.88, 0.90),
                node_fill: Color(1.0, 1.0, 1.0),
                node_border: Color(0.76, 0.79, 0.83),
                text: Color(0.12, 0.14, 0.18),
                muted_text: Color(0.42, 0.46, 0.52),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::arrival_angle;

    #[test]
    fn a_flat_arrival_between_rows_points_along_the_end_tangent() {
        let angle = arrival_angle((0.0, 0.0), (270.0, 124.0));
        assert!(angle.abs() < f64::EPSILON, "{angle}");
    }

    #[test]
    fn a_vertical_pair_uses_the_chord() {
        let angle = arrival_angle((10.0, 0.0), (10.0, 124.0));
        assert!(
            (angle - std::f64::consts::FRAC_PI_2).abs() < 1e-9,
            "{angle}"
        );
    }

    #[test]
    fn a_leftward_flat_arrival_points_left() {
        let angle = arrival_angle((270.0, 0.0), (0.0, 40.0));
        assert!((angle - std::f64::consts::PI).abs() < 1e-9, "{angle}");
    }
}
