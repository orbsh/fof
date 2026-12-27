//! v2 overlay slot model (PLAN-v2.md §5): the core exposes anchor/position data for external
//! DOM, images, Leptos or fluxen components; hosts own rendering and asset loading.

use crate::scene::{Geometry, Scene};
use serde::{Deserialize, Serialize};

/// What kind of external content a slot is intended for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OverlayKind {
    Tooltip,
    Legend,
    Annotation,
    Mark,
    Axis,
    Custom(String),
}

/// Optional placement constraints a host should honour when laying out overlay content
/// anchored at a slot (sizes are in view pixels).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OverlayPlacement {
    pub min_width: f64,
    pub min_height: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_width: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_height: Option<f64>,
}

/// An anchored location in scene coordinates plus optional data coordinates and identity.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OverlaySlot {
    pub id: String,
    pub kind: OverlayKind,
    /// Pixel anchor in scene coordinates.
    pub anchor: (f64, f64),
    /// Optional data-space anchor (for example category/value or angle/radius).
    pub data_anchor: Option<(f64, f64)>,
    pub row_id: Option<String>,
    pub series: Option<String>,
    /// Optional placement constraints for host-rendered content.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub placement: Option<OverlayPlacement>,
}

impl OverlaySlot {
    pub fn new(id: impl Into<String>, kind: OverlayKind, anchor: (f64, f64)) -> Self {
        Self {
            id: id.into(),
            kind,
            anchor,
            data_anchor: None,
            row_id: None,
            series: None,
            placement: None,
        }
    }

    pub fn with_data_anchor(mut self, anchor: (f64, f64)) -> Self {
        self.data_anchor = Some(anchor);
        self
    }

    pub fn with_row_id(mut self, row_id: impl Into<String>) -> Self {
        self.row_id = Some(row_id.into());
        self
    }

    pub fn with_series(mut self, series: impl Into<String>) -> Self {
        self.series = Some(series.into());
        self
    }

    pub fn with_placement(mut self, placement: OverlayPlacement) -> Self {
        self.placement = Some(placement);
        self
    }
}

/// An event emitted by a host-mounted overlay back into the workspace event stream.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OverlayEvent {
    pub slot_id: String,
    pub kind: String,
    pub row_id: Option<String>,
}

impl OverlayEvent {
    pub fn new(slot_id: impl Into<String>, kind: impl Into<String>) -> Self {
        Self {
            slot_id: slot_id.into(),
            kind: kind.into(),
            row_id: None,
        }
    }
}

/// Anchor point for a scene mark geometry.
fn geometry_anchor(geometry: &Geometry) -> (f64, f64) {
    match geometry {
        Geometry::Rect {
            x,
            y,
            width,
            height,
        } => (x + width / 2.0, y + height / 2.0),
        Geometry::Circle { cx, cy, .. } => (*cx, *cy),
        Geometry::Polyline { points } | Geometry::Polygon { points } => {
            if points.is_empty() {
                (0.0, 0.0)
            } else {
                let n = points.len() as f64;
                (
                    points.iter().map(|p| p.0).sum::<f64>() / n,
                    points.iter().map(|p| p.1).sum::<f64>() / n,
                )
            }
        }
        Geometry::Wedge {
            cx,
            cy,
            r_inner,
            r_outer,
            angle_start,
            angle_end,
        } => {
            let mid = (angle_start + angle_end) / 2.0;
            let radius = (r_inner + r_outer) / 2.0;
            (cx + mid.cos() * radius, cy + mid.sin() * radius)
        }
        Geometry::Text { x, y } => (*x, *y),
    }
}

/// A source of overlay slots for a rendered scene. Hosts register providers (mark anchors,
/// annotations, legends, custom widgets) and render the combined slot list.
pub trait OverlayProvider {
    fn slots(&self, scene: &Scene) -> Vec<OverlaySlot>;
}

/// Default provider exposing one slot per scene mark (including tooltip/annotation anchors).
pub struct MarkOverlayProvider;

impl OverlayProvider for MarkOverlayProvider {
    fn slots(&self, scene: &Scene) -> Vec<OverlaySlot> {
        mark_overlay_slots(scene)
    }
}

/// Ordered collection of overlay providers; `slots` concatenates their output for a scene.
#[derive(Default)]
pub struct OverlayRegistry {
    providers: Vec<Box<dyn OverlayProvider>>,
}

impl OverlayRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add(&mut self, provider: impl OverlayProvider + 'static) {
        self.providers.push(Box::new(provider));
    }

    pub fn slots(&self, scene: &Scene) -> Vec<OverlaySlot> {
        let mut slots = Vec::new();
        for provider in &self.providers {
            slots.extend(provider.slots(scene));
        }
        slots
    }
}

/// Build one overlay slot per scene mark, anchored at the mark's visual centre. Hosts can use
/// these slots to mount external tooltip/content components at mark positions.
pub fn mark_overlay_slots(scene: &Scene) -> Vec<OverlaySlot> {
    scene
        .marks
        .iter()
        .enumerate()
        .map(|(index, mark)| {
            let mut slot = OverlaySlot::new(
                format!("mark:{index}"),
                OverlayKind::Mark,
                geometry_anchor(&mark.geometry),
            );
            slot.row_id = mark.rows.first().cloned();
            slot.series = mark.series.clone();
            if let Some(row_id) = slot.row_id.as_deref()
                && let Some(row) = scene.row(row_id)
                && let Some(x) = row
                    .fields
                    .get(&scene.encoding.x.field)
                    .and_then(|datum| datum.as_number())
                && let Some(y) = row
                    .fields
                    .get(&scene.encoding.y.field)
                    .and_then(|datum| datum.as_number())
            {
                slot.data_anchor = Some((x, y));
            }
            slot
        })
        .collect()
}
