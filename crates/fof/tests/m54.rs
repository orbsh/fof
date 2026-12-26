//! M54 tests: the `median` aggregate and window op.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::{
    AggregateKind, AggregateOp, Code, Color, Datum, Margin, ReaderState, Spec, Style, Transform,
    View, build_scene_with, validate,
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
fn aggregate_median_handles_odd_even_and_single_groups() {
    let spec = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "A", "sales": 10}},
            {"id": "b", "fields": {"month": "A", "sales": 30}},
            {"id": "c", "fields": {"month": "A", "sales": 20}},
            {"id": "d", "fields": {"month": "B", "sales": 5}},
            {"id": "e", "fields": {"month": "B", "sales": 15}},
            {"id": "f", "fields": {"month": "C", "sales": 7}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "median", "scale": "linear"}
        },
        "transforms": [{
            "type": "aggregate",
            "group_by": ["month"],
            "ops": [{"op": "median", "field": "sales", "as": "median"}]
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
    assert_eq!(scene.readout.rows_in, 6);
    assert_eq!(scene.readout.rows_out, 3);
    assert_eq!(values(&scene, "median"), vec![20.0, 10.0, 7.0]);
    let ids: Vec<&str> = scene.rows.iter().map(|row| row.id.as_str()).collect();
    assert_eq!(ids, vec!["A", "B", "C"]);
    let encoded = serde_json::to_value(&spec.transforms[0]).unwrap();
    let roundtrip: Transform = serde_json::from_value(encoded).unwrap();
    assert_eq!(roundtrip, spec.transforms[0]);
    let op: AggregateOp =
        serde_json::from_value(json!({"op": "median", "field": "sales", "as": "median"})).unwrap();
    assert_eq!(op.op, AggregateKind::Median);
}

#[test]
fn window_median_tracks_trailing_window_per_series() {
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
            "y": {"field": "med", "scale": "linear"}
        },
        "transforms": [{"type": "window", "field": "sales", "size": 3, "op": "median", "as": "med"}]
    }));
    let scene = build_scene_with(
        &spec,
        &spec.data,
        &ReaderState::default(),
        &view(),
        &style(),
    )
    .unwrap();
    assert_eq!(values(&scene, "med"), vec![10.0, 20.0, 20.0, 30.0]);
    assert_eq!(values(&scene, "sales"), vec![10.0, 30.0, 20.0, 40.0]);
}

#[test]
fn median_requires_numeric_values_in_aggregate_and_window() {
    let aggregate = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "A", "sales": 10}},
            {"id": "b", "fields": {"month": "A", "sales": 20}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "median", "scale": "linear"}
        },
        "transforms": [{
            "type": "aggregate",
            "group_by": ["month"],
            "ops": [{"op": "median", "field": "month", "as": "median"}]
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
            "y": {"field": "med", "scale": "linear"}
        },
        "transforms": [{"type": "window", "field": "month", "size": 2, "op": "median", "as": "med"}]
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
