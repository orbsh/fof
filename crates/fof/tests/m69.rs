//! M69 tests: the `clamp` data transform.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::{
    Code, Color, Datum, Margin, ReaderState, Spec, Style, Transform, View, build_scene_with,
    validate,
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
fn clamp_bounds_values_in_place_and_serializes_omitted_bounds_out() {
    let spec = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "Jan", "sales": -5}},
            {"id": "b", "fields": {"month": "Feb", "sales": 50}},
            {"id": "c", "fields": {"month": "Mar", "sales": 150}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "sales", "scale": "linear"}
        },
        "transforms": [{"type": "clamp", "field": "sales", "min": 0, "max": 100, "as": "sales"}]
    }));
    let scene = build_scene_with(
        &spec,
        &spec.data,
        &ReaderState::default(),
        &view(),
        &style(),
    )
    .unwrap();
    assert_eq!(values(&scene, "sales"), vec![0.0, 50.0, 100.0]);
    let encoded = serde_json::to_value(&spec.transforms[0]).unwrap();
    assert_eq!(
        encoded,
        json!({"type": "clamp", "field": "sales", "min": 0.0, "max": 100.0, "as": "sales"})
    );
    let roundtrip: Transform = serde_json::from_value(encoded).unwrap();
    assert_eq!(roundtrip, spec.transforms[0]);

    let min_only = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "Jan", "sales": -5}},
            {"id": "b", "fields": {"month": "Feb", "sales": 150}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "sales", "scale": "linear"}
        },
        "transforms": [{"type": "clamp", "field": "sales", "min": 0, "as": "sales"}]
    }));
    let encoded = serde_json::to_value(&min_only.transforms[0]).unwrap();
    assert_eq!(
        encoded,
        json!({"type": "clamp", "field": "sales", "min": 0.0, "as": "sales"})
    );
}

#[test]
fn clamp_supports_one_sided_bounds_and_separate_output_field() {
    let spec = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "Jan", "sales": -5}},
            {"id": "b", "fields": {"month": "Feb", "sales": 50}},
            {"id": "c", "fields": {"month": "Mar", "sales": 150}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "capped", "scale": "linear"}
        },
        "transforms": [{"type": "clamp", "field": "sales", "max": 100, "as": "capped"}]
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
    assert_eq!(values(&scene, "capped"), vec![-5.0, 50.0, 100.0]);
    assert_eq!(values(&scene, "sales"), vec![-5.0, 50.0, 150.0]);
}

#[test]
fn clamp_validation_reports_numeric_bounds_and_output_errors() {
    let base_rows = json!([
        {"id": "a", "fields": {"month": "Jan", "sales": 10, "label": "x"}}
    ]);
    let cases = [
        (
            json!({"type": "clamp", "field": "label", "min": 0, "as": "out"}),
            Code::ClampRequiresNumeric,
            "transforms[0].field",
        ),
        (
            json!({"type": "clamp", "field": "sales", "as": "out"}),
            Code::ClampRequiresBound,
            "transforms[0].min",
        ),
        (
            json!({"type": "clamp", "field": "sales", "min": 10, "max": 5, "as": "out"}),
            Code::InvalidClampBounds,
            "transforms[0].min",
        ),
        (
            json!({"type": "clamp", "field": "sales", "min": 0, "as": ""}),
            Code::EmptyClampOutput,
            "transforms[0].as",
        ),
        (
            json!({"type": "clamp", "field": "sales", "min": 0, "as": "label"}),
            Code::DuplicateClampOutput,
            "transforms[0].as",
        ),
    ];
    for (transform, code, path) in cases {
        let spec = parse(json!({
            "coordinate": "cartesian",
            "data": {"rows": base_rows},
            "mark": "bar",
            "encoding": {
                "x": {"field": "month", "scale": "band"},
                "y": {"field": "sales", "scale": "linear"}
            },
            "transforms": [transform]
        }));
        let diagnostics = validate(&spec).unwrap_err();
        assert!(
            diagnostics
                .iter()
                .any(|item| item.code == code && item.path.to_string() == path),
            "{diagnostics:?}"
        );
    }
}
