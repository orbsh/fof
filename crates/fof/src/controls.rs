//! v2 chart-embedded control model (PLAN-v2.md §3): controls are pure read-only descriptors
//! derived from the shared workspace state plus the base spec/reader, so a host renders them
//! without keeping a second palette/presentation copy. External changes update the same state
//! and therefore the next control snapshot.

use crate::color::{ColorScheme, ColorSchemeError};
use crate::data::rows_from_data;
use crate::scene::Color;
use crate::spec::{
    Coordinate, Data, Mark, Predicate, Presentation, ScaleType, SortKey, SortOrder, Spec, StackMode,
};
use crate::state::ReaderState;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// One selectable option in a control.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ControlOption<T> {
    pub value: T,
    pub label: String,
    pub selected: bool,
}

/// A select control with its currently effective value and allowed options.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SelectControl<T> {
    pub value: T,
    pub options: Vec<ControlOption<T>>,
}

fn coordinate_label(coordinate: Coordinate) -> &'static str {
    match coordinate {
        Coordinate::Cartesian => "Cartesian",
        Coordinate::Polar => "Polar",
    }
}

fn mark_label(mark: Mark) -> &'static str {
    match mark {
        Mark::Bar => "Bar",
        Mark::Line => "Line",
        Mark::Point => "Point",
        Mark::Rect => "Rect",
        Mark::Rule => "Rule",
        Mark::Text => "Text",
    }
}

fn stack_label(stack: StackMode) -> &'static str {
    match stack {
        StackMode::Off => "Off",
        StackMode::X => "X",
        StackMode::Y => "Y",
    }
}

impl<T: Copy + PartialEq> SelectControl<T> {
    fn new(value: T, options: Vec<(T, &str)>) -> Self {
        Self {
            value,
            options: options
                .into_iter()
                .map(|(option, label)| ControlOption {
                    value: option,
                    label: label.to_string(),
                    selected: option == value,
                })
                .collect(),
        }
    }
}

/// A continuous slider control (for example colour lightness/chroma).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SliderControl {
    pub value: f64,
    pub min: f64,
    pub max: f64,
    pub step: f64,
}

/// One category colour control showing the generated colour and whether it is pinned.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CategoryColorControl {
    pub category: String,
    pub color: Color,
    pub overridden: bool,
}

/// One legend visibility toggle.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LegendControl {
    pub series: String,
    pub hidden: bool,
}

/// One table column control: visibility in the current projection plus active sort indicator.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TableColumnControl {
    pub field: String,
    pub visible: bool,
    pub sort: Option<SortOrder>,
}

/// Table-side control descriptors derived from the shared table view state and data. Hosts
/// dispatch `SetTableProjection`/`SetTableSort`/`SetTablePage`/`SetTablePageSize`/`SetTableFilter`
/// and re-read `WorkspaceState::table_controls` after each update.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TableControls {
    pub columns: Vec<TableColumnControl>,
    pub sort: Vec<SortKey>,
    pub page: usize,
    pub page_size: usize,
    pub page_size_options: Vec<usize>,
    pub total_rows: usize,
    pub total_pages: usize,
    pub local_filter: Option<Predicate>,
    pub page_scope: bool,
}

/// Complete descriptor set for chart-embedded controls. Hosts dispatch the corresponding
/// `WorkspaceAction`s (`SetCoordinate`, `SetMark`, `SetStack`, `SetColorParams`,
/// `SetColorOverride`, `ToggleSeries`) and re-read this snapshot after each state update.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChartControls {
    pub coordinate: SelectControl<Coordinate>,
    pub mark: SelectControl<Mark>,
    pub stack: SelectControl<StackMode>,
    pub lightness: SliderControl,
    pub chroma: SliderControl,
    pub categories: Vec<CategoryColorControl>,
    pub legend: Vec<LegendControl>,
}

/// Category names for legend/colour controls: declared series values plus any discrete
/// (`band`/`point`) colour-channel values, sorted deterministically.
pub(crate) fn category_names(spec: &Spec, data: &Data) -> Vec<String> {
    let mut fields: Vec<String> = spec
        .series
        .iter()
        .map(|series| series.field.clone())
        .collect();
    if let Some(color) = &spec.encoding.color
        && matches!(color.scale, ScaleType::Band | ScaleType::Point)
        && !fields.contains(&color.field)
    {
        fields.push(color.field.clone());
    }
    let mut names = std::collections::BTreeSet::new();
    for row in rows_from_data(data) {
        for field in &fields {
            if let Some(value) = row.fields.get(field) {
                names.insert(value.label());
            }
        }
    }
    names.into_iter().collect()
}

impl ChartControls {
    /// Build a control snapshot directly from a spec/reader/style colour scheme (without a
    /// `WorkspaceState`), for hosts that mount a single chart.
    pub fn for_spec(
        spec: &Spec,
        reader: &ReaderState,
        scheme: &ColorScheme,
    ) -> Result<Self, ColorSchemeError> {
        let coordinate = reader.coordinate.unwrap_or(spec.coordinate);
        let mark = reader.mark.unwrap_or(spec.mark);
        let stack = reader.stack.unwrap_or(StackMode::Off);
        let categories = category_names(spec, &spec.data);
        Self::build(
            coordinate,
            mark,
            stack,
            &spec.presentation,
            scheme,
            categories,
            &reader.hidden_series,
        )
    }

    /// Build the control snapshot from the effective presentation, colour scheme and categories.
    pub(crate) fn build(
        coordinate: Coordinate,
        mark: Mark,
        stack: StackMode,
        presentation: &Presentation,
        scheme: &crate::color::ColorScheme,
        categories: impl IntoIterator<Item = String>,
        hidden_series: &[String],
    ) -> Result<Self, ColorSchemeError> {
        let names: BTreeSet<String> = categories.into_iter().collect();
        let colors = scheme.category_colors(names.iter().map(String::as_str))?;
        let categories = names
            .iter()
            .filter_map(|name| {
                colors.get(name).map(|color| CategoryColorControl {
                    category: name.clone(),
                    color: *color,
                    overridden: scheme.overrides.contains_key(name),
                })
            })
            .collect();
        let legend = names
            .iter()
            .map(|name| LegendControl {
                series: name.clone(),
                hidden: hidden_series.contains(name),
            })
            .collect();
        let mut coordinate_options = vec![(coordinate, coordinate_label(coordinate))];
        for offered in &presentation.coordinates {
            if !coordinate_options
                .iter()
                .any(|(existing, _)| existing == offered)
            {
                coordinate_options.push((*offered, coordinate_label(*offered)));
            }
        }
        let mut mark_options = vec![(mark, mark_label(mark))];
        for offered in &presentation.marks {
            if !mark_options.iter().any(|(existing, _)| existing == offered) {
                mark_options.push((*offered, mark_label(*offered)));
            }
        }
        let mut stack_options = vec![(StackMode::Off, "Off")];
        for offered in &presentation.stack {
            if !stack_options
                .iter()
                .any(|(existing, _)| existing == offered)
            {
                stack_options.push((*offered, stack_label(*offered)));
            }
        }
        if !stack_options.iter().any(|(existing, _)| *existing == stack) {
            stack_options.push((stack, stack_label(stack)));
        }
        Ok(Self {
            coordinate: SelectControl::new(coordinate, coordinate_options),
            mark: SelectControl::new(mark, mark_options),
            stack: SelectControl::new(stack, stack_options),
            lightness: SliderControl {
                value: scheme.lightness,
                min: 0.0,
                max: 1.0,
                step: 0.02,
            },
            chroma: SliderControl {
                value: scheme.chroma,
                min: 0.0,
                max: 0.4,
                step: 0.01,
            },
            categories,
            legend,
        })
    }
}
