//! M11 tests: explicit sequential palette token and polar label collision handling.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::{
    Color, ColorScheme, Element, Margin, PolarTick, Spec, Style, TextAnchor, View, build_scene,
};
use serde_json::json;

fn style() -> Style {
    Style {
        color_scheme: fof::ColorScheme::morandi(),
        font_family: "Test Sans".to_string(),
        font_size: 12.0,
        text_color: Color::rgb(20, 20, 20),
        axis_color: Color::rgb(100, 100, 100),
        axis_width: 1.0,
        tick_length: 4.0,
        label_gap: 5.0,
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

fn parse(value: serde_json::Value) -> Spec {
    serde_json::from_value(value).unwrap()
}

fn box_of(tick: &PolarTick, size: f64) -> (f64, f64, f64, f64) {
    let width = tick.label.chars().count() as f64 * size * 0.6;
    let x0 = match tick.label_anchor {
        TextAnchor::Start => tick.label_at.0,
        TextAnchor::Middle => tick.label_at.0 - width / 2.0,
        TextAnchor::End => tick.label_at.0 - width,
    };
    (
        x0,
        tick.label_at.1 - size / 2.0,
        x0 + width,
        tick.label_at.1 + size / 2.0,
    )
}

fn assert_disjoint(tick_lists: &[&Vec<PolarTick>], size: f64) {
    let boxes: Vec<(f64, f64, f64, f64)> = tick_lists
        .iter()
        .flat_map(|ticks| ticks.iter().map(|tick| box_of(tick, size)))
        .collect();
    for (i, a) in boxes.iter().enumerate() {
        for b in boxes.iter().skip(i + 1) {
            assert!(
                !(a.0 < b.2 && b.0 < a.2 && a.1 < b.3 && b.1 < a.3),
                "labels overlap: {a:?} vs {b:?}"
            );
        }
    }
}

#[test]
fn colour_scheme_drives_continuous_and_discrete_colours() {
    let scheme = ColorScheme::morandi();
    let continuous = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "r1", "fields": {"x": 1, "y": 1, "v": 0}},
            {"id": "r2", "fields": {"x": 2, "y": 2, "v": 5}},
            {"id": "r3", "fields": {"x": 3, "y": 3, "v": 10}}
        ]},
        "mark": "point",
        "encoding": {
            "x": {"field": "x", "scale": "linear"},
            "y": {"field": "y", "scale": "linear"},
            "color": {"field": "v", "scale": "linear"}
        }
    }));
    let scene = build_scene(&continuous, &view(), &style()).unwrap();
    let circles: Vec<Color> = scene
        .elements
        .iter()
        .filter_map(|element| match element {
            Element::Circle { fill, .. } => Some(*fill),
            _ => None,
        })
        .collect();
    assert_eq!(circles.len(), 3);
    assert_eq!(
        circles,
        vec![
            scheme.data_color(0.0).unwrap(),
            scheme.data_color(0.5).unwrap(),
            scheme.data_color(1.0).unwrap()
        ]
    );

    let discrete = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "r1", "fields": {"x": 1, "y": 1, "kind": "A"}},
            {"id": "r2", "fields": {"x": 2, "y": 2, "kind": "B"}}
        ]},
        "mark": "point",
        "encoding": {
            "x": {"field": "x", "scale": "linear"},
            "y": {"field": "y", "scale": "linear"},
            "color": {"field": "kind", "scale": "band"}
        }
    }));
    let scene = build_scene(&discrete, &view(), &style()).unwrap();
    let circles: Vec<Color> = scene
        .elements
        .iter()
        .filter_map(|element| match element {
            Element::Circle { fill, .. } => Some(*fill),
            _ => None,
        })
        .collect();
    let colors = scheme.category_colors(["A", "B"]).unwrap();
    assert_eq!(circles, vec![colors["A"], colors["B"]]);
}

#[test]
fn style_payload_defaults_color_scheme() {
    let payload = json!({
        "font_family": "Test Sans",
        "font_size": 12.0,
        "text_color": {"r": 20, "g": 20, "b": 20, "a": 255},
        "axis_color": {"r": 100, "g": 100, "b": 100, "a": 255},
        "axis_width": 1.0,
        "tick_length": 4.0,
        "label_gap": 5.0,
        "stroke_width": 2.0,
        "point_radius": 4.0,
        "size_range": [3.0, 9.0],
        "background": null,
        "selection_color": null,
        "hover_color": null
    });
    let parsed: Style = serde_json::from_value(payload).unwrap();
    assert_eq!(parsed.color_scheme, ColorScheme::morandi());
    assert_eq!(parsed.grid_color, None);
    assert_eq!(parsed.grid_width, 1.0);
    assert_eq!(parsed.donut_hole, 0.0);
}

#[test]
fn polar_angular_labels_fan_out_to_avoid_overlap() {
    let rows: Vec<serde_json::Value> = (0..12)
        .map(|index| {
            json!({
                "id": format!("r{index}"),
                "fields": {
                    "cat": format!("Category {index:02}"),
                    "value": 10 + index
                }
            })
        })
        .collect();
    let spec = parse(json!({
        "coordinate": "polar",
        "data": {"rows": rows},
        "mark": "point",
        "encoding": {
            "x": {"field": "cat", "scale": "band"},
            "y": {"field": "value", "scale": "linear"}
        }
    }));
    let scene = build_scene(&spec, &view(), &style()).unwrap();
    let polar = scene.polar_axes.as_ref().unwrap();
    assert_eq!(polar.angular.len(), 12);
    assert_disjoint(&[&polar.angular, &polar.radial], 12.0);
    let (cx, cy) = polar.center;
    let mut moved = false;
    for tick in &polar.angular {
        let dir = (
            (tick.at.0 - cx) / polar.radius,
            (tick.at.1 - cy) / polar.radius,
        );
        let naive = (
            cx + dir.0 * (polar.radius + 4.0 + 5.0),
            cy + dir.1 * (polar.radius + 4.0 + 5.0),
        );
        if (tick.label_at.0 - naive.0).hypot(tick.label_at.1 - naive.1) > 1.0 {
            moved = true;
        }
    }
    assert!(
        moved,
        "expected at least one angular label to be pushed outward"
    );
    let texts: Vec<&str> = scene
        .elements
        .iter()
        .filter_map(|element| match element {
            Element::Text { text, .. } if text.starts_with("Category ") => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(texts.len(), 12);
}

#[test]
fn dense_polar_radial_labels_push_along_the_ray() {
    let spec = parse(json!({
        "coordinate": "polar",
        "data": {"rows": [
            {"id": "r1", "fields": {"cat": "A", "value": 0}},
            {"id": "r2", "fields": {"cat": "B", "value": 50}},
            {"id": "r3", "fields": {"cat": "C", "value": 100}}
        ]},
        "mark": "point",
        "encoding": {
            "x": {"field": "cat", "scale": "band"},
            "y": {"field": "value", "scale": "linear"}
        }
    }));
    let small = View {
        width: 400.0,
        height: 100.0,
        margin: Margin {
            top: 20.0,
            right: 20.0,
            bottom: 40.0,
            left: 50.0,
        },
    };
    let scene = build_scene(&spec, &small, &style()).unwrap();
    let polar = scene.polar_axes.as_ref().unwrap();
    assert_eq!(polar.radial.len(), 6);
    assert_disjoint(&[&polar.angular, &polar.radial], 12.0);
    for pair in polar.radial.windows(2) {
        assert!(pair[1].label_at.0 > pair[0].label_at.0);
        assert!((pair[1].label_at.1 - pair[0].label_at.1).abs() < 1e-9);
    }
}
