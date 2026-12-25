//! Small-multiples composition (ADR 0012): several figures laid out in a grid.
//!
//! Facets stay outside the grammar (ADR 0003): a caller partitions the data table by a field and
//! composes the resulting panel scenes. Each panel is a complete scene built from the same spec,
//! reader state and style; the composition translates each panel's paint list and mark geometry
//! into the grid and exposes the flattened lists for host backends.

use crate::scene::{
    Element, Geometry, MarkGeometry, Scene, SceneError, Style, View, build_scene_with,
};
use crate::spec::{Data, Row, Spec, Value};
use crate::state::ReaderState;
use crate::validate::Path;

/// Grid layout for small multiples.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GridLayout {
    /// Panels per row; must be at least 1.
    pub columns: usize,
    /// Space between panels in pixels; must be finite and non-negative.
    pub gap: f64,
}

/// One panel of a composition: the facet label, the grid cell and the panel's local scene.
#[derive(Debug, Clone, PartialEq)]
pub struct Panel {
    pub key: String,
    pub column: usize,
    pub row: usize,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub scene: Scene,
}

/// A composed grid of figures: panel records plus the translated paint list and marks.
#[derive(Debug, Clone, PartialEq)]
pub struct Composition {
    pub width: f64,
    pub height: f64,
    pub columns: usize,
    pub gap: f64,
    pub panels: Vec<Panel>,
    /// All panels' elements translated into composition coordinates, in panel order.
    pub elements: Vec<Element>,
    /// All panels' mark geometries translated into composition coordinates.
    pub marks: Vec<MarkGeometry>,
}

fn scalar_label(value: &Value) -> Option<String> {
    match value {
        Value::Null => Some("null".to_string()),
        Value::Bool(value) => Some(value.to_string()),
        Value::Int(value) => Some(value.to_string()),
        Value::Uint(value) => Some(value.to_string()),
        Value::Float(value) => Some(value.to_string()),
        Value::Str(value) => Some(value.clone()),
        Value::Bytes(_) | Value::List(_) | Value::Map(_) => None,
    }
}

fn facet_label(row: &Row, field: &str) -> Option<String> {
    let Value::Map(pairs) = &row.fields else {
        return None;
    };
    let value = pairs
        .iter()
        .find(|(key, _)| key == field)
        .map(|(_, value)| value)?;
    scalar_label(value)
}

fn translate_point(point: (f64, f64), dx: f64, dy: f64) -> (f64, f64) {
    (point.0 + dx, point.1 + dy)
}

fn translate_element(element: &Element, dx: f64, dy: f64) -> Element {
    match element {
        Element::Rect {
            x,
            y,
            width,
            height,
            fill,
            stroke,
            stroke_width,
        } => Element::Rect {
            x: x + dx,
            y: y + dy,
            width: *width,
            height: *height,
            fill: *fill,
            stroke: *stroke,
            stroke_width: *stroke_width,
        },
        Element::Line {
            x1,
            y1,
            x2,
            y2,
            stroke,
            stroke_width,
        } => Element::Line {
            x1: x1 + dx,
            y1: y1 + dy,
            x2: x2 + dx,
            y2: y2 + dy,
            stroke: *stroke,
            stroke_width: *stroke_width,
        },
        Element::Polyline {
            points,
            stroke,
            stroke_width,
        } => Element::Polyline {
            points: points
                .iter()
                .map(|&point| translate_point(point, dx, dy))
                .collect(),
            stroke: *stroke,
            stroke_width: *stroke_width,
        },
        Element::Polygon { points, fill } => Element::Polygon {
            points: points
                .iter()
                .map(|&point| translate_point(point, dx, dy))
                .collect(),
            fill: *fill,
        },
        Element::Circle { cx, cy, r, fill } => Element::Circle {
            cx: cx + dx,
            cy: cy + dy,
            r: *r,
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
            x: x + dx,
            y: y + dy,
            text: text.clone(),
            anchor: *anchor,
            size: *size,
            fill: *fill,
        },
    }
}

fn translate_geometry(geometry: &Geometry, dx: f64, dy: f64) -> Geometry {
    match geometry {
        Geometry::Rect {
            x,
            y,
            width,
            height,
        } => Geometry::Rect {
            x: x + dx,
            y: y + dy,
            width: *width,
            height: *height,
        },
        Geometry::Circle { cx, cy, r } => Geometry::Circle {
            cx: cx + dx,
            cy: cy + dy,
            r: *r,
        },
        Geometry::Polyline { points } => Geometry::Polyline {
            points: points
                .iter()
                .map(|&point| translate_point(point, dx, dy))
                .collect(),
        },
        Geometry::Polygon { points } => Geometry::Polygon {
            points: points
                .iter()
                .map(|&point| translate_point(point, dx, dy))
                .collect(),
        },
        Geometry::Wedge {
            cx,
            cy,
            r_inner,
            r_outer,
            angle_start,
            angle_end,
        } => Geometry::Wedge {
            cx: cx + dx,
            cy: cy + dy,
            r_inner: *r_inner,
            r_outer: *r_outer,
            angle_start: *angle_start,
            angle_end: *angle_end,
        },
        Geometry::Text { x, y } => Geometry::Text {
            x: x + dx,
            y: y + dy,
        },
    }
}

impl Composition {
    /// Render the composition with the SVG backend.
    pub fn to_svg(&self, style: &Style) -> String {
        crate::svg::elements_to_svg(self.width, self.height, &self.elements, style)
    }

    /// Render the composition with the PNG backend (feature `png`).
    #[cfg(feature = "png")]
    pub fn to_png(&self, font_data: &[u8]) -> Result<Vec<u8>, crate::png::PngError> {
        crate::png::elements_to_png(self.width, self.height, &self.elements, font_data)
    }
}

/// Partition `data` by `facet_field` (first-appearance label order), build one scene per panel
/// with the same spec, reader state, view, and style, and lay the panels into a grid.
pub fn small_multiples(
    spec: &Spec,
    data: &Data,
    state: &ReaderState,
    facet_field: &str,
    view: View,
    layout: GridLayout,
    style: &Style,
) -> Result<Composition, SceneError> {
    if layout.columns == 0 {
        return Err(SceneError::Render {
            path: Path::new().field("layout").field("columns"),
            message: "columns must be at least 1".to_string(),
        });
    }
    if !layout.gap.is_finite() || layout.gap < 0.0 {
        return Err(SceneError::Render {
            path: Path::new().field("layout").field("gap"),
            message: "gap must be finite and non-negative".to_string(),
        });
    }
    let mut groups: Vec<(String, Vec<Row>)> = Vec::new();
    for row in &data.rows {
        let label = facet_label(row, facet_field).ok_or_else(|| SceneError::Render {
            path: Path::new().field("facet").field(facet_field),
            message: format!(
                "facet field {facet_field:?} is missing or not a scalar in row {:?}",
                row.id
            ),
        })?;
        if let Some((_, rows)) = groups.iter_mut().find(|(key, _)| key == &label) {
            rows.push(row.clone());
        } else {
            groups.push((label, vec![row.clone()]));
        }
    }

    let columns_used = layout.columns.min(groups.len().max(1));
    let panel_count = groups.len();
    let row_count = panel_count.div_ceil(layout.columns);
    let width = if panel_count == 0 {
        0.0
    } else {
        columns_used as f64 * view.width + (columns_used.saturating_sub(1)) as f64 * layout.gap
    };
    let height = if panel_count == 0 {
        0.0
    } else {
        row_count as f64 * view.height + (row_count.saturating_sub(1)) as f64 * layout.gap
    };

    let mut panels = Vec::with_capacity(panel_count);
    let mut elements = Vec::new();
    let mut marks = Vec::new();
    for (index, (key, rows)) in groups.into_iter().enumerate() {
        let column = index % layout.columns;
        let row_index = index / layout.columns;
        let x = column as f64 * (view.width + layout.gap);
        let y = row_index as f64 * (view.height + layout.gap);
        let panel_data = Data { rows };
        let scene = build_scene_with(spec, &panel_data, state, &view, style)?;
        elements.extend(
            scene
                .elements
                .iter()
                .map(|element| translate_element(element, x, y)),
        );
        marks.extend(scene.marks.iter().map(|mark| MarkGeometry {
            mark: mark.mark,
            rows: mark.rows.clone(),
            series: mark.series.clone(),
            geometry: translate_geometry(&mark.geometry, x, y),
            selected: mark.selected,
            hovered: mark.hovered,
            focused: mark.focused,
        }));
        panels.push(Panel {
            key,
            column,
            row: row_index,
            x,
            y,
            width: view.width,
            height: view.height,
            scene,
        });
    }
    Ok(Composition {
        width,
        height,
        columns: layout.columns,
        gap: layout.gap,
        panels,
        elements,
        marks,
    })
}
