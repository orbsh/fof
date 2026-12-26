//! V2 axis flip tests.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::{Color, Geometry, Margin, Spec, Style, View, build_scene, validate};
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
fn axis_flip_swaps_x_and_y_channels_for_horizontal_bars() {
    let flipped: Spec = serde_json::from_value(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"cat": "A", "value": 10}},
            {"id": "b", "fields": {"cat": "B", "value": 20}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "cat", "scale": "band"},
            "y": {"field": "value", "scale": "linear"}
        },
        "axis_layout": {"flip": true}
    }))
    .unwrap();
    let manual: Spec = serde_json::from_value(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"cat": "A", "value": 10}},
            {"id": "b", "fields": {"cat": "B", "value": 20}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "value", "scale": "linear"},
            "y": {"field": "cat", "scale": "band"}
        }
    }))
    .unwrap();
    assert_eq!(validate(&flipped), Ok(()));
    assert_eq!(validate(&manual), Ok(()));
    let flipped_scene = build_scene(&flipped, &view(), &style()).unwrap();
    let manual_scene = build_scene(&manual, &view(), &style()).unwrap();
    for index in 0..2 {
        let Geometry::Rect {
            x: fx,
            y: fy,
            width: fw,
            height: fh,
        } = &flipped_scene.marks[index].geometry
        else {
            panic!("expected rect");
        };
        let Geometry::Rect {
            x: mx,
            y: my,
            width: mw,
            height: mh,
        } = &manual_scene.marks[index].geometry
        else {
            panic!("expected rect");
        };
        assert!((fx - mx).abs() < 1e-6);
        assert!((fy - my).abs() < 1e-6);
        assert!((fw - mw).abs() < 1e-6);
        assert!((fh - mh).abs() < 1e-6);
    }
    let scale_x = flipped_scene
        .scales
        .iter()
        .find(|scale| scale.channel == "x")
        .unwrap();
    let scale_y = flipped_scene
        .scales
        .iter()
        .find(|scale| scale.channel == "y")
        .unwrap();
    let manual_y = manual_scene
        .scales
        .iter()
        .find(|scale| scale.channel == "y")
        .unwrap();
    assert_eq!(scale_x.domain, manual_scene.scales[0].domain);
    assert_eq!(scale_y.domain, manual_y.domain);
}

#[test]
fn flip_roundtrips_json() {
    let spec: Spec = serde_json::from_value(json!({
        "coordinate": "cartesian",
        "data": {"rows": []},
        "mark": "bar",
        "encoding": {
            "x": {"field": "cat", "scale": "band"},
            "y": {"field": "value", "scale": "linear"}
        },
        "axis_layout": {"flip": true}
    }))
    .unwrap();
    let value = serde_json::to_value(&spec).unwrap();
    assert_eq!(value["axis_layout"]["flip"], true);
}

#[test]
fn flip_swaps_dodge_and_stack_axes_for_horizontal_layouts() {
    let flipped: Spec = serde_json::from_value(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a1", "fields": {"cat": "A", "value": 10, "series": "s1"}},
            {"id": "a2", "fields": {"cat": "A", "value": 14, "series": "s2"}},
            {"id": "b1", "fields": {"cat": "B", "value": 12, "series": "s1"}},
            {"id": "b2", "fields": {"cat": "B", "value": 16, "series": "s2"}}
        ]},
        "series": {"field": "series"},
        "transforms": [{"type": "dodge", "axis": "x"}],
        "mark": "bar",
        "encoding": {
            "x": {"field": "cat", "scale": "band"},
            "y": {"field": "value", "scale": "linear"}
        },
        "axis_layout": {"flip": true}
    }))
    .unwrap();
    let manual: Spec = serde_json::from_value(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a1", "fields": {"cat": "A", "value": 10, "series": "s1"}},
            {"id": "a2", "fields": {"cat": "A", "value": 14, "series": "s2"}},
            {"id": "b1", "fields": {"cat": "B", "value": 12, "series": "s1"}},
            {"id": "b2", "fields": {"cat": "B", "value": 16, "series": "s2"}}
        ]},
        "series": {"field": "series"},
        "transforms": [{"type": "dodge", "axis": "y"}],
        "mark": "bar",
        "encoding": {
            "x": {"field": "value", "scale": "linear"},
            "y": {"field": "cat", "scale": "band"}
        }
    }))
    .unwrap();
    let flipped_scene = build_scene(&flipped, &view(), &style()).unwrap();
    let manual_scene = build_scene(&manual, &view(), &style()).unwrap();
    for index in 0..4 {
        let Geometry::Rect {
            x: fx,
            y: fy,
            width: fw,
            height: fh,
        } = &flipped_scene.marks[index].geometry
        else {
            panic!("expected rect");
        };
        let Geometry::Rect {
            x: mx,
            y: my,
            width: mw,
            height: mh,
        } = &manual_scene.marks[index].geometry
        else {
            panic!("expected rect");
        };
        assert!((fx - mx).abs() < 1e-6);
        assert!((fy - my).abs() < 1e-6);
        assert!((fw - mw).abs() < 1e-6);
        assert!((fh - mh).abs() < 1e-6);
    }
}
