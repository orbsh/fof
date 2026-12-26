//! M64 tests: the `mode` aggregate and window op.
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
fn aggregate_mode_picks_most_frequent_datum_with_earliest_tie() {
    let categorical = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"group": "A", "region": "east", "sales": 5}},
            {"id": "b", "fields": {"group": "A", "region": "west", "sales": 7}},
            {"id": "c", "fields": {"group": "A", "region": "east", "sales": 5}},
            {"id": "d", "fields": {"group": "B", "region": "north", "sales": 4}},
            {"id": "e", "fields": {"group": "B", "region": "south", "sales": 3}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "group", "scale": "band"},
            "y": {"field": "sales", "scale": "linear"},
            "color": {"field": "region_mode", "scale": "band"}
        },
        "transforms": [{
            "type": "aggregate",
            "group_by": ["group"],
            "ops": [
                {"op": "mode", "field": "region", "as": "region_mode"},
                {"op": "max", "field": "sales", "as": "sales"}
            ]
        }]
    }));
    let scene = build_scene_with(
        &categorical,
        &categorical.data,
        &ReaderState::default(),
        &view(),
        &style(),
    )
    .unwrap();
    assert_eq!(
        scene.rows[0].fields.get("region_mode"),
        Some(&Datum::Str("east".to_string()))
    );
    assert_eq!(
        scene.rows[1].fields.get("region_mode"),
        Some(&Datum::Str("north".to_string()))
    );

    let spec = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"group": "A", "month": "Jan", "sales": 5}},
            {"id": "b", "fields": {"group": "A", "month": "Feb", "sales": 7}},
            {"id": "c", "fields": {"group": "A", "month": "Jan", "sales": 5}},
            {"id": "d", "fields": {"group": "B", "month": "Mar", "sales": 4}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "group", "scale": "band"},
            "y": {"field": "sales_mode", "scale": "linear"}
        },
        "transforms": [{
            "type": "aggregate",
            "group_by": ["group"],
            "ops": [
                {"op": "mode", "field": "month", "as": "month_mode"},
                {"op": "mode", "field": "sales", "as": "sales_mode"}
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
    assert_eq!(
        scene.rows[0].fields.get("month_mode"),
        Some(&Datum::Str("Jan".to_string()))
    );
    assert_eq!(
        scene.rows[0].fields.get("sales_mode"),
        Some(&Datum::Number(5.0))
    );
    assert_eq!(
        scene.rows[1].fields.get("month_mode"),
        Some(&Datum::Str("Mar".to_string()))
    );
    assert_eq!(
        scene.rows[1].fields.get("sales_mode"),
        Some(&Datum::Number(4.0))
    );
    let op: AggregateOp =
        serde_json::from_value(json!({"op": "mode", "field": "month", "as": "month_mode"}))
            .unwrap();
    assert_eq!(op.op, AggregateKind::Mode);
}

#[test]
fn window_mode_tracks_trailing_window_earliest_tie() {
    let spec = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "A", "sales": 10}},
            {"id": "b", "fields": {"month": "B", "sales": 30}},
            {"id": "c", "fields": {"month": "C", "sales": 30}},
            {"id": "d", "fields": {"month": "D", "sales": 20}}
        ]},
        "mark": "line",
        "encoding": {
            "x": {"field": "month", "scale": "point"},
            "y": {"field": "mode", "scale": "linear"}
        },
        "transforms": [{
            "type": "window",
            "field": "sales",
            "size": 3,
            "op": "mode",
            "as": "mode"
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
    assert_eq!(values(&scene, "mode"), vec![10.0, 10.0, 30.0, 30.0]);
}

#[test]
fn mode_requires_field_and_window_keeps_numeric_input_rule() {
    let missing = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [{"id": "a", "fields": {"group": "A", "region": "east"}}]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "group", "scale": "band"},
            "y": {"field": "region", "scale": "linear"}
        },
        "transforms": [{
            "type": "aggregate",
            "group_by": ["group"],
            "ops": [{"op": "mode", "as": "region_mode"}]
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

    let window_mode = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [{"id": "a", "fields": {"month": "A", "region": "east"}}]},
        "mark": "line",
        "encoding": {
            "x": {"field": "month", "scale": "point"},
            "y": {"field": "mode", "scale": "linear"}
        },
        "transforms": [{
            "type": "window",
            "field": "region",
            "size": 2,
            "op": "mode",
            "as": "mode"
        }]
    }));
    let diagnostics = validate(&window_mode).unwrap_err();
    assert!(
        diagnostics.iter().any(|item| {
            item.code == Code::WindowRequiresNumeric
                && item.path.to_string() == "transforms[0].field"
        }),
        "{diagnostics:?}"
    );
}
