//! M73 tests: the `fill` data transform.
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
fn fill_replaces_null_and_missing_values_in_place() {
    let spec = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "Jan", "sales": 10}},
            {"id": "b", "fields": {"month": "Feb", "sales": null}},
            {"id": "c", "fields": {"month": "Mar"}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "sales", "scale": "linear"}
        },
        "transforms": [{"type": "fill", "field": "sales", "value": 0, "as": "sales"}]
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
    assert_eq!(values(&scene, "sales"), vec![10.0, 0.0, 0.0]);
    let ids: Vec<&str> = scene.rows.iter().map(|row| row.id.as_str()).collect();
    assert_eq!(ids, vec!["a", "b", "c"]);
    let encoded = serde_json::to_value(&spec.transforms[0]).unwrap();
    assert_eq!(
        encoded,
        json!({"type": "fill", "field": "sales", "value": 0.0, "as": "sales"})
    );
    let roundtrip: Transform = serde_json::from_value(encoded).unwrap();
    assert_eq!(roundtrip, spec.transforms[0]);
}

#[test]
fn fill_supports_separate_output_and_preserves_source() {
    let spec = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "Jan", "sales": 10}},
            {"id": "b", "fields": {"month": "Feb", "sales": null}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "filled", "scale": "linear"}
        },
        "transforms": [{"type": "fill", "field": "sales", "value": 5, "as": "filled"}]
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
    assert_eq!(values(&scene, "filled"), vec![10.0, 5.0]);
    assert_eq!(scene.rows[1].fields.get("sales"), Some(&Datum::Null));
}

#[test]
fn fill_validation_reports_numeric_output_and_field_errors() {
    let rows = json!([
        {"id": "a", "fields": {"month": "Jan", "sales": null, "label": "x"}}
    ]);
    let cases = [
        (
            json!({"type": "fill", "field": "label", "value": 0, "as": "out"}),
            Code::FillRequiresNumeric,
            "transforms[0].field",
        ),
        (
            json!({"type": "fill", "field": "missing", "value": 0, "as": "out"}),
            Code::UnknownField,
            "transforms[0].field",
        ),
        (
            json!({"type": "fill", "field": "sales", "value": 0, "as": ""}),
            Code::EmptyFillOutput,
            "transforms[0].as",
        ),
        (
            json!({"type": "fill", "field": "sales", "value": 0, "as": "label"}),
            Code::DuplicateFillOutput,
            "transforms[0].as",
        ),
    ];
    for (transform, code, path) in cases {
        let spec = parse(json!({
            "coordinate": "cartesian",
            "data": {"rows": rows},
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
    let mut nonfinite = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": rows},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "sales", "scale": "linear"}
        },
        "transforms": [{"type": "fill", "field": "sales", "value": 0, "as": "sales"}]
    }));
    if let Transform::Fill { value, .. } = &mut nonfinite.transforms[0] {
        *value = f64::NAN;
    }
    let diagnostics = validate(&nonfinite).unwrap_err();
    assert!(
        diagnostics
            .iter()
            .any(|item| item.code == Code::InvalidFillValue
                && item.path.to_string() == "transforms[0].value"),
        "{diagnostics:?}"
    );
}
