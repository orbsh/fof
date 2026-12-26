//! M56 tests: `first` and `last` aggregate and window ops.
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
fn aggregate_first_and_last_keep_group_edge_values() {
    let spec = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "A", "sales": 10, "label": "first-a"}},
            {"id": "b", "fields": {"month": "A", "sales": 30, "label": "mid-a"}},
            {"id": "c", "fields": {"month": "A", "sales": 20, "label": "last-a"}},
            {"id": "d", "fields": {"month": "B", "sales": 5, "label": "only-b"}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "first", "scale": "linear"}
        },
        "transforms": [{
            "type": "aggregate",
            "group_by": ["month"],
            "ops": [
                {"op": "first", "field": "sales", "as": "first"},
                {"op": "last", "field": "sales", "as": "last"},
                {"op": "first", "field": "label", "as": "first_label"},
                {"op": "last", "field": "label", "as": "last_label"}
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
    assert_eq!(scene.rows.len(), 2);
    assert_eq!(values(&scene, "first"), vec![10.0, 5.0]);
    assert_eq!(values(&scene, "last"), vec![20.0, 5.0]);
    assert_eq!(
        scene.rows[0].fields.get("first_label"),
        Some(&Datum::Str("first-a".to_string()))
    );
    assert_eq!(
        scene.rows[0].fields.get("last_label"),
        Some(&Datum::Str("last-a".to_string()))
    );
    let op: AggregateOp =
        serde_json::from_value(json!({"op": "first", "field": "sales", "as": "first"})).unwrap();
    assert_eq!(op.op, AggregateKind::First);
    let op: AggregateOp =
        serde_json::from_value(json!({"op": "last", "field": "sales", "as": "last"})).unwrap();
    assert_eq!(op.op, AggregateKind::Last);
}

#[test]
fn window_first_and_last_track_trailing_window_edges() {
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
            "y": {"field": "first", "scale": "linear"}
        },
        "transforms": [
            {"type": "window", "field": "sales", "size": 2, "op": "first", "as": "first"},
            {"type": "window", "field": "sales", "size": 2, "op": "last", "as": "last"}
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
    assert_eq!(values(&scene, "first"), vec![10.0, 10.0, 30.0, 20.0]);
    assert_eq!(values(&scene, "last"), vec![10.0, 30.0, 20.0, 40.0]);
}

#[test]
fn first_and_last_require_input_fields_and_keep_profile_numeric_when_input_is() {
    let missing = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [{"id": "a", "fields": {"month": "A", "sales": 10}}]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "sales", "scale": "linear"}
        },
        "transforms": [{
            "type": "aggregate",
            "group_by": ["month"],
            "ops": [{"op": "first", "as": "first"}]
        }]
    }));
    let diagnostics = validate(&missing).unwrap_err();
    assert!(
        diagnostics.iter().any(|item| {
            item.code == Code::AggregateFieldRequired
                && item.path.to_string() == "transforms[0].ops[0]"
        }),
        "{diagnostics:?}"
    );

    let categorical = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [{"id": "a", "fields": {"month": "A", "label": "x"}}]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "month", "scale": "linear"}
        },
        "transforms": [{
            "type": "aggregate",
            "group_by": ["month"],
            "ops": [{"op": "first", "field": "label", "as": "label_first"}]
        }]
    }));
    // Non-numeric first/last is legal in aggregate; the invalid encoding is the only error.
    let diagnostics = validate(&categorical).unwrap_err();
    assert!(
        !diagnostics
            .iter()
            .any(|item| item.code == Code::AggregateRequiresNumeric),
        "{diagnostics:?}"
    );
}
