//! v2 overlay slot model (PLAN-v2.md §5): the core exposes anchor/position data for external
//! DOM, images, Leptos or fluxen components; hosts own rendering and asset loading.

/// What kind of external content a slot is intended for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OverlayKind {
    Tooltip,
    Legend,
    Annotation,
    Mark,
    Axis,
    Custom(String),
}

/// An anchored location in scene coordinates plus optional data coordinates and identity.
#[derive(Debug, Clone, PartialEq)]
pub struct OverlaySlot {
    pub id: String,
    pub kind: OverlayKind,
    /// Pixel anchor in scene coordinates.
    pub anchor: (f64, f64),
    /// Optional data-space anchor (for example category/value or angle/radius).
    pub data_anchor: Option<(f64, f64)>,
    pub row_id: Option<String>,
    pub series: Option<String>,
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
        }
    }
}

/// An event emitted by a host-mounted overlay back into the workspace event stream.
#[derive(Debug, Clone, PartialEq, Eq)]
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
