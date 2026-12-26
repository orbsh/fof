//! M21 tests: `DataDelta` convenience wrapper for transitions.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::{
    Color, DataDelta, Datum, Easing, Margin, ReaderState, Scene, SceneError, Spec, Style,
    Transition, TransitionBaselines, TransitionTiming, View,
};
use serde_json::json;
use std::collections::BTreeMap;

fn style() -> Style {
    Style {
        color_scheme: None,
        font_family: "Test Sans".to_string(),
        font_size: 12.0,
        text_color: Color::rgb(20, 20, 20),
        axis_color: Color::rgb(100, 100, 100),
        axis_width: 1.0,
        tick_length: 4.0,
        label_gap: 5.0,
        series_colors: vec![Color::rgb(30, 80, 200), Color::rgb(200, 80, 30)],
        sequential_colors: None,
        stroke_width: 2.0,
        point_radius: 4.0,
        size_range: (3.0, 9.0),
        grid_color: None,
        grid_width: 1.0,
        donut_hole: 0.0,
        background: None,
        selection_color: None,
        hover_color: None,
        focus_color: None,
    }
}

fn view() -> View {
    View {
        width: 400.0,
        height: 300.0,
        margin: Margin {
            top: 20.0,
            right: 20.0,
            bottom: 40.0,
            left: 50.0,
        },
    }
}

fn timing(duration_ms: f64) -> TransitionTiming {
    TransitionTiming {
        duration_ms,
        easing: Easing::Linear,
    }
}

fn spec(rows: Vec<(&str, &str, f64)>) -> Spec {
    let rows: Vec<_> = rows
        .into_iter()
        .map(|(id, cat, value)| json!({"id": id, "fields": {"cat": cat, "value": value}}))
        .collect();
    serde_json::from_value(json!({
        "coordinate": "cartesian",
        "data": {"rows": rows},
        "mark": "bar",
        "encoding": {
            "x": {"field": "cat", "scale": "band"},
            "y": {"field": "value", "scale": "linear"}
        }
    }))
    .unwrap()
}

fn value_of(scene: &Scene, row_id: &str) -> Option<f64> {
    scene
        .rows
        .iter()
        .find(|row| row.id == row_id)
        .and_then(|row| row.fields.get("value"))
        .and_then(Datum::as_number)
}

#[test]
fn transition_from_delta_interpolates_updates_appends_and_removals() {
    let from = spec(vec![("a", "A", 10.0), ("b", "B", 20.0)]);
    let delta: DataDelta = serde_json::from_value(json!({
        "update": [{"id": "b", "fields": {"cat": "B", "value": 30}}],
        "append": [{"id": "c", "fields": {"cat": "C", "value": 15}}],
        "remove": ["a"]
    }))
    .unwrap();
    let transition = Transition::from_delta(
        &from,
        &delta,
        view(),
        style(),
        ReaderState::default(),
        timing(1000.0),
    )
    .unwrap();

    let start = transition.at(0.0).unwrap();
    assert_eq!(value_of(&start, "a"), Some(10.0));
    assert_eq!(value_of(&start, "b"), Some(20.0));
    assert_eq!(value_of(&start, "c"), Some(0.0));

    let mid = transition.at(500.0).unwrap();
    assert_eq!(value_of(&mid, "a"), Some(5.0));
    assert_eq!(value_of(&mid, "b"), Some(25.0));
    assert_eq!(value_of(&mid, "c"), Some(7.5));

    let target = transition.at(1000.0).unwrap();
    assert_eq!(value_of(&target, "a"), None);
    assert_eq!(value_of(&target, "b"), Some(30.0));
    assert_eq!(value_of(&target, "c"), Some(15.0));
}

#[test]
fn transition_from_delta_composes_with_baselines() {
    let from = spec(vec![("a", "A", 10.0)]);
    let delta: DataDelta = serde_json::from_value(json!({
        "append": [{"id": "b", "fields": {"cat": "B", "value": 30}}]
    }))
    .unwrap();
    let transition = Transition::from_delta(
        &from,
        &delta,
        view(),
        style(),
        ReaderState::default(),
        timing(1000.0),
    )
    .unwrap()
    .with_baselines(TransitionBaselines {
        enter: BTreeMap::from([("value".to_string(), 20.0)]),
        exit: BTreeMap::new(),
    })
    .unwrap();
    assert_eq!(value_of(&transition.at(0.0).unwrap(), "b"), Some(20.0));
    assert_eq!(value_of(&transition.at(500.0).unwrap(), "b"), Some(25.0));
    assert_eq!(value_of(&transition.at(1000.0).unwrap(), "b"), Some(30.0));
}

#[test]
fn invalid_delta_reports_diagnostics_and_leaves_source_untouched() {
    let from = spec(vec![("a", "A", 10.0)]);
    let delta: DataDelta = serde_json::from_value(json!({
        "remove": ["missing"]
    }))
    .unwrap();
    let error = Transition::from_delta(
        &from,
        &delta,
        view(),
        style(),
        ReaderState::default(),
        timing(1000.0),
    )
    .unwrap_err();
    assert!(matches!(error, SceneError::Invalid(ref errors) if !errors.is_empty()));
    assert_eq!(from.data.rows.len(), 1);
    assert_eq!(from.data.rows[0].id, "a");
}

#[test]
fn zero_duration_from_delta_returns_the_target_frame() {
    let from = spec(vec![("a", "A", 10.0)]);
    let delta: DataDelta = serde_json::from_value(json!({
        "update": [{"id": "a", "fields": {"cat": "A", "value": 40}}]
    }))
    .unwrap();
    let transition = Transition::from_delta(
        &from,
        &delta,
        view(),
        style(),
        ReaderState::default(),
        timing(0.0),
    )
    .unwrap();
    assert_eq!(value_of(&transition.at(0.0).unwrap(), "a"), Some(40.0));
}
