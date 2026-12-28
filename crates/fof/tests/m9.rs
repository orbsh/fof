//! M9 tests: text mark (and the text channel).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::{
    Code, Color, ColorScheme, Domain, Element, Geometry, Margin, Mark, SceneError, Spec, Style,
    TextAnchor, View, build_scene, validate,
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


#[test]
fn text_mark_renders_the_text_channel() {
    let spec = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "r1", "fields": {"x": 1, "y": 10, "label": "one"}},
            {"id": "r2", "fields": {"x": 2, "y": 20, "label": "two"}}
        ]},
        "mark": "text",
        "encoding": {
            "x": {"field": "x", "scale": "linear"},
            "y": {"field": "y", "scale": "linear"},
            "text": {"field": "label", "scale": "band"}
        }
    }));
    let scene = build_scene(&spec, &view(), &style()).unwrap();
    assert_eq!(scene.marks.len(), 2);
    assert!(scene.marks.iter().all(|mark| mark.mark == Mark::Text));
    assert_eq!(
        scene.marks[0].geometry,
        Geometry::Text { x: 50.0, y: 260.0 }
    );
    assert_eq!(
        scene.marks[1].geometry,
        Geometry::Text { x: 380.0, y: 20.0 }
    );
    let labels: Vec<(&str, f64, f64, TextAnchor)> = scene
        .elements
        .iter()
        .filter_map(|element| match element {
            Element::Text {
                text,
                x,
                y,
                anchor,
                size,
                fill,
            } => {
                if text != "one" && text != "two" {
                    return None;
                }
                assert_eq!(*size, 12.0);
                assert_eq!(
                    *fill,
                    ColorScheme::morandi().category_colors(["series"]).unwrap()["series"]
                );
                Some((text.as_str(), *x, *y, *anchor))
            }
            _ => None,
        })
        .collect();
    // Axis tick labels are also Text elements; the mark labels are at the data anchors.
    assert!(
        labels
            .iter()
            .any(|label| label.0 == "one" && (label.1 - 50.0).abs() < 1e-6)
    );
    assert!(
        labels
            .iter()
            .any(|label| label.0 == "two" && (label.1 - 380.0).abs() < 1e-6)
    );
    let text_scale = scene
        .scales
        .iter()
        .find(|scale| scale.channel == "text")
        .unwrap();
    assert_eq!(
        text_scale.domain,
        Domain::Discrete(vec!["one".to_string(), "two".to_string()])
    );
    assert_eq!(scene.hit_test(50.0, 260.0, 2.0).unwrap().row, "r1");

    let no_text = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [{"id": "r1", "fields": {"x": 1, "y": 10}}]},
        "mark": "text",
        "encoding": {
            "x": {"field": "x", "scale": "linear"},
            "y": {"field": "y", "scale": "linear"}
        }
    }));
    assert!(matches!(
        build_scene(&no_text, &view(), &style()).unwrap_err(),
        SceneError::Render { ref path, .. } if path.to_string() == "mark"
    ));

    let bar_with_text = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [{"id": "r1", "fields": {"x": "A", "y": 1, "label": "one"}}]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "x", "scale": "band"},
            "y": {"field": "y", "scale": "linear"},
            "text": {"field": "label", "scale": "band"}
        }
    }));
    assert!(matches!(
        build_scene(&bar_with_text, &view(), &style()).unwrap_err(),
        SceneError::Render { ref path, .. } if path.to_string() == "encoding.text"
    ));

    let bad_scale = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [{"id": "r1", "fields": {"x": 1, "y": 10, "label": "one"}}]},
        "mark": "text",
        "encoding": {
            "x": {"field": "x", "scale": "linear"},
            "y": {"field": "y", "scale": "linear"},
            "text": {"field": "label", "scale": "linear"}
        }
    }));
    let errors = validate(&bad_scale).unwrap_err();
    assert!(
        errors
            .iter()
            .any(|diagnostic| diagnostic.code == Code::ScaleNotAllowed
                && diagnostic.path.to_string() == "encoding.text.scale")
    );
}
