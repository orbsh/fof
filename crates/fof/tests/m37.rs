//! M37 tests: the `bin` data transform.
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

fn base_spec(rows: Value, transforms: Value) -> Spec {
    parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": rows},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "sales", "scale": "linear"}
        },
        "transforms": transforms
    }))
}

#[test]
fn bin_adds_lower_edges_without_disturbing_original_fields() {
    let spec = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "Jan", "sales": 10}},
            {"id": "b", "fields": {"month": "Feb", "sales": 14}},
            {"id": "c", "fields": {"month": "Mar", "sales": 12}},
            {"id": "d", "fields": {"month": "Apr", "sales": 16}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "sales", "scale": "linear"}
        },
        "transforms": [{"type": "bin", "field": "sales", "step": 5, "as": "bucket"}]
    }));
    let scene = build_scene(&spec, &view(), &style()).unwrap();
    assert_eq!(scene.readout.rows_in, 4);
    assert_eq!(scene.readout.rows_out, 4);
    let ids: Vec<&str> = scene.rows.iter().map(|row| row.id.as_str()).collect();
    assert_eq!(ids, vec!["a", "b", "c", "d"]);
    let buckets: Vec<f64> = scene
        .rows
        .iter()
        .map(|row| match row.fields.get("bucket") {
            Some(Datum::Number(value)) => *value,
            other => panic!("unexpected bucket {other:?}"),
        })
        .collect();
    assert_eq!(buckets, vec![10.0, 10.0, 10.0, 15.0]);
    assert_eq!(
        scene.rows[1].fields.get("sales"),
        Some(&Datum::Number(14.0))
    );
    assert_eq!(
        scene.rows[3].fields.get("sales"),
        Some(&Datum::Number(16.0))
    );
    assert_eq!(
        scene.accessible_table().columns,
        vec!["id", "bucket", "month", "sales"]
    );
    let value = serde_json::to_value(&spec.transforms[0]).unwrap();
    assert_eq!(
        value,
        json!({"type": "bin", "field": "sales", "step": 5.0, "as": "bucket"})
    );
    let roundtrip: Transform = serde_json::from_value(value).unwrap();
    assert_eq!(roundtrip, spec.transforms[0]);
}

#[test]
fn bin_floor_handles_negatives_zero_and_step_overwrite() {
    let spec = base_spec(
        json!([
            {"id": "a", "fields": {"month": "A", "sales": -1.2}},
            {"id": "b", "fields": {"month": "B", "sales": 0}},
            {"id": "c", "fields": {"month": "C", "sales": 0.4}},
            {"id": "d", "fields": {"month": "D", "sales": 5}},
            {"id": "e", "fields": {"month": "E", "sales": 7.5}},
            {"id": "f", "fields": {"month": "F", "sales": 10}}
        ]),
        json!([{"type": "bin", "field": "sales", "step": 5, "as": "bucket"}]),
    );
    let scene = build_scene(&spec, &view(), &style()).unwrap();
    let buckets: Vec<f64> = scene
        .rows
        .iter()
        .map(|row| match row.fields.get("bucket") {
            Some(Datum::Number(value)) => *value,
            other => panic!("unexpected bucket {other:?}"),
        })
        .collect();
    assert_eq!(buckets, vec![-5.0, 0.0, 0.0, 5.0, 5.0, 10.0]);
    assert!(!buckets[1].is_sign_negative());
    assert!(!buckets[2].is_sign_negative());

    let mut overwrite = spec.clone();
    overwrite.transforms = vec![Transform::Bin {
        field: "sales".to_string(),
        step: 5.0,
        output: "sales".to_string(),
    }];
    let overwritten = build_scene(&overwrite, &view(), &style()).unwrap();
    assert_eq!(
        overwritten.rows[0].fields.get("sales"),
        Some(&Datum::Number(-5.0))
    );
    assert_eq!(overwritten.rows[0].fields.len(), 2);
}

#[test]
fn bin_feeds_aggregate_count_histogram_and_bar_scene() {
    let spec = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "Jan", "sales": 10}},
            {"id": "b", "fields": {"month": "Feb", "sales": 14}},
            {"id": "c", "fields": {"month": "Mar", "sales": 12}},
            {"id": "d", "fields": {"month": "Apr", "sales": 16}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "bucket", "scale": "band"},
            "y": {"field": "n", "scale": "linear"}
        },
        "transforms": [
            {"type": "bin", "field": "sales", "step": 5, "as": "bucket"},
            {"type": "aggregate", "group_by": ["bucket"], "ops": [{"op": "count", "as": "n"}]}
        ]
    }));
    let scene = build_scene(&spec, &view(), &style()).unwrap();
    assert_eq!(scene.readout.rows_in, 4);
    assert_eq!(scene.readout.rows_out, 2);
    assert_eq!(scene.rows[0].id, "10");
    assert_eq!(
        scene.rows[0].fields.get("bucket"),
        Some(&Datum::Number(10.0))
    );
    assert_eq!(scene.rows[0].fields.get("n"), Some(&Datum::Number(3.0)));
    assert_eq!(scene.rows[1].id, "15");
    assert_eq!(
        scene.rows[1].fields.get("bucket"),
        Some(&Datum::Number(15.0))
    );
    assert_eq!(scene.rows[1].fields.get("n"), Some(&Datum::Number(1.0)));
    assert_eq!(scene.marks.len(), 2);
    assert_eq!(scene.accessible_table().columns, vec!["id", "bucket", "n"]);
    assert!(
        scene
            .accessible_table()
            .summary
            .starts_with("bar chart in cartesian coordinates: 2 rows; x=bucket, y=n")
    );
}

#[test]
fn bin_validation_reports_step_output_collision_and_numeric_input_errors() {
    let rows = json!([
        {"id": "a", "fields": {"month": "Jan", "sales": 10}},
        {"id": "b", "fields": {"month": "Feb", "sales": 16}}
    ]);

    let cases = [
        (
            json!({"type": "bin", "field": "sales", "step": 0, "as": "bucket"}),
            Code::InvalidBinStep,
            "transforms[0].step",
        ),
        (
            json!({"type": "bin", "field": "sales", "step": -5, "as": "bucket"}),
            Code::InvalidBinStep,
            "transforms[0].step",
        ),
        (
            json!({"type": "bin", "field": "sales", "step": 5, "as": ""}),
            Code::EmptyBinOutput,
            "transforms[0].as",
        ),
        (
            json!({"type": "bin", "field": "sales", "step": 5, "as": "month"}),
            Code::DuplicateBinOutput,
            "transforms[0].as",
        ),
        (
            json!({"type": "bin", "field": "month", "step": 5, "as": "bucket"}),
            Code::BinRequiresNumeric,
            "transforms[0].field",
        ),
        (
            json!({"type": "bin", "field": "nope", "step": 5, "as": "bucket"}),
            Code::UnknownField,
            "transforms[0].field",
        ),
    ];
    for (transform, code, path) in cases {
        let spec = base_spec(rows.clone(), json!([transform]));
        let errors = validate(&spec).unwrap_err();
        assert_eq!(errors.len(), 1, "unexpected diagnostics: {errors}");
        assert_eq!(errors[0].code, code);
        assert_eq!(errors[0].path.to_string(), path);
    }
}
