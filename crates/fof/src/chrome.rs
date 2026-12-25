//! Axis and legend hit testing (ADR 0039).
//!
//! Axis chrome geometry already lives in `Scene.axes` (lines, ticks, label anchors); this
//! module adds outline hit tests using the same text-width estimate as polar label placement.
//! Legends are host-rendered from `Controls.legend`; `Scene::legend_layout` lays entries out from
//! an explicit origin and orientation so a host can draw and hit-test the same boxes.

use crate::scene::{AxisTick, Color, Element, Scene, Style, TextAnchor};

/// Which part of an axis was hit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AxisPart {
    /// The axis baseline.
    Line,
    /// One tick mark.
    Tick,
    /// One tick label's approximate text box.
    Label,
}

/// One axis hit result. `label`/`value`/`position` are present for tick and label hits and
/// absent for baseline hits.
#[derive(Debug, Clone, PartialEq)]
pub struct AxisHit {
    pub channel: String,
    pub part: AxisPart,
    pub label: Option<String>,
    pub value: Option<f64>,
    pub position: Option<f64>,
}

/// Legend layout orientation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LegendOrientation {
    Horizontal,
    Vertical,
}

/// One laid-out legend entry box in view pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct LegendItemLayout {
    pub series: String,
    pub color: Option<Color>,
    pub hidden: bool,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub swatch_x: f64,
    pub swatch_y: f64,
    pub swatch_size: f64,
}

/// One legend hit result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LegendHit {
    pub index: usize,
    pub series: String,
    pub hidden: bool,
}

fn font_size(style: &Style) -> f64 {
    if style.font_size.is_finite() && style.font_size > 0.0 {
        style.font_size
    } else {
        12.0
    }
}

fn estimated_text_width(text: &str, size: f64) -> f64 {
    text.chars().count() as f64 * size * 0.6
}

fn axis_label_box(
    at: (f64, f64),
    anchor: TextAnchor,
    text: &str,
    size: f64,
    tolerance: f64,
) -> (f64, f64, f64, f64) {
    let width = estimated_text_width(text, size);
    let x0 = match anchor {
        TextAnchor::Start => at.0,
        TextAnchor::Middle => at.0 - width / 2.0,
        TextAnchor::End => at.0 - width,
    };
    (
        x0 - tolerance,
        at.1 - size / 2.0 - tolerance,
        x0 + width + tolerance,
        at.1 + size / 2.0 + tolerance,
    )
}

fn distance_to_segment(px: f64, py: f64, a: (f64, f64), b: (f64, f64)) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let length_sq = dx * dx + dy * dy;
    if length_sq <= 0.0 {
        return (px - a.0).hypot(py - a.1);
    }
    let t = (((px - a.0) * dx + (py - a.1) * dy) / length_sq).clamp(0.0, 1.0);
    let cx = a.0 + t * dx;
    let cy = a.1 + t * dy;
    (px - cx).hypot(py - cy)
}

fn sanitize_tolerance(tolerance: f64) -> f64 {
    if tolerance.is_finite() {
        tolerance.max(0.0)
    } else {
        0.0
    }
}

impl Scene {
    /// Every axis chrome hit at `(x, y)` in deterministic order: axes in scene order; per axis
    /// tick labels, tick marks, then the baseline. `tolerance` expands all hit regions
    /// (clamped to `>= 0`; non-finite treated as 0).
    pub fn hit_test_axis_all(&self, x: f64, y: f64, style: &Style, tolerance: f64) -> Vec<AxisHit> {
        let tolerance = sanitize_tolerance(tolerance);
        let size = font_size(style);
        let mut hits = Vec::new();
        for axis in &self.axes {
            let is_x = axis.channel == "x";
            for tick in &axis.ticks {
                let position = if is_x { tick.tick.0.0 } else { tick.tick.0.1 };
                if hit_axis_label(tick, x, y, size, tolerance) {
                    hits.push(AxisHit {
                        channel: axis.channel.clone(),
                        part: AxisPart::Label,
                        label: Some(tick.label.clone()),
                        value: tick.value,
                        position: Some(position),
                    });
                }
                if distance_to_segment(x, y, tick.tick.0, tick.tick.1) <= tolerance {
                    hits.push(AxisHit {
                        channel: axis.channel.clone(),
                        part: AxisPart::Tick,
                        label: Some(tick.label.clone()),
                        value: tick.value,
                        position: Some(position),
                    });
                }
            }
            if distance_to_segment(x, y, axis.line.0, axis.line.1) <= tolerance {
                hits.push(AxisHit {
                    channel: axis.channel.clone(),
                    part: AxisPart::Line,
                    label: None,
                    value: None,
                    position: None,
                });
            }
        }
        hits
    }

    /// Topmost/first axis chrome hit at `(x, y)` (see [`Scene::hit_test_axis_all`]).
    pub fn hit_test_axis(&self, x: f64, y: f64, style: &Style, tolerance: f64) -> Option<AxisHit> {
        self.hit_test_axis_all(x, y, style, tolerance)
            .into_iter()
            .next()
    }

    /// Lay out the series legend entries from `Controls.legend` starting at `origin` (top-left).
    ///
    /// Fixed metrics from the style font size (fallback 12): swatch `font_size` square, swatch
    /// gap `font_size * 0.5`, text width `chars * font_size * 0.6`, entry height `font_size`,
    /// and `font_size` spacing between entries.
    pub fn legend_layout(
        &self,
        style: &Style,
        origin: (f64, f64),
        orientation: LegendOrientation,
    ) -> Vec<LegendItemLayout> {
        let size = font_size(style);
        let gap = size * 0.5;
        let item_gap = size;
        let mut cursor = origin;
        let mut items = Vec::with_capacity(self.controls.legend.len());
        for entry in &self.controls.legend {
            let width = size + gap + estimated_text_width(&entry.series, size);
            let height = size;
            items.push(LegendItemLayout {
                series: entry.series.clone(),
                color: entry.color,
                hidden: entry.hidden,
                x: cursor.0,
                y: cursor.1,
                width,
                height,
                swatch_x: cursor.0,
                swatch_y: cursor.1,
                swatch_size: size,
            });
            match orientation {
                LegendOrientation::Horizontal => cursor.0 += width + item_gap,
                LegendOrientation::Vertical => cursor.1 += height + item_gap,
            }
        }
        items
    }

    /// Paint elements for the laid-out series legend (ADR 0056), using the same origin,
    /// orientation and boxes as [`Scene::legend_layout`]. Visible entries draw a filled swatch in
    /// the entry colour (or `style.text_color` when absent) and a `style.text_color` label;
    /// hidden entries draw a hollow swatch outlined in `style.axis_color` with `style.axis_width`
    /// and an `axis_color` label. Labels are `Start`-anchored at `swatch_x + swatch_size +
    /// font_size * 0.5`, vertically centred on the entry box.
    pub fn legend_elements(
        &self,
        style: &Style,
        origin: (f64, f64),
        orientation: LegendOrientation,
    ) -> Vec<Element> {
        let size = font_size(style);
        let gap = size * 0.5;
        let mut elements = Vec::new();
        for item in self.legend_layout(style, origin, orientation) {
            let (fill, stroke, text_fill) = if item.hidden {
                (None, Some(style.axis_color), style.axis_color)
            } else {
                (
                    Some(item.color.unwrap_or(style.text_color)),
                    None,
                    style.text_color,
                )
            };
            elements.push(Element::Rect {
                x: item.swatch_x,
                y: item.swatch_y,
                width: item.swatch_size,
                height: item.swatch_size,
                fill,
                stroke,
                stroke_width: if item.hidden { style.axis_width } else { 0.0 },
            });
            elements.push(Element::Text {
                x: item.swatch_x + item.swatch_size + gap,
                y: item.y + item.height / 2.0,
                text: item.series,
                anchor: TextAnchor::Start,
                size,
                fill: text_fill,
            });
        }
        elements
    }

    /// Hit test the laid-out legend at `(x, y)` using the same origin/orientation as
    /// [`Scene::legend_layout`]; tolerance expands each entry box.
    pub fn hit_test_legend(
        &self,
        x: f64,
        y: f64,
        style: &Style,
        origin: (f64, f64),
        orientation: LegendOrientation,
        tolerance: f64,
    ) -> Option<LegendHit> {
        let tolerance = sanitize_tolerance(tolerance);
        self.legend_layout(style, origin, orientation)
            .into_iter()
            .enumerate()
            .find(|(_, item)| {
                x >= item.x - tolerance
                    && x <= item.x + item.width + tolerance
                    && y >= item.y - tolerance
                    && y <= item.y + item.height + tolerance
            })
            .map(|(index, item)| LegendHit {
                index,
                series: item.series,
                hidden: item.hidden,
            })
    }
}

fn hit_axis_label(tick: &AxisTick, x: f64, y: f64, size: f64, tolerance: f64) -> bool {
    let (x0, y0, x1, y1) = axis_label_box(tick.label_at, tick.anchor, &tick.label, size, tolerance);
    x >= x0 && x <= x1 && y >= y0 && y <= y1
}
