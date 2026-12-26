//! M80 tests: the `product` aggregate and window op.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::{Code, Color, Datum, Margin, ReaderState, Spec, Style, View, build_scene_with, validate};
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
fn aggregate_product_multiplies_group_values() {
    let spec = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "Jan", "factor": 2}},
            {"id": "b", "fields": {"month": "Jan", "factor": 3}},
            {"id": "c", "fields": {"month": "Feb", "factor": 4}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "compound", "scale": "linear"}
        },
        "transforms": [{"type": "aggregate", "group_by": ["month"], "ops": [
            {"op": "product", "field": "factor", "as": "compound"}
        ]}]
    }));
    assert_eq!(validate(&spec), Ok(()));
    let scene = build_scene_with(
        &spec,
        &spec.data,
        &ReaderState::default(),
        &view(),
        &style(),
    )
    .unwrap();
    assert_eq!(values(&scene, "compound"), vec![6.0, 4.0]);
    assert_eq!(
        serde_json::to_value(&spec.transforms[0]).unwrap()["ops"][0]["op"],
        json!("product")
    );
}

#[test]
fn window_product_multiplies_trailing_window_values() {
    let spec = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "Jan", "factor": 2}},
            {"id": "b", "fields": {"month": "Feb", "factor": 3}},
            {"id": "c", "fields": {"month": "Mar", "factor": 4}}
        ]},
        "mark": "line",
        "encoding": {
            "x": {"field": "month", "scale": "point"},
            "y": {"field": "compound", "scale": "linear"}
        },
        "transforms": [{"type": "window", "field": "factor", "size": 2, "op": "product", "as": "compound"}]
    }));
    assert_eq!(validate(&spec), Ok(()));
    let scene = build_scene_with(
        &spec,
        &spec.data,
        &ReaderState::default(),
        &view(),
        &style(),
    )
    .unwrap();
    assert_eq!(values(&scene, "compound"), vec![2.0, 6.0, 12.0]);
}

#[test]
fn product_validation_requires_numeric_field() {
    let spec = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "Jan", "label": "x"}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "compound", "scale": "linear"}
        },
        "transforms": [{"type": "aggregate", "group_by": ["month"], "ops": [
            {"op": "product", "field": "label", "as": "compound"}
        ]}]
    }));
    let diagnostics = validate(&spec).unwrap_err();
    assert!(
        diagnostics
            .iter()
            .any(|item| item.code == Code::AggregateRequiresNumeric
                && item.path.to_string() == "transforms[0].ops[0].field"),
        "{diagnostics:?}"
    );

    let window = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "Jan", "label": "x"}}
        ]},
        "mark": "line",
        "encoding": {
            "x": {"field": "month", "scale": "point"},
            "y": {"field": "compound", "scale": "linear"}
        },
        "transforms": [{"type": "window", "field": "label", "size": 2, "op": "product", "as": "compound"}]
    }));
    let diagnostics = validate(&window).unwrap_err();
    assert!(
        diagnostics
            .iter()
            .any(|item| item.code == Code::WindowRequiresNumeric
                && item.path.to_string() == "transforms[0].field"),
        "{diagnostics:?}"
    );
}
