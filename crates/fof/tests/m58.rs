//! M58 tests: the `count_distinct` aggregate and window op.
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
fn aggregate_count_distinct_counts_unique_labels_per_group() {
    let spec = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "A", "region": "east", "sales": 10}},
            {"id": "b", "fields": {"month": "A", "region": "east", "sales": 10}},
            {"id": "c", "fields": {"month": "A", "region": "west", "sales": 20}},
            {"id": "d", "fields": {"month": "B", "region": "west", "sales": 5}},
            {"id": "e", "fields": {"month": "B", "region": "north", "sales": 5}},
            {"id": "f", "fields": {"month": "B", "region": "south", "sales": 6}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "regions", "scale": "linear"}
        },
        "transforms": [{
            "type": "aggregate",
            "group_by": ["month"],
            "ops": [
                {"op": "count_distinct", "field": "region", "as": "regions"},
                {"op": "count_distinct", "field": "sales", "as": "sales_values"}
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
    assert_eq!(values(&scene, "regions"), vec![2.0, 3.0]);
    assert_eq!(values(&scene, "sales_values"), vec![2.0, 2.0]);
    let op: AggregateOp =
        serde_json::from_value(json!({"op": "count_distinct", "field": "region", "as": "regions"}))
            .unwrap();
    assert_eq!(op.op, AggregateKind::CountDistinct);
}

#[test]
fn window_count_distinct_tracks_unique_labels_per_trailing_window() {
    let spec = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "A", "region": "east"}},
            {"id": "b", "fields": {"month": "B", "region": "east"}},
            {"id": "c", "fields": {"month": "C", "region": "west"}},
            {"id": "d", "fields": {"month": "D", "region": "west"}}
        ]},
        "mark": "line",
        "encoding": {
            "x": {"field": "month", "scale": "point"},
            "y": {"field": "distinct_regions", "scale": "linear"}
        },
        "transforms": [{
            "type": "window",
            "field": "region",
            "size": 2,
            "op": "count_distinct",
            "as": "distinct_regions"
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
    assert_eq!(values(&scene, "distinct_regions"), vec![1.0, 1.0, 2.0, 1.0]);
    assert_eq!(
        scene.rows[2].fields.get("region"),
        Some(&Datum::Str("west".to_string()))
    );
}

#[test]
fn count_distinct_requires_field_and_allows_non_numeric_only_for_this_op() {
    let missing = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [{"id": "a", "fields": {"month": "A", "region": "east"}}]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "regions", "scale": "linear"}
        },
        "transforms": [{
            "type": "aggregate",
            "group_by": ["month"],
            "ops": [{"op": "count_distinct", "as": "regions"}]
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

    let window_sum = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [{"id": "a", "fields": {"month": "A", "region": "east"}}]},
        "mark": "line",
        "encoding": {
            "x": {"field": "month", "scale": "point"},
            "y": {"field": "total", "scale": "linear"}
        },
        "transforms": [{"type": "window", "field": "region", "size": 2, "op": "sum", "as": "total"}]
    }));
    let diagnostics = validate(&window_sum).unwrap_err();
    assert!(
        diagnostics.iter().any(|item| {
            item.code == Code::WindowRequiresNumeric
                && item.path.to_string() == "transforms[0].field"
        }),
        "{diagnostics:?}"
    );

    let window_distinct = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [{"id": "a", "fields": {"month": "A", "region": "east"}}]},
        "mark": "line",
        "encoding": {
            "x": {"field": "month", "scale": "point"},
            "y": {"field": "regions", "scale": "linear"}
        },
        "transforms": [{
            "type": "window",
            "field": "region",
            "size": 2,
            "op": "count_distinct",
            "as": "regions"
        }]
    }));
    assert_eq!(validate(&window_distinct), Ok(()));
}
