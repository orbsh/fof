//! M100 tests: the `exp` transform.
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

fn assert_close(left: &[f64], right: &[f64]) {
    assert_eq!(left.len(), right.len());
    for (a, b) in left.iter().zip(right) {
        assert!((a - b).abs() < 1e-12, "{left:?} vs {right:?}");
    }
}

#[test]
fn exp_in_place_natural_exponential() {
    let ln2 = std::f64::consts::LN_2;
    let spec = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "Jan", "value": 0.0}},
            {"id": "b", "fields": {"month": "Feb", "value": ln2}},
            {"id": "c", "fields": {"month": "Mar", "value": 1.0}}
        ]},
        "mark": "line",
        "encoding": {
            "x": {"field": "month", "scale": "point"},
            "y": {"field": "value", "scale": "linear"}
        },
        "transforms": [{"type": "exp", "field": "value", "as": "value"}]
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
    assert_close(&values(&scene, "value"), &[1.0, 2.0, std::f64::consts::E]);
    assert_eq!(
        serde_json::to_value(&spec.transforms[0]).unwrap(),
        json!({"type": "exp", "field": "value", "as": "value"})
    );
}

#[test]
fn exp_separate_output_preserves_source_and_roundtrips() {
    let spec = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "Jan", "value": 0.0}},
            {"id": "b", "fields": {"month": "Feb", "value": 1.0}}
        ]},
        "mark": "line",
        "encoding": {
            "x": {"field": "month", "scale": "point"},
            "y": {"field": "expanded", "scale": "linear"}
        },
        "transforms": [{"type": "exp", "field": "value", "as": "expanded"}]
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
    assert_close(&values(&scene, "expanded"), &[1.0, std::f64::consts::E]);
    assert_eq!(values(&scene, "value"), vec![0.0, 1.0]);
    let roundtrip: Transform = serde_json::from_value(json!({
        "type": "exp",
        "field": "value",
        "as": "expanded"
    }))
    .unwrap();
    assert_eq!(
        serde_json::to_value(&roundtrip).unwrap(),
        json!({"type": "exp", "field": "value", "as": "expanded"})
    );
}

#[test]
fn exp_validation_diagnostics() {
    let base = json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "Jan", "value": 1}}
        ]},
        "mark": "line",
        "encoding": {
            "x": {"field": "month", "scale": "point"},
            "y": {"field": "value", "scale": "linear"}
        }
    });
    let non_numeric = {
        let mut spec = base.clone();
        spec["transforms"] = json!([{"type": "exp", "field": "month", "as": "expanded"}]);
        parse(spec)
    };
    let diagnostics = validate(&non_numeric).unwrap_err();
    assert!(
        diagnostics
            .iter()
            .any(|item| item.code == Code::ExpRequiresNumeric
                && item.path.to_string() == "transforms[0].field"),
        "{diagnostics:?}"
    );

    let empty = {
        let mut spec = base.clone();
        spec["transforms"] = json!([{"type": "exp", "field": "value", "as": ""}]);
        parse(spec)
    };
    let diagnostics = validate(&empty).unwrap_err();
    assert!(
        diagnostics
            .iter()
            .any(|item| item.code == Code::EmptyExpOutput
                && item.path.to_string() == "transforms[0].as"),
        "{diagnostics:?}"
    );

    let collision = {
        let mut spec = base;
        spec["transforms"] = json!([{"type": "exp", "field": "value", "as": "month"}]);
        parse(spec)
    };
    let diagnostics = validate(&collision).unwrap_err();
    assert!(
        diagnostics
            .iter()
            .any(|item| item.code == Code::DuplicateExpOutput
                && item.path.to_string() == "transforms[0].as"),
        "{diagnostics:?}"
    );
}
