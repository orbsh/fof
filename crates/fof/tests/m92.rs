//! M92 tests: the `round` numeric transform.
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

fn number(scene: &fof::Scene, row: usize, field: &str) -> f64 {
    match &scene.rows[row].fields[field] {
        Datum::Number(value) => *value,
        other => panic!("unexpected {other:?}"),
    }
}

fn base(predicate: Value) -> Value {
    json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "Jan", "sales": 1.2345, "value": 1}},
            {"id": "b", "fields": {"month": "Feb", "sales": 2.3456, "value": 1}},
            {"id": "c", "fields": {"month": "Mar", "sales": -1.236, "value": 1}},
            {"id": "d", "fields": {"month": "Apr", "sales": 10.999, "value": 1}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "value", "scale": "linear"}
        },
        "transforms": [predicate]
    })
}

#[test]
fn round_in_place_to_two_digits() {
    let spec = parse(base(json!({
        "type": "round",
        "field": "sales",
        "digits": 2,
        "as": "sales"
    })));
    assert_eq!(validate(&spec), Ok(()));
    let scene = build_scene_with(
        &spec,
        &spec.data,
        &ReaderState::default(),
        &view(),
        &style(),
    )
    .unwrap();
    assert!((number(&scene, 0, "sales") - 1.23).abs() < 1e-12);
    assert!((number(&scene, 1, "sales") - 2.35).abs() < 1e-12);
    assert!((number(&scene, 2, "sales") + 1.24).abs() < 1e-12);
    assert!((number(&scene, 3, "sales") - 11.0).abs() < 1e-12);
}

#[test]
fn round_separate_output_preserves_source_and_handles_zero_and_large() {
    let spec = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "Jan", "sales": 1.6, "value": 1}},
            {"id": "b", "fields": {"month": "Feb", "sales": 2.4, "value": 1}},
            {"id": "c", "fields": {"month": "Mar", "sales": 1e300, "value": 1}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "value", "scale": "linear"}
        },
        "transforms": [{"type": "round", "field": "sales", "digits": 0, "as": "rounded"}]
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
    assert_eq!(number(&scene, 0, "rounded"), 2.0);
    assert_eq!(number(&scene, 1, "rounded"), 2.0);
    assert_eq!(number(&scene, 2, "rounded"), 1e300);
    assert_eq!(number(&scene, 0, "sales"), 1.6);
    assert_eq!(
        serde_json::to_value(&spec.transforms[0]).unwrap(),
        json!({"type": "round", "field": "sales", "digits": 0, "as": "rounded"})
    );
    let roundtrip: Transform = serde_json::from_value(json!({
        "type": "round",
        "field": "sales",
        "digits": 3,
        "as": "sales"
    }))
    .unwrap();
    assert_eq!(
        serde_json::to_value(&roundtrip).unwrap(),
        json!({"type": "round", "field": "sales", "digits": 3, "as": "sales"})
    );
}

#[test]
fn round_validation_diagnostics() {
    let text_field = parse(base(json!({
        "type": "round",
        "field": "month",
        "digits": 2,
        "as": "rounded"
    })));
    let diagnostics = validate(&text_field).unwrap_err();
    assert!(
        diagnostics
            .iter()
            .any(|item| item.code == Code::RoundRequiresNumeric
                && item.path.to_string() == "transforms[0].field"),
        "{diagnostics:?}"
    );

    let too_many = parse(base(json!({
        "type": "round",
        "field": "sales",
        "digits": 13,
        "as": "rounded"
    })));
    let diagnostics = validate(&too_many).unwrap_err();
    assert!(
        diagnostics
            .iter()
            .any(|item| item.code == Code::InvalidRoundDigits
                && item.path.to_string() == "transforms[0].digits"),
        "{diagnostics:?}"
    );

    let empty = parse(base(json!({
        "type": "round",
        "field": "sales",
        "digits": 2,
        "as": ""
    })));
    let diagnostics = validate(&empty).unwrap_err();
    assert!(
        diagnostics
            .iter()
            .any(|item| item.code == Code::EmptyRoundOutput
                && item.path.to_string() == "transforms[0].as"),
        "{diagnostics:?}"
    );

    let duplicate = parse(base(json!({
        "type": "round",
        "field": "sales",
        "digits": 2,
        "as": "value"
    })));
    let diagnostics = validate(&duplicate).unwrap_err();
    assert!(
        diagnostics
            .iter()
            .any(|item| item.code == Code::DuplicateRoundOutput
                && item.path.to_string() == "transforms[0].as"),
        "{diagnostics:?}"
    );
}
