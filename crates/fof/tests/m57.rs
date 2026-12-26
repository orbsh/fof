//! M57 tests: `variance` and `stddev` aggregate and window ops.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::{
    AggregateKind, AggregateOp, Code, Color, Datum, Margin, ReaderState, Spec, Style, View,
    build_scene_with, validate,
};
use serde_json::{Value, json};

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

fn parse(value: Value) -> Spec {
    serde_json::from_value(value).unwrap()
}

fn values(scene: &fof::Scene, field: &str) -> Vec<f64> {
    scene
        .rows
        .iter()
        .map(|row| match row.fields.get(field) {
            Some(Datum::Number(value)) => *value,
            other => panic!("unexpected {field} {other:?}"),
        })
        .collect()
}

#[test]
fn aggregate_variance_and_stddev_use_population_denominator() {
    let spec = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"group": "G", "value": 2}},
            {"id": "b", "fields": {"group": "G", "value": 4}},
            {"id": "c", "fields": {"group": "G", "value": 4}},
            {"id": "d", "fields": {"group": "G", "value": 4}},
            {"id": "e", "fields": {"group": "G", "value": 5}},
            {"id": "f", "fields": {"group": "G", "value": 5}},
            {"id": "g", "fields": {"group": "G", "value": 7}},
            {"id": "h", "fields": {"group": "G", "value": 9}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "group", "scale": "band"},
            "y": {"field": "variance", "scale": "linear"}
        },
        "transforms": [{
            "type": "aggregate",
            "group_by": ["group"],
            "ops": [
                {"op": "variance", "field": "value", "as": "variance"},
                {"op": "std_dev", "field": "value", "as": "stddev"}
            ]
        }]
    }));
    let scene = build_scene_with(
        &spec,
        &spec.data,
        &ReaderState::default(),
        &view(),
        &style(),
    )
    .unwrap();
    assert_eq!(values(&scene, "variance"), vec![4.0]);
    assert_eq!(values(&scene, "stddev"), vec![2.0]);
    let op: AggregateOp =
        serde_json::from_value(json!({"op": "variance", "field": "value", "as": "variance"}))
            .unwrap();
    assert_eq!(op.op, AggregateKind::Variance);
    let op: AggregateOp =
        serde_json::from_value(json!({"op": "std_dev", "field": "value", "as": "stddev"})).unwrap();
    assert_eq!(op.op, AggregateKind::StdDev);
}

#[test]
fn window_variance_and_stddev_track_trailing_window() {
    let spec = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "A", "sales": 10}},
            {"id": "b", "fields": {"month": "B", "sales": 30}},
            {"id": "c", "fields": {"month": "C", "sales": 20}},
            {"id": "d", "fields": {"month": "D", "sales": 40}}
        ]},
        "mark": "line",
        "encoding": {
            "x": {"field": "month", "scale": "point"},
            "y": {"field": "variance", "scale": "linear"}
        },
        "transforms": [
            {"type": "window", "field": "sales", "size": 2, "op": "variance", "as": "variance"},
            {"type": "window", "field": "sales", "size": 2, "op": "std_dev", "as": "stddev"}
        ]
    }));
    let scene = build_scene_with(
        &spec,
        &spec.data,
        &ReaderState::default(),
        &view(),
        &style(),
    )
    .unwrap();
    assert_eq!(values(&scene, "variance"), vec![0.0, 100.0, 25.0, 100.0]);
    assert_eq!(values(&scene, "stddev"), vec![0.0, 10.0, 5.0, 10.0]);
}

#[test]
fn variance_and_stddev_require_numeric_inputs_in_aggregate_and_window() {
    let aggregate = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "A", "sales": 10}},
            {"id": "b", "fields": {"month": "A", "sales": 20}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "variance", "scale": "linear"}
        },
        "transforms": [{
            "type": "aggregate",
            "group_by": ["month"],
            "ops": [{"op": "variance", "field": "month", "as": "variance"}]
        }]
    }));
    let diagnostics = validate(&aggregate).unwrap_err();
    assert!(
        diagnostics.iter().any(|item| {
            item.code == Code::AggregateRequiresNumeric
                && item.path.to_string() == "transforms[0].ops[0].field"
        }),
        "{diagnostics:?}"
    );

    let window = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [{"id": "a", "fields": {"month": "A", "sales": 10}}]},
        "mark": "line",
        "encoding": {
            "x": {"field": "month", "scale": "point"},
            "y": {"field": "stddev", "scale": "linear"}
        },
        "transforms": [{"type": "window", "field": "month", "size": 2, "op": "std_dev", "as": "stddev"}]
    }));
    let diagnostics = validate(&window).unwrap_err();
    assert!(
        diagnostics.iter().any(|item| {
            item.code == Code::WindowRequiresNumeric
                && item.path.to_string() == "transforms[0].field"
        }),
        "{diagnostics:?}"
    );
}
