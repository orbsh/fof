//! M102 tests: continuous colour-scale legend data.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::{Color, Margin, ReaderState, Spec, Style, View, build_scene_with, validate};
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
        sequential_colors: Some(vec![Color::rgb(255, 0, 0), Color::rgb(0, 0, 255)]),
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

fn scene(value: Value) -> fof::Scene {
    let spec = parse(value);
    assert_eq!(validate(&spec), Ok(()));
    build_scene_with(
        &spec,
        &spec.data,
        &ReaderState::default(),
        &view(),
        &style(),
    )
    .unwrap()
}

fn color_spec(scale: &str, values: &[f64]) -> Value {
    let rows: Vec<Value> = values
        .iter()
        .enumerate()
        .map(|(index, value)| {
            json!({
                "id": format!("r{index}"),
                "fields": {"x": format!("c{index}"), "value": value}
            })
        })
        .collect();
    json!({
        "coordinate": "cartesian",
        "data": {"rows": rows},
        "mark": "point",
        "encoding": {
            "x": {"field": "x", "scale": "band"},
            "y": {"field": "value", "scale": "linear"},
            "color": {"field": "value", "scale": scale}
        }
    })
}

fn assert_close(left: f64, right: f64) {
    assert!((left - right).abs() < 1e-9, "{left} vs {right}");
}

#[test]
fn linear_color_legend_exports_domain_stops_and_ticks() {
    let scene = scene(color_spec("linear", &[0.0, 5.0, 10.0]));
    let legend = scene.controls.color_legend.clone().unwrap();
    assert_eq!(legend.field, "value");
    assert_close(legend.min, 0.0);
    assert_close(legend.max, 10.0);
    assert!(!legend.log);
    assert_eq!(legend.stops.len(), 2);
    assert_close(legend.stops[0].position, 0.0);
    assert_close(legend.stops[1].position, 1.0);
    assert_eq!(legend.stops[0].color, Color::rgb(255, 0, 0));
    assert_eq!(legend.stops[1].color, Color::rgb(0, 0, 255));
    assert!(!legend.ticks.is_empty());
    assert_close(legend.ticks.first().unwrap().position, 0.0);
    assert_close(legend.ticks.last().unwrap().position, 1.0);
    for pair in legend.ticks.windows(2) {
        assert!(pair[0].position < pair[1].position);
        assert!(pair[0].value < pair[1].value);
    }
}

#[test]
fn log_color_legend_uses_log_positions() {
    let scene = scene(color_spec("log", &[1.0, 10.0, 100.0]));
    let legend = scene.controls.color_legend.clone().unwrap();
    assert_eq!(legend.field, "value");
    assert_close(legend.min, 1.0);
    assert_close(legend.max, 100.0);
    assert!(legend.log);
    let middle = legend
        .ticks
        .iter()
        .find(|tick| (tick.value - 10.0).abs() < 1e-9)
        .expect("tick at 10");
    assert_close(middle.position, 0.5);
    for tick in &legend.ticks {
        assert!((0.0..=1.0).contains(&tick.position));
        assert!(!tick.label.is_empty());
    }
}

#[test]
fn discrete_and_absent_color_channels_have_no_color_legend() {
    let discrete = scene(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"x": "A", "y": 1, "group": "one"}},
            {"id": "b", "fields": {"x": "B", "y": 2, "group": "two"}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "x", "scale": "band"},
            "y": {"field": "y", "scale": "linear"},
            "color": {"field": "group", "scale": "band"}
        }
    }));
    assert!(discrete.controls.color_legend.is_none());
    let json = serde_json::to_value(&discrete).unwrap();
    assert!(json["controls"].get("color_legend").is_none());

    let plain = scene(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"x": "A", "y": 1}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "x", "scale": "band"},
            "y": {"field": "y", "scale": "linear"}
        }
    }));
    assert!(plain.controls.color_legend.is_none());
    let continuous = scene(color_spec("linear", &[0.0, 10.0]));
    assert!(continuous.controls.color_legend.is_some());
    let serialized = serde_json::to_value(&continuous).unwrap();
    assert_eq!(serialized["controls"]["color_legend"]["field"], "value");
    assert_eq!(
        serialized["controls"]["color_legend"]["stops"][0]["position"],
        0.0
    );
}
