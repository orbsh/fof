//! M39 tests: the `window` data transform.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::{Code, Color, Datum, Margin, Spec, Style, Transform, View, build_scene, validate};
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
fn window_rolls_per_series_in_row_order_and_preserves_source() {
    let rows = json!([
        {"id": "a", "fields": {"month": "A", "sales": 10, "region": "east"}},
        {"id": "b", "fields": {"month": "B", "sales": 20, "region": "east"}},
        {"id": "c", "fields": {"month": "C", "sales": 30, "region": "east"}},
        {"id": "d", "fields": {"month": "D", "sales": 100, "region": "west"}},
        {"id": "e", "fields": {"month": "E", "sales": 200, "region": "west"}}
    ]);
    let spec = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": rows},
        "series": {"field": "region"},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "avg", "scale": "linear"},
            "color": {"field": "region", "scale": "band"}
        },
        "transforms": [{"type": "window", "field": "sales", "size": 2, "op": "mean", "as": "avg"}]
    }));
    let scene = build_scene(&spec, &view(), &style()).unwrap();
    assert_eq!(scene.readout.rows_in, 5);
    assert_eq!(scene.readout.rows_out, 5);
    assert_eq!(values(&scene, "avg"), vec![10.0, 15.0, 25.0, 100.0, 150.0]);
    assert_eq!(
        values(&scene, "sales"),
        vec![10.0, 20.0, 30.0, 100.0, 200.0]
    );
    let ids: Vec<&str> = scene.rows.iter().map(|row| row.id.as_str()).collect();
    assert_eq!(ids, vec!["a", "b", "c", "d", "e"]);
    assert_eq!(
        scene.accessible_table().columns,
        vec!["id", "region", "avg", "month", "sales"]
    );
    let encoded = serde_json::to_value(&spec.transforms[0]).unwrap();
    assert_eq!(
        encoded,
        json!({"type": "window", "field": "sales", "size": 2.0, "op": "mean", "as": "avg"})
    );
    let roundtrip: Transform = serde_json::from_value(encoded).unwrap();
    assert_eq!(roundtrip, spec.transforms[0]);
}

#[test]
fn window_supports_sum_min_max_count_and_in_place_overwrite() {
    let cases: [(&str, f64, Vec<f64>); 5] = [
        ("sum", 3.0, vec![4.0, 6.0, 14.0]),
        ("min", 2.0, vec![4.0, 2.0, 2.0]),
        ("max", 2.0, vec![4.0, 4.0, 8.0]),
        ("count", 2.0, vec![1.0, 2.0, 2.0]),
        ("mean", 3.0, vec![4.0, 3.0, 14.0 / 3.0]),
    ];
    for (op, size, expected) in cases {
        let spec = parse(json!({
            "coordinate": "cartesian",
            "data": {"rows": [
                {"id": "a", "fields": {"month": "A", "sales": 4}},
                {"id": "b", "fields": {"month": "B", "sales": 2}},
                {"id": "c", "fields": {"month": "C", "sales": 8}}
            ]},
            "mark": "bar",
            "encoding": {
                "x": {"field": "month", "scale": "band"},
                "y": {"field": "out", "scale": "linear"}
            },
            "transforms": [{"type": "window", "field": "sales", "size": size, "op": op, "as": "out"}]
        }));
        let scene = build_scene(&spec, &view(), &style()).unwrap();
        assert_eq!(values(&scene, "out"), expected, "op {op}");
    }

    let overwrite = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "A", "sales": 10}},
            {"id": "b", "fields": {"month": "B", "sales": 20}},
            {"id": "c", "fields": {"month": "C", "sales": 30}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "sales", "scale": "linear"}
        },
        "transforms": [{"type": "window", "field": "sales", "size": 2, "op": "sum", "as": "sales"}]
    }));
    let scene = build_scene(&overwrite, &view(), &style()).unwrap();
    assert_eq!(values(&scene, "sales"), vec![10.0, 30.0, 50.0]);
    assert_eq!(scene.rows[0].fields.len(), 2);
}

#[test]
fn window_numeric_profile_feeds_bin_and_encoding() {
    let spec = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "A", "sales": 10}},
            {"id": "b", "fields": {"month": "B", "sales": 20}},
            {"id": "c", "fields": {"month": "C", "sales": 30}},
            {"id": "d", "fields": {"month": "D", "sales": 40}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "bucket", "scale": "linear"}
        },
        "transforms": [
            {"type": "window", "field": "sales", "size": 2, "op": "mean", "as": "avg"},
            {"type": "bin", "field": "avg", "step": 10, "as": "bucket"}
        ]
    }));
    let scene = build_scene(&spec, &view(), &style()).unwrap();
    assert_eq!(values(&scene, "avg"), vec![10.0, 15.0, 25.0, 35.0]);
    assert_eq!(values(&scene, "bucket"), vec![10.0, 10.0, 20.0, 30.0]);
}

#[test]
fn window_validation_reports_size_output_collision_and_numeric_errors() {
    let cases = [
        (
            json!({"type": "window", "field": "sales", "size": 0, "op": "mean", "as": "avg"}),
            Code::InvalidWindowSize,
            "transforms[0].size",
        ),
        (
            json!({"type": "window", "field": "sales", "size": 1.5, "op": "mean", "as": "avg"}),
            Code::InvalidWindowSize,
            "transforms[0].size",
        ),
        (
            json!({"type": "window", "field": "sales", "size": 2, "op": "mean", "as": ""}),
            Code::EmptyWindowOutput,
            "transforms[0].as",
        ),
        (
            json!({"type": "window", "field": "sales", "size": 2, "op": "mean", "as": "month"}),
            Code::DuplicateWindowOutput,
            "transforms[0].as",
        ),
        (
            json!({"type": "window", "field": "month", "size": 2, "op": "mean", "as": "avg"}),
            Code::WindowRequiresNumeric,
            "transforms[0].field",
        ),
        (
            json!({"type": "window", "field": "nope", "size": 2, "op": "mean", "as": "avg"}),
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
        let errors = validate(&spec).unwrap_err();
        assert_eq!(errors[0].code, code, "diagnostics: {errors}");
        assert_eq!(errors[0].path.to_string(), path);
    }
}
