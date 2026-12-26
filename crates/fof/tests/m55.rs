//! M55 tests: the `lag` data transform.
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
fn lag_shifts_values_per_series_and_preserves_rows() {
    let spec = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "A", "sales": 10, "region": "east"}},
            {"id": "b", "fields": {"month": "B", "sales": 20, "region": "east"}},
            {"id": "c", "fields": {"month": "C", "sales": 35, "region": "east"}},
            {"id": "d", "fields": {"month": "D", "sales": 100, "region": "west"}},
            {"id": "e", "fields": {"month": "E", "sales": 80, "region": "west"}}
        ]},
        "series": {"field": "region"},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "previous", "scale": "linear"},
            "color": {"field": "region", "scale": "band"}
        },
        "transforms": [{"type": "lag", "field": "sales", "offset": 1, "as": "previous"}]
    }));
    let scene = build_scene_with(
        &spec,
        &spec.data,
        &ReaderState::default(),
        &view(),
        &style(),
    )
    .unwrap();
    assert_eq!(scene.readout.rows_in, 5);
    assert_eq!(scene.readout.rows_out, 5);
    assert_eq!(
        values(&scene, "previous"),
        vec![0.0, 10.0, 20.0, 0.0, 100.0]
    );
    assert_eq!(values(&scene, "sales"), vec![10.0, 20.0, 35.0, 100.0, 80.0]);
    let ids: Vec<&str> = scene.rows.iter().map(|row| row.id.as_str()).collect();
    assert_eq!(ids, vec!["a", "b", "c", "d", "e"]);
    let encoded = serde_json::to_value(&spec.transforms[0]).unwrap();
    assert_eq!(
        encoded,
        json!({"type": "lag", "field": "sales", "offset": 1.0, "as": "previous"})
    );
    let roundtrip: Transform = serde_json::from_value(encoded).unwrap();
    assert_eq!(roundtrip, spec.transforms[0]);
}

#[test]
fn lag_offset_two_and_in_place_overwrite_use_source_values() {
    let spec = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "A", "sales": 10}},
            {"id": "b", "fields": {"month": "B", "sales": 20}},
            {"id": "c", "fields": {"month": "C", "sales": 35}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "sales", "scale": "linear"}
        },
        "transforms": [{"type": "lag", "field": "sales", "offset": 2, "as": "sales"}]
    }));
    let scene = build_scene_with(
        &spec,
        &spec.data,
        &ReaderState::default(),
        &view(),
        &style(),
    )
    .unwrap();
    assert_eq!(values(&scene, "sales"), vec![0.0, 0.0, 10.0]);
    assert_eq!(scene.rows[0].fields.len(), 2);
}

#[test]
fn lag_validation_and_runtime_reject_invalid_configuration() {
    let cases = [
        (
            json!({"type": "lag", "field": "sales", "offset": 0, "as": "prev"}),
            Code::InvalidLagOffset,
            "transforms[0].offset",
        ),
        (
            json!({"type": "lag", "field": "sales", "offset": 1.5, "as": "prev"}),
            Code::InvalidLagOffset,
            "transforms[0].offset",
        ),
        (
            json!({"type": "lag", "field": "sales", "offset": 1, "as": ""}),
            Code::EmptyLagOutput,
            "transforms[0].as",
        ),
        (
            json!({"type": "lag", "field": "sales", "offset": 1, "as": "month"}),
            Code::DuplicateLagOutput,
            "transforms[0].as",
        ),
        (
            json!({"type": "lag", "field": "month", "offset": 1, "as": "prev"}),
            Code::LagRequiresNumeric,
            "transforms[0].field",
        ),
        (
            json!({"type": "lag", "field": "nope", "offset": 1, "as": "prev"}),
            Code::UnknownField,
            "transforms[0].field",
        ),
    ];
    for (transform, code, path) in cases {
        let spec = parse(json!({
            "coordinate": "cartesian",
            "data": {"rows": [
                {"id": "a", "fields": {"month": "A", "sales": 10}},
                {"id": "b", "fields": {"month": "B", "sales": 20}}
            ]},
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
