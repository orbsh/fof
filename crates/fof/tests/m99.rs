//! M99 tests: the `log` transform.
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
fn log_in_place_natural_logarithm() {
    let spec = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "Jan", "sales": 1}},
            {"id": "b", "fields": {"month": "Feb", "sales": 2}},
            {"id": "c", "fields": {"month": "Mar", "sales": 4}}
        ]},
        "mark": "line",
        "encoding": {
            "x": {"field": "month", "scale": "point"},
            "y": {"field": "sales", "scale": "linear"}
        },
        "transforms": [{"type": "log", "field": "sales", "as": "sales"}]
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
    assert_close(
        &values(&scene, "sales"),
        &[0.0, std::f64::consts::LN_2, std::f64::consts::LN_2 * 2.0],
    );
    assert_eq!(
        serde_json::to_value(&spec.transforms[0]).unwrap(),
        json!({"type": "log", "field": "sales", "as": "sales"})
    );
}

#[test]
fn log_separate_output_preserves_source_and_roundtrips() {
    let e = std::f64::consts::E;
    let spec = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "Jan", "sales": 1.0}},
            {"id": "b", "fields": {"month": "Feb", "sales": e}},
            {"id": "c", "fields": {"month": "Mar", "sales": 10.0}}
        ]},
        "mark": "line",
        "encoding": {
            "x": {"field": "month", "scale": "point"},
            "y": {"field": "logged", "scale": "linear"}
        },
        "transforms": [{"type": "log", "field": "sales", "as": "logged"}]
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
    assert_close(&values(&scene, "logged"), &[0.0, 1.0, 10.0_f64.ln()]);
    assert_eq!(values(&scene, "sales"), vec![1.0, e, 10.0]);
    let roundtrip: Transform = serde_json::from_value(json!({
        "type": "log",
        "field": "sales",
        "as": "logged"
    }))
    .unwrap();
    assert_eq!(
        serde_json::to_value(&roundtrip).unwrap(),
        json!({"type": "log", "field": "sales", "as": "logged"})
    );
}

#[test]
fn log_validation_diagnostics() {
    let base = json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "Jan", "sales": 10}}
        ]},
        "mark": "line",
        "encoding": {
            "x": {"field": "month", "scale": "point"},
            "y": {"field": "sales", "scale": "linear"}
        }
    });
    let non_positive = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "Jan", "sales": 0}},
            {"id": "b", "fields": {"month": "Feb", "sales": -1}}
        ]},
        "mark": "line",
        "encoding": {
            "x": {"field": "month", "scale": "point"},
            "y": {"field": "sales", "scale": "linear"}
        },
        "transforms": [{"type": "log", "field": "sales", "as": "logged"}]
    }));
    let diagnostics = validate(&non_positive).unwrap_err();
    assert!(
        diagnostics
            .iter()
            .any(|item| item.code == Code::LogRequiresPositive
                && item.path.to_string() == "transforms[0].field"),
        "{diagnostics:?}"
    );

    let non_numeric = {
        let mut spec = base.clone();
        spec["transforms"] = json!([{"type": "log", "field": "month", "as": "logged"}]);
        parse(spec)
    };
    let diagnostics = validate(&non_numeric).unwrap_err();
    assert!(
        diagnostics
            .iter()
            .any(|item| item.code == Code::LogRequiresPositive
                && item.path.to_string() == "transforms[0].field"),
        "{diagnostics:?}"
    );

    let empty = {
        let mut spec = base.clone();
        spec["transforms"] = json!([{"type": "log", "field": "sales", "as": ""}]);
        parse(spec)
    };
    let diagnostics = validate(&empty).unwrap_err();
    assert!(
        diagnostics
            .iter()
            .any(|item| item.code == Code::EmptyLogOutput
                && item.path.to_string() == "transforms[0].as"),
        "{diagnostics:?}"
    );

    let collision = {
        let mut spec = base;
        spec["transforms"] = json!([{"type": "log", "field": "sales", "as": "month"}]);
        parse(spec)
    };
    let diagnostics = validate(&collision).unwrap_err();
    assert!(
        diagnostics
            .iter()
            .any(|item| item.code == Code::DuplicateLogOutput
                && item.path.to_string() == "transforms[0].as"),
        "{diagnostics:?}"
    );
}
