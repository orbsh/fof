//! M24 tests: automatic baseline inference from scene geometry.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::{
    Color, Easing, Margin, ReaderState, Scene, Spec, Style, Transition, TransitionBaselines,
    TransitionTiming, View, build_scene,
};
use serde_json::json;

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

fn parse(value: serde_json::Value) -> Spec {
    serde_json::from_value(value).unwrap()
}

fn point_spec(rows: Vec<(&str, &str, f64)>) -> Spec {
    let rows: Vec<_> = rows
        .into_iter()
        .map(|(id, cat, value)| json!({"id": id, "fields": {"cat": cat, "value": value}}))
        .collect();
    parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": rows},
        "mark": "point",
        "encoding": {
            "x": {"field": "cat", "scale": "band"},
            "y": {"field": "value", "scale": "linear"}
        }
    }))
}

fn bar_spec() -> Spec {
    parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"cat": "A", "value": 10}},
            {"id": "b", "fields": {"cat": "B", "value": 20}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "cat", "scale": "band"},
            "y": {"field": "value", "scale": "linear"}
        }
    }))
}

fn build(spec: &Spec) -> Scene {
    build_scene(spec, &view(), &style()).unwrap()
}

fn transition(from: Spec, to: Spec) -> Transition {
    Transition::new(
        from,
        to,
        view(),
        style(),
        ReaderState::default(),
        TransitionTiming {
            duration_ms: 1000.0,
            easing: Easing::Linear,
        },
    )
    .unwrap()
}

#[test]
fn point_chart_y_baseline_is_the_domain_minimum() {
    let scene = build(&point_spec(vec![("a", "A", 10.0), ("b", "B", 20.0)]));
    let baselines = TransitionBaselines::from_scene(&scene);
    assert_eq!(baselines.enter.get("value"), Some(&10.0));
    assert_eq!(baselines.exit.get("value"), Some(&10.0));
    // Band x is discrete, so it is not given a numeric baseline.
    assert!(!baselines.enter.contains_key("cat"));
}

#[test]
fn bar_chart_zero_domain_still_yields_zero_baseline() {
    let scene = build(&bar_spec());
    let baselines = TransitionBaselines::from_scene(&scene);
    assert_eq!(baselines.enter.get("value"), Some(&0.0));
    assert_eq!(baselines.exit.get("value"), Some(&0.0));
}

#[test]
fn linear_scatter_gets_baselines_for_both_position_fields() {
    let spec = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"x": 5, "y": 10}},
            {"id": "b", "fields": {"x": 15, "y": 20}}
        ]},
        "mark": "point",
        "encoding": {
            "x": {"field": "x", "scale": "linear"},
            "y": {"field": "y", "scale": "linear"}
        }
    }));
    let scene = build(&spec);
    let baselines = TransitionBaselines::from_scene(&scene);
    assert_eq!(baselines.enter.get("x"), Some(&5.0));
    assert_eq!(baselines.enter.get("y"), Some(&10.0));
    assert_eq!(baselines.exit.get("x"), Some(&5.0));
    assert_eq!(baselines.exit.get("y"), Some(&10.0));
}

#[test]
fn time_string_fields_are_not_given_numeric_baselines() {
    let spec = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"date": "2024-01-01", "value": 1}},
            {"id": "b", "fields": {"date": "2024-01-11", "value": 2}}
        ]},
        "mark": "point",
        "encoding": {
            "x": {"field": "date", "scale": "time"},
            "y": {"field": "value", "scale": "linear"}
        }
    }));
    let scene = build(&spec);
    let baselines = TransitionBaselines::from_scene(&scene);
    assert!(!baselines.enter.contains_key("date"));
    assert_eq!(baselines.enter.get("value"), Some(&1.0));
}

#[test]
fn inferred_baselines_drive_entering_rows() {
    let from = point_spec(vec![("a", "A", 10.0)]);
    let to = point_spec(vec![("a", "A", 10.0), ("b", "B", 20.0)]);
    let target_scene = build(&to);
    let transition = transition(from, to)
        .with_baselines(TransitionBaselines::from_scene(&target_scene))
        .unwrap();
    let value_of = |scene: &Scene| -> f64 {
        scene
            .rows
            .iter()
            .find(|row| row.id == "b")
            .and_then(|row| row.fields.get("value"))
            .and_then(fof::Datum::as_number)
            .unwrap()
    };
    // Entering b starts at domain min 10 (not zero) and reaches 20 at the target.
    assert_eq!(value_of(&transition.at(0.0).unwrap()), 10.0);
    assert_eq!(value_of(&transition.at(500.0).unwrap()), 15.0);
    assert_eq!(value_of(&transition.at(1000.0).unwrap()), 20.0);
}
