//! M60 tests: value/pixel mapping on continuous scales (linear, log, time).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::{Color, Margin, ReaderState, Spec, Style, View, build_scene_with};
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

fn approx(left: f64, right: f64) {
    assert!((left - right).abs() < 1e-6, "{left} != {right}");
}

#[test]
fn log_scale_maps_values_geometrically_between_pixels() {
    let spec = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"x": 1, "y": 1}},
            {"id": "b", "fields": {"x": 2, "y": 10}},
            {"id": "c", "fields": {"x": 3, "y": 100}}
        ]},
        "mark": "line",
        "encoding": {
            "x": {"field": "x", "scale": "linear"},
            "y": {"field": "y", "scale": "log"}
        }
    }));
    let scene = build_scene_with(
        &spec,
        &spec.data,
        &ReaderState::default(),
        &view(),
        &style(),
    )
    .unwrap();
    let bottom = scene.pixel_at_value("y", 1.0).unwrap();
    let middle = scene.pixel_at_value("y", 10.0).unwrap();
    let top = scene.pixel_at_value("y", 100.0).unwrap();
    approx(bottom, 260.0);
    approx(top, 20.0);
    approx(middle, 140.0);
    approx(scene.value_at_pixel("y", middle).unwrap(), 10.0);
    approx(scene.value_at_pixel("y", bottom).unwrap(), 1.0);
    approx(scene.value_at_pixel("y", top).unwrap(), 100.0);
    assert!(scene.pixel_at_value("y", 0.0).is_none());
    assert!(scene.pixel_at_value("y", -5.0).is_none());
    assert!(scene.pixel_at_value("y", f64::NAN).is_none());
}

#[test]
fn time_scale_maps_milliseconds_linearly_and_clamps_pixels() {
    let spec = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"day": 0, "y": 1}},
            {"id": "b", "fields": {"day": 86_400_000, "y": 2}}
        ]},
        "mark": "line",
        "encoding": {
            "x": {"field": "day", "scale": "time"},
            "y": {"field": "y", "scale": "linear"}
        }
    }));
    let scene = build_scene_with(
        &spec,
        &spec.data,
        &ReaderState::default(),
        &view(),
        &style(),
    )
    .unwrap();
    let left = scene.pixel_at_value("x", 0.0).unwrap();
    let right = scene.pixel_at_value("x", 86_400_000.0).unwrap();
    let mid = scene.pixel_at_value("x", 43_200_000.0).unwrap();
    approx(left, 50.0);
    approx(right, 380.0);
    approx(mid, 215.0);
    approx(scene.value_at_pixel("x", mid).unwrap(), 43_200_000.0);
    approx(scene.value_at_pixel("x", left - 500.0).unwrap(), 0.0);
    approx(
        scene.value_at_pixel("x", right + 500.0).unwrap(),
        86_400_000.0,
    );
}

#[test]
fn band_and_non_position_channels_have_no_pixel_mapping() {
    let spec = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "Jan", "sales": 10}},
            {"id": "b", "fields": {"month": "Feb", "sales": 20}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "sales", "scale": "linear"}
        }
    }));
    let scene = build_scene_with(
        &spec,
        &spec.data,
        &ReaderState::default(),
        &view(),
        &style(),
    )
    .unwrap();
    assert!(scene.pixel_at_value("x", 0.0).is_none());
    assert!(scene.value_at_pixel("x", 100.0).is_none());
    assert!(scene.pixel_at_value("color", 1.0).is_none());
    assert!(scene.value_at_pixel("missing", 100.0).is_none());
    assert!(scene.pixel_at_value("y", f64::INFINITY).is_none());
    assert!(scene.value_at_pixel("y", f64::NAN).is_none());
}
