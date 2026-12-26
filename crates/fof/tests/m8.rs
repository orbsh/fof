//! M8 tests: cartesian grid, polar axis chrome and polar donut hole.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::{
    Color, Coordinate, Element, Geometry, Margin, SceneError, Spec, Style, View, build_scene,
};
use serde_json::json;

fn style(grid: Option<Color>, donut_hole: f64) -> Style {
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
        grid_color: grid,
        grid_width: 1.5,
        donut_hole,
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
fn cartesian_grid_lines_follow_ticks_only_when_styled() {
    let spec = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "r1", "fields": {"month": "Jan", "value": 4}},
            {"id": "r2", "fields": {"month": "Feb", "value": 8}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "value", "scale": "linear"}
        }
    }));
    let grid_color = Color::rgb(200, 200, 200);
    let scene = build_scene(&spec, &view(), &style(Some(grid_color), 0.0)).unwrap();
    assert!(scene.polar_axes.is_none());
    let grid_lines: Vec<&Element> = scene
        .elements
        .iter()
        .filter(|element| matches!(element, Element::Line { stroke, .. } if *stroke == grid_color))
        .collect();
    // 2 band ticks + 5 linear ticks (0,2,4,6,8) in domain 0..8.
    assert_eq!(grid_lines.len(), 2 + 5);
    for element in &grid_lines {
        let Element::Line { stroke_width, .. } = element else {
            panic!("expected line");
        };
        approx(*stroke_width, 1.5);
    }
    assert!(matches!(grid_lines[0], Element::Line { x1, .. } if *x1 > 50.0 && *x1 < 380.0));

    let plain = build_scene(&spec, &view(), &style(None, 0.0)).unwrap();
    assert!(
        !plain.elements.iter().any(
            |element| matches!(element, Element::Line { stroke, .. } if *stroke == grid_color)
        )
    );

    let mut bad_style = style(Some(grid_color), 0.0);
    bad_style.grid_width = 0.0;
    assert!(matches!(
        build_scene(&spec, &view(), &bad_style).unwrap_err(),
        SceneError::Render { ref path, .. } if path.to_string() == "style.grid_width"
    ));
}

#[test]
fn polar_axes_export_angular_and_radial_ticks_with_chrome() {
    let spec = parse(json!({
        "coordinate": "polar",
        "data": {"rows": [
            {"id": "r1", "fields": {"cat": "A", "value": 10}},
            {"id": "r2", "fields": {"cat": "B", "value": 20}}
        ]},
        "mark": "point",
        "encoding": {
            "x": {"field": "cat", "scale": "band"},
            "y": {"field": "value", "scale": "linear"}
        }
    }));
    let grid_color = Color::rgb(220, 220, 220);
    let scene = build_scene(&spec, &view(), &style(Some(grid_color), 0.0)).unwrap();
    assert_eq!(scene.coordinate, Coordinate::Polar);
    assert!(scene.axes.is_empty());
    let polar = scene.polar_axes.as_ref().unwrap();
    approx(polar.center.0, 215.0);
    approx(polar.center.1, 140.0);
    approx(polar.radius, 120.0);
    let angular_labels: Vec<&str> = polar
        .angular
        .iter()
        .map(|tick| tick.label.as_str())
        .collect();
    assert_eq!(angular_labels, vec!["A", "B"]);
    approx(polar.angular[0].position, 0.25);
    approx(polar.angular[0].at.0, 335.0);
    approx(polar.angular[0].at.1, 140.0);
    approx(polar.angular[1].at.0, 95.0);
    let radial_labels: Vec<&str> = polar
        .radial
        .iter()
        .map(|tick| tick.label.as_str())
        .collect();
    assert_eq!(radial_labels, vec!["0", "5", "10", "15", "20"]);
    approx(polar.radial[1].position, 0.25);
    approx(polar.radial[1].at.0, 215.0 + 30.0);
    approx(polar.radial[1].at.1, 140.0);

    let outer_rings = scene
        .elements
        .iter()
        .filter(|element| {
            matches!(element, Element::Polyline { stroke, .. } if *stroke == Color::rgb(100, 100, 100))
        })
        .count();
    assert_eq!(outer_rings, 1);
    let grid_rings = scene
        .elements
        .iter()
        .filter(
            |element| matches!(element, Element::Polyline { stroke, .. } if *stroke == grid_color),
        )
        .count();
    assert_eq!(grid_rings, 4);
    let grid_spokes = scene
        .elements
        .iter()
        .filter(|element| matches!(element, Element::Line { stroke, .. } if *stroke == grid_color))
        .count();
    assert_eq!(grid_spokes, 2);
    let texts = scene
        .elements
        .iter()
        .filter(|element| matches!(element, Element::Text { .. }))
        .count();
    assert_eq!(texts, 2 + 5);
}

#[test]
fn polar_donut_hole_scales_the_radial_extent() {
    let spec = parse(json!({
        "coordinate": "polar",
        "data": {"rows": [{"id": "r1", "fields": {"cat": "A", "value": 5}}]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "cat", "scale": "band"},
            "y": {"field": "value", "scale": "linear"}
        }
    }));
    let scene = build_scene(&spec, &view(), &style(None, 0.5)).unwrap();
    let Geometry::Wedge {
        r_inner, r_outer, ..
    } = scene.marks[0].geometry
    else {
        panic!("expected wedge");
    };
    approx(r_inner, 0.5 * 120.0);
    approx(r_outer, 120.0);

    let polar = scene.polar_axes.as_ref().unwrap();
    let angular_labels: Vec<&str> = polar
        .angular
        .iter()
        .map(|tick| tick.label.as_str())
        .collect();
    // Polar: x (category A) is angular; y (value 0..5) is radial.
    assert_eq!(angular_labels, vec!["A"]);
    let radial_labels: Vec<&str> = polar
        .radial
        .iter()
        .map(|tick| tick.label.as_str())
        .collect();
    assert_eq!(radial_labels, vec!["0", "1", "2", "3", "4", "5"]);

    assert!(matches!(
        build_scene(&spec, &view(), &style(None, 1.5)).unwrap_err(),
        SceneError::Render { ref path, .. } if path.to_string() == "style.donut_hole"
    ));
}
