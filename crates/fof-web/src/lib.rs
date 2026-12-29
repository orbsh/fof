//! FoF browser layer (ADR 0113): Canvas2D painting and small browser helpers over the
//! platform-independent `fof` core. This crate carries no JS module/Addon contract; the wasm
//! binding and a native Leptos/fluxen component can both call it.

use fof::{Element, LayoutAxis, Scene, Style, TextAnchor};
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement};

/// Browser device pixel ratio, clamped to a finite positive value.
pub fn device_scale() -> f64 {
    web_sys::window()
        .map(|window| window.device_pixel_ratio())
        .filter(|scale| scale.is_finite() && *scale > 0.0)
        .unwrap_or(1.0)
}

/// Size the backing store of a canvas for CSS dimensions at the current device pixel ratio.
pub fn size_canvas(canvas: &HtmlCanvasElement, width: f64, height: f64) {
    let scale = device_scale();
    let pixel_width = (width * scale).round().max(1.0) as u32;
    let pixel_height = (height * scale).round().max(1.0) as u32;
    canvas.set_width(pixel_width);
    canvas.set_height(pixel_height);
}

/// Convert a FoF colour token to a CSS colour string.
pub fn css_color(color: fof::Color) -> String {
    if color.a == 255 {
        format!("#{:02x}{:02x}{:02x}", color.r, color.g, color.b)
    } else {
        format!(
            "rgba({},{},{},{})",
            color.r,
            color.g,
            color.b,
            f64::from(color.a) / 255.0
        )
    }
}

/// Trace a polyline/polygon path into the current Canvas2D path.
pub fn trace_path(ctx: &CanvasRenderingContext2d, points: &[(f64, f64)], close: bool) {
    ctx.begin_path();
    let mut iter = points.iter();
    if let Some(&(x, y)) = iter.next() {
        ctx.move_to(x, y);
    }
    for &(x, y) in iter {
        ctx.line_to(x, y);
    }
    if close {
        ctx.close_path();
    }
}

/// Paint one FoF scene through Canvas2D at CSS dimensions `width` × `height`.
///
/// `zoom_active` controls the plot-rectangle clip: marks are clipped only while an axis zoom is
/// active (otherwise line/point strokes may extend to the domain edge). `hover_axis` draws the
/// hovered continuous axis highlight.
pub fn paint_scene(
    ctx: &CanvasRenderingContext2d,
    scene: &Scene,
    style: &Style,
    width: f64,
    height: f64,
    zoom_active: bool,
    hover_axis: Option<LayoutAxis>,
) {
    let scale = device_scale();
    let _ = ctx.set_transform(scale, 0.0, 0.0, scale, 0.0, 0.0);
    ctx.clear_rect(0.0, 0.0, width, height);
    let mut clipped = false;
    for (index, element) in scene.elements.iter().enumerate() {
        if !clipped
            && index == scene.first_mark_element
            && zoom_active
            && let Some((left, top, right, bottom)) = scene.plot_clip
        {
            ctx.save();
            ctx.begin_path();
            ctx.rect(left, top, right - left, bottom - top);
            ctx.clip();
            clipped = true;
        }
        match element {
            Element::Rect {
                x,
                y,
                width,
                height,
                fill,
                stroke,
                stroke_width,
            } => {
                if let Some(fill) = fill {
                    ctx.set_fill_style_str(&css_color(*fill));
                    ctx.fill_rect(*x, *y, *width, *height);
                }
                if let Some(stroke) = stroke
                    && *stroke_width > 0.0
                {
                    ctx.set_stroke_style_str(&css_color(*stroke));
                    ctx.set_line_width(*stroke_width);
                    ctx.stroke_rect(*x, *y, *width, *height);
                }
            }
            Element::Line {
                x1,
                y1,
                x2,
                y2,
                stroke,
                stroke_width,
            } => {
                ctx.begin_path();
                ctx.move_to(*x1, *y1);
                ctx.line_to(*x2, *y2);
                ctx.set_stroke_style_str(&css_color(*stroke));
                ctx.set_line_width(*stroke_width);
                ctx.set_line_cap("round");
                ctx.stroke();
            }
            Element::Polyline {
                points,
                stroke,
                stroke_width,
            } => {
                trace_path(ctx, points, false);
                ctx.set_stroke_style_str(&css_color(*stroke));
                ctx.set_line_width(*stroke_width);
                ctx.set_line_cap("round");
                ctx.set_line_join("round");
                ctx.stroke();
            }
            Element::Polygon { points, fill } => {
                trace_path(ctx, points, true);
                ctx.set_fill_style_str(&css_color(*fill));
                ctx.fill();
            }
            Element::Circle { cx, cy, r, fill } => {
                ctx.begin_path();
                let _ = ctx.arc(*cx, *cy, *r, 0.0, std::f64::consts::TAU);
                ctx.set_fill_style_str(&css_color(*fill));
                ctx.fill();
            }
            Element::Text {
                x,
                y,
                text,
                anchor,
                size,
                fill,
            } => {
                ctx.set_font(&format!("{size}px {}", style.font_family));
                ctx.set_fill_style_str(&css_color(*fill));
                ctx.set_text_align(match anchor {
                    TextAnchor::Start => "left",
                    TextAnchor::Middle => "center",
                    TextAnchor::End => "right",
                });
                ctx.set_text_baseline("middle");
                let _ = ctx.fill_text(text, *x, *y);
            }
        }
    }
    if clipped {
        ctx.restore();
    }
    if let Some(axis) = hover_axis {
        let channel = match axis {
            LayoutAxis::X => "x",
            LayoutAxis::Y => "y",
        };
        if let Some(info) = scene.axes.iter().find(|info| info.channel == channel) {
            let ((x1, y1), (x2, y2)) = info.line;
            ctx.begin_path();
            ctx.move_to(x1, y1);
            ctx.line_to(x2, y2);
            ctx.set_stroke_style_str(&css_color(
                style.hover_color.unwrap_or(style.axis_color),
            ));
            ctx.set_line_width((style.axis_width.max(1.0)) * 2.0);
            ctx.set_line_cap("round");
            ctx.stroke();
        }
    }
}
