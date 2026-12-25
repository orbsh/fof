//! SVG writer: paints a [`Scene`] as an SVG document (ADR 0008).
//!
//! The SVG backend only paints; it reads the paint list (`scene.elements`) and the font family
//! token from the style. Coordinates are rounded to two decimals so golden output is stable.

use crate::chrome::LegendOrientation;
use crate::scene::{Color, Element, Scene, Style, TextAnchor};

fn num(value: f64) -> String {
    if !value.is_finite() {
        return "0".to_string();
    }
    let rounded = (value * 100.0).round() / 100.0;
    if rounded == 0.0 {
        return "0".to_string();
    }
    let mut text = format!("{rounded:.2}");
    while text.ends_with('0') {
        text.pop();
    }
    if text.ends_with('.') {
        text.pop();
    }
    text
}

fn color(value: Color) -> String {
    if value.a == 255 {
        format!("rgb({},{},{})", value.r, value.g, value.b)
    } else {
        format!(
            "rgba({},{},{},{})",
            value.r,
            value.g,
            value.b,
            num(f64::from(value.a) / 255.0)
        )
    }
}

fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

fn points(points: &[(f64, f64)]) -> String {
    points
        .iter()
        .map(|(x, y)| format!("{},{}", num(*x), num(*y)))
        .collect::<Vec<_>>()
        .join(" ")
}

fn anchor(anchor: TextAnchor) -> &'static str {
    match anchor {
        TextAnchor::Start => "start",
        TextAnchor::Middle => "middle",
        TextAnchor::End => "end",
    }
}

/// Render a scene as an SVG document. `style` supplies the font family token.
pub fn to_svg(scene: &Scene, style: &Style) -> String {
    elements_to_svg(scene.width, scene.height, &scene.elements, style)
}

/// Render a scene as an SVG document with its series legend appended at `origin` (see
/// [`Scene::legend_elements`], ADR 0056).
pub fn to_svg_with_legend(
    scene: &Scene,
    style: &Style,
    origin: (f64, f64),
    orientation: LegendOrientation,
) -> String {
    let mut elements = scene.elements.clone();
    elements.extend(scene.legend_elements(style, origin, orientation));
    elements_to_svg(scene.width, scene.height, &elements, style)
}

/// Render the scene as SVG with the wrapped horizontal legend appended at `origin` within
/// `max_width` pixels (ADR 0077).
pub fn to_svg_with_legend_wrapped(
    scene: &Scene,
    style: &Style,
    origin: (f64, f64),
    max_width: f64,
) -> String {
    let mut elements = scene.elements.clone();
    elements.extend(scene.legend_elements_wrapped(style, origin, max_width));
    elements_to_svg(scene.width, scene.height, &elements, style)
}

/// Render a paint list as an SVG document of the given size.
pub fn elements_to_svg(width: f64, height: f64, elements: &[Element], style: &Style) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}\" height=\"{}\" viewBox=\"0 0 {} {}\" font-family=\"{}\">\n",
        num(width),
        num(height),
        num(width),
        num(height),
        escape(&style.font_family),
    ));
    for element in elements {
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
                let mut line = format!(
                    "  <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"",
                    num(*x),
                    num(*y),
                    num(*width),
                    num(*height)
                );
                if let Some(fill) = fill {
                    line.push_str(&format!(" fill=\"{}\"", color(*fill)));
                } else {
                    line.push_str(" fill=\"none\"");
                }
                if let Some(stroke) = stroke {
                    line.push_str(&format!(
                        " stroke=\"{}\" stroke-width=\"{}\"",
                        color(*stroke),
                        num(*stroke_width)
                    ));
                }
                line.push_str("/>\n");
                out.push_str(&line);
            }
            Element::Line {
                x1,
                y1,
                x2,
                y2,
                stroke,
                stroke_width,
            } => {
                out.push_str(&format!(
                    "  <line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{}\" stroke-width=\"{}\"/>\n",
                    num(*x1),
                    num(*y1),
                    num(*x2),
                    num(*y2),
                    color(*stroke),
                    num(*stroke_width)
                ));
            }
            Element::Polyline {
                points: pts,
                stroke,
                stroke_width,
            } => {
                out.push_str(&format!(
                    "  <polyline points=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{}\" stroke-linejoin=\"round\" stroke-linecap=\"round\"/>\n",
                    points(pts),
                    color(*stroke),
                    num(*stroke_width)
                ));
            }
            Element::Polygon { points: pts, fill } => {
                out.push_str(&format!(
                    "  <polygon points=\"{}\" fill=\"{}\"/>\n",
                    points(pts),
                    color(*fill)
                ));
            }
            Element::Circle { cx, cy, r, fill } => {
                out.push_str(&format!(
                    "  <circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{}\"/>\n",
                    num(*cx),
                    num(*cy),
                    num(*r),
                    color(*fill)
                ));
            }
            Element::Text {
                x,
                y,
                text,
                anchor: text_anchor,
                size,
                fill,
            } => {
                out.push_str(&format!(
                    "  <text x=\"{}\" y=\"{}\" font-size=\"{}\" fill=\"{}\" text-anchor=\"{}\" dominant-baseline=\"central\">{}</text>\n",
                    num(*x),
                    num(*y),
                    num(*size),
                    color(*fill),
                    anchor(*text_anchor),
                    escape(text)
                ));
            }
        }
    }
    out.push_str("</svg>\n");
    out
}
