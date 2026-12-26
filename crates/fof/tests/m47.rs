//! M47 tests: the `normalize` data transform.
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
fn normalize_divides_by_group_sum_and_preserves_source() {
    let spec = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "A", "sales": 10, "region": "east"}},
            {"id": "b", "fields": {"month": "A", "sales": 30, "region": "west"}},
            {"id": "c", "fields": {"month": "B", "sales": 20, "region": "east"}},
            {"id": "d", "fields": {"month": "B", "sales": 20, "region": "west"}}
        ]},
        "series": {"field": "region"},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "share", "scale": "linear"},
            "color": {"field": "region", "scale": "band"}
        },
        "transforms": [{"type": "normalize", "field": "sales", "group_by": ["month"], "as": "share"}]
    }));
    let scene = build_scene(&spec, &view(), &style()).unwrap();
    assert_eq!(scene.readout.rows_in, 4);
    assert_eq!(scene.readout.rows_out, 4);
    assert_eq!(values(&scene, "share"), vec![0.25, 0.75, 0.5, 0.5]);
    assert_eq!(values(&scene, "sales"), vec![10.0, 30.0, 20.0, 20.0]);
    let ids: Vec<&str> = scene.rows.iter().map(|row| row.id.as_str()).collect();
    assert_eq!(ids, vec!["a", "b", "c", "d"]);
    assert_eq!(
        scene.accessible_table().columns,
        vec!["id", "region", "month", "sales", "share"]
    );
    let encoded = serde_json::to_value(&spec.transforms[0]).unwrap();
    assert_eq!(
        encoded,
        json!({"type": "normalize", "field": "sales", "group_by": ["month"], "as": "share"})
    );
    let roundtrip: Transform = serde_json::from_value(encoded).unwrap();
    assert_eq!(roundtrip, spec.transforms[0]);
}

#[test]
fn normalize_supports_whole_table_zero_sum_and_in_place_overwrite() {
    let whole = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "A", "sales": 10}},
            {"id": "b", "fields": {"month": "B", "sales": 30}},
            {"id": "c", "fields": {"month": "C", "sales": 60}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "share", "scale": "linear"}
        },
        "transforms": [{"type": "normalize", "field": "sales", "group_by": [], "as": "share"}]
    }));
    let scene = build_scene(&whole, &view(), &style()).unwrap();
    let shares = values(&scene, "share");
    assert!((shares[0] - 0.1).abs() < 1e-12, "{shares:?}");
    assert!((shares[1] - 0.3).abs() < 1e-12, "{shares:?}");
    assert!((shares[2] - 0.6).abs() < 1e-12, "{shares:?}");

    let zero = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "A", "sales": 0}},
            {"id": "b", "fields": {"month": "B", "sales": 0}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "share", "scale": "linear"}
        },
        "transforms": [{"type": "normalize", "field": "sales", "group_by": [], "as": "share"}]
    }));
    let scene = build_scene(&zero, &view(), &style()).unwrap();
    assert_eq!(values(&scene, "share"), vec![0.0, 0.0]);

    let overwrite = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "A", "sales": 10}},
            {"id": "b", "fields": {"month": "B", "sales": 30}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "sales", "scale": "linear"}
        },
        "transforms": [{"type": "normalize", "field": "sales", "group_by": [], "as": "sales"}]
    }));
    let scene = build_scene(&overwrite, &view(), &style()).unwrap();
    assert_eq!(values(&scene, "sales"), vec![0.25, 0.75]);
    assert_eq!(scene.rows[0].fields.len(), 2);
}

#[test]
fn normalize_rejects_overflow_and_missing_group_field_at_runtime() {
    let overflow = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "A", "sales": 1e308}},
            {"id": "b", "fields": {"month": "A", "sales": 1e308}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "share", "scale": "linear"}
        },
        "transforms": [{"type": "normalize", "field": "sales", "group_by": ["month"], "as": "share"}]
    }));
    match build_scene(&overflow, &view(), &style()) {
        Err(SceneError::Render { path, message }) => {
            assert_eq!(path.to_string(), "transforms[0].field");
            assert!(
                message.contains("normalize sum is not finite for field \"sales\""),
                "{message}"
            );
        }
        other => panic!("expected render error, got {other:?}"),
    }
    let missing_group = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "A", "sales": 10}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "share", "scale": "linear"}
        },
        "transforms": [{"type": "normalize", "field": "sales", "group_by": ["region"], "as": "share"}]
    }));
    let errors = validate(&missing_group).unwrap_err();
    assert!(
        errors.iter().any(|item| item.code == Code::UnknownField
            && item.path.to_string() == "transforms[0].group_by[0]"),
        "{errors:?}"
    );
}

#[test]
fn normalize_validation_reports_output_collision_and_numeric_errors() {
    let cases = [
        (
            json!({"type": "normalize", "field": "sales", "group_by": ["month"], "as": ""}),
            Code::EmptyNormalizeOutput,
            "transforms[0].as",
        ),
        (
            json!({"type": "normalize", "field": "sales", "group_by": ["month"], "as": "month"}),
            Code::DuplicateNormalizeOutput,
            "transforms[0].as",
        ),
        (
            json!({"type": "normalize", "field": "month", "group_by": ["month"], "as": "share"}),
            Code::NormalizeRequiresNumeric,
            "transforms[0].field",
        ),
        (
            json!({"type": "normalize", "field": "nope", "group_by": ["month"], "as": "share"}),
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
