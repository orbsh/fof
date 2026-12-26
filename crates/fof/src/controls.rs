//! v2 chart-embedded control model (PLAN-v2.md §3): controls are pure read-only descriptors
//! derived from the shared workspace state plus the base spec/reader, so a host renders them
//! without keeping a second palette/presentation copy. External changes update the same state
//! and therefore the next control snapshot.

use crate::color::ColorSchemeError;
use crate::scene::Color;
use crate::spec::{Coordinate, Mark, StackMode};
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

impl ChartControls {
    /// Build the control snapshot from the effective presentation, colour scheme and categories.
    pub(crate) fn build(
        coordinate: Coordinate,
        mark: Mark,
        stack: StackMode,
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
        Ok(Self {
            coordinate: SelectControl::new(
                coordinate,
                vec![
                    (Coordinate::Cartesian, "Cartesian"),
                    (Coordinate::Polar, "Polar"),
                ],
            ),
            mark: SelectControl::new(
                mark,
                vec![
                    (Mark::Bar, "Bar"),
                    (Mark::Line, "Line"),
                    (Mark::Point, "Point"),
                    (Mark::Rect, "Rect"),
                    (Mark::Rule, "Rule"),
                    (Mark::Text, "Text"),
                ],
            ),
            stack: SelectControl::new(
                stack,
                vec![
                    (StackMode::Off, "Off"),
                    (StackMode::X, "X"),
                    (StackMode::Y, "Y"),
                ],
            ),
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
