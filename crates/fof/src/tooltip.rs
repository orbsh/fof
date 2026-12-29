//! Tooltip content layout (ADR 0038).
//!
//! The engine does not create a tooltip unless the spec declares
//! `interaction.tooltip`; this module turns that declaration plus a row and an anchor point
//! into a deterministic box (content entries + clamped placement).

use crate::data::Datum;
use crate::scene::{Geometry, Scene, Style};
use crate::spec::{Coordinate, Mark, ScaleType};
use serde::{Deserialize, Serialize};

/// Placement side chosen for the tooltip box relative to its anchor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TooltipSide {
    Right,
    Left,
}

/// One tooltip field line: declaration field name plus formatted row value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TooltipEntry {
    pub field: String,
    pub value: String,
}

/// Geometry of the hover guide line/circle in view pixels.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum GuideShape {
    /// Cartesian line/point hover at an x category: vertical line spanning the plot.
    Vertical { x: f64, y0: f64, y1: f64 },
    /// Cartesian bar hover: the bar's top edge extended across the plot.
    Horizontal { y: f64, x0: f64, x1: f64 },
    /// Polar line/point hover: radial line from the centre outward at the category angle.
    Radial { cx: f64, cy: f64, x: f64, y: f64 },
    /// Polar bar hover: concentric ring at the bar's outer radius.
    Ring { cx: f64, cy: f64, r: f64 },
}

/// One guide ∩ mark intersection rendered as a small dot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GuidePoint {
    pub row_id: String,
    pub series: Option<String>,
    pub x: f64,
    pub y: f64,
    /// Intersection dots are hollow except the hovered row.
    pub hollow: bool,
    /// Series/category colour from the scene legend, for a host dot stroke/fill.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<crate::scene::Color>,
}

/// Hover guide geometry plus all series intersections along it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TooltipGuide {
    pub shape: GuideShape,
    pub points: Vec<GuidePoint>,
}

/// One series value in the cross-series comparison shown at a guide.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TooltipComparison {
    pub row_id: String,
    pub series: Option<String>,
    pub field: String,
    pub value: String,
    /// Series/category colour from the scene legend, for a host swatch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<crate::scene::Color>,
}

/// Deterministic tooltip box layout in view pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct TooltipLayout {
    /// Title entry (field name + value) when the tooltip declares `title`.
    pub title: Option<TooltipEntry>,
    /// Entries in declared `fields` order.
    pub entries: Vec<TooltipEntry>,
    /// Pointer/view anchor the box was laid out around.
    pub anchor: (f64, f64),
    /// Box top-left position after placement and clamping to the scene bounds.
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    /// Preferred horizontal side chosen before clamping.
    pub side: TooltipSide,
    /// Row identity the tooltip was resolved for.
    pub row_id: String,
    /// Full row data (all row fields in sorted field order) so hosts can render rich overlays
    /// (for example images or links) without another lookup.
    pub row_fields: Vec<TooltipEntry>,
    /// Hover guide line/circle (vertical for cartesian lines, horizontal for cartesian bars,
    /// radial for polar lines, concentric ring for polar bars).
    pub guide: Option<TooltipGuide>,
    /// All visible rows sharing the hovered x/category for cross-series comparison.
    pub comparison: Vec<TooltipComparison>,
}

const OFFSET: f64 = 12.0;
const PADDING: f64 = 8.0;
const LINE_HEIGHT_FACTOR: f64 = 1.4;
const CHAR_WIDTH_FACTOR: f64 = 0.6;

/// Lay out the declared tooltip for `row_id` around `anchor` (view pixels). Returns `None` when
/// no tooltip is declared or the row is not visible in the scene.
///
/// Box metrics are fixed from the style font size: padding 8, line height `font_size * 1.4`,
/// character width `font_size * 0.6`; entries measure `"field: value"` (title measures its
/// value). Placement prefers right/below at offset 12, flips left or above when it fits, and
/// clamps the top-left into the scene bounds.
pub fn tooltip_layout(
    scene: &Scene,
    style: &Style,
    row_id: &str,
    anchor: (f64, f64),
) -> Option<TooltipLayout> {
    let tooltip = scene.controls.interaction.tooltip.as_ref()?;
    let row = scene.row(row_id)?;
    let title = tooltip.title.as_ref().and_then(|field| {
        row.fields.get(field).map(|datum| TooltipEntry {
            field: field.clone(),
            value: datum.label(),
        })
    });
    let entries: Vec<TooltipEntry> = tooltip
        .fields
        .iter()
        .filter_map(|field| {
            row.fields.get(field).map(|datum| TooltipEntry {
                field: field.clone(),
                value: datum.label(),
            })
        })
        .collect();
    let row_fields = row
        .fields
        .iter()
        .map(|(field, datum)| TooltipEntry {
            field: field.clone(),
            value: datum.label(),
        })
        .collect();
    let font_size = if style.font_size.is_finite() && style.font_size > 0.0 {
        style.font_size
    } else {
        12.0
    };
    let (guide, comparison) = guide_for_row(scene, row, row_id).unwrap_or((None, Vec::new()));
    // The box covers every line the host draws: title value, declared entries, and the
    // cross-series comparison lines (which carry a swatch offset when coloured).
    let mut content_width = title
        .as_ref()
        .map(|entry| entry.value.chars().count() as f64 * CHAR_WIDTH_FACTOR * font_size)
        .unwrap_or(0.0);
    for entry in &entries {
        let chars = entry.field.chars().count() + 2 + entry.value.chars().count();
        content_width = content_width.max(chars as f64 * CHAR_WIDTH_FACTOR * font_size);
    }
    for row in &comparison {
        let label = match &row.series {
            Some(series) => format!("{series} · {}: {}", row.field, row.value),
            None => format!("{}: {}", row.field, row.value),
        };
        let mut line = label.chars().count() as f64 * CHAR_WIDTH_FACTOR * font_size;
        if row.color.is_some() {
            line += font_size * 1.1;
        }
        content_width = content_width.max(line);
    }
    let line_count = usize::from(title.is_some()) + entries.len() + comparison.len();
    let width = content_width + 2.0 * PADDING;
    let height = line_count as f64 * LINE_HEIGHT_FACTOR * font_size + 2.0 * PADDING;
    let max_x = (scene.width - width).max(0.0);
    let max_y = (scene.height - height).max(0.0);
    let mut side = TooltipSide::Right;
    let mut x = anchor.0 + OFFSET;
    if x + width > scene.width {
        let left = anchor.0 - OFFSET - width;
        if left >= 0.0 {
            side = TooltipSide::Left;
            x = left;
        }
    }
    let mut y = anchor.1 + OFFSET;
    if y + height > scene.height {
        let above = anchor.1 - OFFSET - height;
        if above >= 0.0 {
            y = above;
        }
    }
    Some(TooltipLayout {
        title,
        entries,
        anchor,
        x: x.clamp(0.0, max_x),
        y: y.clamp(0.0, max_y),
        width,
        height,
        side,
        row_id: row_id.to_string(),
        row_fields,
        guide,
        comparison,
    })
}

fn channel_range(scene: &Scene, channel: &str) -> Option<(f64, f64)> {
    let scale = scene.scales.iter().find(|scale| scale.channel == channel)?;
    let (start, end) = scale.range?;
    Some((start.min(end), start.max(end)))
}

fn position_for(scene: &Scene, channel: &str, datum: &Datum) -> Option<f64> {
    match datum {
        Datum::Number(value) => scene.pixel_at_value(channel, *value),
        Datum::Str(label) => {
            if scene
                .scales
                .iter()
                .any(|scale| scale.channel == channel && scale.scale == ScaleType::Time)
            {
                let value = crate::scale::time_ms(datum)?;
                return scene.pixel_at_value(channel, value);
            }
            scene.pixel_at_label(channel, label)
        }
        _ => None,
    }
}

fn y_pixel_for(scene: &Scene, row: &crate::data::DataRow) -> Option<f64> {
    let value = row
        .fields
        .get(&scene.encoding.y.field)
        .and_then(Datum::as_number)?;
    scene.pixel_at_value("y", value)
}

fn y_on_path(points: &[(f64, f64)], x: f64) -> Option<f64> {
    if points.is_empty() {
        return None;
    }
    for pair in points.windows(2) {
        let (x0, y0) = pair[0];
        let (x1, y1) = pair[1];
        if x >= x0.min(x1) && x <= x0.max(x1) {
            if (x1 - x0).abs() < f64::EPSILON {
                return Some(y0);
            }
            let t = (x - x0) / (x1 - x0);
            return Some(y0 + t * (y1 - y0));
        }
    }
    points
        .iter()
        .min_by(|left, right| (left.0 - x).abs().total_cmp(&(right.0 - x).abs()))
        .map(|point| point.1)
}

fn cartesian_line_y(scene: &Scene, row_id: &str, x: f64) -> Option<f64> {
    for mark in &scene.marks {
        if mark.mark != Mark::Line || !mark.rows.iter().any(|id| id == row_id) {
            continue;
        }
        let points = match &mark.geometry {
            Geometry::Polyline { points } | Geometry::Polygon { points } => points,
            _ => continue,
        };
        if let Some(y) = y_on_path(points, x) {
            return Some(y);
        }
    }
    None
}

fn polar_line_radius(scene: &Scene, row_id: &str, angle_fraction: f64) -> Option<f64> {
    let axes = scene.polar_axes.as_ref()?;
    let (cx, cy) = axes.center;
    if axes.radius <= 0.0 || !angle_fraction.is_finite() {
        return None;
    }
    let angle = -std::f64::consts::FRAC_PI_2 + angle_fraction * std::f64::consts::TAU;
    let (dx, dy) = (angle.cos(), angle.sin());
    let mut best: Option<f64> = None;
    for mark in &scene.marks {
        if mark.mark != Mark::Line || !mark.rows.iter().any(|id| id == row_id) {
            continue;
        }
        let (points, closed) = match &mark.geometry {
            Geometry::Polyline { points } => (points, false),
            Geometry::Polygon { points } => (points, true),
            _ => continue,
        };
        let count = points.len();
        if count < 2 {
            continue;
        }
        let segments = if closed { count } else { count - 1 };
        for index in 0..segments {
            let p0 = (points[index].0 - cx, points[index].1 - cy);
            let p1 = (points[(index + 1) % count].0 - cx, points[(index + 1) % count].1 - cy);
            let v = (p1.0 - p0.0, p1.1 - p0.1);
            let denom = v.0 * dy - v.1 * dx;
            if denom.abs() < 1e-9 {
                continue;
            }
            let t = (p0.1 * dx - p0.0 * dy) / denom;
            if !(0.0..=1.0).contains(&t) {
                continue;
            }
            let point = (p0.0 + t * v.0, p0.1 + t * v.1);
            let distance = point.0 * dx + point.1 * dy;
            if distance >= 0.0 {
                best = Some(best.map_or(distance, |current| current.min(distance)));
            }
        }
    }
    best.map(|distance| (distance / axes.radius).clamp(0.0, 1.0))
}

fn legend_color_for(scene: &Scene, series: Option<&str>) -> Option<crate::scene::Color> {
    let label = series?;
    scene
        .controls
        .legend
        .iter()
        .find(|entry| entry.series == label)
        .and_then(|entry| entry.color)
}

fn same_x(left: Option<&Datum>, right: Option<&Datum>) -> bool {
    match (left, right) {
        (Some(a), Some(b)) => a.label() == b.label(),
        _ => false,
    }
}

/// Series name for comparison/colour lookups: explicit `series` field, or a discrete colour
/// channel when no `series` is declared (matching discrete colour legend categories).
fn guide_series_label(scene: &Scene, row: &crate::data::DataRow) -> Option<String> {
    if let Some(field) = &scene.series_field {
        return row.fields.get(field).map(Datum::label);
    }
    let color = scene.encoding.color.as_ref()?;
    if !matches!(color.scale, ScaleType::Band | ScaleType::Point) {
        return None;
    }
    row.fields.get(&color.field).map(Datum::label)
}

fn guide_for_row(
    scene: &Scene,
    row: &crate::data::DataRow,
    row_id: &str,
) -> Option<(Option<TooltipGuide>, Vec<TooltipComparison>)> {
    let x_field = &scene.encoding.x.field;
    let x_datum = row.fields.get(x_field);
    let y_field = &scene.encoding.y.field;
    let bar_geometry = scene
        .marks
        .iter()
        .find(|mark| mark.mark == Mark::Bar && mark.rows.iter().any(|id| id == row_id))
        .map(|mark| &mark.geometry);
    match scene.coordinate {
        Coordinate::Cartesian => {
            if let Some(geometry) = bar_geometry {
                let (x0, x1) = channel_range(scene, "x").unwrap_or((0.0, scene.width));
                let guide = match geometry {
                    Geometry::Rect { y, .. } => Some(TooltipGuide {
                        shape: GuideShape::Horizontal { y: *y, x0, x1 },
                        points: Vec::new(),
                    }),
                    _ => None,
                };
                return Some((guide, Vec::new()));
            }
            let x = x_datum.and_then(|datum| position_for(scene, "x", datum))?;
            let (y0, y1) = channel_range(scene, "y").unwrap_or((0.0, scene.height));
            let mut comparison = Vec::new();
            let mut points = Vec::new();
            for candidate in &scene.rows {
                if !same_x(candidate.fields.get(x_field), x_datum) {
                    continue;
                }
                let series = guide_series_label(scene, candidate);
                let color = legend_color_for(scene, series.as_deref());
                comparison.push(TooltipComparison {
                    row_id: candidate.id.clone(),
                    series: series.clone(),
                    color,
                    field: scene.encoding.y.field.clone(),
                    value: candidate
                        .fields
                        .get(y_field)
                        .map(Datum::label)
                        .unwrap_or_default(),
                });
                if let Some(y) = cartesian_line_y(scene, &candidate.id, x)
                    .or_else(|| y_pixel_for(scene, candidate))
                {
                    let color = legend_color_for(scene, series.as_deref());
                    points.push(GuidePoint {
                        row_id: candidate.id.clone(),
                        series,
                        x,
                        y,
                        hollow: candidate.id != row_id,
                        color,
                    });
                }
            }
            Some((
                Some(TooltipGuide {
                    shape: GuideShape::Vertical { x, y0, y1 },
                    points,
                }),
                comparison,
            ))
        }
        Coordinate::Polar => {
            if let Some(geometry) = bar_geometry {
                let guide = match geometry {
                    Geometry::Wedge {
                        cx, cy, r_outer, ..
                    } => Some(TooltipGuide {
                        shape: GuideShape::Ring {
                            cx: *cx,
                            cy: *cy,
                            r: *r_outer,
                        },
                        points: Vec::new(),
                    }),
                    _ => None,
                };
                return Some((guide, Vec::new()));
            }
            let angle = x_datum.and_then(|datum| position_for(scene, "x", datum))?;
            let axes = scene.polar_axes.as_ref()?;
            let (cx, cy) = axes.center;
            let (x, y) = scene.polar_pixel_at(angle, 1.0)?;
            let mut comparison = Vec::new();
            let mut points = Vec::new();
            for candidate in &scene.rows {
                if !same_x(candidate.fields.get(x_field), x_datum) {
                    continue;
                }
                let series = guide_series_label(scene, candidate);
                let color = legend_color_for(scene, series.as_deref());
                comparison.push(TooltipComparison {
                    row_id: candidate.id.clone(),
                    series: series.clone(),
                    color,
                    field: scene.encoding.y.field.clone(),
                    value: candidate
                        .fields
                        .get(y_field)
                        .map(Datum::label)
                        .unwrap_or_default(),
                });
                if let Some(radius_fraction) = polar_line_radius(scene, &candidate.id, angle)
                    .or_else(|| y_pixel_for(scene, candidate))
                    && let Some((px, py)) = scene.polar_pixel_at(angle, radius_fraction)
                {
                    let color = legend_color_for(scene, series.as_deref());
                    points.push(GuidePoint {
                        row_id: candidate.id.clone(),
                        series,
                        x: px,
                        y: py,
                        hollow: candidate.id != row_id,
                        color,
                    });
                }
            }
            Some((
                Some(TooltipGuide {
                    shape: GuideShape::Radial { cx, cy, x, y },
                    points,
                }),
                comparison,
            ))
        }
    }
}
