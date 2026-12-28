//! Reader state (ADR 0009): the presentation choices a reader makes on a figure — coordinate,
//! mark, stack mode, hidden series and per-series overrides. State is a value (ADR 0002):
//! callers pass a complete state to every build; it is snapshottable, settable and replayable.

use crate::scene::Color;
use crate::spec::{Coordinate, Data, LayoutAxis, Mark, StackMode};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// A reader's presentation state. Absent fields mean "no choice": the spec's own value stands.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "acc-carrier", derive(acc_derive::AccWire))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ReaderState {
    /// Coordinate choice; any coordinate is accepted (an incompatible combination falls back).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coordinate: Option<Coordinate>,
    /// Mark choice; any mark is accepted (an incompatible combination falls back).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mark: Option<Mark>,
    /// Stack mode choice; must be offered by the spec's presentation when it differs from the
    /// spec's own stack transform.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stack: Option<StackMode>,
    /// Reader fill toggle override; absent uses the mark default (and `spec.line.fill` for lines).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fill: Option<bool>,
    /// Reader stroke toggle override; absent uses the mark default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stroke: Option<bool>,
    /// Selected row ids (row identity is the row's `data.id`); order is first selection order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub selection: Vec<String>,
    /// Row id under the pointer, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hover: Option<String>,
    /// Row id with keyboard focus, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub focus: Option<String>,
    /// Active range brush on a linear position axis.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub brush: Option<Brush>,
    /// Series labels hidden by the reader (the declared series field's values).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hidden_series: Vec<String>,
    /// Per-series presentation overrides; series are named by their label.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub overrides: Vec<SeriesOverride>,
    /// Reader zoom on continuous position axes (wheel zoom, anchored at the cursor).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zoom: Option<AxisZoom>,
}

/// Reader zoom ranges on continuous position axes, in raw data units (screen `x`/`y`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "acc-carrier", derive(acc_derive::AccWire))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct AxisZoom {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x: Option<AxisRange>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub y: Option<AxisRange>,
}

/// One zoomed data domain on a continuous axis.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "acc-carrier", derive(acc_derive::AccWire))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct AxisRange {
    pub min: f64,
    pub max: f64,
}

/// A range brush on one linear position axis, in data units (min <= max).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "acc-carrier", derive(acc_derive::AccWire))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Brush {
    pub axis: LayoutAxis,
    pub min: f64,
    pub max: f64,
}

impl ReaderState {
    /// Drop selection, hover and focus ids that no longer exist in `data`, and deduplicate
    /// selection while preserving order (ADR 0010). Presentation choices and the brush range
    /// stand. Whole-spec replacement follows the same rule: ids still present survive, absent ids
    /// are pruned.
    pub fn retain_rows(&self, data: &Data) -> ReaderState {
        let ids: BTreeSet<&str> = data.rows.iter().map(|row| row.id.as_str()).collect();
        let mut seen: BTreeSet<&str> = BTreeSet::new();
        let selection = self
            .selection
            .iter()
            .filter(|id| ids.contains(id.as_str()) && seen.insert(id.as_str()))
            .cloned()
            .collect();
        let hover = self.hover.clone().filter(|id| ids.contains(id.as_str()));
        let focus = self.focus.clone().filter(|id| ids.contains(id.as_str()));
        ReaderState {
            selection,
            hover,
            focus,
            ..self.clone()
        }
    }
}

/// Per-series override of colour and/or mark. Per-series mark overrides that differ from the
/// effective mark are refused by the scene builder in this revision.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "acc-carrier", derive(acc_derive::AccWire))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct SeriesOverride {
    pub series: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<Color>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mark: Option<Mark>,
}
