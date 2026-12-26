//! M10 tests: time scales (ISO-8601 strings and epoch milliseconds, UTC calendar ticks).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::{
    Code, Color, Domain, Geometry, Margin, ScaleType, Spec, Style, View, build_scene,
    parse_time_str, validate,
};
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
        series_colors: vec![Color::rgb(30, 80, 200), Color::rgb(200, 80, 30)],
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

fn parse(value: serde_json::Value) -> Spec {
    serde_json::from_value(value).unwrap()
}

fn approx(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "{a} != {b}");
}

#[test]
fn parse_time_strings_and_epoch_milliseconds() {
    assert_eq!(parse_time_str("1970-01-01"), Some(0.0));
    assert_eq!(parse_time_str("1970-01-02T00:00:00Z"), Some(86_400_000.0));
    assert_eq!(
        parse_time_str("2024-01-01T00:00:00Z"),
        Some(1_704_067_200_000.0)
    );
    // Offset is applied: 02:00+02:00 is midnight UTC.
    assert_eq!(
        parse_time_str("2024-01-01T02:00:00+02:00"),
        Some(1_704_067_200_000.0)
    );
    assert_eq!(
        parse_time_str("2024-01-01T00:00:00.250Z"),
        Some(1_704_067_200_250.0)
    );
    assert_eq!(
        parse_time_str("2024-02-29"),
        parse_time_str("2024-02-29T00:00:00Z")
    );
    assert_eq!(parse_time_str("2024-02-30"), None);
    assert_eq!(parse_time_str("2023-02-29"), None);
    assert_eq!(parse_time_str("not a date"), None);
    assert_eq!(parse_time_str("2024-01-01T24:00:00Z"), None);
    assert_eq!(parse_time_str("2024-01-01T00:00:00+25:00"), None);
}

#[test]
fn time_scale_maps_dates_and_emits_daily_ticks() {
    let spec = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "r1", "fields": {"day": "2024-01-01", "value": 1}},
            {"id": "r2", "fields": {"day": "2024-01-02", "value": 2}},
            {"id": "r3", "fields": {"day": "2024-01-03", "value": 3}}
        ]},
        "mark": "line",
        "encoding": {
            "x": {"field": "day", "scale": "time"},
            "y": {"field": "value", "scale": "linear"}
        }
    }));
    let scene = build_scene(&spec, &view(), &style()).unwrap();
    let x_scale = scene
        .scales
        .iter()
        .find(|scale| scale.channel == "x")
        .unwrap();
    assert_eq!(x_scale.scale, ScaleType::Time);
    assert_eq!(
        x_scale.domain,
        Domain::Continuous {
            min: 1_704_067_200_000.0,
            max: 1_704_240_000_000.0
        }
    );
    let labels: Vec<&str> = x_scale
        .ticks
        .iter()
        .map(|tick| tick.label.as_str())
        .collect();
    assert_eq!(
        labels,
        vec![
            "2024-01-01 00:00",
            "2024-01-01 06:00",
            "2024-01-01 12:00",
            "2024-01-01 18:00",
            "2024-01-02 00:00",
            "2024-01-02 06:00",
            "2024-01-02 12:00",
            "2024-01-02 18:00",
            "2024-01-03 00:00",
        ]
    );
    let Geometry::Polyline { points } = &scene.marks[0].geometry else {
        panic!("expected polyline");
    };
    approx(points[0].0, 50.0);
    approx(points[1].0, 215.0);
    approx(points[2].0, 380.0);
}

#[test]
fn time_scale_accepts_epoch_milliseconds_and_month_ticks() {
    let numeric = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "r1", "fields": {"t": 0, "value": 1}},
            {"id": "r2", "fields": {"t": 86400000, "value": 2}}
        ]},
        "mark": "point",
        "encoding": {
            "x": {"field": "t", "scale": "time"},
            "y": {"field": "value", "scale": "linear"}
        }
    }));
    let scene = build_scene(&numeric, &view(), &style()).unwrap();
    let x_scale = scene
        .scales
        .iter()
        .find(|scale| scale.channel == "x")
        .unwrap();
    assert_eq!(
        x_scale.domain,
        Domain::Continuous {
            min: 0.0,
            max: 86_400_000.0
        }
    );
    assert_eq!(x_scale.ticks.len(), 9);
    assert_eq!(x_scale.ticks[0].label, "1970-01-01 00:00");
    assert_eq!(x_scale.ticks[8].label, "1970-01-02 00:00");

    let months = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "r1", "fields": {"day": "2024-01-01", "value": 1}},
            {"id": "r2", "fields": {"day": "2024-04-01", "value": 2}}
        ]},
        "mark": "line",
        "encoding": {
            "x": {"field": "day", "scale": "time"},
            "y": {"field": "value", "scale": "linear"}
        }
    }));
    let scene = build_scene(&months, &view(), &style()).unwrap();
    let x_scale = scene
        .scales
        .iter()
        .find(|scale| scale.channel == "x")
        .unwrap();
    let labels: Vec<&str> = x_scale
        .ticks
        .iter()
        .map(|tick| tick.label.as_str())
        .collect();
    assert_eq!(labels, vec!["2024-01", "2024-02", "2024-03", "2024-04"]);
}

#[test]
fn time_scale_validation_reports_bad_values() {
    let bad = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "r1", "fields": {"day": "2024-01-01", "value": 1}},
            {"id": "r2", "fields": {"day": "not-a-date", "value": 2}}
        ]},
        "mark": "line",
        "encoding": {
            "x": {"field": "day", "scale": "time"},
            "y": {"field": "value", "scale": "linear"}
        }
    }));
    let errors = validate(&bad).unwrap_err();
    assert!(
        errors
            .iter()
            .any(|diagnostic| diagnostic.code == Code::ScaleRequiresTime
                && diagnostic.path.to_string() == "encoding.x.field")
    );

    let boolean = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [{"id": "r1", "fields": {"day": true, "value": 1}}]},
        "mark": "line",
        "encoding": {
            "x": {"field": "day", "scale": "time"},
            "y": {"field": "value", "scale": "linear"}
        }
    }));
    assert!(validate(&boolean).is_err());
}
