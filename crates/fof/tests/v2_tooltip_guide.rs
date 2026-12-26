//! V2 tooltip guide-line (auxiliary axis) tests.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::{Color, Margin, Style, TooltipLayout, View, build_scene, tooltip_layout};
use serde_json::json;

fn style() -> Style {
    Style {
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
        color_scheme: None,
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

#[test]
fn tooltip_exposes_x_and_y_guide_pixels() {
    let spec: fof::Spec = serde_json::from_value(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "r1", "fields": {"month": "Jan", "sales": 10}},
            {"id": "r2", "fields": {"month": "Feb", "sales": 20}}
        ]},
        "mark": "point",
        "encoding": {
            "x": {"field": "sales", "scale": "linear"},
            "y": {"field": "sales", "scale": "linear"}
        },
        "interaction": {"hover": true, "tooltip": {"fields": ["month", "sales"]}}
    }))
    .unwrap();
    let scene = build_scene(&spec, &view(), &style()).unwrap();
    let layout: TooltipLayout = tooltip_layout(&scene, &style(), "r1", (100.0, 80.0)).unwrap();
    assert_eq!(layout.guide_x, scene.pixel_at_value("x", 10.0));
    assert_eq!(layout.guide_y, scene.pixel_at_value("y", 10.0));
    assert!(layout.guide_x.is_some());
    assert!(layout.guide_y.is_some());
    assert_eq!(layout.row_id, "r1");
    assert_eq!(layout.row_fields.len(), 2);
    assert!(
        layout
            .row_fields
            .iter()
            .any(|entry| entry.field == "sales" && entry.value == "10")
    );
}

#[test]
fn polar_tooltip_keeps_cartesian_guide_lines_disabled() {
    let spec: fof::Spec = serde_json::from_value(json!({
        "coordinate": "polar",
        "data": {"rows": [
            {"id": "r1", "fields": {"cat": "A", "value": 10}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "cat", "scale": "band"},
            "y": {"field": "value", "scale": "linear"}
        },
        "interaction": {"hover": true, "tooltip": {"fields": ["cat", "value"]}}
    }))
    .unwrap();
    let scene = build_scene(&spec, &view(), &style()).unwrap();
    let layout = tooltip_layout(&scene, &style(), "r1", (100.0, 80.0)).unwrap();
    assert!(layout.guide_x.is_none());
    assert!(layout.guide_y.is_none());
}
