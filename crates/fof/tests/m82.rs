//! M82 tests: the `cumprod` running product transform.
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
fn cumprod_running_product_per_series_and_roundtrip() {
    let spec = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "Jan", "region": "east", "factor": 2}},
            {"id": "b", "fields": {"month": "Jan", "region": "west", "factor": 4}},
            {"id": "c", "fields": {"month": "Feb", "region": "east", "factor": 3}},
            {"id": "d", "fields": {"month": "Feb", "region": "west", "factor": 2}},
            {"id": "e", "fields": {"month": "Mar", "region": "east", "factor": 0.5}}
        ]},
        "mark": "line",
        "encoding": {
            "x": {"field": "month", "scale": "point"},
            "y": {"field": "compound", "scale": "linear"}
        },
        "series": {"field": "region"},
        "transforms": [{"type": "cumprod", "field": "factor", "as": "compound"}]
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
    assert_eq!(values(&scene, "compound"), vec![2.0, 4.0, 6.0, 8.0, 3.0]);
    let ids: Vec<&str> = scene.rows.iter().map(|row| row.id.as_str()).collect();
    assert_eq!(ids, vec!["a", "b", "c", "d", "e"]);
    let encoded: Transform =
        serde_json::from_value(json!({"type": "cumprod", "field": "factor", "as": "compound"}))
            .unwrap();
    assert_eq!(encoded, spec.transforms[0]);
}

#[test]
fn cumprod_without_series_and_in_place_output() {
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
            "y": {"field": "factor", "scale": "linear"}
        },
        "transforms": [{"type": "cumprod", "field": "factor", "as": "factor"}]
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
    assert_eq!(values(&scene, "factor"), vec![2.0, 6.0, 24.0]);
}

#[test]
fn cumprod_validation_reports_numeric_output_and_field_errors() {
    let numeric = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "Jan", "label": "x"}}
        ]},
        "mark": "line",
        "encoding": {
            "x": {"field": "month", "scale": "point"},
            "y": {"field": "out", "scale": "linear"}
        },
        "transforms": [{"type": "cumprod", "field": "label", "as": "out"}]
    }));
    let diagnostics = validate(&numeric).unwrap_err();
    assert!(
        diagnostics
            .iter()
            .any(|item| item.code == Code::CumprodRequiresNumeric
                && item.path.to_string() == "transforms[0].field"),
        "{diagnostics:?}"
    );

    for (transform, code) in [
        (
            json!({"type": "cumprod", "field": "factor", "as": ""}),
            Code::EmptyCumprodOutput,
        ),
        (
            json!({"type": "cumprod", "field": "factor", "as": "month"}),
            Code::DuplicateCumprodOutput,
        ),
    ] {
        let spec = parse(json!({
            "coordinate": "cartesian",
            "data": {"rows": [
                {"id": "a", "fields": {"month": "Jan", "factor": 2}}
            ]},
            "mark": "line",
            "encoding": {
                "x": {"field": "month", "scale": "point"},
                "y": {"field": "factor", "scale": "linear"}
            },
            "transforms": [transform]
        }));
        let diagnostics = validate(&spec).unwrap_err();
        assert!(
            diagnostics.iter().any(|item| item.code == code),
            "{diagnostics:?}"
        );
    }
}
