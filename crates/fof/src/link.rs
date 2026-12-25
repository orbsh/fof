//! Cross-chart linkage through a local value slot (ADR 0019, extended to multi-field tuples in
//! ADR 0023).
//!
//! The linkage channel is deliberately not a network or a grammar feature: a host owns one
//! [`LinkSlot`] value (field names plus distinct key tuples), derives it from a source chart's
//! selection/brush, and projects it onto other charts' reader state. All functions are pure and
//! can be called from outside; no system state or event loop is involved.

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

fn link_error_at(segment: &str, message: impl Into<String>) -> SceneError {
    SceneError::Render {
        path: Path::new().field("link").field(segment),
        message: message.into(),
    }
}

/// A local linkage slot: an ordered list of field names and the distinct key tuples selected on
/// the source chart, in source row order. A target row matches when all fields equal one tuple.
/// Hosts keep one of these in memory and pass it to linked charts.
#[derive(Debug, Clone, PartialEq)]
pub struct LinkSlot {
    pub fields: Vec<String>,
    pub tuples: Vec<Vec<Datum>>,
}

impl LinkSlot {
    /// Convenience constructor for a single-field slot (each value becomes a one-element tuple).
    pub fn single(field: &str, values: Vec<Datum>) -> Self {
        Self {
            fields: vec![field.to_string()],
            tuples: values.into_iter().map(|value| vec![value]).collect(),
        }
    }

    /// Check the slot shape: non-empty unique fields and tuple lengths matching the field count.
    pub fn validate(&self) -> Result<(), SceneError> {
        validate_slot(self)
    }
}

fn validate_fields(fields: &[String]) -> Result<(), SceneError> {
    if fields.is_empty() {
        return Err(link_error_at(
            "fields",
            "link slot must declare at least one field",
        ));
    }
    for (index, field) in fields.iter().enumerate() {
        if fields[..index].contains(field) {
            return Err(link_error_at(
                "fields",
                format!("link field {field:?} is declared more than once"),
            ));
        }
    }
    Ok(())
}

fn validate_slot(slot: &LinkSlot) -> Result<(), SceneError> {
    validate_fields(&slot.fields)?;
    for tuple in &slot.tuples {
        if tuple.len() != slot.fields.len() {
            return Err(link_error_at(
                "tuples",
                format!(
                    "link tuple has {} values but {} fields are declared",
                    tuple.len(),
                    slot.fields.len()
                ),
            ));
        }
    }
    Ok(())
}

/// Derive a linkage slot from a chart's current selection (brush selections are included because
/// the brush populates the selection). Returns `None` when nothing is selected.
pub fn link_slot_from_selection(
    scene: &Scene,
    state: &ReaderState,
    fields: &[String],
) -> Result<Option<LinkSlot>, SceneError> {
    validate_fields(fields)?;
    let mut tuples: Vec<Vec<Datum>> = Vec::new();
    let mut saw_selected = false;
    for row in &scene.rows {
        if !state.selection.iter().any(|id| id == &row.id) {
            continue;
        }
        saw_selected = true;
        let mut tuple = Vec::with_capacity(fields.len());
        for field in fields {
            let Some(value) = row.fields.get(field) else {
                return Err(link_error(format!(
                    "link field {field:?} is not present in the scene rows"
                )));
            };
            tuple.push(value.clone());
        }
        if !tuples.contains(&tuple) {
            tuples.push(tuple);
        }
    }
    if !saw_selected {
        return Ok(None);
    }
    Ok(Some(LinkSlot {
        fields: fields.to_vec(),
        tuples,
    }))
}

/// Return the row ids of a chart whose field tuple equals one slot tuple, in scene row order.
pub fn linked_rows(scene: &Scene, slot: &LinkSlot) -> Result<Vec<String>, SceneError> {
    validate_slot(slot)?;
    if slot.tuples.is_empty() {
        return Ok(Vec::new());
    }
    let mut rows = Vec::new();
    for row in &scene.rows {
        let mut tuple = Vec::with_capacity(slot.fields.len());
        for field in &slot.fields {
            let Some(value) = row.fields.get(field) else {
                return Err(link_error(format!(
                    "link field {field:?} is not present in the scene rows"
                )));
            };
            tuple.push(value.clone());
        }
        if slot.tuples.contains(&tuple) {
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
