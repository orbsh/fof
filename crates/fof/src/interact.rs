//! Interaction: hit testing, pointer events, selection/hover/brush transitions (ADR 0010).
//!
//! `events = h(scene, pointer, reader_state)`: the pointer is in view pixels, the result is the
//! next reader state plus the events to export. Hit testing is a scene query; events carry row
//! identity, series and field values.

use crate::chrome::LegendOrientation;
use crate::data::{DataRow, Datum};
use crate::scene::{Domain, Geometry, MarkGeometry, Scene, Style};
use crate::scale::time_ms;
use crate::spec::{Coordinate, LayoutAxis, ScaleType, SelectMode};
use crate::state::{AxisRange, AxisZoom, Brush, ReaderState};
use std::collections::BTreeMap;

/// Tolerance used by [`events`] when a pointer has no explicit radius.
pub const HIT_TOLERANCE: f64 = 4.0;

/// Tolerance for guide-line hover (vertical x guide / polar radial guide).
pub const GUIDE_TOLERANCE: f64 = 10.0;

/// One mark hit at a point.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    /// Index into [`Scene::marks`].
    pub mark: usize,
    /// Row id the hit resolves to (for line/area: the nearest row vertex of the series mark).
    pub row: String,
    /// Series label of the mark, if a series field is declared.
    pub series: Option<String>,
}

/// A row identity carried by an event.
#[derive(Debug, Clone, PartialEq)]
pub struct EventRow {
    pub id: String,
    pub series: Option<String>,
    pub fields: BTreeMap<String, Datum>,
}

/// Pointer input in view pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PointerEvent {
    Move {
        x: f64,
        y: f64,
    },
    Leave,
    /// A click; `extend` toggles membership in multi-select mode.
    Click {
        x: f64,
        y: f64,
        extend: bool,
    },
    /// A completed drag from `start` to `end` in pixels.
    Brush {
        start: (f64, f64),
        end: (f64, f64),
    },
    /// An in-progress drag from `start` to `end` in pixels (brush preview live update).
    BrushPreview {
        start: (f64, f64),
        end: (f64, f64),
    },
}

/// Keyboard key input for accessible row navigation (view-level keys; host maps DOM key names).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    ArrowRight,
    ArrowLeft,
    ArrowDown,
    ArrowUp,
    Home,
    End,
    Enter,
    Space,
    Escape,
}

/// An interaction event carrying data identity and pointer context.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    Hover {
        row: Option<EventRow>,
        x: f64,
        y: f64,
    },
    Leave,
    Select {
        row: Option<EventRow>,
        selection: Vec<String>,
        x: f64,
        y: f64,
    },
    Brush {
        axis: LayoutAxis,
        min: f64,
        max: f64,
        rows: Vec<EventRow>,
        start: (f64, f64),
        end: (f64, f64),
    },
    /// Live brush range during a drag (committed as [`Event::Brush`] on release).
    BrushPreview {
        axis: LayoutAxis,
        min: f64,
        max: f64,
        rows: Vec<EventRow>,
        start: (f64, f64),
        end: (f64, f64),
    },
    /// Keyboard focus moved to a row (or cleared when `row` is `None`).
    Focus {
        row: Option<EventRow>,
    },
    /// Enter/Space activated the focused row and updated selection.
    Activate {
        row: Option<EventRow>,
        selection: Vec<String>,
        extend: bool,
    },
    /// A legend entry click toggled one series' hidden state (ADR 0046).
    LegendToggle {
        series: String,
        hidden: bool,
        hidden_series: Vec<String>,
    },
    /// The reader wheel-zoomed or reset one continuous axis; `zoom` is the whole axis-zoom state.
    Zoom {
        axis: LayoutAxis,
        zoom: Option<AxisZoom>,
    },
}

fn point_in_polygon(x: f64, y: f64, points: &[(f64, f64)]) -> bool {
    if points.len() < 3 {
        return false;
    }
    let mut inside = false;
    let mut j = points.len() - 1;
    for i in 0..points.len() {
        let (xi, yi) = points[i];
        let (xj, yj) = points[j];
        let crosses = (yi > y) != (yj > y);
        if crosses && x < (xj - xi) * (y - yi) / (yj - yi) + xi {
            inside = !inside;
        }
        j = i;
    }
    inside
}

fn segment_distance(px: f64, py: f64, a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    let (ax, ay) = a;
    let (bx, by) = b;
    let dx = bx - ax;
    let dy = by - ay;
    let length_sq = dx * dx + dy * dy;
    if length_sq == 0.0 {
        return ((px - ax).hypot(py - ay), 0.0);
    }
    let t = (((px - ax) * dx + (py - ay) * dy) / length_sq).clamp(0.0, 1.0);
    let cx = ax + t * dx;
    let cy = ay + t * dy;
    ((px - cx).hypot(py - cy), t)
}

fn nearest_vertex(px: f64, py: f64, points: &[(f64, f64)], count: usize) -> Option<usize> {
    let limit = count.min(points.len());
    let mut best: Option<(f64, usize)> = None;
    for (index, &(x, y)) in points.iter().take(limit).enumerate() {
        let distance = (px - x).hypot(py - y);
        if best.is_none_or(|(best_distance, _)| distance < best_distance) {
            best = Some((distance, index));
        }
    }
    best.map(|(_, index)| index)
}

fn hit_mark(mark: &MarkGeometry, x: f64, y: f64, tolerance: f64) -> Option<String> {
    if mark.rows.is_empty() {
        return None;
    }
    match &mark.geometry {
        Geometry::Rect {
            x: rx,
            y: ry,
            width,
            height,
        } => {
            if x >= rx - tolerance
                && x <= rx + width + tolerance
                && y >= ry - tolerance
                && y <= ry + height + tolerance
            {
                Some(mark.rows[0].clone())
            } else {
                None
            }
        }
        Geometry::Circle { cx, cy, r } => {
            let radius = r + tolerance;
            if radius >= 0.0 && (x - cx).hypot(y - cy) <= radius {
                Some(mark.rows[0].clone())
            } else {
                None
            }
        }
        Geometry::Polyline { points } => {
            if points.is_empty() {
                return None;
            }
            let mut best: Option<(f64, usize)> = None;
            if points.len() == 1 {
                let distance = (x - points[0].0).hypot(y - points[0].1);
                best = Some((distance, 0));
            } else {
                for index in 0..points.len() - 1 {
                    let (distance, t) = segment_distance(x, y, points[index], points[index + 1]);
                    if best.is_none_or(|(best_distance, _)| distance < best_distance) {
                        let vertex = if t < 0.5 { index } else { index + 1 };
                        best = Some((distance, vertex));
                    }
                }
            }
            let (distance, vertex) = best?;
            if distance > tolerance {
                return None;
            }
            let row_index = if mark.rows.len() == points.len() {
                vertex
            } else {
                0
            };
            mark.rows.get(row_index).cloned()
        }
        Geometry::Polygon { points } => {
            if points.len() < 3 {
                return None;
            }
            let inside = point_in_polygon(x, y, points);
            let mut near = inside;
            if !near {
                for index in 0..points.len() {
                    let next = (index + 1) % points.len();
                    let (distance, _) = segment_distance(x, y, points[index], points[next]);
                    if distance <= tolerance {
                        near = true;
                        break;
                    }
                }
            }
            if !near {
                return None;
            }
            let row_index = nearest_vertex(x, y, points, mark.rows.len()).unwrap_or(0);
            let row_index = if mark.rows.len() <= points.len() {
                row_index
            } else {
                0
            };
            mark.rows.get(row_index).cloned()
        }
        Geometry::Wedge {
            cx,
            cy,
            r_inner,
            r_outer,
            angle_start,
            angle_end,
        } => {
            let dx = x - cx;
            let dy = y - cy;
            let radius = dx.hypot(dy);
            if radius < (r_inner - tolerance).max(0.0) || radius > r_outer + tolerance {
                return None;
            }
            let span = angle_end - angle_start;
            if span <= 0.0 {
                return None;
            }
            let angle = dy.atan2(dx);
            let delta = (angle - angle_start).rem_euclid(std::f64::consts::TAU);
            let angular_tolerance = if radius > 1e-9 {
                (tolerance / radius).min(std::f64::consts::PI)
            } else {
                std::f64::consts::TAU
            };
            if span + angular_tolerance >= std::f64::consts::TAU
                || delta <= span + angular_tolerance
                || delta >= std::f64::consts::TAU - angular_tolerance
            {
                Some(mark.rows[0].clone())
            } else {
                None
            }
        }
        Geometry::Text { x: tx, y: ty } => {
            if (x - tx).hypot(y - ty) <= tolerance {
                Some(mark.rows[0].clone())
            } else {
                None
            }
        }
    }
}

fn nearest_line_row(scene: &Scene, mark: &MarkGeometry, x: f64, y: f64) -> Option<String> {
    let mut best: Option<(f64, String)> = None;
    for id in &mark.rows {
        let Some(row) = scene.row(id) else {
            continue;
        };
        let Some(x_datum) = row.fields.get(&scene.encoding.x.field) else {
            continue;
        };
        let Some(x_pos) = scene.datum_position("x", x_datum) else {
            continue;
        };
        let Some(y_value) = row
            .fields
            .get(&scene.encoding.y.field)
            .and_then(Datum::as_number)
        else {
            continue;
        };
        let point = match scene.coordinate {
            Coordinate::Cartesian => scene
                .pixel_at_value("y", y_value)
                .map(|py| (x_pos, py)),
            Coordinate::Polar => scene
                .pixel_at_value("y", y_value)
                .and_then(|radius| scene.polar_pixel_at(x_pos, radius)),
        };
        let Some((px, py)) = point else {
            continue;
        };
        let distance = (px - x).hypot(py - y);
        if best.as_ref().is_none_or(|(best_distance, _)| distance < *best_distance) {
            best = Some((distance, id.clone()));
        }
    }
    best.map(|(_, id)| id)
}

impl Scene {
    /// The evaluated row with this id, if it is visible in the scene.
    pub fn row(&self, id: &str) -> Option<&DataRow> {
        self.rows.iter().find(|row| row.id == id)
    }

    /// All marks hit at a view-space point, in draw order (later marks are on top).
    pub fn hit_test_all(&self, x: f64, y: f64, tolerance: f64) -> Vec<Hit> {
        let tolerance = tolerance.max(0.0);
        let mut hits = Vec::new();
        for (index, mark) in self.marks.iter().enumerate() {
            if let Some(row) = hit_mark(mark, x, y, tolerance) {
                let row = if mark.mark == crate::spec::Mark::Line && mark.rows.len() > 1 {
                    nearest_line_row(self, mark, x, y).unwrap_or(row)
                } else {
                    row
                };
                hits.push(Hit {
                    mark: index,
                    row,
                    series: mark.series.clone(),
                });
            }
        }
        hits
    }

    /// The topmost mark hit at a view-space point, with an explicit hit tolerance.
    pub fn hit_test(&self, x: f64, y: f64, tolerance: f64) -> Option<Hit> {
        self.hit_test_all(x, y, tolerance).pop()
    }

    fn continuous_scale(&self, channel: &str) -> Option<(ScaleType, f64, f64, f64, f64)> {
        let scale = self.scales.iter().find(|scale| scale.channel == channel)?;
        if !matches!(
            scale.scale,
            ScaleType::Linear | ScaleType::Log | ScaleType::Sqrt | ScaleType::Time
        ) {
            return None;
        }
        let Domain::Continuous { min, max } = scale.domain else {
            return None;
        };
        let (start, end) = scale.range?;
        if start == end {
            return None;
        }
        if scale.scale == ScaleType::Log && (min <= 0.0 || max <= 0.0) {
            return None;
        }
        Some((scale.scale, min, max, start, end))
    }

    /// Position on a continuous position channel (linear, log, sqrt or time) for a data value.
    /// In cartesian coordinates this is a view pixel; in polar coordinates it is the normalised
    /// `0..=1` radius fraction (combine with [`Scene::polar_pixel_at`] to get a view point).
    /// Returns `None` for other scales, non-positive log values or a degenerate range.
    pub fn pixel_at_value(&self, channel: &str, value: f64) -> Option<f64> {
        let (kind, min, max, start, end) = self.continuous_scale(channel)?;
        if !value.is_finite() {
            return None;
        }
        let t = match kind {
            ScaleType::Log => {
                if value <= 0.0 {
                    return None;
                }
                (value.ln() - min.ln()) / (max.ln() - min.ln())
            }
            ScaleType::Sqrt => {
                if value < 0.0 {
                    return None;
                }
                (value.sqrt() - min.sqrt()) / (max.sqrt() - min.sqrt())
            }
            _ => (value - min) / (max - min),
        };
        Some(start + t * (end - start))
    }

    /// Data value on a continuous position channel at a pixel (cartesian) or at a normalised
    /// `0..=1` axis fraction (polar), clamped to the scale's range.
    pub fn value_at_pixel(&self, channel: &str, pixel: f64) -> Option<f64> {
        let (kind, min, max, start, end) = self.continuous_scale(channel)?;
        if !pixel.is_finite() {
            return None;
        }
        let t = ((pixel - start) / (end - start)).clamp(0.0, 1.0);
        Some(match kind {
            ScaleType::Log => min * (max / min).powf(t),
            ScaleType::Sqrt => {
                let root = min.sqrt() + t * (max.sqrt() - min.sqrt());
                root * root
            }
            _ => min + t * (max - min),
        })
    }

    fn discrete_scale(&self, channel: &str) -> Option<(&[String], f64, f64)> {
        let scale = self.scales.iter().find(|scale| scale.channel == channel)?;
        if !matches!(scale.scale, ScaleType::Band | ScaleType::Point) {
            return None;
        }
        let Domain::Discrete(labels) = &scale.domain else {
            return None;
        };
        let (start, end) = scale.range?;
        if labels.is_empty() || start == end {
            return None;
        }
        Some((labels.as_slice(), start, end))
    }

    /// Position of the centre of a category on a band or point position channel. In cartesian
    /// coordinates this is a view pixel; in polar coordinates it is the normalised `0..=1` angle
    /// fraction.
    pub fn pixel_at_label(&self, channel: &str, label: &str) -> Option<f64> {
        let (labels, start, end) = self.discrete_scale(channel)?;
        let index = labels.iter().position(|existing| existing == label)?;
        let step = (end - start) / labels.len() as f64;
        Some(start + (index as f64 + 0.5) * step)
    }

    /// Category label whose band/point contains a pixel (cartesian) or normalised axis fraction
    /// (polar), clamped to the first/last category outside the scale's range.
    pub fn label_at_pixel(&self, channel: &str, pixel: f64) -> Option<String> {
        let (labels, start, end) = self.discrete_scale(channel)?;
        if !pixel.is_finite() {
            return None;
        }
        let t = ((pixel - start) / (end - start)).clamp(0.0, 1.0);
        let index = ((t * labels.len() as f64).floor() as usize).min(labels.len() - 1);
        Some(labels[index].clone())
    }

    /// Map normalised polar `0..=1` angle and radius fractions to a view pixel. Angle 0 is at
    /// the top and runs clockwise; returns `None` outside polar coordinates.
    pub fn polar_pixel_at(&self, angle_fraction: f64, radius_fraction: f64) -> Option<(f64, f64)> {
        if self.coordinate != crate::spec::Coordinate::Polar
            || !angle_fraction.is_finite()
            || !radius_fraction.is_finite()
        {
            return None;
        }
        let axes = self.polar_axes.as_ref()?;
        let angle = -std::f64::consts::FRAC_PI_2 + angle_fraction * std::f64::consts::TAU;
        let radius = radius_fraction * axes.radius;
        Some((
            axes.center.0 + angle.cos() * radius,
            axes.center.1 + angle.sin() * radius,
        ))
    }

    /// Map a polar category label and continuous value to a view pixel. Useful for anchoring
    /// external overlays/annotations at data positions on pie/rose/radar charts.
    pub fn polar_pixel_at_label(&self, label: &str, value: f64) -> Option<(f64, f64)> {
        if self.coordinate != crate::spec::Coordinate::Polar {
            return None;
        }
        let angle_fraction = self.pixel_at_label("x", label)?;
        let radius_fraction = self.pixel_at_value("y", value)?;
        self.polar_pixel_at(angle_fraction, radius_fraction)
    }

    fn datum_position(&self, channel: &str, datum: &Datum) -> Option<f64> {
        match datum {
            Datum::Number(value) => self.pixel_at_value(channel, *value),
            Datum::Str(label) => {
                if self
                    .scales
                    .iter()
                    .any(|scale| scale.channel == channel && scale.scale == ScaleType::Time)
                {
                    let value = time_ms(datum)?;
                    return self.pixel_at_value(channel, value);
                }
                self.pixel_at_label(channel, label)
            }
            _ => None,
        }
    }

    /// Nearest line/point guide target to the pointer (cartesian vertical x guide or polar
    /// radial category guide). Bars rely on their own mark hit (top-edge/ring guide).
    pub fn guide_hit_row(&self, x: f64, y: f64, tolerance: f64) -> Option<String> {
        let bar_marks: Vec<&MarkGeometry> = self
            .marks
            .iter()
            .filter(|mark| mark.mark == crate::spec::Mark::Bar)
            .collect();
        if !bar_marks.is_empty() {
            return match self.coordinate {
                crate::spec::Coordinate::Cartesian => {
                    if let Some(x_scale) = self.scales.iter().find(|scale| scale.channel == "x")
                        && let Some((x_start, x_end)) = x_scale.range
                    {
                        let (x_min, x_max) = (x_start.min(x_end), x_start.max(x_end));
                        if x < x_min - tolerance || x > x_max + tolerance {
                            return None;
                        }
                    }
                    let mut best: Option<(f64, f64, String)> = None;
                    for mark in bar_marks {
                        let Geometry::Rect {
                            x: bar_x,
                            y: bar_y,
                            width,
                            ..
                        } = &mark.geometry
                        else {
                            continue;
                        };
                        let dy = (*bar_y - y).abs();
                        if dy > tolerance {
                            continue;
                        }
                        let center_dx = (*bar_x + *width / 2.0 - x).abs();
                        if best.as_ref().is_none_or(|(best_dy, best_dx, _)| {
                            (dy, center_dx) < (*best_dy, *best_dx)
                        }) && let Some(row_id) = mark.rows.first()
                        {
                            best = Some((dy, center_dx, row_id.clone()));
                        }
                    }
                    best.map(|(_, _, id)| id)
                }
                crate::spec::Coordinate::Polar => {
                    let axes = self.polar_axes.as_ref()?;
                    let (cx, cy) = axes.center;
                    let radius = (x - cx).hypot(y - cy);
                    if radius > axes.radius + tolerance {
                        return None;
                    }
                    let pointer_angle = (y - cy).atan2(x - cx);
                    let mut best: Option<(f64, f64, String)> = None;
                    for mark in bar_marks {
                        let Geometry::Wedge {
                            cx: wedge_x,
                            cy: wedge_y,
                            r_outer,
                            angle_start,
                            angle_end,
                            ..
                        } = &mark.geometry
                        else {
                            continue;
                        };
                        if (*wedge_x - cx).abs() > 0.5 || (*wedge_y - cy).abs() > 0.5 {
                            continue;
                        }
                        let dr = (radius - *r_outer).abs();
                        if dr > tolerance {
                            continue;
                        }
                        let mid = (*angle_start + *angle_end) / 2.0;
                        let mut d_angle = (pointer_angle - mid).abs();
                        d_angle = d_angle.min(std::f64::consts::TAU - d_angle);
                        if best.as_ref().is_none_or(|(best_dr, best_angle, _)| {
                            (dr, d_angle) < (*best_dr, *best_angle)
                        }) && let Some(row_id) = mark.rows.first()
                        {
                            best = Some((dr, d_angle, row_id.clone()));
                        }
                    }
                    best.map(|(_, _, id)| id)
                }
            };
        }
        let x_field = &self.encoding.x.field;
        match self.coordinate {
            crate::spec::Coordinate::Cartesian => {
                let y_scale = self.scales.iter().find(|scale| scale.channel == "y")?;
                let (y_start, y_end) = y_scale.range?;
                let (y_min, y_max) = (y_start.min(y_end), y_start.max(y_end));
                if y < y_min - tolerance || y > y_max + tolerance {
                    return None;
                }
                if let Some(x_scale) = self.scales.iter().find(|scale| scale.channel == "x")
                    && let Some((x_start, x_end)) = x_scale.range
                {
                    let (x_min, x_max) = (x_start.min(x_end), x_start.max(x_end));
                    if x < x_min - tolerance || x > x_max + tolerance {
                        return None;
                    }
                }
                let mut best: Option<(f64, f64, String)> = None;
                for row in &self.rows {
                    let Some(datum) = row.fields.get(x_field) else {
                        continue;
                    };
                    let Some(px) = self.datum_position("x", datum) else {
                        continue;
                    };
                    let dx = (px - x).abs();
                    let py = row
                        .fields
                        .get(&self.encoding.y.field)
                        .and_then(Datum::as_number)
                        .and_then(|value| self.pixel_at_value("y", value));
                    let dy = py.map(|py| (py - y).abs()).unwrap_or(f64::INFINITY);
                    if best
                        .as_ref()
                        .is_none_or(|(best_dx, best_dy, _)| (dx, dy) < (*best_dx, *best_dy))
                    {
                        best = Some((dx, dy, row.id.clone()));
                    }
                }
                best.map(|(_, _, id)| id)
            }
            crate::spec::Coordinate::Polar => {
                let axes = self.polar_axes.as_ref()?;
                let (cx, cy) = axes.center;
                let dx = x - cx;
                let dy = y - cy;
                let radius = dx.hypot(dy);
                if radius > axes.radius + tolerance || radius < tolerance {
                    return None;
                }
                let pointer_fraction = (dy.atan2(dx) + std::f64::consts::FRAC_PI_2)
                    .rem_euclid(std::f64::consts::TAU)
                    / std::f64::consts::TAU;
                let mut best: Option<(f64, f64, String)> = None;
                for row in &self.rows {
                    let Some(datum) = row.fields.get(x_field) else {
                        continue;
                    };
                    let Some(fraction) = self.datum_position("x", datum) else {
                        continue;
                    };
                    let mut diff = (fraction - pointer_fraction).abs();
                    diff = diff.min(1.0 - diff);
                    let angular = diff * std::f64::consts::TAU * radius;
                    let distance = row
                        .fields
                        .get(&self.encoding.y.field)
                        .and_then(Datum::as_number)
                        .and_then(|value| self.pixel_at_value("y", value))
                        .and_then(|rf| self.polar_pixel_at(fraction, rf))
                        .map(|(px, py)| (px - x).hypot(py - y))
                        .unwrap_or(f64::INFINITY);
                    if best.as_ref().is_none_or(|(best_angular, best_dist, _)| {
                        (angular, distance) < (*best_angular, *best_dist)
                    }) {
                        best = Some((angular, distance, row.id.clone()));
                    }
                }
                best.map(|(_, _, id)| id)
            }
        }
    }
}

fn event_row(scene: &Scene, row: &DataRow) -> EventRow {
    let series = scene
        .series_field
        .as_ref()
        .and_then(|field| row.fields.get(field))
        .map(Datum::label);
    EventRow {
        id: row.id.clone(),
        series,
        fields: row.fields.clone(),
    }
}

/// Handle a legend click at view pixel `point`: hit test the legend laid out at `origin` with
/// `orientation` and `tolerance`, toggle that series in `ReaderState.hidden_series`, and return
/// the next state plus a `LegendToggle` event (or unchanged state / `None` when nothing was hit).
pub fn toggle_legend(
    scene: &Scene,
    style: &Style,
    origin: (f64, f64),
    orientation: LegendOrientation,
    tolerance: f64,
    point: (f64, f64),
    state: &ReaderState,
) -> (ReaderState, Option<Event>) {
    let Some(hit) = scene.hit_test_legend(point.0, point.1, style, origin, orientation, tolerance)
    else {
        return (state.clone(), None);
    };
    toggle_legend_hit(hit, state)
}

/// Like [`toggle_legend`] but hits the wrapped horizontal layout at `max_width`.
pub fn toggle_legend_wrapped(
    scene: &Scene,
    style: &Style,
    origin: (f64, f64),
    max_width: f64,
    tolerance: f64,
    point: (f64, f64),
    state: &ReaderState,
) -> (ReaderState, Option<Event>) {
    let Some(hit) =
        scene.hit_test_legend_wrapped(point.0, point.1, style, origin, max_width, tolerance)
    else {
        return (state.clone(), None);
    };
    toggle_legend_hit(hit, state)
}

fn toggle_legend_hit(
    hit: crate::chrome::LegendHit,
    state: &ReaderState,
) -> (ReaderState, Option<Event>) {
    let hidden = !hit.hidden;
    let mut next = state.clone();
    next.hidden_series.retain(|name| name != &hit.series);
    if hidden {
        next.hidden_series.push(hit.series.clone());
    }
    let event = Event::LegendToggle {
        series: hit.series,
        hidden,
        hidden_series: next.hidden_series.clone(),
    };
    (next, Some(event))
}

/// Apply a keyboard event: returns the next reader state and the events to export. Keyboard
/// navigation is offered only when the spec declares selection or hover; arrow keys move focus
/// through visible rows in scene order (clamped at the ends), Home/End jump to the ends, Escape
/// clears focus, and Enter/Space activate the focused row when selection is declared (single
/// replaces, multi replaces or toggles with `extend`).
pub fn key_event(
    scene: &Scene,
    key: Key,
    extend: bool,
    state: &ReaderState,
) -> (ReaderState, Vec<Event>) {
    let interaction = &scene.controls.interaction;
    if interaction.select.is_none() && !interaction.hover {
        return (state.clone(), Vec::new());
    }
    let rows = &scene.rows;
    let mut next = state.clone();
    let mut out = Vec::new();
    let current = state
        .focus
        .as_deref()
        .and_then(|id| rows.iter().position(|row| row.id == id));
    let set_focus = |index: usize, next: &mut ReaderState, out: &mut Vec<Event>| {
        let row = &rows[index];
        if next.focus.as_deref() == Some(row.id.as_str()) {
            return;
        }
        next.focus = Some(row.id.clone());
        out.push(Event::Focus {
            row: Some(event_row(scene, row)),
        });
    };
    match key {
        Key::ArrowRight | Key::ArrowDown => {
            if !rows.is_empty() {
                let index = current.map_or(0, |index| (index + 1).min(rows.len() - 1));
                set_focus(index, &mut next, &mut out);
            }
        }
        Key::ArrowLeft | Key::ArrowUp => {
            if !rows.is_empty() {
                let index = current.map_or(rows.len() - 1, |index| index.saturating_sub(1));
                set_focus(index, &mut next, &mut out);
            }
        }
        Key::Home => {
            if !rows.is_empty() {
                set_focus(0, &mut next, &mut out);
            }
        }
        Key::End => {
            if !rows.is_empty() {
                set_focus(rows.len() - 1, &mut next, &mut out);
            }
        }
        Key::Escape => {
            if next.focus.is_some() {
                next.focus = None;
                out.push(Event::Focus { row: None });
            }
        }
        Key::Enter | Key::Space => {
            let Some(mode) = interaction.select else {
                return (state.clone(), Vec::new());
            };
            let Some(focus_id) = state.focus.as_deref() else {
                return (state.clone(), Vec::new());
            };
            let Some(row) = rows.iter().find(|row| row.id == focus_id) else {
                return (state.clone(), Vec::new());
            };
            let selection = match mode {
                SelectMode::Single => vec![row.id.clone()],
                SelectMode::Multi if extend => {
                    let mut selection = state.selection.clone();
                    if let Some(position) = selection.iter().position(|id| id == &row.id) {
                        selection.remove(position);
                    } else {
                        selection.push(row.id.clone());
                    }
                    selection
                }
                SelectMode::Multi => vec![row.id.clone()],
            };
            next.selection = selection.clone();
            out.push(Event::Activate {
                row: Some(event_row(scene, row)),
                selection,
                extend,
            });
        }
    }
    (next, out)
}

/// Apply a pointer event: returns the next reader state and the events to export. Unoffered
/// interactions leave the state untouched and emit nothing.
pub fn events(
    scene: &Scene,
    pointer: &PointerEvent,
    state: &ReaderState,
) -> (ReaderState, Vec<Event>) {
    let mut next = state.clone();
    let mut out = Vec::new();
    let interaction = &scene.controls.interaction;
    match pointer {
        PointerEvent::Move { x, y } => {
            if !interaction.hover {
                return (next, out);
            }
            let mut row = scene
                .hit_test(*x, *y, HIT_TOLERANCE)
                .and_then(|hit| scene.row(&hit.row))
                .map(|row| event_row(scene, row));
            if row.is_none() && interaction.tooltip.is_some() {
                row = scene
                    .guide_hit_row(*x, *y, GUIDE_TOLERANCE)
                    .and_then(|id| scene.row(&id))
                    .map(|row| event_row(scene, row));
            }
            next.hover = row.as_ref().map(|row| row.id.clone());
            out.push(Event::Hover { row, x: *x, y: *y });
        }
        PointerEvent::Leave => {
            if !interaction.hover {
                return (next, out);
            }
            next.hover = None;
            out.push(Event::Leave);
        }
        PointerEvent::Click { x, y, extend } => {
            let Some(mode) = interaction.select else {
                return (next, out);
            };
            let row = scene
                .hit_test(*x, *y, HIT_TOLERANCE)
                .and_then(|hit| scene.row(&hit.row))
                .map(|row| event_row(scene, row));
            let selection = match mode {
                SelectMode::Single => row
                    .as_ref()
                    .map(|row| vec![row.id.clone()])
                    .unwrap_or_default(),
                SelectMode::Multi => {
                    let mut current = next.selection.clone();
                    match &row {
                        Some(row) => {
                            if *extend {
                                if let Some(position) = current.iter().position(|id| id == &row.id)
                                {
                                    current.remove(position);
                                } else {
                                    current.push(row.id.clone());
                                }
                            } else {
                                current = vec![row.id.clone()];
                            }
                        }
                        None => {
                            if !*extend {
                                current.clear();
                            }
                        }
                    }
                    current
                }
            };
            next.selection = selection.clone();
            out.push(Event::Select {
                row,
                selection,
                x: *x,
                y: *y,
            });
        }
        PointerEvent::Brush { start, end } | PointerEvent::BrushPreview { start, end } => {
            let Some(axis) = interaction.brush else {
                return (next, out);
            };
            let channel = match axis {
                LayoutAxis::X => "x",
                LayoutAxis::Y => "y",
            };
            let (p0, p1) = match axis {
                LayoutAxis::X => (start.0, end.0),
                LayoutAxis::Y => (start.1, end.1),
            };
            let (Some(v0), Some(v1)) = (
                scene.value_at_pixel(channel, p0),
                scene.value_at_pixel(channel, p1),
            ) else {
                return (next, out);
            };
            let (min, max) = if v0 <= v1 { (v0, v1) } else { (v1, v0) };
            let field = match axis {
                LayoutAxis::X => &scene.encoding.x.field,
                LayoutAxis::Y => &scene.encoding.y.field,
            };
            let mut rows = Vec::new();
            let mut selection = Vec::new();
            for row in &scene.rows {
                if let Some(Datum::Number(value)) = row.fields.get(field)
                    && *value >= min
                    && *value <= max
                {
                    selection.push(row.id.clone());
                    rows.push(event_row(scene, row));
                }
            }
            next.brush = Some(Brush { axis, min, max });
            next.selection = selection.clone();
            if matches!(pointer, PointerEvent::BrushPreview { .. }) {
                out.push(Event::BrushPreview {
                    axis,
                    min,
                    max,
                    rows,
                    start: *start,
                    end: *end,
                });
            } else {
                out.push(Event::Brush {
                    axis,
                    min,
                    max,
                    rows,
                    start: *start,
                    end: *end,
                });
            }
        }
    }
    (next, out)
}


/// Which continuous cartesian axis the pointer is over, if any. A continuous axis owns the
/// plot-projected strip outside the plot rectangle (the axis line, ticks and label margin): the
/// bottom strip is the x axis and the left strip is the y axis. Band/point axes are not zoomable
/// and return `None`; polar coordinates have no cartesian axis strip.
pub fn axis_at_pixel(scene: &Scene, x: f64, y: f64) -> Option<LayoutAxis> {
    if scene.coordinate != Coordinate::Cartesian {
        return None;
    }
    let x_axis = scene.axes.iter().find(|axis| axis.channel == "x")?;
    let y_axis = scene.axes.iter().find(|axis| axis.channel == "y")?;
    let (left, bottom) = x_axis.line.0;
    let (right, _) = x_axis.line.1;
    let (_, top) = y_axis.line.1;
    let x_lo = left.min(right);
    let x_hi = left.max(right);
    let y_lo = top.min(bottom);
    let y_hi = top.max(bottom);
    let x_continuous = scene.continuous_scale("x").is_some();
    let y_continuous = scene.continuous_scale("y").is_some();
    if x_continuous && x >= x_lo && x <= x_hi && y >= bottom && y <= scene.height {
        return Some(LayoutAxis::X);
    }
    if y_continuous && y >= y_lo && y <= y_hi && x >= 0.0 && x <= left {
        return Some(LayoutAxis::Y);
    }
    None
}

fn scale_value_at_fraction(
    kind: ScaleType,
    min: f64,
    max: f64,
    fraction: f64,
) -> Option<f64> {
    let value = match kind {
        ScaleType::Log => min * (max / min).powf(fraction),
        ScaleType::Sqrt => {
            let root = min.sqrt() + fraction * (max.sqrt() - min.sqrt());
            root.max(0.0).powi(2)
        }
        _ => min + fraction * (max - min),
    };
    value.is_finite().then_some(value)
}

/// Wheel-zoom one continuous cartesian axis around a pointer position.
///
/// `factor < 1` zooms in, `factor > 1` zooms out (or restores beyond the current domain); the
/// pointer's data value stays at the same pixel because the new domain endpoints are sampled in
/// transformed scale space through the current scale. Returns the next reader state, or `None`
/// when the axis is not continuous or the result would be degenerate.
pub fn zoom_axis_at_pixel(
    scene: &Scene,
    state: &ReaderState,
    axis: LayoutAxis,
    pixel: f64,
    factor: f64,
) -> Option<ReaderState> {
    if !pixel.is_finite() || !factor.is_finite() || factor <= 0.0 {
        return None;
    }
    let channel = match axis {
        LayoutAxis::X => "x",
        LayoutAxis::Y => "y",
    };
    let (kind, min, max, start, end) = scene.continuous_scale(channel)?;
    if start == end {
        return None;
    }
    let lo = start.min(end);
    let hi = start.max(end);
    let p = pixel.clamp(lo, hi);
    let fraction = (p - start) / (end - start);
    let lower_fraction = fraction - fraction * factor;
    let upper_fraction = fraction + (1.0 - fraction) * factor;
    let new_min = scale_value_at_fraction(kind, min, max, lower_fraction)?;
    let new_max = scale_value_at_fraction(kind, min, max, upper_fraction)?;
    if !new_min.is_finite()
        || !new_max.is_finite()
        || new_min >= new_max
        || (kind == ScaleType::Log && new_min <= 0.0)
    {
        return None;
    }
    let mut next = state.clone();
    let mut zoom = state.zoom.clone().unwrap_or_default();
    let range = AxisRange {
        min: new_min,
        max: new_max,
    };
    match axis {
        LayoutAxis::X => zoom.x = Some(range),
        LayoutAxis::Y => zoom.y = Some(range),
    }
    if zoom.x.is_none() && zoom.y.is_none() {
        next.zoom = None;
    } else {
        next.zoom = Some(zoom);
    }
    Some(next)
}

/// Clear the zoom on one axis, leaving any zoom on the other axis in place.
pub fn reset_axis_zoom(state: &ReaderState, axis: LayoutAxis) -> ReaderState {
    let Some(mut zoom) = state.zoom.clone() else {
        return state.clone();
    };
    match axis {
        LayoutAxis::X => zoom.x = None,
        LayoutAxis::Y => zoom.y = None,
    }
    let mut next = state.clone();
    next.zoom = if zoom.x.is_none() && zoom.y.is_none() {
        None
    } else {
        Some(zoom)
    };
    next
}
