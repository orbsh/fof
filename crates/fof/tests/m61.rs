//! M61 tests: category pixel mapping on band and point position channels.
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
fn band_scale_maps_category_centres_and_clamps_inverse_pixels() {
    let spec = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "Jan", "sales": 10}},
            {"id": "b", "fields": {"month": "Feb", "sales": 20}},
            {"id": "c", "fields": {"month": "Mar", "sales": 15}}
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
    approx(scene.pixel_at_label("x", "Jan").unwrap(), 105.0);
    approx(scene.pixel_at_label("x", "Feb").unwrap(), 215.0);
    approx(scene.pixel_at_label("x", "Mar").unwrap(), 325.0);
    assert_eq!(scene.label_at_pixel("x", 105.0).as_deref(), Some("Jan"));
    assert_eq!(scene.label_at_pixel("x", 159.9).as_deref(), Some("Jan"));
    assert_eq!(scene.label_at_pixel("x", 160.0).as_deref(), Some("Feb"));
    assert_eq!(scene.label_at_pixel("x", 390.0).as_deref(), Some("Mar"));
    assert_eq!(scene.label_at_pixel("x", 0.0).as_deref(), Some("Jan"));
    assert!(scene.pixel_at_label("x", "Apr").is_none());
    assert!(scene.label_at_pixel("x", f64::NAN).is_none());
}

#[test]
fn point_scale_maps_category_centres_like_bands() {
    let spec = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"day": "Mon", "value": 1}},
            {"id": "b", "fields": {"day": "Tue", "value": 2}}
        ]},
        "mark": "line",
        "encoding": {
            "x": {"field": "day", "scale": "point"},
            "y": {"field": "value", "scale": "linear"}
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
    approx(scene.pixel_at_label("x", "Mon").unwrap(), 132.5);
    approx(scene.pixel_at_label("x", "Tue").unwrap(), 297.5);
    assert_eq!(scene.label_at_pixel("x", 132.5).as_deref(), Some("Mon"));
    assert_eq!(scene.label_at_pixel("x", 250.0).as_deref(), Some("Tue"));
    assert_eq!(scene.label_at_pixel("x", 999.0).as_deref(), Some("Tue"));
}

#[test]
fn discrete_mapping_rejects_continuous_and_non_position_channels() {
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
    assert!(scene.pixel_at_label("y", "10").is_none());
    assert!(scene.label_at_pixel("y", 100.0).is_none());
    assert!(scene.pixel_at_label("color", "Jan").is_none());
    assert!(scene.label_at_pixel("missing", 100.0).is_none());
}
