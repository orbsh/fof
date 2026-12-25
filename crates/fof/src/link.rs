//! Cross-chart linkage through a local value slot (ADR 0019).
//!
//! The linkage channel is deliberately not a network or a grammar feature: a host owns one
//! [`LinkSlot`] value (a field name plus distinct linked values), derives it from a source
//! chart's selection/brush, and projects it onto other charts' reader state. All functions are
//! pure and can be called from outside; no system state or event loop is involved.

use crate::data::Datum;
use crate::scene::{Scene, SceneError};
use crate::state::ReaderState;
use crate::validate::Path;

fn link_error(message: impl Into<String>) -> SceneError {
    SceneError::Render {
        path: Path::new().field("link").field("field"),
        message: message.into(),
    }
}

/// A local linkage slot: the linked field name and the distinct values selected on the source
/// chart, in source row order. Hosts keep one of these in memory and pass it to linked charts.
#[derive(Debug, Clone, PartialEq)]
pub struct LinkSlot {
    pub field: String,
    pub values: Vec<Datum>,
}

/// Derive a linkage slot from a chart's current selection (brush selections are included because
/// the brush populates the selection). Returns `None` when nothing is selected.
pub fn link_slot_from_selection(
    scene: &Scene,
    state: &ReaderState,
    field: &str,
) -> Result<Option<LinkSlot>, SceneError> {
    let mut values: Vec<Datum> = Vec::new();
    let mut saw_selected = false;
    for row in &scene.rows {
        if !state.selection.iter().any(|id| id == &row.id) {
            continue;
        }
        saw_selected = true;
        let Some(value) = row.fields.get(field) else {
            return Err(link_error(format!(
                "link field {field:?} is not present in the scene rows"
            )));
        };
        if !values.contains(value) {
            values.push(value.clone());
        }
    }
    if !saw_selected {
        return Ok(None);
    }
    Ok(Some(LinkSlot {
        field: field.to_string(),
        values,
    }))
}

/// Return the row ids of a chart whose `slot.field` value is in the slot, in scene row order.
pub fn linked_rows(scene: &Scene, slot: &LinkSlot) -> Result<Vec<String>, SceneError> {
    if slot.values.is_empty() {
        return Ok(Vec::new());
    }
    let mut rows = Vec::new();
    for row in &scene.rows {
        let Some(value) = row.fields.get(&slot.field) else {
            return Err(link_error(format!(
                "link field {:?} is not present in the scene rows",
                slot.field
            )));
        };
        if slot.values.contains(value) {
            rows.push(row.id.clone());
        }
    }
    Ok(rows)
}

/// Apply a linkage slot to a target chart's reader state: the selection becomes the linked rows
/// (or empty when the slot is `None`) and any active brush is cleared. Other state fields are
/// preserved. Applying linkage emits no events, so linked charts do not feed back into each other.
pub fn state_with_link(
    scene: &Scene,
    state: &ReaderState,
    slot: Option<&LinkSlot>,
) -> Result<ReaderState, SceneError> {
    let selection = match slot {
        Some(slot) => linked_rows(scene, slot)?,
        None => Vec::new(),
    };
    let mut next = state.clone();
    next.selection = selection;
    next.brush = None;
    Ok(next)
}
