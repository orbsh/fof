//! Stacking over continuous/time position scales (trends and time bars).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use fof::{Domain, Geometry, Margin, Mark, ReaderState, Spec, StackMode, Style, View, build_scene_with};
use serde_json::json;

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

fn style() -> Style {
    Style {
        font_family: "sans-serif".into(),
        font_size: 12.0,
        text_color: fof::Color::rgb(20, 20, 20),
        axis_color: fof::Color::rgb(100, 100, 100),
        axis_width: 1.0,
        tick_length: 4.0,
        label_gap: 5.0,
        color_scheme: fof::ColorScheme::morandi(),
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

fn rows() -> serde_json::Value {
    json!([
        {"id": "a1", "fields": {"day": "2026-12-01", "value": 2, "dept": "A"}},
        {"id": "b1", "fields": {"day": "2026-12-01", "value": 3, "dept": "B"}},
        {"id": "a2", "fields": {"day": "2026-12-02", "value": 1.5, "dept": "A"}},
        {"id": "b2", "fields": {"day": "2026-12-02", "value": 2.5, "dept": "B"}}
    ])
}

fn spec(mark: &str) -> Spec {
    serde_json::from_value(json!({
        "coordinate": "cartesian",
        "data": {"rows": rows()},
        "series": {"field": "dept"},
        "mark": mark,
        "line": {"smooth": false},
        "encoding": {
            "x": {"field": "day", "scale": "time"},
            "y": {"field": "value", "scale": "linear"}
        }
    }))
    .unwrap()
}

fn y_max(scene: &fof::Scene) -> f64 {
    match &scene
        .scales
        .iter()
        .find(|scale| scale.channel == "y")
        .expect("y scale")
        .domain
    {
        Domain::Continuous { max, .. } => *max,
        other => panic!("unexpected y domain {other:?}"),
    }
}

#[test]
fn stacked_time_line_builds_and_sums_series() {
    let spec = spec("line");
    let state = ReaderState {
        stack: Some(StackMode::Y),
        ..ReaderState::default()
    };
    let scene = build_scene_with(&spec, &spec.data, &state, &view(), &style()).unwrap();
    assert_eq!(scene.controls.stack_mode, StackMode::Y);
    assert_eq!(y_max(&scene), 5.0);
    assert_eq!(scene.marks.len(), 2);
    // Series B at day 2 has raw 2.5 but stack top 4.0 (1.5 + 2.5): on the 0..5 y scale its
    // pixel y is 260 - 4/5 * 240 = 68, not the raw-value position.
    let b = scene
        .marks
        .iter()
        .find(|mark| mark.series.as_deref() == Some("B"))
        .expect("series B mark");
    let Geometry::Polyline { points } = &b.geometry else {
        panic!("expected stacked line polyline, got {:?}", b.geometry);
    };
    assert!((points[1].1 - 68.0).abs() < 1e-6, "stacked y {}", points[1].1);

    let off = build_scene_with(&spec, &spec.data, &ReaderState::default(), &view(), &style())
        .unwrap();
    assert_eq!(off.controls.stack_mode, StackMode::Off);
    assert!(y_max(&off) < 3.5, "unstacked y max {}", y_max(&off));
}

#[test]
fn stacked_time_bars_use_vertical_y_stack() {
    // A time-x bar is reached through the universal mark override (the declared line spec
    // validates; the reader switches it to bar), then stacked on y like any vertical bar.
    let spec = spec("line");
    let state = ReaderState {
        mark: Some(Mark::Bar),
        stack: Some(StackMode::Y),
        ..ReaderState::default()
    };
    let scene = build_scene_with(&spec, &spec.data, &state, &view(), &style()).unwrap();
    assert_eq!(scene.controls.stack_mode, StackMode::Y);
    assert_eq!(y_max(&scene), 5.0);
    assert_eq!(scene.marks.len(), 4);
}

#[test]
fn stacked_time_bars_reject_the_wrong_axis_choice_with_fallback_off() {
    let spec = spec("line");
    let state = ReaderState {
        mark: Some(Mark::Bar),
        stack: Some(StackMode::X),
        ..ReaderState::default()
    };
    let scene = build_scene_with(&spec, &spec.data, &state, &view(), &style()).unwrap();
    assert_eq!(scene.controls.stack_mode, StackMode::Off);
}
