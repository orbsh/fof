//! M48 tests: the `diff` data transform.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::{
    Code, Color, Datum, Margin, SceneError, Spec, Style, Transform, View, build_scene, validate,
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
fn diff_differences_per_series_in_row_order_and_preserves_source() {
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
            "y": {"field": "delta", "scale": "linear"},
            "color": {"field": "region", "scale": "band"}
        },
        "transforms": [{"type": "diff", "field": "sales", "as": "delta"}]
    }));
    let scene = build_scene(&spec, &view(), &style()).unwrap();
    assert_eq!(scene.readout.rows_in, 5);
    assert_eq!(scene.readout.rows_out, 5);
    assert_eq!(values(&scene, "delta"), vec![0.0, 10.0, 15.0, 0.0, -20.0]);
    assert_eq!(values(&scene, "sales"), vec![10.0, 20.0, 35.0, 100.0, 80.0]);
    let ids: Vec<&str> = scene.rows.iter().map(|row| row.id.as_str()).collect();
    assert_eq!(ids, vec!["a", "b", "c", "d", "e"]);
    assert_eq!(
        scene.accessible_table().columns,
        vec!["id", "region", "delta", "month", "sales"]
    );
    let encoded = serde_json::to_value(&spec.transforms[0]).unwrap();
    assert_eq!(
        encoded,
        json!({"type": "diff", "field": "sales", "as": "delta"})
    );
    let roundtrip: Transform = serde_json::from_value(encoded).unwrap();
    assert_eq!(roundtrip, spec.transforms[0]);
}

#[test]
fn diff_in_place_overwrite_and_single_row_group_start_at_zero() {
    let overwrite = parse(json!({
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
        "transforms": [{"type": "diff", "field": "sales", "as": "sales"}]
    }));
    let scene = build_scene(&overwrite, &view(), &style()).unwrap();
    assert_eq!(values(&scene, "sales"), vec![0.0, 10.0, 15.0]);
    assert_eq!(scene.rows[0].fields.len(), 2);

    let single = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [{"id": "a", "fields": {"month": "A", "sales": 10}}]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "delta", "scale": "linear"}
        },
        "transforms": [{"type": "diff", "field": "sales", "as": "delta"}]
    }));
    let scene = build_scene(&single, &view(), &style()).unwrap();
    assert_eq!(values(&scene, "delta"), vec![0.0]);
}

#[test]
fn diff_rejects_non_finite_difference_at_runtime() {
    let overflow = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "A", "sales": 1e308}},
            {"id": "b", "fields": {"month": "B", "sales": -1e308}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "delta", "scale": "linear"}
        },
        "transforms": [{"type": "diff", "field": "sales", "as": "delta"}]
    }));
    match build_scene(&overflow, &view(), &style()) {
        Err(SceneError::Render { path, message }) => {
            assert_eq!(path.to_string(), "transforms[0].field");
            assert!(
                message.contains("diff result is not finite for field \"sales\""),
                "{message}"
            );
        }
        other => panic!("expected render error, got {other:?}"),
    }
}

#[test]
fn diff_validation_reports_output_collision_numeric_and_missing_errors() {
    let cases = [
        (
            json!({"type": "diff", "field": "sales", "as": ""}),
            Code::EmptyDiffOutput,
            "transforms[0].as",
        ),
        (
            json!({"type": "diff", "field": "sales", "as": "month"}),
            Code::DuplicateDiffOutput,
            "transforms[0].as",
        ),
        (
            json!({"type": "diff", "field": "month", "as": "delta"}),
            Code::DiffRequiresNumeric,
            "transforms[0].field",
        ),
        (
            json!({"type": "diff", "field": "nope", "as": "delta"}),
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
