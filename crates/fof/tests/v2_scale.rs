//! V2-2 sqrt scale tests (area-proportional radius encoding).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::{Code, Color, Margin, Spec, Style, View, build_scene, validate};
use serde_json::json;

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
        series_colors: vec![Color::rgb(30, 80, 200)],
        stroke_width: 2.0,
        point_radius: 4.0,
        size_range: (3.0, 9.0),
        grid_color: None,
        grid_width: 1.0,
        donut_hole: 0.0,
        sequential_colors: None,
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

fn approx(left: f64, right: f64) {
    assert!((left - right).abs() < 1e-6, "{left} vs {right}");
}

#[test]
fn sqrt_scale_maps_and_inverts_non_negative_values() {
    let spec: Spec = serde_json::from_value(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"x": 1, "y": 0}},
            {"id": "b", "fields": {"x": 2, "y": 4}},
            {"id": "c", "fields": {"x": 3, "y": 9}}
        ]},
        "mark": "point",
        "encoding": {
            "x": {"field": "x", "scale": "linear"},
            "y": {"field": "y", "scale": "sqrt"}
        }
    }))
    .unwrap();
    assert_eq!(validate(&spec), Ok(()));
    let scene = build_scene(&spec, &view(), &style()).unwrap();
    approx(scene.pixel_at_value("y", 0.0).unwrap(), 260.0);
    approx(scene.pixel_at_value("y", 4.0).unwrap(), 100.0);
    approx(scene.pixel_at_value("y", 9.0).unwrap(), 20.0);
    approx(scene.value_at_pixel("y", 100.0).unwrap(), 4.0);
    approx(scene.value_at_pixel("y", 260.0).unwrap(), 0.0);
    let scale = scene
        .scales
        .iter()
        .find(|scale| scale.channel == "y")
        .unwrap();
    assert_eq!(scale.scale, fof::ScaleType::Sqrt);
    assert!(scale.ticks.iter().any(|tick| tick.label == "4"));
}

#[test]
fn sqrt_scale_works_on_polar_bars_for_area_proportional_radius() {
    let spec: Spec = serde_json::from_value(json!({
        "coordinate": "polar",
        "data": {"rows": [
            {"id": "a", "fields": {"cat": "A", "value": 4}},
            {"id": "b", "fields": {"cat": "B", "value": 16}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "cat", "scale": "band"},
            "y": {"field": "value", "scale": "sqrt"}
        }
    }))
    .unwrap();
    assert_eq!(validate(&spec), Ok(()));
    let scene = build_scene(&spec, &view(), &style()).unwrap();
    let fof::Geometry::Wedge { r_outer: first, .. } = scene.marks[0].geometry else {
        panic!("expected wedge");
    };
    let fof::Geometry::Wedge {
        r_outer: second, ..
    } = scene.marks[1].geometry
    else {
        panic!("expected wedge");
    };
    approx(first, 60.0);
    approx(second, 120.0);
}

#[test]
fn sqrt_scale_validation_rejects_negative_values() {
    let spec: Spec = serde_json::from_value(json!({
        "coordinate": "cartesian",
        "data": {"rows": [{"id": "a", "fields": {"x": 1, "y": -1}}]},
        "mark": "point",
        "encoding": {
            "x": {"field": "x", "scale": "linear"},
            "y": {"field": "y", "scale": "sqrt"}
        }
    }))
    .unwrap();
    let diagnostics = validate(&spec).unwrap_err();
    assert!(
        diagnostics
            .iter()
            .any(|item| item.code == Code::ScaleRequiresNonNegative),
        "{diagnostics:?}"
    );
}
