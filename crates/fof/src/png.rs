//! PNG backend: rasterizes a [`Scene`] with `tiny-skia` and rasterizes text glyphs with
//! `ab_glyph` (ADR 0006 / ADR 0008).
//!
//! Fonts come in from the caller as raw font bytes (the host resolves the style's font token to
//! a font it owns); the paint list is the same one the SVG backend consumes.

use crate::chrome::LegendOrientation;
use crate::scene::{Color, Element, Scene, Style, TextAnchor};
use ab_glyph::{Font, FontVec, GlyphId, PxScale, ScaleFont, point};
use tiny_skia::{LineCap, LineJoin, Path, PathBuilder, Pixmap, Shader, Stroke, Transform};

/// Why a PNG could not be produced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PngError {
    /// The supplied font bytes are not a usable OpenType/TrueType font.
    InvalidFont(String),
    /// The scene's dimensions cannot form a pixmap.
    InvalidSize(String),
    /// The PNG encoder failed.
    Encode(String),
}

impl std::fmt::Display for PngError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PngError::InvalidFont(message) => write!(f, "invalid font: {message}"),
            PngError::InvalidSize(message) => write!(f, "invalid size: {message}"),
            PngError::Encode(message) => write!(f, "png encode: {message}"),
        }
    }
}

impl std::error::Error for PngError {}

fn solid_paint(color: Color) -> tiny_skia::Paint<'static> {
    let color = tiny_skia::Color::from_rgba8(color.r, color.g, color.b, color.a);
    tiny_skia::Paint {
        shader: Shader::SolidColor(color),
        anti_alias: true,
        ..tiny_skia::Paint::default()
    }
}

fn stroke_style(width: f32) -> Stroke {
    Stroke {
        width,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Stroke::default()
    }
}

fn path_from_points(points: &[(f64, f64)], close: bool) -> Option<Path> {
    let mut builder = PathBuilder::new();
    let mut iter = points.iter();
    let (first_x, first_y) = *iter.next()?;
    builder.move_to(first_x as f32, first_y as f32);
    for (x, y) in iter {
        builder.line_to(*x as f32, *y as f32);
    }
    if close {
        builder.close();
    }
    builder.finish()
}

fn draw_rect(
    pixmap: &mut Pixmap,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    fill: Option<Color>,
    stroke: Option<(Color, f64)>,
) {
    if width <= 0.0
        || height <= 0.0
        || !width.is_finite()
        || !height.is_finite()
        || !x.is_finite()
        || !y.is_finite()
    {
        return;
    }
    let Some(rect) = tiny_skia::Rect::from_xywh(x as f32, y as f32, width as f32, height as f32)
    else {
        return;
    };
    if let Some(fill) = fill {
        let paint = solid_paint(fill);
        pixmap.fill_rect(rect, &paint, Transform::identity(), None);
    }
    if let Some((stroke, stroke_width)) = stroke
        && stroke_width > 0.0
    {
        let paint = solid_paint(stroke);
        let path = PathBuilder::from_rect(rect);
        pixmap.stroke_path(
            &path,
            &paint,
            &stroke_style(stroke_width as f32),
            Transform::identity(),
            None,
        );
    }
}

fn draw_line(
    pixmap: &mut Pixmap,
    x1: f64,
    y1: f64,
    x2: f64,
    y2: f64,
    stroke: Color,
    stroke_width: f64,
) {
    if !stroke_width.is_finite() || stroke_width < 0.0 {
        return;
    }
    let Some(path) = path_from_points(&[(x1, y1), (x2, y2)], false) else {
        return;
    };
    let paint = solid_paint(stroke);
    pixmap.stroke_path(
        &path,
        &paint,
        &stroke_style(stroke_width as f32),
        Transform::identity(),
        None,
    );
}

fn draw_polyline(pixmap: &mut Pixmap, points: &[(f64, f64)], stroke: Color, stroke_width: f64) {
    if points.len() < 2 || !stroke_width.is_finite() || stroke_width < 0.0 {
        return;
    }
    let Some(path) = path_from_points(points, false) else {
        return;
    };
    let paint = solid_paint(stroke);
    pixmap.stroke_path(
        &path,
        &paint,
        &stroke_style(stroke_width as f32),
        Transform::identity(),
        None,
    );
}

fn draw_polygon(pixmap: &mut Pixmap, points: &[(f64, f64)], fill: Color) {
    if points.len() < 3 {
        return;
    }
    let Some(path) = path_from_points(points, true) else {
        return;
    };
    let paint = solid_paint(fill);
    pixmap.fill_path(
        &path,
        &paint,
        tiny_skia::FillRule::Winding,
        Transform::identity(),
        None,
    );
}

fn draw_circle(pixmap: &mut Pixmap, cx: f64, cy: f64, r: f64, fill: Color) {
    if r <= 0.0 || !r.is_finite() {
        return;
    }
    let Some(path) = PathBuilder::from_circle(cx as f32, cy as f32, r as f32) else {
        return;
    };
    let paint = solid_paint(fill);
    pixmap.fill_path(
        &path,
        &paint,
        tiny_skia::FillRule::Winding,
        Transform::identity(),
        None,
    );
}

/// Blend a straight-alpha source colour over one premultiplied RGBA pixel with coverage.
fn blend_pixel(pixmap: &mut Pixmap, x: i32, y: i32, color: Color, coverage: f32) {
    if !coverage.is_finite() || coverage <= 0.0 {
        return;
    }
    let (width, height) = (pixmap.width() as i32, pixmap.height() as i32);
    if x < 0 || y < 0 || x >= width || y >= height {
        return;
    }
    let alpha = (f32::from(color.a) / 255.0) * coverage.clamp(0.0, 1.0);
    if alpha <= 0.0 {
        return;
    }
    let pwidth = pixmap.width() as usize;
    let index = (y as usize * pwidth + x as usize) * 4;
    let data = pixmap.data_mut();
    let inv = 1.0 - alpha;
    for (offset, src) in [(0usize, color.r), (1, color.g), (2, color.b)] {
        let dst = f32::from(data[index + offset]);
        let out = f32::from(src) * alpha + dst * inv;
        data[index + offset] = out.round().clamp(0.0, 255.0) as u8;
    }
    let dst_alpha = f32::from(data[index + 3]);
    let out_alpha = 255.0 * alpha + dst_alpha * inv;
    data[index + 3] = out_alpha.round().clamp(0.0, 255.0) as u8;
}

fn text_width<F: Font, SF: ScaleFont<F>>(scaled: &SF, text: &str) -> f32 {
    let mut width = 0.0;
    let mut previous: Option<GlyphId> = None;
    for ch in text.chars() {
        let id = scaled.glyph_id(ch);
        if let Some(previous) = previous {
            width += scaled.kern(previous, id);
        }
        width += scaled.h_advance(id);
        previous = Some(id);
    }
    width
}

struct TextSpec<'a> {
    text: &'a str,
    anchor: TextAnchor,
    size: f64,
    fill: Color,
}

fn draw_text(pixmap: &mut Pixmap, font: &FontVec, x: f64, y: f64, spec: &TextSpec<'_>) {
    if spec.text.is_empty() || !spec.size.is_finite() || spec.size <= 0.0 {
        return;
    }
    let scaled = font.as_scaled(PxScale::from(spec.size as f32));
    let width = text_width(&scaled, spec.text);
    let start_x = match spec.anchor {
        TextAnchor::Start => x as f32,
        TextAnchor::Middle => x as f32 - width / 2.0,
        TextAnchor::End => x as f32 - width,
    };
    // The scene treats `y` as the vertical centre of the text (SVG dominant-baseline="central").
    let baseline = y as f32 + (scaled.ascent() + scaled.descent()) / 2.0;
    let mut cursor = start_x;
    let mut previous: Option<GlyphId> = None;
    for ch in spec.text.chars() {
        let id = scaled.glyph_id(ch);
        if let Some(previous) = previous {
            cursor += scaled.kern(previous, id);
        }
        let mut glyph = scaled.scaled_glyph(ch);
        glyph.position = point(cursor, baseline);
        if let Some(outlined) = font.outline_glyph(glyph) {
            let bounds = outlined.px_bounds();
            let bx = bounds.min.x as i32;
            let by = bounds.min.y as i32;
            outlined.draw(|gx, gy, coverage| {
                blend_pixel(pixmap, bx + gx as i32, by + gy as i32, spec.fill, coverage);
            });
        }
        cursor += scaled.h_advance(id);
        previous = Some(id);
    }
}

fn paint_element(pixmap: &mut Pixmap, font: &FontVec, element: &Element) {
    match element {
        Element::Rect {
            x,
            y,
            width,
            height,
            fill,
            stroke,
            stroke_width,
        } => draw_rect(
            pixmap,
            *x,
            *y,
            *width,
            *height,
            *fill,
            stroke.map(|colour| (colour, *stroke_width)),
        ),
        Element::Line {
            x1,
            y1,
            x2,
            y2,
            stroke,
            stroke_width,
        } => draw_line(pixmap, *x1, *y1, *x2, *y2, *stroke, *stroke_width),
        Element::Polyline {
            points,
            stroke,
            stroke_width,
        } => draw_polyline(pixmap, points, *stroke, *stroke_width),
        Element::Polygon { points, fill } => draw_polygon(pixmap, points, *fill),
        Element::Circle { cx, cy, r, fill } => draw_circle(pixmap, *cx, *cy, *r, *fill),
        Element::Text {
            x,
            y,
            text,
            anchor,
            size,
            fill,
        } => draw_text(
            pixmap,
            font,
            *x,
            *y,
            &TextSpec {
                text,
                anchor: *anchor,
                size: *size,
                fill: *fill,
            },
        ),
    }
}

fn dimension(value: f64) -> Result<u32, PngError> {
    if !value.is_finite() || value < 1.0 || value > f64::from(u32::MAX) {
        return Err(PngError::InvalidSize(format!(
            "scene dimension {value} is out of range"
        )));
    }
    Ok(value.round() as u32)
}

/// Rasterize a scene to PNG bytes. `font_data` is the caller's font file (resolved from the
/// style's font token on the host side).
pub fn to_png(scene: &Scene, font_data: &[u8]) -> Result<Vec<u8>, PngError> {
    elements_to_png(scene.width, scene.height, &scene.elements, font_data)
}

/// Rasterize a scene to PNG bytes scaled by `scale` (view pixels multiplied; ADR 0059).
/// `scale` must be finite and positive, and the scaled dimensions must be representable.
pub fn to_png_scaled(scene: &Scene, font_data: &[u8], scale: f64) -> Result<Vec<u8>, PngError> {
    let scale = sanitize_scale(scale)?;
    let elements: Vec<Element> = scene
        .elements
        .iter()
        .map(|element| element.scaled(scale))
        .collect();
    elements_to_png(
        scene.width * scale,
        scene.height * scale,
        &elements,
        font_data,
    )
}

/// Rasterize a scene to PNG bytes with its series legend appended at `origin`, scaled by `scale`
/// (see [`Scene::legend_elements`], ADR 0056/0059).
pub fn to_png_with_legend_scaled(
    scene: &Scene,
    style: &Style,
    font_data: &[u8],
    origin: (f64, f64),
    orientation: LegendOrientation,
    scale: f64,
) -> Result<Vec<u8>, PngError> {
    let scale = sanitize_scale(scale)?;
    let mut elements = scene.elements.clone();
    elements.extend(scene.legend_elements(style, origin, orientation));
    let elements: Vec<Element> = elements
        .iter()
        .map(|element| element.scaled(scale))
        .collect();
    elements_to_png(
        scene.width * scale,
        scene.height * scale,
        &elements,
        font_data,
    )
}

fn sanitize_scale(scale: f64) -> Result<f64, PngError> {
    if !scale.is_finite() || scale <= 0.0 {
        return Err(PngError::InvalidSize(format!(
            "export scale {scale} must be a positive finite number"
        )));
    }
    Ok(scale)
}

/// Rasterize a scene to PNG bytes with its series legend appended at `origin` (see
/// [`Scene::legend_elements`], ADR 0056).
pub fn to_png_with_legend(
    scene: &Scene,
    style: &Style,
    font_data: &[u8],
    origin: (f64, f64),
    orientation: LegendOrientation,
) -> Result<Vec<u8>, PngError> {
    let mut elements = scene.elements.clone();
    elements.extend(scene.legend_elements(style, origin, orientation));
    elements_to_png(scene.width, scene.height, &elements, font_data)
}

/// Rasterize the scene with its wrapped horizontal legend appended at `origin` within
/// `max_width` pixels (ADR 0077).
pub fn to_png_with_legend_wrapped(
    scene: &Scene,
    style: &Style,
    font_data: &[u8],
    origin: (f64, f64),
    max_width: f64,
) -> Result<Vec<u8>, PngError> {
    let mut elements = scene.elements.clone();
    elements.extend(scene.legend_elements_wrapped(style, origin, max_width));
    elements_to_png(scene.width, scene.height, &elements, font_data)
}

/// Rasterize the scene with its wrapped horizontal legend appended at `origin` within
/// `max_width` pixels, scaled by `scale` (ADR 0077).
pub fn to_png_with_legend_wrapped_scaled(
    scene: &Scene,
    style: &Style,
    font_data: &[u8],
    origin: (f64, f64),
    max_width: f64,
    scale: f64,
) -> Result<Vec<u8>, PngError> {
    let scale = sanitize_scale(scale)?;
    let mut elements = scene.elements.clone();
    elements.extend(scene.legend_elements_wrapped(style, origin, max_width));
    let elements: Vec<Element> = elements
        .iter()
        .map(|element| element.scaled(scale))
        .collect();
    elements_to_png(
        scene.width * scale,
        scene.height * scale,
        &elements,
        font_data,
    )
}

/// Rasterize a paint list to PNG bytes of the given size.
pub fn elements_to_png(
    width: f64,
    height: f64,
    elements: &[Element],
    font_data: &[u8],
) -> Result<Vec<u8>, PngError> {
    let width = dimension(width)?;
    let height = dimension(height)?;
    let Some(mut pixmap) = Pixmap::new(width, height) else {
        return Err(PngError::InvalidSize(format!(
            "cannot allocate a {width}x{height} pixmap"
        )));
    };
    let font = FontVec::try_from_vec(font_data.to_vec())
        .map_err(|e| PngError::InvalidFont(e.to_string()))?;
    for element in elements {
        paint_element(&mut pixmap, &font, element);
    }
    pixmap
        .encode_png()
        .map_err(|e| PngError::Encode(e.to_string()))
}
