//! Scales, layout and the scene graph (ADR 0008).
//!
//! `build_scene` is the M2 form of `scene = f(spec, data, reader_state)`: the reader state is
//! not modelled yet, so the scene is computed from the spec (which carries inline data), the
//! view (size and margins) and the style tokens. Every scale, domain, tick, axis and mark
//! geometry is readable from the returned [`Scene`]; the paint list in `elements` is what the
//! SVG (and later PNG/canvas) backends consume.

use crate::color::{ColorScheme, HighlightKind};
use crate::curve::{catmull_rom_smooth, monotone_smooth};
use crate::data::{DataRow, Datum, evaluate};
use crate::scale::{BandScale, LinearScale, LogScale, PointScale, SqrtScale, TimeScale, time_ms};
use crate::spec::{
    Channel, Coordinate, Data, Encoding, Interaction, LayoutAxis, Mark, ScaleType, Spec, StackMode,
    Transform,
};
use crate::state::{AxisRange, Brush, ReaderState};
use crate::validate::{Path, ValidationErrors, validate};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// A colour token value. The core defines no colour literals; callers pass every colour through
/// [`Style`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "acc-carrier", derive(acc_derive::AccWire))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    /// An opaque RGB colour.
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    /// An RGB colour with an alpha channel.
    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }
}

/// Style and typography tokens. No colour literal lives in the engine; the caller supplies all
/// of these.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Style {
    pub font_family: String,
    pub font_size: f64,
    pub text_color: Color,
    pub axis_color: Color,
    pub axis_width: f64,
    pub tick_length: f64,
    /// Gap between a tick mark's end and the tick label's box.
    pub label_gap: f64,
    /// Global OKLCH colour scheme; generates category/data colours, legends and highlight
    /// variants for every mark.
    #[serde(default = "ColorScheme::morandi")]
    pub color_scheme: ColorScheme,
    pub stroke_width: f64,
    /// Point radius when no `size` channel is declared.
    pub point_radius: f64,
    /// Point radius range when a `size` channel is declared.
    pub size_range: (f64, f64),
    /// Optional grid line colour; `None` draws no grid.
    #[serde(default)]
    pub grid_color: Option<Color>,
    /// Grid line width; required positive when `grid_color` is set.
    #[serde(default = "default_grid_width")]
    pub grid_width: f64,
    /// Inner hole fraction (0..1) for polar bar rings; 0 means no hole.
    #[serde(default)]
    pub donut_hole: f64,
    pub background: Option<Color>,
    /// Colour used to repaint selected marks; `None` leaves them with their series colour.
    pub selection_color: Option<Color>,
    /// Colour used to repaint hovered marks (selection wins); `None` leaves them unchanged.
    pub hover_color: Option<Color>,
    /// Colour used to repaint the keyboard-focused mark when neither selected nor hovered
    /// (selection wins, then hover); `None` leaves it unchanged.
    #[serde(default)]
    pub focus_color: Option<Color>,
}

fn default_grid_width() -> f64 {
    1.0
}

/// Outer margins of the plot rectangle. The caller supplies them (M2 does not measure label
/// text to derive margins).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Margin {
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
    pub left: f64,
}

/// The figure's size and plot margins.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    pub width: f64,
    pub height: f64,
    pub margin: Margin,
}

/// Horizontal text alignment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TextAnchor {
    Start,
    Middle,
    End,
}

/// One drawing primitive in the paint list.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Element {
    Rect {
        x: f64,
        y: f64,
        width: f64,
        height: f64,
        fill: Option<Color>,
        stroke: Option<Color>,
        stroke_width: f64,
    },
    Line {
        x1: f64,
        y1: f64,
        x2: f64,
        y2: f64,
        stroke: Color,
        stroke_width: f64,
    },
    Polyline {
        points: Vec<(f64, f64)>,
        stroke: Color,
        stroke_width: f64,
    },
    Polygon {
        points: Vec<(f64, f64)>,
        fill: Color,
    },
    Circle {
        cx: f64,
        cy: f64,
        r: f64,
        fill: Color,
    },
    Text {
        x: f64,
        y: f64,
        text: String,
        anchor: TextAnchor,
        size: f64,
        fill: Color,
    },
}

impl Element {
    /// Return a copy of this paint element with every coordinate, length, stroke width and text
    /// size multiplied by `factor` (ADR 0059). Colours and text content are unchanged.
    pub fn scaled(&self, factor: f64) -> Element {
        match self {
            Element::Rect {
                x,
                y,
                width,
                height,
                fill,
                stroke,
                stroke_width,
            } => Element::Rect {
                x: x * factor,
                y: y * factor,
                width: width * factor,
                height: height * factor,
                fill: *fill,
                stroke: *stroke,
                stroke_width: stroke_width * factor,
            },
            Element::Line {
                x1,
                y1,
                x2,
                y2,
                stroke,
                stroke_width,
            } => Element::Line {
                x1: x1 * factor,
                y1: y1 * factor,
                x2: x2 * factor,
                y2: y2 * factor,
                stroke: *stroke,
                stroke_width: stroke_width * factor,
            },
            Element::Polyline {
                points,
                stroke,
                stroke_width,
            } => Element::Polyline {
                points: points
                    .iter()
                    .map(|(x, y)| (x * factor, y * factor))
                    .collect(),
                stroke: *stroke,
                stroke_width: stroke_width * factor,
            },
            Element::Polygon { points, fill } => Element::Polygon {
                points: points
                    .iter()
                    .map(|(x, y)| (x * factor, y * factor))
                    .collect(),
                fill: *fill,
            },
            Element::Circle { cx, cy, r, fill } => Element::Circle {
                cx: cx * factor,
                cy: cy * factor,
                r: r * factor,
                fill: *fill,
            },
            Element::Text {
                x,
                y,
                text,
                anchor,
                size,
                fill,
            } => Element::Text {
                x: x * factor,
                y: y * factor,
                text: text.clone(),
                anchor: *anchor,
                size: size * factor,
                fill: *fill,
            },
        }
    }

    fn as_geometry(&self) -> Geometry {
        match self {
            Element::Rect {
                x,
                y,
                width,
                height,
                ..
            } => Geometry::Rect {
                x: *x,
                y: *y,
                width: *width,
                height: *height,
            },
            Element::Line { x1, y1, x2, y2, .. } => Geometry::Polyline {
                points: vec![(*x1, *y1), (*x2, *y2)],
            },
            Element::Polyline { points, .. } => Geometry::Polyline {
                points: points.clone(),
            },
            Element::Polygon { points, .. } => Geometry::Polygon {
                points: points.clone(),
            },
            Element::Circle { cx, cy, r, .. } => Geometry::Circle {
                cx: *cx,
                cy: *cy,
                r: *r,
            },
            Element::Text { x, y, .. } => Geometry::Text { x: *x, y: *y },
        }
    }

    fn fill_color(&self) -> Color {
        match self {
            Element::Rect { fill, stroke, .. } => {
                fill.or(*stroke).unwrap_or_else(|| Color::rgb(0, 0, 0))
            }
            Element::Line { stroke, .. } | Element::Polyline { stroke, .. } => *stroke,
            Element::Polygon { fill, .. }
            | Element::Circle { fill, .. }
            | Element::Text { fill, .. } => *fill,
        }
    }

    fn stroke_color(&self) -> Option<Color> {
        match self {
            Element::Rect { stroke, .. } => *stroke,
            Element::Line { stroke, .. } | Element::Polyline { stroke, .. } => Some(*stroke),
            Element::Polygon { .. } | Element::Circle { .. } | Element::Text { .. } => None,
        }
    }

    fn stroke_width(&self) -> f64 {
        match self {
            Element::Rect { stroke_width, .. }
            | Element::Line { stroke_width, .. }
            | Element::Polyline { stroke_width, .. } => *stroke_width,
            Element::Polygon { .. } | Element::Circle { .. } | Element::Text { .. } => 0.0,
        }
    }

    /// Morph this paint element toward `other` at progress `t` (`0..=1`). Same-kind elements
    /// interpolate their geometry; different kinds are converted to [`Geometry`] and morphed as
    /// paths, then painted with `other`'s colour tokens. Text content, anchors and sizes always
    /// come from `other`.
    pub fn morph(&self, other: &Element, t: f64) -> Element {
        let t = t.clamp(0.0, 1.0);
        let lerp = |a: f64, b: f64| a + (b - a) * t;
        match (self, other) {
            (
                Element::Rect {
                    x: ax,
                    y: ay,
                    width: aw,
                    height: ah,
                    ..
                },
                Element::Rect {
                    x: bx,
                    y: by,
                    width: bw,
                    height: bh,
                    fill,
                    stroke,
                    stroke_width,
                },
            ) => Element::Rect {
                x: lerp(*ax, *bx),
                y: lerp(*ay, *by),
                width: lerp(*aw, *bw),
                height: lerp(*ah, *bh),
                fill: *fill,
                stroke: *stroke,
                stroke_width: *stroke_width,
            },
            (
                Element::Line {
                    x1: ax1,
                    y1: ay1,
                    x2: ax2,
                    y2: ay2,
                    ..
                },
                Element::Line {
                    x1: bx1,
                    y1: by1,
                    x2: bx2,
                    y2: by2,
                    stroke,
                    stroke_width,
                },
            ) => Element::Line {
                x1: lerp(*ax1, *bx1),
                y1: lerp(*ay1, *by1),
                x2: lerp(*ax2, *bx2),
                y2: lerp(*ay2, *by2),
                stroke: *stroke,
                stroke_width: *stroke_width,
            },
            (
                Element::Polyline { points: a, .. },
                Element::Polyline {
                    points: b,
                    stroke,
                    stroke_width,
                },
            ) => {
                let points = if a.len() == b.len() {
                    lerp_points(a, b, t)
                } else {
                    let n = a.len().max(b.len()).clamp(2, 128);
                    let pa = resample_open(a, n);
                    let pb = resample_open(b, n);
                    lerp_points(&pa, &pb, t)
                };
                Element::Polyline {
                    points,
                    stroke: *stroke,
                    stroke_width: *stroke_width,
                }
            }
            (Element::Polygon { points: a, .. }, Element::Polygon { points: b, fill }) => {
                let pts = morph_closed_points(a, b, t, 3);
                Element::Polygon {
                    points: pts,
                    fill: *fill,
                }
            }
            (
                Element::Circle {
                    cx: ax,
                    cy: ay,
                    r: ar,
                    ..
                },
                Element::Circle {
                    cx: bx,
                    cy: by,
                    r: br,
                    fill,
                },
            ) => Element::Circle {
                cx: lerp(*ax, *bx),
                cy: lerp(*ay, *by),
                r: lerp(*ar, *br),
                fill: *fill,
            },
            (
                Element::Text { x: ax, y: ay, .. },
                Element::Text {
                    x: bx,
                    y: by,
                    text,
                    anchor,
                    size,
                    fill,
                },
            ) => Element::Text {
                x: lerp(*ax, *bx),
                y: lerp(*ay, *by),
                text: text.clone(),
                anchor: *anchor,
                size: *size,
                fill: *fill,
            },
            _ => {
                let geometry = self.as_geometry().morph(&other.as_geometry(), t);
                let fill = other.fill_color();
                let stroke = other.stroke_color();
                let stroke_width = other.stroke_width();
                match geometry {
                    Geometry::Rect {
                        x,
                        y,
                        width,
                        height,
                    } => Element::Rect {
                        x,
                        y,
                        width,
                        height,
                        fill: Some(fill),
                        stroke,
                        stroke_width,
                    },
                    Geometry::Circle { cx, cy, r } => Element::Circle { cx, cy, r, fill },
                    Geometry::Polyline { points } => Element::Polyline {
                        points,
                        stroke: stroke.unwrap_or(fill),
                        stroke_width: if stroke_width > 0.0 {
                            stroke_width
                        } else {
                            1.0
                        },
                    },
                    Geometry::Polygon { points } => Element::Polygon { points, fill },
                    Geometry::Text { x, y } => Element::Text {
                        x,
                        y,
                        text: String::new(),
                        anchor: TextAnchor::Start,
                        size: 0.0,
                        fill,
                    },
                    Geometry::Wedge { .. } => Element::Polygon {
                        points: Vec::new(),
                        fill,
                    },
                }
            }
        }
    }
}

/// A scale's domain in the readout.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Domain {
    Continuous { min: f64, max: f64 },
    Discrete(Vec<String>),
}

/// One tick in a scale's readout.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TickInfo {
    /// Numeric value for a linear scale; `None` for a category.
    pub value: Option<f64>,
    pub label: String,
    /// Pixel position along the scale (x for the x scale, y for the y scale).
    pub position: f64,
}

/// A scale as exposed by the scene readout.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ScaleInfo {
    pub channel: String,
    pub scale: ScaleType,
    pub domain: Domain,
    /// Numeric range for position/size scales; `None` for the colour palette.
    pub range: Option<(f64, f64)>,
    pub ticks: Vec<TickInfo>,
}

/// One axis tick's geometry.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AxisTick {
    pub label: String,
    pub value: Option<f64>,
    pub tick: ((f64, f64), (f64, f64)),
    pub label_at: (f64, f64),
    pub anchor: TextAnchor,
}

/// One polar tick readout: label, numeric value (if linear), normalised position (0..1) and the
/// anchor point on the ring or ray.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PolarTick {
    pub label: String,
    pub value: Option<f64>,
    pub position: f64,
    pub at: (f64, f64),
    /// Where the label was actually placed after collision resolution.
    pub label_at: (f64, f64),
    /// Anchor used for the placed label.
    pub label_anchor: TextAnchor,
}

/// Polar axis readout: centre, radius and the angular/radial tick lists.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PolarAxes {
    pub center: (f64, f64),
    pub radius: f64,
    pub angular: Vec<PolarTick>,
    pub radial: Vec<PolarTick>,
}

/// One axis's geometry.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AxisInfo {
    pub channel: String,
    pub line: ((f64, f64), (f64, f64)),
    pub ticks: Vec<AxisTick>,
}

/// One legend entry: a series label, its resolved colour and whether the reader hid it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LegendEntry {
    pub series: String,
    pub color: Option<Color>,
    pub hidden: bool,
}

/// One continuous colour-scale legend segment stop: position 0..1 and the colour there.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ColorLegendStop {
    pub position: f64,
    pub color: Color,
}

/// One continuous colour-scale legend tick: position 0..1, numeric value and formatted label.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ColorLegendTick {
    pub position: f64,
    pub value: f64,
    pub label: String,
}

/// Continuous colour-scale legend data (ADR 0108): domain and gradient stops for a linear/log
/// colour channel. Hosts paint it; absent for discrete or missing colour.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ColorLegend {
    pub field: String,
    pub min: f64,
    pub max: f64,
    pub log: bool,
    pub stops: Vec<ColorLegendStop>,
    pub ticks: Vec<ColorLegendTick>,
}

/// The control surface exported as data: switches the presentation offers, the current
/// choices, and the series legend (ADR 0002, ADR 0009). A continuous colour channel also
/// carries its colour legend data when present (ADR 0108).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Controls {
    pub coordinates: Vec<Coordinate>,
    pub coordinate: Coordinate,
    pub marks: Vec<Mark>,
    pub mark: Mark,
    pub stack: Vec<StackMode>,
    pub stack_mode: StackMode,
    pub legend: Vec<LegendEntry>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color_legend: Option<ColorLegend>,
    /// Interaction offered by the spec (select mode, hover, brush axis).
    pub interaction: Interaction,
    /// Effective selected row ids (pruned to rows that exist in the data).
    pub selection: Vec<String>,
    /// Effective hovered row id (pruned to rows that exist in the data).
    pub hover: Option<String>,
    /// Effective keyboard-focused row id (pruned to rows that exist in the data).
    pub focus: Option<String>,
    /// Active range brush, if the reader state carries one.
    pub brush: Option<Brush>,
}

/// A mark's geometry, queryable without pixels.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Geometry {
    Rect {
        x: f64,
        y: f64,
        width: f64,
        height: f64,
    },
    Circle {
        cx: f64,
        cy: f64,
        r: f64,
    },
    Polyline {
        points: Vec<(f64, f64)>,
    },
    Polygon {
        points: Vec<(f64, f64)>,
    },
    /// A circular sector / annular sector (polar bar marks).
    Wedge {
        cx: f64,
        cy: f64,
        r_inner: f64,
        r_outer: f64,
        angle_start: f64,
        angle_end: f64,
    },
    /// A text label anchor (the text mark).
    Text {
        x: f64,
        y: f64,
    },
}

impl Geometry {
    /// Morph this geometry toward `other` at progress `t` (`0..=1`).
    ///
    /// Same-variant pairs interpolate their parameters directly (`Rect`, `Circle`, `Wedge`,
    /// `Text`) or their point lists; when two polylines or polygons have different point counts
    /// both are resampled along their length to the larger count (capped at 128). Different
    /// variants are converted to closed polygons and morphed as polygons: rectangles use their
    /// four corners, circles use 32 sampled points, wedges sample outer and inner arcs, polylines
    /// are closed, and text anchors collapse to their position.
    pub fn morph(&self, other: &Geometry, t: f64) -> Geometry {
        let t = t.clamp(0.0, 1.0);
        let lerp = |a: f64, b: f64| a + (b - a) * t;
        match (self, other) {
            (
                Geometry::Rect {
                    x: ax,
                    y: ay,
                    width: aw,
                    height: ah,
                },
                Geometry::Rect {
                    x: bx,
                    y: by,
                    width: bw,
                    height: bh,
                },
            ) => Geometry::Rect {
                x: lerp(*ax, *bx),
                y: lerp(*ay, *by),
                width: lerp(*aw, *bw),
                height: lerp(*ah, *bh),
            },
            (
                Geometry::Circle {
                    cx: ax,
                    cy: ay,
                    r: ar,
                },
                Geometry::Circle {
                    cx: bx,
                    cy: by,
                    r: br,
                },
            ) => Geometry::Circle {
                cx: lerp(*ax, *bx),
                cy: lerp(*ay, *by),
                r: lerp(*ar, *br),
            },
            (
                Geometry::Wedge {
                    cx: ax,
                    cy: ay,
                    r_inner: ari,
                    r_outer: aro,
                    angle_start: aas,
                    angle_end: aae,
                },
                Geometry::Wedge {
                    cx: bx,
                    cy: by,
                    r_inner: bri,
                    r_outer: bro,
                    angle_start: bas,
                    angle_end: bae,
                },
            ) => Geometry::Wedge {
                cx: lerp(*ax, *bx),
                cy: lerp(*ay, *by),
                r_inner: lerp(*ari, *bri),
                r_outer: lerp(*aro, *bro),
                angle_start: lerp(*aas, *bas),
                angle_end: lerp(*aae, *bae),
            },
            (Geometry::Text { x: ax, y: ay }, Geometry::Text { x: bx, y: by }) => Geometry::Text {
                x: lerp(*ax, *bx),
                y: lerp(*ay, *by),
            },
            (Geometry::Polyline { points: a }, Geometry::Polyline { points: b }) => {
                Geometry::Polyline {
                    points: morph_open_points(a, b, t, 2),
                }
            }
            (Geometry::Polygon { points: a }, Geometry::Polygon { points: b }) => {
                Geometry::Polygon {
                    points: morph_closed_points(a, b, t, 3),
                }
            }
            _ => {
                let a = self.closed_outline();
                let b = other.closed_outline();
                Geometry::Polygon {
                    points: morph_closed_points(&a, &b, t, 3),
                }
            }
        }
    }

    fn closed_outline(&self) -> Vec<(f64, f64)> {
        match self {
            Geometry::Rect {
                x,
                y,
                width,
                height,
            } => vec![
                (*x, *y),
                (x + width, *y),
                (x + width, y + height),
                (*x, y + height),
            ],
            Geometry::Circle { cx, cy, r } => {
                let tau = std::f64::consts::TAU;
                (0..32)
                    .map(|i| {
                        let angle = tau * f64::from(i) / 32.0;
                        (cx + r * angle.cos(), cy + r * angle.sin())
                    })
                    .collect()
            }
            Geometry::Polyline { points } => points.clone(),
            Geometry::Polygon { points } => points.clone(),
            Geometry::Wedge {
                cx,
                cy,
                r_inner,
                r_outer,
                angle_start,
                angle_end,
            } => {
                let steps = 24;
                let mut points = Vec::new();
                for i in 0..=steps {
                    let angle =
                        angle_start + (angle_end - angle_start) * f64::from(i) / f64::from(steps);
                    points.push((cx + r_outer * angle.cos(), cy + r_outer * angle.sin()));
                }
                if *r_inner > 0.0 {
                    for i in (0..=steps).rev() {
                        let angle = angle_start
                            + (angle_end - angle_start) * f64::from(i) / f64::from(steps);
                        points.push((cx + r_inner * angle.cos(), cy + r_inner * angle.sin()));
                    }
                } else {
                    points.push((*cx, *cy));
                }
                points
            }
            Geometry::Text { x, y } => vec![(*x, *y); 4],
        }
    }
}

fn lerp_points(a: &[(f64, f64)], b: &[(f64, f64)], t: f64) -> Vec<(f64, f64)> {
    a.iter()
        .zip(b)
        .map(|(&(ax, ay), &(bx, by))| (ax + (bx - ax) * t, ay + (by - ay) * t))
        .collect()
}

fn morph_open_points(a: &[(f64, f64)], b: &[(f64, f64)], t: f64, min: usize) -> Vec<(f64, f64)> {
    if a.is_empty() || b.is_empty() {
        return if t >= 0.5 { b.to_vec() } else { a.to_vec() };
    }
    if a.len() == b.len() {
        return lerp_points(a, b, t);
    }
    let n = a.len().max(b.len()).clamp(min, 128);
    let pa = resample_open(a, n);
    let pb = resample_open(b, n);
    lerp_points(&pa, &pb, t)
}

fn strip_closed(points: &[(f64, f64)]) -> &[(f64, f64)] {
    if points.len() > 1 && points.first() == points.last() {
        &points[..points.len() - 1]
    } else {
        points
    }
}

fn morph_closed_points(a: &[(f64, f64)], b: &[(f64, f64)], t: f64, min: usize) -> Vec<(f64, f64)> {
    let a = strip_closed(a);
    let b = strip_closed(b);
    if a.is_empty() || b.is_empty() {
        return if t >= 0.5 { b.to_vec() } else { a.to_vec() };
    }
    if a.len() == b.len() {
        return lerp_points(a, b, t);
    }
    let n = a.len().max(b.len()).clamp(min, 128);
    let pa = resample_closed(a, n);
    let pb = resample_closed(b, n);
    lerp_points(&pa, &pb, t)
}

fn resample_open(points: &[(f64, f64)], n: usize) -> Vec<(f64, f64)> {
    if points.is_empty() {
        return Vec::new();
    }
    if points.len() == 1 || n < 2 {
        return vec![points[0]; n.max(1)];
    }
    let mut lengths = Vec::with_capacity(points.len() - 1);
    let mut total = 0.0;
    for pair in points.windows(2) {
        let dx = pair[1].0 - pair[0].0;
        let dy = pair[1].1 - pair[0].1;
        let length = (dx * dx + dy * dy).sqrt();
        lengths.push(length);
        total += length;
    }
    if total <= f64::EPSILON {
        return vec![points[0]; n];
    }
    let mut out = Vec::with_capacity(n);
    let mut segment = 0usize;
    let mut walked = 0.0;
    for i in 0..n {
        let target = total * f64::from(i as u32) / f64::from((n - 1) as u32);
        while segment + 1 < lengths.len() && walked + lengths[segment] < target {
            walked += lengths[segment];
            segment += 1;
        }
        let length = lengths[segment];
        let frac = if length > 0.0 {
            ((target - walked) / length).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let (ax, ay) = points[segment];
        let (bx, by) = points[segment + 1];
        out.push((ax + (bx - ax) * frac, ay + (by - ay) * frac));
    }
    out
}

fn resample_closed(points: &[(f64, f64)], n: usize) -> Vec<(f64, f64)> {
    let mut loop_points = points.to_vec();
    if loop_points.len() > 1 && loop_points.first() == loop_points.last() {
        loop_points.pop();
    }
    if loop_points.is_empty() {
        return Vec::new();
    }
    if loop_points.len() == 1 || n < 3 {
        return vec![loop_points[0]; n.max(1)];
    }
    let count = loop_points.len();
    let mut lengths = Vec::with_capacity(count);
    let mut total = 0.0;
    for index in 0..count {
        let (ax, ay) = loop_points[index];
        let (bx, by) = loop_points[(index + 1) % count];
        let length = ((bx - ax) * (bx - ax) + (by - ay) * (by - ay)).sqrt();
        lengths.push(length);
        total += length;
    }
    if total <= f64::EPSILON {
        return vec![loop_points[0]; n];
    }
    let mut out = Vec::with_capacity(n);
    let mut segment = 0usize;
    let mut walked = 0.0;
    for i in 0..n {
        let target = total * f64::from(i as u32) / f64::from(n as u32);
        while segment + 1 < count && walked + lengths[segment] < target {
            walked += lengths[segment];
            segment += 1;
        }
        let length = lengths[segment];
        let frac = if length > 0.0 {
            ((target - walked) / length).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let (ax, ay) = loop_points[segment];
        let (bx, by) = loop_points[(segment + 1) % count];
        out.push((ax + (bx - ax) * frac, ay + (by - ay) * frac));
    }
    out
}

/// Point shapes assigned by a discrete `shape` channel in first-appearance order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Shape {
    Circle,
    Square,
    Triangle,
    Diamond,
}

/// One entry of the shape mapping readout.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ShapeEntry {
    pub label: String,
    pub shape: Shape,
}

/// One drawn mark: its kind, the row ids it represents, its series and its geometry.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MarkGeometry {
    pub mark: Mark,
    pub rows: Vec<String>,
    pub series: Option<String>,
    pub geometry: Geometry,
    /// True when any row of the mark is in the reader's selection.
    pub selected: bool,
    /// True when any row of the mark is the reader's hovered row.
    pub hovered: bool,
    /// True when any row of the mark is the reader's keyboard-focused row.
    pub focused: bool,
}

/// Draw readout: what went in, what came out, and why a canvas can be empty.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Readout {
    pub rows_in: usize,
    pub rows_out: usize,
    /// Rows belonging to hidden series (still in the data; not drawn).
    pub rows_hidden: usize,
    pub marks: usize,
    pub empty_reason: Option<String>,
}

/// The computed figure: paint list plus introspection data.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Scene {
    pub width: f64,
    pub height: f64,
    pub scales: Vec<ScaleInfo>,
    /// The shape mapping derived for a `shape` channel (empty when no shape channel is declared).
    pub shapes: Vec<ShapeEntry>,
    pub axes: Vec<AxisInfo>,
    /// Polar axis/grid readout for polar coordinates; `None` in cartesian.
    pub polar_axes: Option<PolarAxes>,
    pub marks: Vec<MarkGeometry>,
    pub elements: Vec<Element>,
    pub controls: Controls,
    pub readout: Readout,
    /// Visible evaluated rows (drawn marks refer to these by id); events carry their fields.
    pub rows: Vec<DataRow>,
    /// Effective encoding (after any reader mark switch), for data↔pixel queries.
    pub encoding: Encoding,
    /// Declared series field, if any.
    pub series_field: Option<String>,
    /// Effective coordinate system of the scene.
    pub coordinate: Coordinate,
    /// Plot rectangle `(left, top, right, bottom)` used by canvas hosts to clip mark paint
    /// elements (not serialized; chrome stays unclipped).
    #[serde(skip)]
    pub plot_clip: Option<(f64, f64, f64, f64)>,
    /// Index into `elements` where mark paint starts (everything before it is chrome).
    #[serde(skip)]
    pub first_mark_element: usize,
}

impl Scene {
    /// Morph this scene toward `other` at progress `t` (`0..=1`) producing a renderable
    /// cross-mark frame. Scenes must share dimensions and have the same number of marks and
    /// elements (typically two mark structures over the same row count and axis chrome); the
    /// result takes `other`'s metadata, marks and paint tokens, interpolating every mark
    /// geometry and every paint element with [`Geometry::morph`]/[`Element::morph`].
    pub fn morph(&self, other: &Scene, t: f64) -> Result<Scene, SceneError> {
        let path = Path::new().field("morph");
        if (self.width - other.width).abs() > f64::EPSILON
            || (self.height - other.height).abs() > f64::EPSILON
        {
            return Err(render_error(
                path,
                "scenes must have the same width and height to morph",
            ));
        }
        if self.marks.len() != other.marks.len() {
            return Err(render_error(
                path.clone().field("marks"),
                format!(
                    "scenes have different mark counts: {} and {}",
                    self.marks.len(),
                    other.marks.len()
                ),
            ));
        }
        if self.elements.len() != other.elements.len() {
            return Err(render_error(
                path.field("elements"),
                format!(
                    "scenes have different element counts: {} and {}",
                    self.elements.len(),
                    other.elements.len()
                ),
            ));
        }
        let elements = self
            .elements
            .iter()
            .zip(&other.elements)
            .map(|(from, to)| from.morph(to, t))
            .collect();
        let marks = other
            .marks
            .iter()
            .zip(&self.marks)
            .map(|(to, from)| MarkGeometry {
                mark: to.mark,
                rows: to.rows.clone(),
                series: to.series.clone(),
                geometry: from.geometry.morph(&to.geometry, t),
                selected: to.selected,
                hovered: to.hovered,
                focused: to.focused,
            })
            .collect();
        Ok(Scene {
            width: other.width,
            height: other.height,
            scales: other.scales.clone(),
            shapes: other.shapes.clone(),
            axes: other.axes.clone(),
            polar_axes: other.polar_axes.clone(),
            marks,
            elements,
            controls: other.controls.clone(),
            readout: other.readout.clone(),
            rows: other.rows.clone(),
            encoding: other.encoding.clone(),
            series_field: other.series_field.clone(),
            coordinate: other.coordinate,
            plot_clip: other.plot_clip,
            first_mark_element: other.first_mark_element,
        })
    }
}

/// Why a scene could not be built.
#[derive(Debug, Clone, PartialEq)]
pub enum SceneError {
    /// The spec failed validation; every diagnostic is included.
    Invalid(ValidationErrors),
    /// A single render-time refusal (unsupported feature or impossible mapping) with its path.
    Render { path: Path, message: String },
}

impl std::fmt::Display for SceneError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SceneError::Invalid(errors) => write!(f, "invalid spec:\n{errors}"),
            SceneError::Render { path, message } => write!(f, "{path}: {message}"),
        }
    }
}

impl std::error::Error for SceneError {}

fn render_error(path: Path, message: impl Into<String>) -> SceneError {
    SceneError::Render {
        path,
        message: message.into(),
    }
}

fn encoding_path(channel: &str) -> Path {
    Path::new().field("encoding").field(channel)
}

fn style_error(field: &str) -> Path {
    Path::new().field("style").field(field)
}

#[derive(Debug, Clone, Copy)]
struct Plot {
    left: f64,
    right: f64,
    top: f64,
    bottom: f64,
}

enum BuiltScale {
    Linear(LinearScale),
    Log(LogScale),
    Sqrt(SqrtScale),
    Time(TimeScale),
    Band(BandScale),
    Point(PointScale),
}

impl BuiltScale {
    fn scale_type(&self) -> ScaleType {
        match self {
            BuiltScale::Linear(_) => ScaleType::Linear,
            BuiltScale::Log(_) => ScaleType::Log,
            BuiltScale::Sqrt(_) => ScaleType::Sqrt,
            BuiltScale::Time(_) => ScaleType::Time,
            BuiltScale::Band(_) => ScaleType::Band,
            BuiltScale::Point(_) => ScaleType::Point,
        }
    }

    fn domain(&self) -> Domain {
        match self {
            BuiltScale::Linear(scale) => Domain::Continuous {
                min: scale.min,
                max: scale.max,
            },
            BuiltScale::Log(scale) => Domain::Continuous {
                min: scale.min,
                max: scale.max,
            },
            BuiltScale::Sqrt(scale) => Domain::Continuous {
                min: scale.min,
                max: scale.max,
            },
            BuiltScale::Time(scale) => Domain::Continuous {
                min: scale.min,
                max: scale.max,
            },
            BuiltScale::Band(scale) => Domain::Discrete(scale.labels.clone()),
            BuiltScale::Point(scale) => Domain::Discrete(scale.labels.clone()),
        }
    }

    fn range(&self) -> (f64, f64) {
        match self {
            BuiltScale::Linear(scale) => (scale.start, scale.end),
            BuiltScale::Log(scale) => (scale.start, scale.end),
            BuiltScale::Sqrt(scale) => (scale.start, scale.end),
            BuiltScale::Time(scale) => (scale.start, scale.end),
            BuiltScale::Band(scale) => (scale.start, scale.end),
            BuiltScale::Point(scale) => (scale.start, scale.end),
        }
    }

    fn linear(&self) -> Option<&LinearScale> {
        match self {
            BuiltScale::Linear(scale) => Some(scale),
            _ => None,
        }
    }

    fn continuous_map(&self, value: f64) -> Option<f64> {
        match self {
            BuiltScale::Linear(scale) => Some(scale.map(value)),
            BuiltScale::Log(scale) => Some(scale.map(value)),
            BuiltScale::Sqrt(scale) => Some(scale.map(value)),
            BuiltScale::Time(scale) => Some(scale.map(value)),
            BuiltScale::Band(_) | BuiltScale::Point(_) => None,
        }
    }

    fn tick_infos(&self) -> Vec<TickInfo> {
        match self {
            BuiltScale::Linear(scale) => scale
                .ticks()
                .into_iter()
                .map(|(value, label)| TickInfo {
                    value: Some(value),
                    label,
                    position: scale.map(value),
                })
                .collect(),
            BuiltScale::Log(scale) => scale
                .ticks()
                .into_iter()
                .map(|(value, label)| TickInfo {
                    value: Some(value),
                    label,
                    position: scale.map(value),
                })
                .collect(),
            BuiltScale::Sqrt(scale) => scale
                .ticks()
                .into_iter()
                .map(|(value, label)| TickInfo {
                    value: Some(value),
                    label,
                    position: scale.map(value),
                })
                .collect(),
            BuiltScale::Time(scale) => scale
                .ticks()
                .into_iter()
                .map(|(value, label)| TickInfo {
                    value: Some(value),
                    label,
                    position: scale.map(value),
                })
                .collect(),
            BuiltScale::Band(scale) => scale
                .labels
                .iter()
                .enumerate()
                .filter_map(|(index, label)| {
                    scale.center_at(index).map(|position| TickInfo {
                        value: None,
                        label: label.clone(),
                        position,
                    })
                })
                .collect(),
            BuiltScale::Point(scale) => scale
                .labels
                .iter()
                .enumerate()
                .filter_map(|(index, label)| {
                    scale.position_at(index).map(|position| TickInfo {
                        value: None,
                        label: label.clone(),
                        position,
                    })
                })
                .collect(),
        }
    }

    fn position(&self, datum: &Datum, field: &str, path: &Path) -> Result<f64, SceneError> {
        match self {
            BuiltScale::Linear(scale) => datum
                .as_number()
                .map(|value| scale.map(value))
                .ok_or_else(|| {
                    render_error(
                        path.clone(),
                        format!("linear scale requires numeric values in field {field:?}"),
                    )
                }),
            BuiltScale::Log(scale) => datum
                .as_number()
                .map(|value| scale.map(value))
                .ok_or_else(|| {
                    render_error(
                        path.clone(),
                        format!("log scale requires numeric values in field {field:?}"),
                    )
                }),
            BuiltScale::Sqrt(scale) => datum
                .as_number()
                .map(|value| scale.map(value))
                .ok_or_else(|| {
                    render_error(
                        path.clone(),
                        format!("sqrt scale requires numeric values in field {field:?}"),
                    )
                }),
            BuiltScale::Time(scale) => time_ms(datum)
                .map(|value| scale.map(value))
                .ok_or_else(|| {
                    render_error(
                        path.clone(),
                        format!(
                            "time scale requires ISO-8601 date strings or numeric epoch milliseconds in field {field:?}"
                        ),
                    )
                }),
            BuiltScale::Band(scale) => scale.center(datum).ok_or_else(|| {
                render_error(
                    path.clone(),
                    format!("value is not in field {field:?}'s band domain"),
                )
            }),
            BuiltScale::Point(scale) => scale.position(datum).ok_or_else(|| {
                render_error(
                    path.clone(),
                    format!("value is not in field {field:?}'s point domain"),
                )
            }),
        }
    }

    fn band_edges(
        &self,
        datum: &Datum,
        field: &str,
        path: &Path,
    ) -> Result<(f64, f64), SceneError> {
        match self {
            BuiltScale::Band(scale) => scale.band(datum).ok_or_else(|| {
                render_error(
                    path.clone(),
                    format!("value is not in field {field:?}'s band domain"),
                )
            }),
            _ => Err(render_error(
                path.clone(),
                format!("field {field:?} is not on a band scale"),
            )),
        }
    }
}

fn unique_datums<'a>(values: impl Iterator<Item = &'a Datum>) -> Vec<Datum> {
    let mut out: Vec<Datum> = Vec::new();
    for value in values {
        if !out.iter().any(|existing| existing == value) {
            out.push(value.clone());
        }
    }
    out
}

fn field_required<'a>(row: &'a DataRow, field: &str, path: &Path) -> Result<&'a Datum, SceneError> {
    row.get(field)
        .ok_or_else(|| render_error(path.clone(), format!("field {field:?} is missing")))
}

fn validate_intervals(
    intervals: &[crate::spec::CategoryInterval],
    expected: usize,
) -> Result<(), SceneError> {
    let path = Path::new().field("axis_layout").field("category_intervals");
    if intervals.len() != expected {
        return Err(render_error(
            path,
            format!(
                "category_intervals needs {expected} intervals (one per category), got {}",
                intervals.len()
            ),
        ));
    }
    let mut previous_end = 0.0_f64;
    for interval in intervals {
        let (start, end) = (interval.start, interval.end);
        if !start.is_finite()
            || !end.is_finite()
            || start < 0.0
            || end > 1.0
            || start >= end
            || start < previous_end
        {
            return Err(render_error(
                path,
                "category_intervals must be ascending non-overlapping intervals within 0..=1",
            ));
        }
        previous_end = end;
    }
    Ok(())
}

#[derive(Clone, Copy)]
struct BandScaleOptions<'a> {
    weights_field: Option<&'a str>,
    occupancy: Option<f64>,
    intervals: Option<&'a [crate::spec::CategoryInterval]>,
}

fn zoom_domain(
    zoom: Option<AxisRange>,
    scale: ScaleType,
    path: &Path,
) -> Result<Option<(f64, f64)>, SceneError> {
    let Some(zoom) = zoom else {
        return Ok(None);
    };
    if !zoom.min.is_finite() || !zoom.max.is_finite() || zoom.min >= zoom.max {
        return Err(render_error(path.clone(), "zoom domain must be finite and increasing"));
    }
    match scale {
        ScaleType::Log if zoom.min <= 0.0 => {
            return Err(render_error(path.clone(), "log zoom domain must be positive"));
        }
        ScaleType::Sqrt if zoom.min < 0.0 => {
            return Err(render_error(
                path.clone(),
                "sqrt zoom domain must be non-negative",
            ));
        }
        _ => {}
    }
    Ok(Some((zoom.min, zoom.max)))
}

fn build_scale(
    channel: &str,
    declared: &Channel,
    rows: &[DataRow],
    range: (f64, f64),
    include_zero: bool,
    options: BandScaleOptions<'_>,
    zoom: Option<AxisRange>,
) -> Result<BuiltScale, SceneError> {
    let path = encoding_path(channel).field("field");
    let field = &declared.field;
    let zoom_path = Path::new().field("state").field("zoom").field(channel);
    match declared.scale {
        ScaleType::Linear => {
            let mut min = f64::INFINITY;
            let mut max = f64::NEG_INFINITY;
            let mut seen = false;
            for row in rows {
                let datum = field_required(row, field, &path)?;
                let Some(value) = datum.as_number() else {
                    return Err(render_error(
                        path,
                        format!("linear scale requires numeric values in field {field:?}"),
                    ));
                };
                seen = true;
                min = min.min(value);
                max = max.max(value);
            }
            if !seen {
                min = 0.0;
                max = 0.0;
            }
            if include_zero {
                min = min.min(0.0);
                max = max.max(0.0);
            }
            if let Some((low, high)) = zoom_domain(zoom, ScaleType::Linear, &zoom_path)? {
                min = low;
                max = high;
            }
            Ok(BuiltScale::Linear(LinearScale::new(
                min, max, range.0, range.1,
            )))
        }
        ScaleType::Log => {
            let mut min = f64::INFINITY;
            let mut max = f64::NEG_INFINITY;
            let mut seen = false;
            for row in rows {
                let datum = field_required(row, field, &path)?;
                let Some(value) = datum.as_number() else {
                    return Err(render_error(
                        path.clone(),
                        format!("log scale requires numeric values in field {field:?}"),
                    ));
                };
                if value <= 0.0 {
                    return Err(render_error(
                        path.clone(),
                        format!("log scale requires positive values in field {field:?}"),
                    ));
                }
                seen = true;
                min = min.min(value);
                max = max.max(value);
            }
            if !seen {
                min = 1.0;
                max = 1.0;
            }
            if let Some((low, high)) = zoom_domain(zoom, ScaleType::Log, &zoom_path)? {
                min = low;
                max = high;
            }
            Ok(BuiltScale::Log(LogScale::new(min, max, range.0, range.1)))
        }
        ScaleType::Sqrt => {
            let mut min = f64::INFINITY;
            let mut max = f64::NEG_INFINITY;
            let mut seen = false;
            for row in rows {
                let datum = field_required(row, field, &path)?;
                let Some(value) = datum.as_number() else {
                    return Err(render_error(
                        path.clone(),
                        format!("sqrt scale requires numeric values in field {field:?}"),
                    ));
                };
                if value < 0.0 {
                    return Err(render_error(
                        path.clone(),
                        format!("sqrt scale requires non-negative values in field {field:?}"),
                    ));
                }
                seen = true;
                min = min.min(value);
                max = max.max(value);
            }
            if !seen {
                min = 0.0;
                max = 0.0;
            }
            if include_zero {
                min = min.min(0.0);
                max = max.max(0.0);
            }
            if let Some((low, high)) = zoom_domain(zoom, ScaleType::Sqrt, &zoom_path)? {
                min = low;
                max = high;
            }
            Ok(BuiltScale::Sqrt(SqrtScale::new(min, max, range.0, range.1)))
        }
        ScaleType::Time => {
            let mut min = f64::INFINITY;
            let mut max = f64::NEG_INFINITY;
            let mut seen = false;
            for row in rows {
                let datum = field_required(row, field, &path)?;
                let Some(value) = time_ms(datum) else {
                    return Err(render_error(
                        path.clone(),
                        format!(
                            "time scale requires ISO-8601 date strings or numeric epoch milliseconds in field {field:?}"
                        ),
                    ));
                };
                seen = true;
                min = min.min(value);
                max = max.max(value);
            }
            if !seen {
                min = 0.0;
                max = 0.0;
            }
            if let Some((low, high)) = zoom_domain(zoom, ScaleType::Time, &zoom_path)? {
                min = low;
                max = high;
            }
            Ok(BuiltScale::Time(TimeScale::new(min, max, range.0, range.1)))
        }
        ScaleType::Band => {
            let domain = unique_datums(rows.iter().filter_map(|row| row.get(field)));
            if let Some(weight_field) = options.weights_field {
                let weight_path = Path::new().field("axis_layout").field("category_weights");
                let mut weights = Vec::with_capacity(domain.len());
                for category in &domain {
                    let mut total = 0.0;
                    for row in rows {
                        if row.get(field) == Some(category) {
                            let datum = field_required(row, weight_field, &weight_path)?;
                            let value = datum.as_number().ok_or_else(|| {
                                render_error(
                                    weight_path.clone(),
                                    format!(
                                        "category weights require numeric values in field {weight_field:?}"
                                    ),
                                )
                            })?;
                            if value < 0.0 {
                                return Err(render_error(
                                    weight_path.clone(),
                                    format!(
                                        "category weights must be non-negative in field {weight_field:?}"
                                    ),
                                ));
                            }
                            total += value;
                        }
                    }
                    weights.push(total);
                }
                let mut scale = BandScale::weighted(domain, weights, range.0, range.1);
                if let Some(occupancy) = options.occupancy {
                    scale = scale.with_occupancy(occupancy);
                }
                if let Some(intervals) = options.intervals {
                    validate_intervals(intervals, scale.domain.len())?;
                    let pairs = intervals.iter().map(|i| (i.start, i.end)).collect();
                    scale = scale.with_intervals(pairs);
                }
                return Ok(BuiltScale::Band(scale));
            }
            let mut scale = BandScale::new(domain, range.0, range.1);
            if let Some(occupancy) = options.occupancy {
                scale = scale.with_occupancy(occupancy);
            }
            if let Some(intervals) = options.intervals {
                validate_intervals(intervals, scale.domain.len())?;
                let pairs = intervals.iter().map(|i| (i.start, i.end)).collect();
                scale = scale.with_intervals(pairs);
            }
            Ok(BuiltScale::Band(scale))
        }
        ScaleType::Point => {
            let domain = unique_datums(rows.iter().filter_map(|row| row.get(field)));
            Ok(BuiltScale::Point(PointScale::new(domain, range.0, range.1)))
        }
    }
}

enum ColorScale {
    Discrete {
        categories: Vec<Datum>,
        palette: Vec<Color>,
    },
    Continuous {
        min: f64,
        max: f64,
        log: bool,
        stops: Vec<Color>,
        scheme: Box<ColorScheme>,
    },
}

fn color_scheme_error(err: crate::color::ColorSchemeError) -> SceneError {
    render_error(style_error("color_scheme"), err.to_string())
}

/// The colour channel's field and whether its scale is continuous (linear/log) or discrete.
fn color_field_and_continuity(spec: &Spec) -> Option<(String, bool)> {
    match (&spec.encoding.color, &spec.series) {
        (Some(channel), _) => Some((
            channel.field.clone(),
            matches!(channel.scale, ScaleType::Linear | ScaleType::Log),
        )),
        (None, Some(series)) => Some((series.field.clone(), false)),
        (None, None) => None,
    }
}

impl ColorScale {
    fn build(spec: &Spec, rows: &[DataRow], style: &Style) -> Result<Option<Self>, SceneError> {
        let Some((field, continuous)) = color_field_and_continuity(spec) else {
            return Ok(None);
        };
        let scheme = &style.color_scheme;
        if continuous {
            scheme.validate().map_err(color_scheme_error)?;
            let path = encoding_path("color").field("field");
            let log = spec
                .encoding
                .color
                .as_ref()
                .is_some_and(|channel| channel.scale == ScaleType::Log);
            let mut min = f64::INFINITY;
            let mut max = f64::NEG_INFINITY;
            let mut seen = false;
            for row in rows {
                let datum = field_required(row, &field, &path)?;
                let Some(value) = datum.as_number() else {
                    return Err(render_error(
                        path.clone(),
                        format!(
                            "continuous colour scale requires numeric values in field {field:?}"
                        ),
                    ));
                };
                if log && value <= 0.0 {
                    return Err(render_error(
                        path.clone(),
                        format!("log colour scale requires positive values in field {field:?}"),
                    ));
                }
                seen = true;
                min = min.min(value);
                max = max.max(value);
            }
            if !seen {
                min = 0.0;
                max = 0.0;
            }
            let stops = (0..=8)
                .map(|index| {
                    scheme
                        .data_color(index as f64 / 8.0)
                        .map_err(color_scheme_error)
                })
                .collect::<Result<Vec<_>, _>>()?;
            Ok(Some(ColorScale::Continuous {
                min,
                max,
                log,
                stops,
                scheme: Box::new(scheme.clone()),
            }))
        } else {
            scheme.validate().map_err(color_scheme_error)?;
            let categories = unique_datums(rows.iter().filter_map(|row| row.get(&field)));
            let labels: Vec<String> = categories.iter().map(Datum::label).collect();
            let colors = scheme
                .category_colors(labels.iter().map(String::as_str))
                .map_err(color_scheme_error)?;
            let palette = labels
                .iter()
                .filter_map(|label| colors.get(label).copied())
                .collect();
            Ok(Some(ColorScale::Discrete {
                categories,
                palette,
            }))
        }
    }

    fn color_for(&self, datum: &Datum, path: &Path) -> Result<Color, SceneError> {
        match self {
            ColorScale::Discrete {
                categories,
                palette,
            } => {
                let index = categories
                    .iter()
                    .position(|existing| existing == datum)
                    .ok_or_else(|| {
                        render_error(path.clone(), "value is not in the colour domain")
                    })?;
                Ok(palette[index % palette.len()])
            }
            ColorScale::Continuous {
                min,
                max,
                log,
                scheme,
                ..
            } => {
                let value = datum.as_number().ok_or_else(|| {
                    render_error(
                        path.clone(),
                        "continuous colour scale requires numeric values",
                    )
                })?;
                let t = if min == max {
                    0.0
                } else if *log {
                    (value.ln() - min.ln()) / (max.ln() - min.ln())
                } else {
                    (value - min) / (max - min)
                }
                .clamp(0.0, 1.0);
                scheme.data_color(t).map_err(color_scheme_error)
            }
        }
    }
}

fn first_color(style: &Style) -> Result<Color, SceneError> {
    let colors = style
        .color_scheme
        .category_colors(["series"])
        .map_err(color_scheme_error)?;
    colors.get("series").copied().ok_or_else(|| {
        render_error(
            style_error("color_scheme"),
            "color scheme produced no colour",
        )
    })
}

fn series_label(
    series: Option<&crate::spec::Series>,
    row: &DataRow,
) -> Result<Option<String>, SceneError> {
    let Some(series) = series else {
        return Ok(None);
    };
    let path = Path::new().field("series").field("field");
    let datum = field_required(row, &series.field, &path)?;
    Ok(Some(datum.label()))
}

fn build_axis_x(
    plot: Plot,
    ticks: &[TickInfo],
    style: &Style,
    elements: &mut Vec<Element>,
) -> AxisInfo {
    let line = ((plot.left, plot.bottom), (plot.right, plot.bottom));
    elements.push(Element::Line {
        x1: line.0.0,
        y1: line.0.1,
        x2: line.1.0,
        y2: line.1.1,
        stroke: style.axis_color,
        stroke_width: style.axis_width,
    });
    let mut axis_ticks = Vec::new();
    for tick in ticks {
        let tick_line = (
            (tick.position, plot.bottom),
            (tick.position, plot.bottom + style.tick_length),
        );
        elements.push(Element::Line {
            x1: tick_line.0.0,
            y1: tick_line.0.1,
            x2: tick_line.1.0,
            y2: tick_line.1.1,
            stroke: style.axis_color,
            stroke_width: style.axis_width,
        });
        let label_at = (
            tick.position,
            plot.bottom + style.tick_length + style.label_gap + style.font_size / 2.0,
        );
        elements.push(Element::Text {
            x: label_at.0,
            y: label_at.1,
            text: tick.label.clone(),
            anchor: TextAnchor::Middle,
            size: style.font_size,
            fill: style.text_color,
        });
        axis_ticks.push(AxisTick {
            label: tick.label.clone(),
            value: tick.value,
            tick: tick_line,
            label_at,
            anchor: TextAnchor::Middle,
        });
    }
    AxisInfo {
        channel: "x".to_string(),
        line,
        ticks: axis_ticks,
    }
}

fn build_axis_y(
    plot: Plot,
    ticks: &[TickInfo],
    style: &Style,
    elements: &mut Vec<Element>,
) -> AxisInfo {
    let line = ((plot.left, plot.bottom), (plot.left, plot.top));
    elements.push(Element::Line {
        x1: line.0.0,
        y1: line.0.1,
        x2: line.1.0,
        y2: line.1.1,
        stroke: style.axis_color,
        stroke_width: style.axis_width,
    });
    let mut axis_ticks = Vec::new();
    for tick in ticks {
        let tick_line = (
            (plot.left - style.tick_length, tick.position),
            (plot.left, tick.position),
        );
        elements.push(Element::Line {
            x1: tick_line.0.0,
            y1: tick_line.0.1,
            x2: tick_line.1.0,
            y2: tick_line.1.1,
            stroke: style.axis_color,
            stroke_width: style.axis_width,
        });
        let label_at = (
            plot.left - style.tick_length - style.label_gap,
            tick.position,
        );
        elements.push(Element::Text {
            x: label_at.0,
            y: label_at.1,
            text: tick.label.clone(),
            anchor: TextAnchor::End,
            size: style.font_size,
            fill: style.text_color,
        });
        axis_ticks.push(AxisTick {
            label: tick.label.clone(),
            value: tick.value,
            tick: tick_line,
            label_at,
            anchor: TextAnchor::End,
        });
    }
    AxisInfo {
        channel: "y".to_string(),
        line,
        ticks: axis_ticks,
    }
}

type StackSegments = BTreeMap<String, (f64, f64)>;

struct DodgeLayout {
    axis: LayoutAxis,
    slots: BTreeMap<String, (usize, usize)>,
}

fn dodge_default(spec: &Spec) -> Result<Option<(LayoutAxis, Path)>, SceneError> {
    let mut found: Option<(LayoutAxis, usize)> = None;
    for (index, transform) in spec.transforms.iter().enumerate() {
        if let Transform::Dodge { axis } = transform {
            if let Some((_, previous)) = found {
                return Err(render_error(
                    Path::new().field("transforms").index(index),
                    format!(
                        "only one dodge transform is supported (the first is at transforms[{previous}])"
                    ),
                ));
            }
            found = Some((*axis, index));
        }
    }
    Ok(found.map(|(axis, index)| (axis, Path::new().field("transforms").index(index))))
}

fn compute_dodge(
    spec: &Spec,
    rows: &[DataRow],
    axis: LayoutAxis,
    series_labels: &[String],
) -> Result<DodgeLayout, SceneError> {
    let field = match axis {
        LayoutAxis::X => &spec.encoding.x.field,
        LayoutAxis::Y => &spec.encoding.y.field,
    };
    let channel = match axis {
        LayoutAxis::X => "x",
        LayoutAxis::Y => "y",
    };
    let field_path = encoding_path(channel).field("field");
    let mut slots = BTreeMap::new();
    if spec.series.is_some() {
        let count = series_labels.len().max(1);
        for row in rows {
            let label = series_label(spec.series.as_ref(), row)?.unwrap_or_default();
            let slot = series_labels
                .iter()
                .position(|candidate| candidate == &label)
                .unwrap_or(0);
            slots.insert(row.id.clone(), (slot, count));
        }
    } else {
        let mut counts: Vec<(String, usize)> = Vec::new();
        let mut assigned: Vec<(String, usize)> = Vec::new();
        let mut max_count = 1usize;
        for row in rows {
            let label = field_required(row, field, &field_path)?.label();
            let slot = match counts.iter_mut().find(|(existing, _)| existing == &label) {
                Some((_, count)) => {
                    let slot = *count;
                    *count += 1;
                    slot
                }
                None => {
                    counts.push((label, 1));
                    0
                }
            };
            max_count = max_count.max(slot + 1);
            assigned.push((row.id.clone(), slot));
        }
        for (id, slot) in assigned {
            slots.insert(id, (slot, max_count));
        }
    }
    Ok(DodgeLayout { axis, slots })
}

fn dodge_entry(dodge: Option<&DodgeLayout>, row_id: &str) -> Option<(LayoutAxis, usize, usize)> {
    let dodge = dodge?;
    let &(slot, count) = dodge.slots.get(row_id)?;
    Some((dodge.axis, slot, count))
}

fn dodge_offset(scale: &BuiltScale, slot: usize, count: usize) -> f64 {
    if count <= 1 {
        return 0.0;
    }
    let span = match scale {
        BuiltScale::Band(band) => band.bandwidth(),
        BuiltScale::Point(point) => point.step(),
        BuiltScale::Linear(_) | BuiltScale::Log(_) | BuiltScale::Sqrt(_) | BuiltScale::Time(_) => {
            return 0.0;
        }
    };
    ((slot as f64 + 0.5) / count as f64 - 0.5) * span
}

fn highlight(style: &Style, fill: Color, selected: bool, hovered: bool, focused: bool) -> Color {
    let state = if selected {
        Some((style.selection_color, HighlightKind::Selected))
    } else if hovered {
        Some((style.hover_color, HighlightKind::Hover))
    } else if focused {
        Some((style.focus_color, HighlightKind::Focus))
    } else {
        None
    };
    match state {
        None => fill,
        Some((Some(color), _)) => color,
        Some((None, kind)) => style
            .color_scheme
            .highlight(fill, kind)
            .unwrap_or(fill),
    }
}

fn push_cartesian_grid(
    plot: Plot,
    x_ticks: &[TickInfo],
    y_ticks: &[TickInfo],
    style: &Style,
    elements: &mut Vec<Element>,
) {
    let Some(color) = style.grid_color else {
        return;
    };
    for tick in x_ticks {
        if tick.position >= plot.left && tick.position <= plot.right {
            elements.push(Element::Line {
                x1: tick.position,
                y1: plot.top,
                x2: tick.position,
                y2: plot.bottom,
                stroke: color,
                stroke_width: style.grid_width,
            });
        }
    }
    for tick in y_ticks {
        if tick.position >= plot.top && tick.position <= plot.bottom {
            elements.push(Element::Line {
                x1: plot.left,
                y1: tick.position,
                x2: plot.right,
                y2: tick.position,
                stroke: color,
                stroke_width: style.grid_width,
            });
        }
    }
}

fn ring_points(cx: f64, cy: f64, radius: f64) -> Vec<(f64, f64)> {
    let segments = 72;
    let mut points = Vec::with_capacity(segments + 1);
    for index in 0..=segments {
        let angle = index as f64 / segments as f64 * std::f64::consts::TAU;
        points.push((cx + angle.cos() * radius, cy + angle.sin() * radius));
    }
    points
}

type LabelBox = (f64, f64, f64, f64);

fn estimated_text_width(text: &str, size: f64) -> f64 {
    text.chars().count() as f64 * size * 0.6
}

fn label_box(at: (f64, f64), anchor: TextAnchor, text: &str, size: f64) -> LabelBox {
    let width = estimated_text_width(text, size);
    let x0 = match anchor {
        TextAnchor::Start => at.0,
        TextAnchor::Middle => at.0 - width / 2.0,
        TextAnchor::End => at.0 - width,
    };
    (x0, at.1 - size / 2.0, x0 + width, at.1 + size / 2.0)
}

fn boxes_overlap(a: &LabelBox, b: &LabelBox) -> bool {
    a.0 < b.2 && b.0 < a.2 && a.1 < b.3 && b.1 < a.3
}

/// Place a polar label at `candidate`, pushing it along `direction` while its approximate box
/// overlaps an already placed label. The final position and anchor are reported in the readout.
fn place_polar_label(
    candidate: (f64, f64),
    direction: (f64, f64),
    anchor: TextAnchor,
    text: &str,
    size: f64,
    placed: &mut Vec<LabelBox>,
) -> (f64, f64) {
    let step = size * 0.75;
    let mut at = candidate;
    for _ in 0..=8 {
        let candidate_box = label_box(at, anchor, text, size);
        if !placed
            .iter()
            .any(|existing| boxes_overlap(&candidate_box, existing))
        {
            placed.push(candidate_box);
            return at;
        }
        at = (at.0 + direction.0 * step, at.1 + direction.1 * step);
    }
    placed.push(label_box(at, anchor, text, size));
    at
}

fn build_polar_axes(
    coordinate: Coordinate,
    plot: Plot,
    x_ticks: &[TickInfo],
    y_ticks: &[TickInfo],
    style: &Style,
    elements: &mut Vec<Element>,
) -> Option<PolarAxes> {
    if coordinate == Coordinate::Cartesian {
        return None;
    }
    let (cx, cy, radius) = polar_frame(plot);
    if radius <= 0.0 {
        return None;
    }
    let (angular_ticks, radial_ticks): (&[TickInfo], &[TickInfo]) = match coordinate {
        Coordinate::Polar => (x_ticks, y_ticks),
        Coordinate::Cartesian => return None,
    };
    elements.push(Element::Polyline {
        points: ring_points(cx, cy, radius),
        stroke: style.axis_color,
        stroke_width: style.axis_width,
    });
    if let Some(color) = style.grid_color {
        for tick in radial_ticks {
            let fraction = tick.position.clamp(0.0, 1.0);
            if fraction > 0.0 {
                elements.push(Element::Polyline {
                    points: ring_points(cx, cy, fraction * radius),
                    stroke: color,
                    stroke_width: style.grid_width,
                });
            }
        }
        for tick in angular_ticks {
            let angle = polar_angle(tick.position.clamp(0.0, 1.0));
            elements.push(Element::Line {
                x1: cx,
                y1: cy,
                x2: cx + angle.cos() * radius,
                y2: cy + angle.sin() * radius,
                stroke: color,
                stroke_width: style.grid_width,
            });
        }
    }
    let mut placed: Vec<LabelBox> = Vec::new();
    let mut angular = Vec::new();
    for tick in angular_ticks {
        let angle = polar_angle(tick.position.clamp(0.0, 1.0));
        let dir = (angle.cos(), angle.sin());
        let at = (cx + dir.0 * radius, cy + dir.1 * radius);
        let tick_end = (
            cx + dir.0 * (radius + style.tick_length),
            cy + dir.1 * (radius + style.tick_length),
        );
        let candidate_label = (
            cx + dir.0 * (radius + style.tick_length + style.label_gap),
            cy + dir.1 * (radius + style.tick_length + style.label_gap),
        );
        let anchor = if dir.0 > 0.35 {
            TextAnchor::Start
        } else if dir.0 < -0.35 {
            TextAnchor::End
        } else {
            TextAnchor::Middle
        };
        let label_at = place_polar_label(
            candidate_label,
            dir,
            anchor,
            &tick.label,
            style.font_size,
            &mut placed,
        );
        elements.push(Element::Line {
            x1: at.0,
            y1: at.1,
            x2: tick_end.0,
            y2: tick_end.1,
            stroke: style.axis_color,
            stroke_width: style.axis_width,
        });
        elements.push(Element::Text {
            x: label_at.0,
            y: label_at.1,
            text: tick.label.clone(),
            anchor,
            size: style.font_size,
            fill: style.text_color,
        });
        angular.push(PolarTick {
            label: tick.label.clone(),
            value: tick.value,
            position: tick.position,
            at,
            label_at,
            label_anchor: anchor,
        });
    }
    let mut radial = Vec::new();
    for tick in radial_ticks {
        let fraction = tick.position.clamp(0.0, 1.0);
        let point = (cx + fraction * radius, cy);
        let candidate_label = (point.0 + style.tick_length / 2.0 + style.label_gap, point.1);
        let label_at = place_polar_label(
            candidate_label,
            (1.0, 0.0),
            TextAnchor::Start,
            &tick.label,
            style.font_size,
            &mut placed,
        );
        elements.push(Element::Line {
            x1: point.0,
            y1: point.1 - style.tick_length / 2.0,
            x2: point.0,
            y2: point.1 + style.tick_length / 2.0,
            stroke: style.axis_color,
            stroke_width: style.axis_width,
        });
        elements.push(Element::Text {
            x: label_at.0,
            y: label_at.1,
            text: tick.label.clone(),
            anchor: TextAnchor::Start,
            size: style.font_size,
            fill: style.text_color,
        });
        radial.push(PolarTick {
            label: tick.label.clone(),
            value: tick.value,
            position: tick.position,
            at: point,
            label_at,
            label_anchor: TextAnchor::Start,
        });
    }
    Some(PolarAxes {
        center: (cx, cy),
        radius,
        angular,
        radial,
    })
}

struct RenderCtx<'a> {
    spec: &'a Spec,
    rows: &'a [DataRow],
    x_scale: &'a BuiltScale,
    y_scale: &'a BuiltScale,
    style: &'a Style,
    overrides: &'a BTreeMap<String, Color>,
    stack: Option<&'a StackSegments>,
    selection: &'a BTreeSet<String>,
    hover: Option<&'a str>,
    focus: Option<&'a str>,
    dodge: Option<&'a DodgeLayout>,
    color_scale: Option<&'a ColorScale>,
    shapes: &'a BTreeMap<String, Shape>,
    fill: bool,
    stroke: bool,
    plot: Plot,
}

fn continuous_bar_width(
    rows: &[DataRow],
    field: &str,
    scale: &BuiltScale,
    path: &Path,
    fallback_span: f64,
) -> Result<f64, SceneError> {
    let mut positions = Vec::with_capacity(rows.len());
    for row in rows {
        let datum = field_required(row, field, path)?;
        let position = scale.position(datum, field, path)?;
        if position.is_finite() {
            positions.push(position);
        }
    }
    positions.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    positions.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
    let gap = positions
        .windows(2)
        .filter_map(|pair| {
            let diff = pair[1] - pair[0];
            (diff > 1e-6).then_some(diff)
        })
        .fold(f64::INFINITY, f64::min);
    if gap.is_finite() {
        Ok(gap * 0.8)
    } else {
        Ok(fallback_span * 0.08)
    }
}

fn render_bar(
    ctx: &RenderCtx<'_>,
    elements: &mut Vec<Element>,
    marks: &mut Vec<MarkGeometry>,
) -> Result<(), SceneError> {
    let spec = ctx.spec;
    let rows = ctx.rows;
    let x_scale = ctx.x_scale;
    let y_scale = ctx.y_scale;
    let style = ctx.style;
    let stack = ctx.stack;
    let overrides = ctx.overrides;
    let selection = ctx.selection;
    let hover = ctx.hover;
    let focus = ctx.focus;
    let dodge = ctx.dodge;
    let vertical = spec.encoding.x.scale == ScaleType::Band
        || spec.encoding.y.scale != ScaleType::Band;
    let continuous_x_width = if vertical && spec.encoding.x.scale != ScaleType::Band {
        Some(continuous_bar_width(
            rows,
            &spec.encoding.x.field,
            x_scale,
            &encoding_path("x").field("field"),
            ctx.plot.right - ctx.plot.left,
        )?)
    } else {
        None
    };
    let color_scale = ctx.color_scale;
    let color_field = color_field_and_continuity(spec).map(|(field, _)| field);

    for row in rows {
        let series = series_label(spec.series.as_ref(), row)?;
        let base_fill = match (color_scale, color_field.as_deref()) {
            (Some(scale), Some(field)) => {
                let path = if spec.encoding.color.is_some() {
                    encoding_path("color").field("field")
                } else {
                    Path::new().field("series").field("field")
                };
                scale.color_for(field_required(row, field, &path)?, &path)?
            }
            _ => first_color(style)?,
        };
        let fill = series
            .as_deref()
            .and_then(|series| overrides.get(series))
            .copied()
            .unwrap_or(base_fill);
        let selected = selection.contains(&row.id);
        let hovered = hover == Some(row.id.as_str());
        let focused = focus == Some(row.id.as_str());
        let fill = highlight(style, fill, selected, hovered, focused);
        let segment = stack.and_then(|segments| segments.get(&row.id).copied());

        let (x, y, width, height) = if vertical {
            let x_datum = field_required(
                row,
                &spec.encoding.x.field,
                &encoding_path("x").field("field"),
            )?;
            let (a, b) = if let Some(width) = continuous_x_width {
                let center = x_scale.position(
                    x_datum,
                    &spec.encoding.x.field,
                    &encoding_path("x").field("field"),
                )?;
                (center - width / 2.0, center + width / 2.0)
            } else {
                x_scale.band_edges(
                    x_datum,
                    &spec.encoding.x.field,
                    &encoding_path("x").field("field"),
                )?
            };
            let mut x = a.min(b);
            let mut width = (b - a).abs();
            if let Some((LayoutAxis::X, slot, count)) = dodge_entry(dodge, &row.id)
                && count > 1
            {
                let sub_width = width / count as f64;
                x += slot as f64 * sub_width;
                width = sub_width;
            }
            let y_linear = y_scale.linear().ok_or_else(|| {
                render_error(
                    encoding_path("y").field("scale"),
                    "y must be a linear scale",
                )
            })?;
            let (base, top) = match segment {
                Some((base, top)) => (base, top),
                None => {
                    let y_datum = field_required(
                        row,
                        &spec.encoding.y.field,
                        &encoding_path("y").field("field"),
                    )?;
                    let value = y_datum.as_number().ok_or_else(|| {
                        render_error(
                            encoding_path("y").field("field"),
                            format!(
                                "linear scale requires numeric values in field {:?}",
                                spec.encoding.y.field
                            ),
                        )
                    })?;
                    (0.0, value)
                }
            };
            let y_a = y_linear.map(base);
            let y_b = y_linear.map(top);
            (x, y_a.min(y_b), width, (y_b - y_a).abs())
        } else {
            let y_datum = field_required(
                row,
                &spec.encoding.y.field,
                &encoding_path("y").field("field"),
            )?;
            let (a, b) = y_scale.band_edges(
                y_datum,
                &spec.encoding.y.field,
                &encoding_path("y").field("field"),
            )?;
            let mut y = a.min(b);
            let mut height = (b - a).abs();
            if let Some((LayoutAxis::Y, slot, count)) = dodge_entry(dodge, &row.id)
                && count > 1
            {
                let sub_height = height / count as f64;
                y += slot as f64 * sub_height;
                height = sub_height;
            }
            let x_linear = x_scale.linear().ok_or_else(|| {
                render_error(
                    encoding_path("x").field("scale"),
                    "x must be a linear scale",
                )
            })?;
            let (base, top) = match segment {
                Some((base, top)) => (base, top),
                None => {
                    let x_datum = field_required(
                        row,
                        &spec.encoding.x.field,
                        &encoding_path("x").field("field"),
                    )?;
                    let value = x_datum.as_number().ok_or_else(|| {
                        render_error(
                            encoding_path("x").field("field"),
                            format!(
                                "linear scale requires numeric values in field {:?}",
                                spec.encoding.x.field
                            ),
                        )
                    })?;
                    (0.0, value)
                }
            };
            let x_a = x_linear.map(base);
            let x_b = x_linear.map(top);
            (x_a.min(x_b), y, (x_b - x_a).abs(), height)
        };

        elements.push(Element::Rect {
            x,
            y,
            width,
            height,
            fill: ctx.fill.then(|| translucent_fill(fill)),
            stroke: ctx.stroke.then_some(fill),
            stroke_width: if ctx.stroke { BAR_STROKE_WIDTH } else { 0.0 },
        });
        marks.push(MarkGeometry {
            mark: Mark::Bar,
            rows: vec![row.id.clone()],
            series,
            geometry: Geometry::Rect {
                x,
                y,
                width,
                height,
            },
            selected,
            hovered,
            focused,
        });
    }
    Ok(())
}

fn render_point(
    ctx: &RenderCtx<'_>,
    elements: &mut Vec<Element>,
    marks: &mut Vec<MarkGeometry>,
) -> Result<(), SceneError> {
    let spec = ctx.spec;
    let rows = ctx.rows;
    if !ctx.fill {
        return Ok(());
    }
    let x_scale = ctx.x_scale;
    let y_scale = ctx.y_scale;
    let style = ctx.style;
    let overrides = ctx.overrides;
    let selection = ctx.selection;
    let hover = ctx.hover;
    let focus = ctx.focus;
    let dodge = ctx.dodge;
    let shapes = ctx.shapes;
    let color_scale = ctx.color_scale;
    let color_field = color_field_and_continuity(spec).map(|(field, _)| field);

    let size_scale = match &spec.encoding.size {
        Some(size) => {
            let path = encoding_path("size").field("field");
            let mut min = f64::INFINITY;
            let mut max = f64::NEG_INFINITY;
            let mut seen = false;
            for row in rows {
                let datum = field_required(row, &size.field, &path)?;
                let Some(value) = datum.as_number() else {
                    return Err(render_error(
                        path.clone(),
                        format!(
                            "linear scale requires numeric values in field {:?}",
                            size.field
                        ),
                    ));
                };
                seen = true;
                min = min.min(value);
                max = max.max(value);
            }
            if !seen {
                min = 0.0;
                max = 0.0;
            }
            Some(LinearScale::new(
                min,
                max,
                style.size_range.0,
                style.size_range.1,
            ))
        }
        None => None,
    };

    for row in rows {
        let series = series_label(spec.series.as_ref(), row)?;
        let base_fill = match (color_scale, color_field.as_deref()) {
            (Some(scale), Some(field)) => {
                let path = if spec.encoding.color.is_some() {
                    encoding_path("color").field("field")
                } else {
                    Path::new().field("series").field("field")
                };
                scale.color_for(field_required(row, field, &path)?, &path)?
            }
            _ => first_color(style)?,
        };
        let fill = series
            .as_deref()
            .and_then(|series| overrides.get(series))
            .copied()
            .unwrap_or(base_fill);
        let selected = selection.contains(&row.id);
        let hovered = hover == Some(row.id.as_str());
        let focused = focus == Some(row.id.as_str());
        let fill = highlight(style, fill, selected, hovered, focused);
        let mut x = x_scale.position(
            field_required(
                row,
                &spec.encoding.x.field,
                &encoding_path("x").field("field"),
            )?,
            &spec.encoding.x.field,
            &encoding_path("x").field("field"),
        )?;
        let mut y = y_scale.position(
            field_required(
                row,
                &spec.encoding.y.field,
                &encoding_path("y").field("field"),
            )?,
            &spec.encoding.y.field,
            &encoding_path("y").field("field"),
        )?;
        if let Some((axis, slot, count)) = dodge_entry(dodge, &row.id) {
            match axis {
                LayoutAxis::X => x += dodge_offset(x_scale, slot, count),
                LayoutAxis::Y => y += dodge_offset(y_scale, slot, count),
            }
        }
        let r = match (&size_scale, &spec.encoding.size) {
            (Some(scale), Some(size)) => {
                let path = encoding_path("size").field("field");
                let datum = field_required(row, &size.field, &path)?;
                let value = datum
                    .as_number()
                    .ok_or_else(|| render_error(path.clone(), "size requires numeric values"))?;
                scale.map(value)
            }
            _ => style.point_radius,
        };
        let shape = shape_of_row(spec, row, shapes)?;
        push_point_shape(
            elements,
            marks,
            PointVisual {
                shape,
                x,
                y,
                r,
                fill,
            },
            PointMeta {
                row_id: row.id.clone(),
                series,
                selected,
                hovered,
                focused,
            },
        );
    }
    Ok(())
}

fn shape_of_row(
    spec: &Spec,
    row: &DataRow,
    shapes: &BTreeMap<String, Shape>,
) -> Result<Shape, SceneError> {
    let Some(channel) = &spec.encoding.shape else {
        return Ok(Shape::Circle);
    };
    let path = encoding_path("shape").field("field");
    let label = field_required(row, &channel.field, &path)?.label();
    shapes
        .get(&label)
        .copied()
        .ok_or_else(|| render_error(path, "value is not in the shape domain"))
}

struct PointVisual {
    shape: Shape,
    x: f64,
    y: f64,
    r: f64,
    fill: Color,
}

struct PointMeta {
    row_id: String,
    series: Option<String>,
    selected: bool,
    hovered: bool,
    focused: bool,
}

fn push_point_shape(
    elements: &mut Vec<Element>,
    marks: &mut Vec<MarkGeometry>,
    visual: PointVisual,
    meta: PointMeta,
) {
    let PointVisual {
        shape,
        x,
        y,
        r,
        fill,
    } = visual;
    let geometry = match shape {
        Shape::Circle => {
            elements.push(Element::Circle {
                cx: x,
                cy: y,
                r,
                fill,
            });
            Geometry::Circle { cx: x, cy: y, r }
        }
        Shape::Square => {
            elements.push(Element::Rect {
                x: x - r,
                y: y - r,
                width: 2.0 * r,
                height: 2.0 * r,
                fill: Some(fill),
                stroke: None,
                stroke_width: 0.0,
            });
            Geometry::Rect {
                x: x - r,
                y: y - r,
                width: 2.0 * r,
                height: 2.0 * r,
            }
        }
        Shape::Triangle => {
            let height = r * 1.732_050_807_568_877_2;
            let points = vec![
                (x, y - r),
                (x + height / 2.0, y + r / 2.0),
                (x - height / 2.0, y + r / 2.0),
            ];
            elements.push(Element::Polygon {
                points: points.clone(),
                fill,
            });
            Geometry::Polygon { points }
        }
        Shape::Diamond => {
            let points = vec![(x, y - r), (x + r, y), (x, y + r), (x - r, y)];
            elements.push(Element::Polygon {
                points: points.clone(),
                fill,
            });
            Geometry::Polygon { points }
        }
    };
    marks.push(MarkGeometry {
        mark: Mark::Point,
        rows: vec![meta.row_id],
        series: meta.series,
        geometry,
        selected: meta.selected,
        hovered: meta.hovered,
        focused: meta.focused,
    });
}

const FILL_OPACITY: f64 = 0.3;
const BAR_STROKE_WIDTH: f64 = 1.0;

fn translucent_fill(color: Color) -> Color {
    let alpha = (f64::from(color.a) * FILL_OPACITY).round().clamp(0.0, 255.0) as u8;
    Color { a: alpha, ..color }
}

fn render_path(
    ctx: &RenderCtx<'_>,
    elements: &mut Vec<Element>,
    marks: &mut Vec<MarkGeometry>,
) -> Result<(), SceneError> {
    let spec = ctx.spec;
    let rows = ctx.rows;
    let x_scale = ctx.x_scale;
    let y_scale = ctx.y_scale;
    let style = ctx.style;
    let overrides = ctx.overrides;
    let selection = ctx.selection;
    let hover = ctx.hover;
    let focus = ctx.focus;
    let dodge = ctx.dodge;
    let series_field = spec.series.as_ref().map(|series| series.field.clone());
    let color_scale = ctx.color_scale;

    // Group rows by the explicit series field; rows keep their evaluated order.
    let mut groups: Vec<(Option<Datum>, Vec<&DataRow>)> = Vec::new();
    match &series_field {
        Some(field) => {
            let path = Path::new().field("series").field("field");
            for row in rows {
                let datum = field_required(row, field, &path)?.clone();
                if let Some((_, members)) = groups
                    .iter_mut()
                    .find(|(key, _)| key.as_ref() == Some(&datum))
                {
                    members.push(row);
                } else {
                    groups.push((Some(datum), vec![row]));
                }
            }
        }
        None => groups.push((None, rows.iter().collect())),
    }

    for (series_datum, members) in groups {
        let series = series_datum.as_ref().map(Datum::label);
        let base_fill = match (color_scale, &series_datum) {
            (Some(scale), Some(datum)) => {
                let path = if spec.encoding.color.is_some() {
                    encoding_path("color").field("field")
                } else {
                    Path::new().field("series").field("field")
                };
                scale.color_for(datum, &path)?
            }
            _ => first_color(style)?,
        };
        let fill = series
            .as_deref()
            .and_then(|series| overrides.get(series))
            .copied()
            .unwrap_or(base_fill);
        let selected = members.iter().any(|row| selection.contains(&row.id));
        let hovered = hover.is_some_and(|hover| members.iter().any(|row| row.id == hover));
        let focused = focus.is_some_and(|focus| members.iter().any(|row| row.id == focus));
        let fill = highlight(style, fill, selected, hovered, focused);
        let mut points = Vec::with_capacity(members.len());
        let mut row_ids = Vec::with_capacity(members.len());
        for row in &members {
            let mut x = x_scale.position(
                field_required(
                    row,
                    &spec.encoding.x.field,
                    &encoding_path("x").field("field"),
                )?,
                &spec.encoding.x.field,
                &encoding_path("x").field("field"),
            )?;
            let y_path = encoding_path("y").field("field");
            let y_datum = field_required(row, &spec.encoding.y.field, &y_path)?;
            let y_value = match ctx.stack.and_then(|segments| segments.get(&row.id)) {
                Some((_, top)) => *top,
                None => y_datum.as_number().unwrap_or(0.0),
            };
            let mut y = y_scale.position(
                &Datum::Number(y_value),
                &spec.encoding.y.field,
                &y_path,
            )?;
            if let Some((axis, slot, count)) = dodge_entry(dodge, &row.id) {
                match axis {
                    LayoutAxis::X => x += dodge_offset(x_scale, slot, count),
                    LayoutAxis::Y => y += dodge_offset(y_scale, slot, count),
                }
            }
            points.push((x, y));
            row_ids.push(row.id.clone());
        }
        if points.is_empty() {
            continue;
        }
        let stroke_points = if spec.line.smooth {
            monotone_smooth(&points, 8).unwrap_or_else(|_| points.clone())
        } else {
            points.clone()
        };
        let mut stroke_points = stroke_points;
        if spec.line.closed
            && let Some(first) = stroke_points.first().copied()
        {
            stroke_points.push(first);
        }
        if ctx.fill {
            let y_linear = y_scale.linear().ok_or_else(|| {
                render_error(
                    encoding_path("y").field("scale"),
                    "line fill requires a linear y scale",
                )
            })?;
            let polygon = if let Some(segments) = ctx.stack {
                let mut top_points = Vec::with_capacity(members.len());
                let mut base_points = Vec::with_capacity(members.len());
                for (row, (x, _)) in members.iter().zip(points.iter()) {
                    let (base, top) = segments.get(&row.id).copied().ok_or_else(|| {
                        render_error(
                            Path::new().field("state").field("stack"),
                            format!("missing stack segment for row {:?}", row.id),
                        )
                    })?;
                    top_points.push((*x, y_linear.map(top)));
                    base_points.push((*x, y_linear.map(base)));
                }
                let mut polygon = top_points;
                polygon.extend(base_points.iter().rev().copied());
                polygon
            } else if spec.line.closed {
                stroke_points.clone()
            } else {
                let baseline = y_linear.map(0.0);
                let first_x = stroke_points.first().map(|point| point.0).unwrap_or(0.0);
                let last_x = stroke_points.last().map(|point| point.0).unwrap_or(0.0);
                let mut polygon = stroke_points.clone();
                polygon.push((last_x, baseline));
                polygon.push((first_x, baseline));
                polygon
            };
            elements.push(Element::Polygon {
                points: polygon.clone(),
                fill: translucent_fill(fill),
            });
            if ctx.stroke {
                elements.push(Element::Polyline {
                    points: stroke_points,
                    stroke: fill,
                    stroke_width: style.stroke_width,
                });
            }
            marks.push(MarkGeometry {
                mark: Mark::Line,
                rows: row_ids,
                series,
                geometry: Geometry::Polygon { points: polygon },
                selected,
                hovered,
                focused,
            });
        } else if ctx.stroke {
            elements.push(Element::Polyline {
                points: stroke_points.clone(),
                stroke: fill,
                stroke_width: style.stroke_width,
            });
            marks.push(MarkGeometry {
                mark: Mark::Line,
                rows: row_ids,
                series,
                geometry: Geometry::Polyline {
                    points: stroke_points,
                },
                selected,
                hovered,
                focused,
            });
        }
    }
    Ok(())
}

fn render_rect(
    ctx: &RenderCtx<'_>,
    elements: &mut Vec<Element>,
    marks: &mut Vec<MarkGeometry>,
) -> Result<(), SceneError> {
    let spec = ctx.spec;
    let rows = ctx.rows;
    let x_scale = ctx.x_scale;
    let y_scale = ctx.y_scale;
    let style = ctx.style;
    let overrides = ctx.overrides;
    let selection = ctx.selection;
    let hover = ctx.hover;
    let focus = ctx.focus;
    let color_field = color_field_and_continuity(spec).map(|(field, _)| field);
    let fill_ctx = FillCtx {
        color_scale: ctx.color_scale,
        color_field: color_field.as_deref(),
        style,
        overrides,
        focus: ctx.focus,
    };
    for row in rows {
        let series = series_label(spec.series.as_ref(), row)?;
        let x_datum = field_required(
            row,
            &spec.encoding.x.field,
            &encoding_path("x").field("field"),
        )?;
        let (x_a, x_b) = x_scale.band_edges(
            x_datum,
            &spec.encoding.x.field,
            &encoding_path("x").field("field"),
        )?;
        let y_datum = field_required(
            row,
            &spec.encoding.y.field,
            &encoding_path("y").field("field"),
        )?;
        let (y_a, y_b) = y_scale.band_edges(
            y_datum,
            &spec.encoding.y.field,
            &encoding_path("y").field("field"),
        )?;
        let x = x_a.min(x_b);
        let width = (x_b - x_a).abs();
        let y = y_a.min(y_b);
        let height = (y_b - y_a).abs();
        let selected = selection.contains(&row.id);
        let hovered = hover == Some(row.id.as_str());
        let focused = focus == Some(row.id.as_str());
        let fill = mark_fill(spec, row, &fill_ctx, &series, selected, hovered)?;
        elements.push(Element::Rect {
            x,
            y,
            width,
            height,
            fill: ctx.fill.then(|| translucent_fill(fill)),
            stroke: ctx.stroke.then_some(fill),
            stroke_width: if ctx.stroke { BAR_STROKE_WIDTH } else { 0.0 },
        });
        marks.push(MarkGeometry {
            mark: Mark::Rect,
            rows: vec![row.id.clone()],
            series,
            geometry: Geometry::Rect {
                x,
                y,
                width,
                height,
            },
            selected,
            hovered,
            focused,
        });
    }
    Ok(())
}

fn render_rule(
    ctx: &RenderCtx<'_>,
    elements: &mut Vec<Element>,
    marks: &mut Vec<MarkGeometry>,
) -> Result<(), SceneError> {
    let spec = ctx.spec;
    let rows = ctx.rows;
    let x_scale = ctx.x_scale;
    let y_scale = ctx.y_scale;
    let style = ctx.style;
    let overrides = ctx.overrides;
    let selection = ctx.selection;
    let hover = ctx.hover;
    let focus = ctx.focus;
    let horizontal = matches!(
        y_scale,
        BuiltScale::Linear(_) | BuiltScale::Log(_) | BuiltScale::Time(_)
    ) && matches!(x_scale, BuiltScale::Band(_) | BuiltScale::Point(_));
    let color_field = color_field_and_continuity(spec).map(|(field, _)| field);
    let fill_ctx = FillCtx {
        color_scale: ctx.color_scale,
        color_field: color_field.as_deref(),
        style,
        overrides,
        focus: ctx.focus,
    };
    for row in rows {
        let series = series_label(spec.series.as_ref(), row)?;
        let points = if horizontal {
            let y_datum = field_required(
                row,
                &spec.encoding.y.field,
                &encoding_path("y").field("field"),
            )?;
            let y = y_scale.position(
                y_datum,
                &spec.encoding.y.field,
                &encoding_path("y").field("field"),
            )?;
            vec![(ctx.plot.left, y), (ctx.plot.right, y)]
        } else {
            let x_datum = field_required(
                row,
                &spec.encoding.x.field,
                &encoding_path("x").field("field"),
            )?;
            let x = x_scale.position(
                x_datum,
                &spec.encoding.x.field,
                &encoding_path("x").field("field"),
            )?;
            vec![(x, ctx.plot.top), (x, ctx.plot.bottom)]
        };
        let selected = selection.contains(&row.id);
        let hovered = hover == Some(row.id.as_str());
        let focused = focus == Some(row.id.as_str());
        let fill = mark_fill(spec, row, &fill_ctx, &series, selected, hovered)?;
        if ctx.stroke {
            elements.push(Element::Polyline {
                points: points.clone(),
                stroke: fill,
                stroke_width: style.stroke_width,
            });
        }
        marks.push(MarkGeometry {
            mark: Mark::Rule,
            rows: vec![row.id.clone()],
            series,
            geometry: Geometry::Polyline { points },
            selected,
            hovered,
            focused,
        });
    }
    Ok(())
}

fn render_text(
    ctx: &RenderCtx<'_>,
    elements: &mut Vec<Element>,
    marks: &mut Vec<MarkGeometry>,
) -> Result<(), SceneError> {
    let spec = ctx.spec;
    let rows = ctx.rows;
    let x_scale = ctx.x_scale;
    let y_scale = ctx.y_scale;
    let style = ctx.style;
    let overrides = ctx.overrides;
    let selection = ctx.selection;
    let hover = ctx.hover;
    let focus = ctx.focus;
    let text_field = spec
        .encoding
        .text
        .as_ref()
        .map(|channel| channel.field.as_str())
        .unwrap_or(spec.encoding.y.field.as_str());
    let color_field = color_field_and_continuity(spec).map(|(field, _)| field);
    let fill_ctx = FillCtx {
        color_scale: ctx.color_scale,
        color_field: color_field.as_deref(),
        style,
        overrides,
        focus: ctx.focus,
    };
    if !ctx.fill {
        return Ok(());
    }
    for row in rows {
        let series = series_label(spec.series.as_ref(), row)?;
        let mut x = x_scale.position(
            field_required(
                row,
                &spec.encoding.x.field,
                &encoding_path("x").field("field"),
            )?,
            &spec.encoding.x.field,
            &encoding_path("x").field("field"),
        )?;
        let mut y = y_scale.position(
            field_required(
                row,
                &spec.encoding.y.field,
                &encoding_path("y").field("field"),
            )?,
            &spec.encoding.y.field,
            &encoding_path("y").field("field"),
        )?;
        if let Some((axis, slot, count)) = dodge_entry(ctx.dodge, &row.id) {
            match axis {
                LayoutAxis::X => x += dodge_offset(x_scale, slot, count),
                LayoutAxis::Y => y += dodge_offset(y_scale, slot, count),
            }
        }
        let label = field_required(row, text_field, &encoding_path("text").field("field"))?.label();
        let selected = selection.contains(&row.id);
        let hovered = hover == Some(row.id.as_str());
        let focused = focus == Some(row.id.as_str());
        let fill = mark_fill(spec, row, &fill_ctx, &series, selected, hovered)?;
        elements.push(Element::Text {
            x,
            y,
            text: label,
            anchor: TextAnchor::Middle,
            size: style.font_size,
            fill,
        });
        marks.push(MarkGeometry {
            mark: Mark::Text,
            rows: vec![row.id.clone()],
            series,
            geometry: Geometry::Text { x, y },
            selected,
            hovered,
            focused,
        });
    }
    Ok(())
}

fn polar_frame(plot: Plot) -> (f64, f64, f64) {
    let cx = (plot.left + plot.right) / 2.0;
    let cy = (plot.top + plot.bottom) / 2.0;
    let radius = ((plot.right - plot.left).min(plot.bottom - plot.top) / 2.0).max(0.0);
    (cx, cy, radius)
}

fn polar_angle(fraction: f64) -> f64 {
    -std::f64::consts::FRAC_PI_2 + fraction * std::f64::consts::TAU
}

fn wedge_points(
    cx: f64,
    cy: f64,
    r_inner: f64,
    r_outer: f64,
    angle_start: f64,
    angle_end: f64,
) -> Vec<(f64, f64)> {
    let span = (angle_end - angle_start).abs();
    if span <= 0.0 {
        return Vec::new();
    }
    let steps = ((span / std::f64::consts::TAU) * 96.0).ceil().max(2.0) as usize;
    let mut points = Vec::with_capacity((steps + 1) * 2 + 1);
    for index in 0..=steps {
        let fraction = index as f64 / steps as f64;
        let angle = angle_start + (angle_end - angle_start) * fraction;
        points.push((cx + angle.cos() * r_outer, cy + angle.sin() * r_outer));
    }
    if r_inner > 0.0 {
        for index in (0..=steps).rev() {
            let fraction = index as f64 / steps as f64;
            let angle = angle_start + (angle_end - angle_start) * fraction;
            points.push((cx + angle.cos() * r_inner, cy + angle.sin() * r_inner));
        }
    } else {
        points.push((cx, cy));
    }
    points
}

struct FillCtx<'a> {
    color_scale: Option<&'a ColorScale>,
    color_field: Option<&'a str>,
    style: &'a Style,
    overrides: &'a BTreeMap<String, Color>,
    focus: Option<&'a str>,
}

fn mark_fill(
    spec: &Spec,
    row: &DataRow,
    fill_ctx: &FillCtx<'_>,
    series: &Option<String>,
    selected: bool,
    hovered: bool,
) -> Result<Color, SceneError> {
    let base_fill = match (fill_ctx.color_scale, fill_ctx.color_field) {
        (Some(scale), Some(field)) => {
            let path = if spec.encoding.color.is_some() {
                encoding_path("color").field("field")
            } else {
                Path::new().field("series").field("field")
            };
            scale.color_for(field_required(row, field, &path)?, &path)?
        }
        _ => first_color(fill_ctx.style)?,
    };
    let fill = series
        .as_deref()
        .and_then(|series| fill_ctx.overrides.get(series))
        .copied()
        .unwrap_or(base_fill);
    let focused = fill_ctx.focus == Some(row.id.as_str());
    Ok(highlight(fill_ctx.style, fill, selected, hovered, focused))
}

fn render_polar_bar(
    ctx: &RenderCtx<'_>,
    elements: &mut Vec<Element>,
    marks: &mut Vec<MarkGeometry>,
) -> Result<(), SceneError> {
    let spec = ctx.spec;
    let rows = ctx.rows;
    let x_scale = ctx.x_scale;
    let y_scale = ctx.y_scale;
    let style = ctx.style;
    let overrides = ctx.overrides;
    let stack = ctx.stack;
    let selection = ctx.selection;
    let hover = ctx.hover;
    let focus = ctx.focus;
    let (cx, cy, radius) = polar_frame(ctx.plot);
    let map_y = |value: f64| -> Result<f64, SceneError> {
        y_scale.continuous_map(value).ok_or_else(|| {
            render_error(
                encoding_path("y").field("scale"),
                "polar requires a continuous y scale",
            )
        })
    };
    let color_scale = ctx.color_scale;
    let color_field = color_field_and_continuity(spec).map(|(field, _)| field);
    let fill_ctx = FillCtx {
        color_scale,
        color_field: color_field.as_deref(),
        style,
        overrides,
        focus: ctx.focus,
    };
    let continuous_x_width = if spec.encoding.x.scale != ScaleType::Band {
        Some(continuous_bar_width(
            rows,
            &spec.encoding.x.field,
            x_scale,
            &encoding_path("x").field("field"),
            1.0,
        )?)
    } else {
        None
    };
    let unit_extent = spec
        .axis_layout
        .as_ref()
        .is_some_and(|layout| layout.unit_extent);
    let unit_stack_max: Option<BTreeMap<String, f64>> = if unit_extent && stack.is_some() {
        let mut maxes = BTreeMap::new();
        if let Some(segments) = stack {
            for row in rows {
                let x_datum = field_required(
                    row,
                    &spec.encoding.x.field,
                    &encoding_path("x").field("field"),
                )?;
                if let Some((_, top)) = segments.get(&row.id) {
                    let entry = maxes.entry(x_datum.label()).or_insert(0.0_f64);
                    if *top > *entry {
                        *entry = *top;
                    }
                }
            }
        }
        Some(maxes)
    } else {
        None
    };
    for row in rows {
        let series = series_label(spec.series.as_ref(), row)?;
        let x_datum = field_required(
            row,
            &spec.encoding.x.field,
            &encoding_path("x").field("field"),
        )?;
        let (a, b) = if let Some(width) = continuous_x_width {
            let center = x_scale.position(
                x_datum,
                &spec.encoding.x.field,
                &encoding_path("x").field("field"),
            )?;
            (center - width / 2.0, center + width / 2.0)
        } else {
            x_scale.band_edges(
                x_datum,
                &spec.encoding.x.field,
                &encoding_path("x").field("field"),
            )?
        };
        let (angle_start, angle_end) = (polar_angle(a.min(b)), polar_angle(a.max(b)));
        let (base, top) = match stack.and_then(|segments| segments.get(&row.id).copied()) {
            Some(segment) => segment,
            None => {
                let value = field_required(
                    row,
                    &spec.encoding.y.field,
                    &encoding_path("y").field("field"),
                )?
                .as_number()
                .ok_or_else(|| {
                    render_error(
                        encoding_path("y").field("field"),
                        format!(
                            "linear scale requires numeric values in field {:?}",
                            spec.encoding.y.field
                        ),
                    )
                })?;
                (0.0, value)
            }
        };
        let hole = style.donut_hole.clamp(0.0, 1.0);
        let (r0, r1) = if unit_extent {
            if let (Some(maxes), Some((base, top))) = (
                &unit_stack_max,
                stack.and_then(|segments| segments.get(&row.id)),
            ) {
                let max = maxes.get(&x_datum.label()).copied().unwrap_or(0.0);
                let norm = |value: f64| if max > 0.0 { value / max } else { 0.0 };
                (
                    (hole + norm(*base) * (1.0 - hole)) * radius,
                    (hole + norm(*top) * (1.0 - hole)) * radius,
                )
            } else {
                (hole * radius, radius)
            }
        } else {
            (
                (hole + map_y(base)? * (1.0 - hole)) * radius,
                (hole + map_y(top)? * (1.0 - hole)) * radius,
            )
        };
        let (r_inner, r_outer) = if r0 <= r1 { (r0, r1) } else { (r1, r0) };
        let selected = selection.contains(&row.id);
        let hovered = hover == Some(row.id.as_str());
        let focused = focus == Some(row.id.as_str());
        let fill = mark_fill(spec, row, &fill_ctx, &series, selected, hovered)?;
        let points = wedge_points(cx, cy, r_inner, r_outer, angle_start, angle_end);
        if points.len() >= 3 {
            if ctx.fill {
                elements.push(Element::Polygon {
                    points: points.clone(),
                    fill: translucent_fill(fill),
                });
            }
            if ctx.stroke {
                let mut outline = points;
                if let Some(first) = outline.first().copied() {
                    outline.push(first);
                }
                elements.push(Element::Polyline {
                    points: outline,
                    stroke: fill,
                    stroke_width: BAR_STROKE_WIDTH,
                });
            }
        }
        marks.push(MarkGeometry {
            mark: Mark::Bar,
            rows: vec![row.id.clone()],
            series,
            geometry: Geometry::Wedge {
                cx,
                cy,
                r_inner,
                r_outer,
                angle_start,
                angle_end,
            },
            selected,
            hovered,
            focused,
        });
    }
    Ok(())
}

fn render_polar_point(
    ctx: &RenderCtx<'_>,
    elements: &mut Vec<Element>,
    marks: &mut Vec<MarkGeometry>,
) -> Result<(), SceneError> {
    let spec = ctx.spec;
    let rows = ctx.rows;
    if !ctx.fill {
        return Ok(());
    }
    let x_scale = ctx.x_scale;
    let y_scale = ctx.y_scale;
    let style = ctx.style;
    let overrides = ctx.overrides;
    let selection = ctx.selection;
    let hover = ctx.hover;
    let focus = ctx.focus;
    let (cx, cy, radius) = polar_frame(ctx.plot);
    let color_scale = ctx.color_scale;
    let color_field = color_field_and_continuity(spec).map(|(field, _)| field);
    let fill_ctx = FillCtx {
        color_scale,
        color_field: color_field.as_deref(),
        style,
        overrides,
        focus: ctx.focus,
    };
    let size_scale = match &spec.encoding.size {
        Some(size) => {
            let path = encoding_path("size").field("field");
            let mut min = f64::INFINITY;
            let mut max = f64::NEG_INFINITY;
            let mut seen = false;
            for row in rows {
                let value = field_required(row, &size.field, &path)?
                    .as_number()
                    .ok_or_else(|| {
                        render_error(
                            path.clone(),
                            format!("size requires numeric values in field {:?}", size.field),
                        )
                    })?;
                seen = true;
                min = min.min(value);
                max = max.max(value);
            }
            if !seen {
                min = 0.0;
                max = 0.0;
            }
            Some(LinearScale::new(
                min,
                max,
                style.size_range.0,
                style.size_range.1,
            ))
        }
        None => None,
    };
    for row in rows {
        let series = series_label(spec.series.as_ref(), row)?;
        let x_fraction = x_scale.position(
            field_required(
                row,
                &spec.encoding.x.field,
                &encoding_path("x").field("field"),
            )?,
            &spec.encoding.x.field,
            &encoding_path("x").field("field"),
        )?;
        let y_fraction = y_scale.position(
            field_required(
                row,
                &spec.encoding.y.field,
                &encoding_path("y").field("field"),
            )?,
            &spec.encoding.y.field,
            &encoding_path("y").field("field"),
        )?;
        let angle = polar_angle(x_fraction);
        let r = y_fraction * radius;
        let x = cx + angle.cos() * r;
        let y = cy + angle.sin() * r;
        let point_radius = match (&size_scale, &spec.encoding.size) {
            (Some(scale), Some(size)) => {
                let path = encoding_path("size").field("field");
                scale.map(
                    field_required(row, &size.field, &path)?
                        .as_number()
                        .unwrap_or(0.0),
                )
            }
            _ => style.point_radius,
        };
        let selected = selection.contains(&row.id);
        let hovered = hover == Some(row.id.as_str());
        let focused = focus == Some(row.id.as_str());
        let fill = mark_fill(spec, row, &fill_ctx, &series, selected, hovered)?;
        let shape = shape_of_row(spec, row, ctx.shapes)?;
        push_point_shape(
            elements,
            marks,
            PointVisual {
                shape,
                x,
                y,
                r: point_radius,
                fill,
            },
            PointMeta {
                row_id: row.id.clone(),
                series,
                selected,
                hovered,
                focused,
            },
        );
    }
    Ok(())
}

fn render_polar_path(
    ctx: &RenderCtx<'_>,
    elements: &mut Vec<Element>,
    marks: &mut Vec<MarkGeometry>,
) -> Result<(), SceneError> {
    let spec = ctx.spec;
    let rows = ctx.rows;
    let x_scale = ctx.x_scale;
    let y_scale = ctx.y_scale;
    let style = ctx.style;
    let overrides = ctx.overrides;
    let stack = ctx.stack;
    let selection = ctx.selection;
    let hover = ctx.hover;
    let focus = ctx.focus;
    let (cx, cy, radius) = polar_frame(ctx.plot);
    let map_y = |value: f64| -> Result<f64, SceneError> {
        y_scale.continuous_map(value).ok_or_else(|| {
            render_error(
                encoding_path("y").field("scale"),
                "polar requires a continuous y scale",
            )
        })
    };
    let series_field = spec.series.as_ref().map(|series| series.field.clone());
    let color_scale = ctx.color_scale;
    let mut groups: Vec<(Option<Datum>, Vec<&DataRow>)> = Vec::new();
    match &series_field {
        Some(field) => {
            let path = Path::new().field("series").field("field");
            for row in rows {
                let datum = field_required(row, field, &path)?.clone();
                if let Some((_, members)) = groups
                    .iter_mut()
                    .find(|(key, _)| key.as_ref() == Some(&datum))
                {
                    members.push(row);
                } else {
                    groups.push((Some(datum), vec![row]));
                }
            }
        }
        None => groups.push((None, rows.iter().collect())),
    }
    for (series_datum, members) in groups {
        let series = series_datum.as_ref().map(Datum::label);
        let base_fill = match (color_scale, &series_datum) {
            (Some(scale), Some(datum)) => {
                let path = if spec.encoding.color.is_some() {
                    encoding_path("color").field("field")
                } else {
                    Path::new().field("series").field("field")
                };
                scale.color_for(datum, &path)?
            }
            _ => first_color(style)?,
        };
        let fill = series
            .as_deref()
            .and_then(|series| overrides.get(series))
            .copied()
            .unwrap_or(base_fill);
        let selected = members.iter().any(|row| selection.contains(&row.id));
        let hovered = hover.is_some_and(|hover| members.iter().any(|row| row.id == hover));
        let focused = focus.is_some_and(|focus| members.iter().any(|row| row.id == focus));
        let fill = highlight(style, fill, selected, hovered, focused);
        let mut points = Vec::with_capacity(members.len());
        let mut row_ids = Vec::with_capacity(members.len());
        for row in &members {
            let x_fraction = x_scale.position(
                field_required(
                    row,
                    &spec.encoding.x.field,
                    &encoding_path("x").field("field"),
                )?,
                &spec.encoding.x.field,
                &encoding_path("x").field("field"),
            )?;
            let raw_value = field_required(
                row,
                &spec.encoding.y.field,
                &encoding_path("y").field("field"),
            )?
            .as_number()
            .ok_or_else(|| {
                render_error(
                    encoding_path("y").field("field"),
                    format!(
                        "linear scale requires numeric values in field {:?}",
                        spec.encoding.y.field
                    ),
                )
            })?;
            let y_value = match stack.and_then(|segments| segments.get(&row.id)) {
                Some((_, top)) => *top,
                None => raw_value,
            };
            let angle = polar_angle(x_fraction);
            let r = map_y(y_value)? * radius;
            points.push((cx + angle.cos() * r, cy + angle.sin() * r));
            row_ids.push(row.id.clone());
        }
        if points.is_empty() {
            continue;
        }
        let mut stroke_points = if spec.line.smooth {
            catmull_rom_smooth(&points, spec.line.closed, 8).unwrap_or_else(|_| points.clone())
        } else {
            points.clone()
        };
        if spec.line.closed
            && stroke_points.first() != stroke_points.last()
            && let Some(first) = stroke_points.first().copied()
        {
            stroke_points.push(first);
        }
        if ctx.fill {
            let polygon = if let Some(segments) = stack {
                let mut top_points = Vec::with_capacity(members.len());
                let mut base_points = Vec::with_capacity(members.len());
                for (row, (x, _)) in members.iter().zip(points.iter()) {
                    let (base, top) = segments.get(&row.id).copied().ok_or_else(|| {
                        render_error(
                            Path::new().field("state").field("stack"),
                            format!("missing stack segment for row {:?}", row.id),
                        )
                    })?;
                    let angle = polar_angle(x_scale.position(
                        field_required(
                            row,
                            &spec.encoding.x.field,
                            &encoding_path("x").field("field"),
                        )?,
                        &spec.encoding.x.field,
                        &encoding_path("x").field("field"),
                    )?);
                    top_points.push((
                        cx + angle.cos() * map_y(top)? * radius,
                        cy + angle.sin() * map_y(top)? * radius,
                    ));
                    base_points.push((
                        cx + angle.cos() * map_y(base)? * radius,
                        cy + angle.sin() * map_y(base)? * radius,
                    ));
                    let _ = x;
                }
                let mut polygon = top_points;
                polygon.extend(base_points.iter().rev().copied());
                polygon
            } else if spec.line.closed {
                let mut polygon = stroke_points.clone();
                if polygon.len() > 1 && polygon.first() == polygon.last() {
                    polygon.pop();
                }
                polygon
            } else {
                stroke_points.clone()
            };
            elements.push(Element::Polygon {
                points: polygon.clone(),
                fill: translucent_fill(fill),
            });
            if ctx.stroke {
                elements.push(Element::Polyline {
                    points: stroke_points,
                    stroke: fill,
                    stroke_width: style.stroke_width,
                });
            }
            marks.push(MarkGeometry {
                mark: Mark::Line,
                rows: row_ids,
                series,
                geometry: Geometry::Polygon { points: polygon },
                selected,
                hovered,
                focused,
            });
        } else if ctx.stroke {
            elements.push(Element::Polyline {
                points: stroke_points.clone(),
                stroke: fill,
                stroke_width: style.stroke_width,
            });
            marks.push(MarkGeometry {
                mark: Mark::Line,
                rows: row_ids,
                series,
                geometry: Geometry::Polyline {
                    points: stroke_points,
                },
                selected,
                hovered,
                focused,
            });
        }
    }
    Ok(())
}

fn scale_info(channel: &str, scale: &BuiltScale) -> ScaleInfo {
    ScaleInfo {
        channel: channel.to_string(),
        scale: scale.scale_type(),
        domain: scale.domain(),
        range: Some(scale.range()),
        ticks: scale.tick_infos(),
    }
}

fn color_domain(field: &str, rows: &[DataRow]) -> Vec<String> {
    unique_datums(rows.iter().filter_map(|row| row.get(field)))
        .iter()
        .map(Datum::label)
        .collect()
}

struct StackDefault {
    mode: StackMode,
    path: Option<Path>,
}

fn stack_default(spec: &Spec) -> Result<StackDefault, SceneError> {
    let mut found: Option<(LayoutAxis, usize)> = None;
    for (index, transform) in spec.transforms.iter().enumerate() {
        if let Transform::Stack { axis } = transform {
            if let Some((_, previous)) = found {
                return Err(render_error(
                    Path::new().field("transforms").index(index),
                    format!(
                        "only one stack transform is supported (the first is at transforms[{previous}])"
                    ),
                ));
            }
            found = Some((*axis, index));
        }
    }
    Ok(match found {
        Some((LayoutAxis::X, index)) => StackDefault {
            mode: StackMode::X,
            path: Some(Path::new().field("transforms").index(index)),
        },
        Some((LayoutAxis::Y, index)) => StackDefault {
            mode: StackMode::Y,
            path: Some(Path::new().field("transforms").index(index)),
        },
        None => StackDefault {
            mode: StackMode::Off,
            path: None,
        },
    })
}

fn category_domain(scale: &BuiltScale) -> Option<&[Datum]> {
    match scale {
        BuiltScale::Band(band) => Some(&band.domain),
        BuiltScale::Point(point) => Some(&point.domain),
        _ => None,
    }
}

fn compute_stack(
    spec: &Spec,
    rows: &[DataRow],
    category_scale: &BuiltScale,
    vertical: bool,
    series_labels: &[String],
) -> Result<(StackSegments, f64, f64), SceneError> {
    let (category_channel, value_channel) = if vertical { ("x", "y") } else { ("y", "x") };
    let category_field = if vertical {
        &spec.encoding.x.field
    } else {
        &spec.encoding.y.field
    };
    let value_field = if vertical {
        &spec.encoding.y.field
    } else {
        &spec.encoding.x.field
    };
    let category_path = encoding_path(category_channel).field("field");
    let value_path = encoding_path(value_channel).field("field");
    let series_field = spec.series.as_ref().map(|series| series.field.as_str());
    let series_path = Path::new().field("series").field("field");
    let categories: Vec<Datum> = match category_domain(category_scale) {
        Some(domain) => domain.to_vec(),
        None => {
            let mut seen: Vec<Datum> = Vec::new();
            for row in rows {
                let datum = field_required(row, category_field, &category_path)?.clone();
                if !seen.contains(&datum) {
                    seen.push(datum);
                }
            }
            seen
        }
    };
    let keys: Vec<Option<&str>> = if series_field.is_some() {
        series_labels
            .iter()
            .map(|label| Some(label.as_str()))
            .collect()
    } else {
        vec![None]
    };

    let mut segments: StackSegments = BTreeMap::new();
    let mut min = f64::INFINITY;
    let mut max = f64::NEG_INFINITY;
    let mut any = false;
    for category in &categories {
        let mut positive = 0.0;
        let mut negative = 0.0;
        for key in &keys {
            for row in rows {
                let row_category = field_required(row, category_field, &category_path)?;
                if row_category != category {
                    continue;
                }
                if let Some(field) = series_field {
                    let label = field_required(row, field, &series_path)?.label();
                    if Some(label.as_str()) != *key {
                        continue;
                    }
                }
                let value = field_required(row, value_field, &value_path)?
                    .as_number()
                    .ok_or_else(|| {
                        render_error(
                            value_path.clone(),
                            format!(
                                "stacked marks require numeric values in field {value_field:?}"
                            ),
                        )
                    })?;
                let (base, top) = if value >= 0.0 {
                    let base = positive;
                    let top = positive + value;
                    positive = top;
                    (base, top)
                } else {
                    let base = negative;
                    let top = negative + value;
                    negative = top;
                    (base, top)
                };
                segments.insert(row.id.clone(), (base, top));
                min = min.min(base).min(top);
                max = max.max(base).max(top);
                any = true;
            }
        }
    }
    if !any {
        min = 0.0;
        max = 0.0;
    }
    Ok((segments, min, max))
}

fn check_mark_compat(mark: Mark, spec: &Spec, path: Path) -> Result<(), SceneError> {
    match mark {
        Mark::Bar => {
            let vertical = matches!(
                spec.encoding.y.scale,
                ScaleType::Linear | ScaleType::Sqrt
            );
            let horizontal = matches!(spec.encoding.x.scale, ScaleType::Linear | ScaleType::Sqrt)
                && spec.encoding.y.scale == ScaleType::Band;
            if !vertical && !horizontal {
                return Err(render_error(
                    path,
                    "bar needs one band position scale and one linear position scale",
                ));
            }
            Ok(())
        }
        Mark::Line => {
            if !matches!(
                spec.encoding.y.scale,
                ScaleType::Linear | ScaleType::Log | ScaleType::Sqrt | ScaleType::Time
            ) {
                return Err(render_error(
                    encoding_path("y").field("scale"),
                    "line requires a linear, log, sqrt or time y scale",
                ));
            }
            if spec.line.fill && spec.encoding.y.scale != ScaleType::Linear {
                return Err(render_error(
                    encoding_path("y").field("scale"),
                    "line fill requires a linear y scale",
                ));
            }
            check_series_color(spec)
        }
        Mark::Rect => {
            if spec.encoding.x.scale != ScaleType::Band || spec.encoding.y.scale != ScaleType::Band
            {
                return Err(render_error(
                    path,
                    "rect requires band scales on both x and y",
                ));
            }
            Ok(())
        }
        Mark::Rule => {
            let horizontal =
                matches!(
                    spec.encoding.y.scale,
                    ScaleType::Linear | ScaleType::Log | ScaleType::Sqrt | ScaleType::Time
                ) && matches!(spec.encoding.x.scale, ScaleType::Band | ScaleType::Point);
            let vertical = matches!(
                spec.encoding.x.scale,
                ScaleType::Linear | ScaleType::Log | ScaleType::Sqrt | ScaleType::Time
            ) && matches!(spec.encoding.y.scale, ScaleType::Band | ScaleType::Point);
            if !horizontal && !vertical {
                return Err(render_error(
                    path,
                    "rule requires one band or point axis and one linear, log or time value axis",
                ));
            }
            Ok(())
        }
        Mark::Text => Ok(()),
        Mark::Point => Ok(()),
    }
}

fn check_series_color(spec: &Spec) -> Result<(), SceneError> {
    if let Some(color) = &spec.encoding.color {
        let matches_series = spec
            .series
            .as_ref()
            .is_some_and(|series| series.field == color.field);
        if !matches_series {
            return Err(render_error(
                encoding_path("color").field("field"),
                "line/area colour must use the declared series field",
            ));
        }
    }
    Ok(())
}

fn mark_compatible(mark: Mark, coordinate: Coordinate, spec: &Spec) -> bool {
    let x = spec.encoding.x.scale;
    let y = spec.encoding.y.scale;
    match coordinate {
        Coordinate::Cartesian => match mark {
            Mark::Bar => {
                matches!(y, ScaleType::Linear | ScaleType::Sqrt)
                    || (matches!(x, ScaleType::Linear | ScaleType::Sqrt)
                        && y == ScaleType::Band)
            }
            Mark::Line => matches!(
                y,
                ScaleType::Linear | ScaleType::Log | ScaleType::Sqrt | ScaleType::Time
            ),
            Mark::Rect => x == ScaleType::Band && y == ScaleType::Band,
            Mark::Rule => {
                (matches!(
                    y,
                    ScaleType::Linear | ScaleType::Log | ScaleType::Sqrt | ScaleType::Time
                ) && matches!(x, ScaleType::Band | ScaleType::Point))
                    || (matches!(
                        x,
                        ScaleType::Linear | ScaleType::Log | ScaleType::Sqrt | ScaleType::Time
                    ) && matches!(y, ScaleType::Band | ScaleType::Point))
            }
            Mark::Point | Mark::Text => true,
        },
        Coordinate::Polar => match mark {
            Mark::Bar => matches!(y, ScaleType::Linear | ScaleType::Sqrt),
            Mark::Line | Mark::Point => true,
            Mark::Rect | Mark::Rule | Mark::Text => false,
        },
    }
}

fn choose_mark(requested: Mark, coordinate: Coordinate, spec: &Spec) -> Mark {
    if mark_compatible(requested, coordinate, spec) {
        return requested;
    }
    let candidates: &[Mark] = match coordinate {
        Coordinate::Polar => match requested {
            Mark::Rule => &[Mark::Line, Mark::Bar, Mark::Point],
            Mark::Text => &[Mark::Point, Mark::Line, Mark::Bar],
            _ => &[Mark::Bar, Mark::Line, Mark::Point],
        },
        Coordinate::Cartesian => match requested {
            Mark::Bar => &[Mark::Line, Mark::Point, Mark::Bar],
            Mark::Rect => &[Mark::Bar, Mark::Line, Mark::Point],
            Mark::Rule => &[Mark::Line, Mark::Point, Mark::Rule, Mark::Bar],
            Mark::Text => &[Mark::Point, Mark::Bar, Mark::Line],
            _ => &[Mark::Bar, Mark::Line, Mark::Point],
        },
    };
    candidates
        .iter()
        .copied()
        .find(|mark| mark_compatible(*mark, coordinate, spec))
        .unwrap_or(Mark::Point)
}

fn build_scene_with_impl(
    spec: &Spec,
    data: &Data,
    state: &ReaderState,
    view: &View,
    style: &Style,
) -> Result<Scene, SceneError> {
    let mut declared = spec.clone();
    declared.data = data.clone();
    validate(&declared).map_err(SceneError::Invalid)?;
    let mut effective = declared;

    if let Some(coordinate) = state.coordinate {
        effective.coordinate = coordinate;
    }
    if effective
        .axis_layout
        .as_ref()
        .is_some_and(|layout| layout.flip)
    {
        std::mem::swap(&mut effective.encoding.x, &mut effective.encoding.y);
        for transform in &mut effective.transforms {
            match transform {
                Transform::Stack { axis } | Transform::Dodge { axis } => {
                    *axis = match *axis {
                        LayoutAxis::X => LayoutAxis::Y,
                        LayoutAxis::Y => LayoutAxis::X,
                    };
                }
                _ => {}
            }
        }
    }
    let presentation_override = state.coordinate.is_some() || state.mark.is_some();
    let requested_mark = state.mark.unwrap_or(spec.mark);
    if presentation_override {
        effective.mark = choose_mark(requested_mark, effective.coordinate, &effective);
        if effective.mark != Mark::Point {
            effective.encoding.shape = None;
            effective.encoding.size = None;
        }
        if effective.mark != Mark::Text {
            effective.encoding.text = None;
        }
        if effective.mark == Mark::Line && effective.encoding.y.scale != ScaleType::Linear {
            effective.line.fill = false;
        }
        let unit_extent_allowed =
            effective.coordinate == Coordinate::Polar && effective.mark == Mark::Bar;
        if let Some(layout) = effective.axis_layout.as_mut()
            && layout.unit_extent
            && !unit_extent_allowed
        {
            layout.unit_extent = false;
        }
    } else {
        effective.mark = requested_mark;
    }

    let default_stack = stack_default(&effective)?;
    let stack_override = state.stack.is_some();
    let requested_stack = state.stack.unwrap_or(default_stack.mode);
    let stack_ok = match (effective.mark, requested_stack) {
        (Mark::Bar, stack) => {
            let vertical = effective.encoding.x.scale == ScaleType::Band
                || effective.encoding.y.scale != ScaleType::Band;
            let expected = if vertical { StackMode::Y } else { StackMode::X };
            stack != StackMode::Off && stack == expected
        }
        (Mark::Line, StackMode::Y) => true,
        (_, StackMode::Off) => true,
        _ => false,
    };
    let stack_mode = if stack_override && !stack_ok {
        StackMode::Off
    } else {
        requested_stack
    };
    let stack_path = if stack_override {
        Path::new().field("state").field("stack")
    } else {
        default_stack
            .path
            .clone()
            .unwrap_or_else(|| Path::new().field("state").field("stack"))
    };
    if let Some(brush) = state.brush {
        if effective.interaction.brush != Some(brush.axis) {
            return Err(render_error(
                Path::new().field("state").field("brush"),
                "brush is not offered on this axis by the interaction",
            ));
        }
        if !brush.min.is_finite() || !brush.max.is_finite() || brush.min > brush.max {
            return Err(render_error(
                Path::new().field("state").field("brush"),
                "brush range must be finite with min <= max",
            ));
        }
    }
    let retained_state = state.retain_rows(data);
    let selection_set: BTreeSet<String> = retained_state.selection.iter().cloned().collect();
    let hover_row = retained_state.hover.clone();
    let focus_row = retained_state.focus.clone();
    let evaluated = evaluate(&effective)?;
    let all_rows = evaluated.rows;

    let series_field = effective.series.as_ref().map(|series| series.field.clone());
    let mut series_labels: Vec<String> = Vec::new();
    if let Some(field) = &series_field {
        let path = Path::new().field("series").field("field");
        for row in &all_rows {
            let label = field_required(row, field, &path)?.label();
            if !series_labels.contains(&label) {
                series_labels.push(label);
            }
        }
    }
    let color_category_field = match &effective.encoding.color {
        Some(channel) if matches!(channel.scale, ScaleType::Band | ScaleType::Point) => {
            Some(channel.field.clone())
        }
        _ => None,
    };
    let mut color_category_labels: Vec<String> = Vec::new();
    if series_field.is_none()
        && let Some(field) = &color_category_field
    {
        let path = encoding_path("color").field("field");
        for row in &all_rows {
            let label = field_required(row, field, &path)?.label();
            if !color_category_labels.contains(&label) {
                color_category_labels.push(label);
            }
        }
    }
    let legend_labels: Vec<String> = if series_field.is_some() {
        series_labels.clone()
    } else {
        color_category_labels
    };

    if !state.hidden_series.is_empty() && legend_labels.is_empty() {
        return Err(render_error(
            Path::new().field("state").field("hidden_series").index(0),
            "hidden series requires a declared series field",
        ));
    }
    let mut seen_hidden: BTreeSet<&str> = BTreeSet::new();
    for (index, label) in state.hidden_series.iter().enumerate() {
        let path = Path::new()
            .field("state")
            .field("hidden_series")
            .index(index);
        if !legend_labels.contains(label) {
            return Err(render_error(path, format!("unknown series {label:?}")));
        }
        if !seen_hidden.insert(label.as_str()) {
            return Err(render_error(
                path,
                format!("series {label:?} is listed more than once"),
            ));
        }
    }
    let hidden_series: BTreeSet<&str> = state.hidden_series.iter().map(String::as_str).collect();

    if !state.overrides.is_empty() && series_field.is_none() {
        return Err(render_error(
            Path::new().field("state").field("overrides").index(0),
            "series overrides require a declared series field",
        ));
    }
    let mut color_overrides: BTreeMap<String, Color> = BTreeMap::new();
    let mut mark_overrides: BTreeMap<String, Mark> = BTreeMap::new();
    let mut seen_overrides: BTreeSet<&str> = BTreeSet::new();
    for (index, series_override) in state.overrides.iter().enumerate() {
        let path = Path::new().field("state").field("overrides").index(index);
        if !series_labels.contains(&series_override.series) {
            return Err(render_error(
                path.clone().field("series"),
                format!("unknown series {:?}", series_override.series),
            ));
        }
        if !seen_overrides.insert(series_override.series.as_str()) {
            return Err(render_error(
                path.clone().field("series"),
                format!(
                    "series {:?} is overridden more than once",
                    series_override.series
                ),
            ));
        }
        if let Some(color) = series_override.color {
            color_overrides.insert(series_override.series.clone(), color);
        }
        if let Some(mark) = series_override.mark {
            if mark != effective.mark {
                if stack_mode != StackMode::Off {
                    return Err(render_error(
                        path.clone().field("mark"),
                        "per-series mark overrides cannot be combined with stacking",
                    ));
                }
                if effective.coordinate != Coordinate::Cartesian {
                    return Err(render_error(
                        path.clone().field("mark"),
                        "per-series mark overrides are only supported in cartesian coordinates",
                    ));
                }
                check_mark_compat(mark, &effective, path.clone().field("mark"))?;
            }
            mark_overrides.insert(series_override.series.clone(), mark);
        }
    }

    let mut visible_rows: Vec<DataRow> = Vec::new();
    for row in &all_rows {
        let label = if series_field.is_some() {
            series_label(effective.series.as_ref(), row)?
        } else {
            color_category_field
                .as_ref()
                .and_then(|field| row.fields.get(field))
                .map(Datum::label)
        };
        let is_hidden = label
            .as_deref()
            .is_some_and(|label| hidden_series.contains(label));
        if !is_hidden {
            visible_rows.push(row.clone());
        }
    }
    let rows_hidden = all_rows.len() - visible_rows.len();

    let dodge_info = dodge_default(&effective)?;
    let dodge_layout = if let Some((axis, dodge_path)) = dodge_info {
        if effective.coordinate != Coordinate::Cartesian {
            return Err(render_error(
                dodge_path,
                "dodge is only supported in cartesian coordinates in this revision",
            ));
        }
        if matches!(effective.mark, Mark::Rect | Mark::Rule)
            || mark_overrides
                .values()
                .any(|mark| matches!(mark, Mark::Rect | Mark::Rule))
        {
            return Err(render_error(
                dodge_path,
                "dodge is not supported for rect or rule marks",
            ));
        }
        if stack_mode != StackMode::Off {
            return Err(render_error(
                dodge_path.clone(),
                "stack and dodge cannot be combined in this revision",
            ));
        }
        let scale_type = match axis {
            LayoutAxis::X => effective.encoding.x.scale,
            LayoutAxis::Y => effective.encoding.y.scale,
        };
        if !matches!(scale_type, ScaleType::Band | ScaleType::Point) {
            return Err(render_error(
                dodge_path.clone().field("axis"),
                "dodge needs a band or point position scale",
            ));
        }
        let visible_labels: Vec<String> = series_labels
            .iter()
            .filter(|label| !hidden_series.contains(label.as_str()))
            .cloned()
            .collect();
        Some(compute_dodge(
            &effective,
            &visible_rows,
            axis,
            &visible_labels,
        )?)
    } else {
        None
    };

    let plot = Plot {
        left: view.margin.left,
        right: view.width - view.margin.right,
        top: view.margin.top,
        bottom: view.height - view.margin.bottom,
    };
    if plot.right <= plot.left || plot.bottom <= plot.top {
        return Err(render_error(
            Path::new().field("view"),
            "view is too small for its margins",
        ));
    }

    style
        .color_scheme
        .validate()
        .map_err(color_scheme_error)?;
    if style.grid_color.is_some() && (!style.grid_width.is_finite() || style.grid_width <= 0.0) {
        return Err(render_error(
            style_error("grid_width"),
            "grid width must be finite and positive when a grid colour is set",
        ));
    }
    if !style.donut_hole.is_finite() || !(0.0..=1.0).contains(&style.donut_hole) {
        return Err(render_error(
            style_error("donut_hole"),
            "donut hole must be between 0 and 1",
        ));
    }
    if effective.encoding.shape.is_some()
        && (effective.mark != Mark::Point
            || mark_overrides.values().any(|mark| *mark != Mark::Point))
    {
        return Err(render_error(
            encoding_path("shape"),
            "shape channel is supported on point marks",
        ));
    }
    if effective.encoding.size.is_some() && effective.mark != Mark::Point {
        return Err(render_error(
            encoding_path("size"),
            "size channel is supported on point marks",
        ));
    }

    let stack_supported = match stack_mode {
        StackMode::Off => false,
        StackMode::X | StackMode::Y => match effective.mark {
            Mark::Bar => {
                let vertical = effective.encoding.x.scale == ScaleType::Band
                    || effective.encoding.y.scale != ScaleType::Band;
                let expected = if vertical { StackMode::Y } else { StackMode::X };
                if stack_mode != expected {
                    return Err(render_error(
                        stack_path.clone(),
                        format!(
                            "stack mode {stack_mode:?} does not match the bar's linear position axis"
                        ),
                    ));
                }
                true
            }
            Mark::Line => {
                if stack_mode != StackMode::Y {
                    return Err(render_error(
                        stack_path.clone(),
                        "stacked lines stack on the y axis",
                    ));
                }
                true
            }
            other => {
                return Err(render_error(
                    stack_path.clone(),
                    format!("stack mode is not supported for {other:?} marks in this revision"),
                ));
            }
        },
    };

    match effective.mark {
        Mark::Bar => {
            let vertical = matches!(
                effective.encoding.y.scale,
                ScaleType::Linear | ScaleType::Sqrt
            );
            let horizontal = matches!(
                effective.encoding.x.scale,
                ScaleType::Linear | ScaleType::Sqrt
            ) && effective.encoding.y.scale == ScaleType::Band;
            if !vertical && !horizontal {
                return Err(render_error(
                    Path::new().field("mark"),
                    "bar needs one band position scale and one linear position scale",
                ));
            }
        }
        Mark::Line => {
            if !matches!(
                effective.encoding.y.scale,
                ScaleType::Linear | ScaleType::Log | ScaleType::Sqrt | ScaleType::Time
            ) {
                return Err(render_error(
                    encoding_path("y").field("scale"),
                    "line requires a linear, log, sqrt or time y scale",
                ));
            }
            if effective.line.fill && effective.encoding.y.scale != ScaleType::Linear {
                return Err(render_error(
                    encoding_path("y").field("scale"),
                    "line fill requires a linear y scale",
                ));
            }
            if let Some(color) = &effective.encoding.color {
                let matches_series = effective
                    .series
                    .as_ref()
                    .is_some_and(|series| series.field == color.field);
                if !matches_series {
                    return Err(render_error(
                        encoding_path("color").field("field"),
                        "line colour must use the declared series field",
                    ));
                }
            }
        }
        Mark::Rect => {
            check_mark_compat(Mark::Rect, &effective, Path::new().field("mark"))?;
        }
        Mark::Rule => {
            check_mark_compat(Mark::Rule, &effective, Path::new().field("mark"))?;
        }
        Mark::Text => {}
        Mark::Point => {}
    }

    if !presentation_override && effective.encoding.text.is_some() && effective.mark != Mark::Text {
        return Err(render_error(
            encoding_path("text"),
            "text channel is supported on text marks",
        ));
    }
    if !presentation_override && effective.mark == Mark::Text && effective.encoding.text.is_none() {
        return Err(render_error(
            Path::new().field("mark"),
            "text mark requires a text channel",
        ));
    }

    let cartesian = effective.coordinate == Coordinate::Cartesian;

    let has_bar =
        effective.mark == Mark::Bar || mark_overrides.values().any(|mark| *mark == Mark::Bar);
    let has_line_fill = effective.mark == Mark::Line && effective.line.fill;
    let include_zero_y = !cartesian
        || has_line_fill
        || (has_bar
            && matches!(
                effective.encoding.y.scale,
                ScaleType::Linear | ScaleType::Sqrt
            ));
    let include_zero_x = cartesian
        && has_bar
        && matches!(
            effective.encoding.x.scale,
            ScaleType::Linear | ScaleType::Sqrt
        )
        && effective.encoding.y.scale == ScaleType::Band;
    let (x_range, y_range) = if cartesian {
        ((plot.left, plot.right), (plot.bottom, plot.top))
    } else {
        ((0.0, 1.0), (0.0, 1.0))
    };

    if effective
        .axis_layout
        .as_ref()
        .is_some_and(|layout| layout.unit_extent)
        && (effective.coordinate != Coordinate::Polar || effective.mark != Mark::Bar)
    {
        return Err(render_error(
            Path::new().field("axis_layout").field("unit_extent"),
            "unit_extent requires a polar bar mark",
        ));
    }
    let weights_field = effective
        .axis_layout
        .as_ref()
        .and_then(|layout| layout.category_weights.as_deref());
    let band_occupancy = effective
        .axis_layout
        .as_ref()
        .and_then(|layout| layout.band_occupancy);
    let category_intervals = effective
        .axis_layout
        .as_ref()
        .and_then(|layout| layout.category_intervals.as_deref());
    if let Some(occupancy) = band_occupancy
        && (!occupancy.is_finite() || !(0.0..=1.0).contains(&occupancy))
    {
        return Err(render_error(
            Path::new().field("axis_layout").field("band_occupancy"),
            "band_occupancy must be finite and between 0 and 1",
        ));
    }
    let scale_options = BandScaleOptions {
        weights_field,
        occupancy: band_occupancy,
        intervals: category_intervals,
    };
    let x_scale = build_scale(
        "x",
        &effective.encoding.x,
        &visible_rows,
        x_range,
        include_zero_x,
        scale_options,
        state.zoom.as_ref().and_then(|zoom| zoom.x),
    )?;
    let y_scale = build_scale(
        "y",
        &effective.encoding.y,
        &visible_rows,
        y_range,
        include_zero_y,
        scale_options,
        state.zoom.as_ref().and_then(|zoom| zoom.y),
    )?;

    let (x_scale, y_scale, stack_segments) = if stack_supported {
        let vertical = effective.mark == Mark::Line
            || effective.encoding.x.scale == ScaleType::Band
            || effective.encoding.y.scale != ScaleType::Band;
        let band_scale = if vertical { &x_scale } else { &y_scale };
        let (segments, min, max) = compute_stack(
            &effective,
            &visible_rows,
            band_scale,
            vertical,
            &series_labels,
        )?;
        if vertical {
            let (start, end) = if cartesian {
                (plot.bottom, plot.top)
            } else {
                (0.0, 1.0)
            };
            let y = BuiltScale::Linear(LinearScale::new(min.min(0.0), max.max(0.0), start, end));
            (x_scale, y, Some(segments))
        } else {
            let (start, end) = if cartesian {
                (plot.left, plot.right)
            } else {
                (0.0, 1.0)
            };
            let x = BuiltScale::Linear(LinearScale::new(min.min(0.0), max.max(0.0), start, end));
            (x, y_scale, Some(segments))
        }
    } else {
        (x_scale, y_scale, None)
    };

    let x_ticks = x_scale.tick_infos();
    let y_ticks = y_scale.tick_infos();

    let color_scale = ColorScale::build(&effective, &all_rows, style)?;
    let mut shapes: BTreeMap<String, Shape> = BTreeMap::new();
    let mut shape_entries: Vec<ShapeEntry> = Vec::new();
    if let Some(channel) = &effective.encoding.shape {
        let path = encoding_path("shape").field("field");
        let palette = [
            Shape::Circle,
            Shape::Square,
            Shape::Triangle,
            Shape::Diamond,
        ];
        let mut labels: Vec<String> = Vec::new();
        for row in &all_rows {
            let label = field_required(row, &channel.field, &path)?.label();
            if !labels.contains(&label) {
                labels.push(label);
            }
        }
        if labels.len() > palette.len() {
            return Err(render_error(
                path,
                "shape scale supports at most 4 distinct values in this revision",
            ));
        }
        for (index, label) in labels.iter().enumerate() {
            let shape = palette[index];
            shapes.insert(label.clone(), shape);
            shape_entries.push(ShapeEntry {
                label: label.clone(),
                shape,
            });
        }
    }

    let mut mark_groups: Vec<(Mark, Vec<DataRow>)> = Vec::new();
    for row in &visible_rows {
        let label = series_label(effective.series.as_ref(), row)?;
        let row_mark = label
            .as_deref()
            .and_then(|label| mark_overrides.get(label).copied())
            .unwrap_or(effective.mark);
        if let Some((_, rows)) = mark_groups.iter_mut().find(|(mark, _)| *mark == row_mark) {
            rows.push(row.clone());
        } else {
            mark_groups.push((row_mark, vec![row.clone()]));
        }
    }

    let mut scales = vec![scale_info("x", &x_scale), scale_info("y", &y_scale)];
    if let Some(color) = &effective.encoding.color {
        let (domain, ticks) = match color_scale.as_ref() {
            Some(ColorScale::Continuous { min, max, log, .. }) => {
                if *log {
                    let scale = LogScale::new(*min, *max, 0.0, 1.0);
                    (
                        Domain::Continuous {
                            min: scale.min,
                            max: scale.max,
                        },
                        scale
                            .ticks()
                            .into_iter()
                            .map(|(value, label)| TickInfo {
                                value: Some(value),
                                label,
                                position: scale.map(value),
                            })
                            .collect(),
                    )
                } else {
                    let scale = LinearScale::new(*min, *max, 0.0, 1.0);
                    (
                        Domain::Continuous {
                            min: scale.min,
                            max: scale.max,
                        },
                        scale
                            .ticks()
                            .into_iter()
                            .map(|(value, label)| TickInfo {
                                value: Some(value),
                                label,
                                position: scale.map(value),
                            })
                            .collect(),
                    )
                }
            }
            _ => (
                Domain::Discrete(color_domain(&color.field, &all_rows)),
                Vec::new(),
            ),
        };
        scales.push(ScaleInfo {
            channel: "color".to_string(),
            scale: color.scale,
            domain,
            range: None,
            ticks,
        });
    }
    if let Some(shape) = &effective.encoding.shape {
        scales.push(ScaleInfo {
            channel: "shape".to_string(),
            scale: shape.scale,
            domain: Domain::Discrete(
                shape_entries
                    .iter()
                    .map(|entry| entry.label.clone())
                    .collect(),
            ),
            range: None,
            ticks: Vec::new(),
        });
    }
    if let Some(text) = &effective.encoding.text {
        scales.push(ScaleInfo {
            channel: "text".to_string(),
            scale: text.scale,
            domain: Domain::Discrete(color_domain(&text.field, &all_rows)),
            range: None,
            ticks: Vec::new(),
        });
    }
    if let Some(size) = &effective.encoding.size {
        let mut min = f64::INFINITY;
        let mut max = f64::NEG_INFINITY;
        let mut seen = false;
        for row in &visible_rows {
            if let Some(value) = row.get(&size.field).and_then(Datum::as_number) {
                seen = true;
                min = min.min(value);
                max = max.max(value);
            }
        }
        if !seen {
            min = 0.0;
            max = 0.0;
        }
        let scale = LinearScale::new(min, max, style.size_range.0, style.size_range.1);
        scales.push(ScaleInfo {
            channel: "size".to_string(),
            scale: size.scale,
            domain: Domain::Continuous {
                min: scale.min,
                max: scale.max,
            },
            range: Some(style.size_range),
            ticks: scale
                .ticks()
                .into_iter()
                .map(|(value, label)| TickInfo {
                    value: Some(value),
                    label,
                    position: scale.map(value),
                })
                .collect(),
        });
    }

    let mut elements = Vec::new();
    if let Some(background) = style.background {
        elements.push(Element::Rect {
            x: 0.0,
            y: 0.0,
            width: view.width,
            height: view.height,
            fill: Some(background),
            stroke: None,
            stroke_width: 0.0,
        });
    }
    if cartesian {
        push_cartesian_grid(plot, &x_ticks, &y_ticks, style, &mut elements);
    }
    let axes = if cartesian {
        vec![
            build_axis_x(plot, &x_ticks, style, &mut elements),
            build_axis_y(plot, &y_ticks, style, &mut elements),
        ]
    } else {
        Vec::new()
    };
    let polar_axes = if cartesian {
        None
    } else {
        build_polar_axes(
            effective.coordinate,
            plot,
            &x_ticks,
            &y_ticks,
            style,
            &mut elements,
        )
    };

    let first_mark_element = elements.len();
    let mut marks = Vec::new();
    for (group_mark, group_rows) in &mark_groups {
        if group_rows.is_empty() {
            continue;
        }
        let mut group_spec = effective.clone();
        group_spec.mark = *group_mark;
        let mut fill = state
            .fill
            .unwrap_or_else(|| group_spec.default_fill(*group_mark));
        let stroke = state
            .stroke
            .unwrap_or_else(|| group_spec.default_stroke(*group_mark));
        if *group_mark == Mark::Line && !matches!(y_scale, BuiltScale::Linear(_)) {
            fill = false;
        }
        let render_ctx = RenderCtx {
            spec: &group_spec,
            rows: group_rows,
            x_scale: &x_scale,
            y_scale: &y_scale,
            style,
            overrides: &color_overrides,
            stack: stack_segments.as_ref(),
            selection: &selection_set,
            hover: hover_row.as_deref(),
            focus: focus_row.as_deref(),
            dodge: dodge_layout.as_ref(),
            color_scale: color_scale.as_ref(),
            shapes: &shapes,
            fill,
            stroke,
            plot,
        };
        if cartesian {
            match *group_mark {
                Mark::Bar => render_bar(&render_ctx, &mut elements, &mut marks)?,
                Mark::Point => render_point(&render_ctx, &mut elements, &mut marks)?,
                Mark::Line => render_path(&render_ctx, &mut elements, &mut marks)?,
                Mark::Rect => render_rect(&render_ctx, &mut elements, &mut marks)?,
                Mark::Rule => render_rule(&render_ctx, &mut elements, &mut marks)?,
                Mark::Text => render_text(&render_ctx, &mut elements, &mut marks)?,
            }
        } else {
            match (effective.coordinate, *group_mark) {
                (Coordinate::Polar, Mark::Bar) => {
                    render_polar_bar(&render_ctx, &mut elements, &mut marks)?
                }
                (Coordinate::Polar, Mark::Point) => {
                    render_polar_point(&render_ctx, &mut elements, &mut marks)?
                }
                (Coordinate::Polar, Mark::Line) => {
                    render_polar_path(&render_ctx, &mut elements, &mut marks)?
                }
                _ => {
                    return Err(render_error(
                        Path::new().field("mark"),
                        "unsupported coordinate and mark combination",
                    ));
                }
            }
        }
    }

    let mut legend = Vec::new();
    let scheme_legend_colors = style
        .color_scheme
        .category_colors(legend_labels.iter().map(String::as_str))
        .map_err(color_scheme_error)?;
    for label in &legend_labels {
        let color = color_overrides
            .get(label)
            .copied()
            .or_else(|| scheme_legend_colors.get(label).copied());
        legend.push(LegendEntry {
            series: label.clone(),
            color,
            hidden: hidden_series.contains(label.as_str()),
        });
    }
    let color_legend = match (&color_scale, &effective.encoding.color) {
        (
            Some(ColorScale::Continuous {
                min,
                max,
                log,
                stops,
                ..
            }),
            Some(channel),
        ) => {
            let last = stops.len().saturating_sub(1);
            let stops = stops
                .iter()
                .enumerate()
                .map(|(index, color)| ColorLegendStop {
                    position: if last == 0 {
                        0.0
                    } else {
                        index as f64 / last as f64
                    },
                    color: *color,
                })
                .collect();
            let ticks = scales
                .iter()
                .find(|scale| scale.channel == "color")
                .map(|scale| {
                    scale
                        .ticks
                        .iter()
                        .filter_map(|tick| {
                            tick.value.map(|value| ColorLegendTick {
                                position: tick.position.clamp(0.0, 1.0),
                                value,
                                label: tick.label.clone(),
                            })
                        })
                        .collect()
                })
                .unwrap_or_default();
            Some(ColorLegend {
                field: channel.field.clone(),
                min: *min,
                max: *max,
                log: *log,
                stops,
                ticks,
            })
        }
        _ => None,
    };
    let controls = Controls {
        coordinates: vec![Coordinate::Cartesian, Coordinate::Polar],
        coordinate: effective.coordinate,
        marks: vec![
            Mark::Bar,
            Mark::Line,
            Mark::Point,
            Mark::Rect,
            Mark::Rule,
            Mark::Text,
        ],
        mark: effective.mark,
        stack: vec![StackMode::Off, StackMode::X, StackMode::Y],
        stack_mode,
        legend,
        color_legend,
        interaction: effective.interaction.clone(),
        selection: retained_state.selection.clone(),
        hover: retained_state.hover.clone(),
        focus: retained_state.focus.clone(),
        brush: state.brush,
    };

    let mark_count = marks.len();
    let empty_reason = if all_rows.is_empty() {
        Some("no rows after transforms".to_string())
    } else if visible_rows.is_empty() {
        Some("no visible rows".to_string())
    } else if mark_count == 0 {
        Some("no marks produced".to_string())
    } else {
        None
    };

    Ok(Scene {
        width: view.width,
        height: view.height,
        scales,
        axes,
        marks,
        elements,
        controls,
        readout: Readout {
            rows_in: evaluated.rows_in,
            rows_out: all_rows.len(),
            rows_hidden,
            marks: mark_count,
            empty_reason,
        },
        rows: visible_rows,
        encoding: effective.encoding.clone(),
        series_field,
        coordinate: effective.coordinate,
        shapes: shape_entries,
        polar_axes,
        plot_clip: Some((plot.left, plot.top, plot.right, plot.bottom)),
        first_mark_element,
    })
}

/// Build the scene from a spec, a data table and a reader state (ADR 0004, ADR 0009).
pub fn build_scene_with(
    spec: &Spec,
    data: &Data,
    state: &ReaderState,
    view: &View,
    style: &Style,
) -> Result<Scene, SceneError> {
    build_scene_with_impl(spec, data, state, view, style)
}

/// Build the scene from a spec, its inline data and an empty reader state.
pub fn build_scene(spec: &Spec, view: &View, style: &Style) -> Result<Scene, SceneError> {
    build_scene_with_impl(spec, &spec.data, &ReaderState::default(), view, style)
}
