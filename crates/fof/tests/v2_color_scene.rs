//! V2 colour-scheme wiring into Scene Style tests.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::{
    Color, ColorScheme, Element, HighlightKind, Margin, ReaderState, Style, View, build_scene,
    build_scene_with,
};
use serde_json::json;

fn style(scheme: ColorScheme) -> Style {
    Style {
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
        color_scheme: scheme,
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
fn scheme_drives_discrete_fills_and_legend() {
    let scheme = ColorScheme::morandi();
    let spec: fof::Spec = serde_json::from_value(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "r1", "fields": {"cat": "A", "value": 1}},
            {"id": "r2", "fields": {"cat": "B", "value": 2}}
        ]},
        "mark": "bar",
        "series": {"field": "cat"},
        "encoding": {
            "x": {"field": "cat", "scale": "band"},
            "y": {"field": "value", "scale": "linear"},
            "color": {"field": "cat", "scale": "band"}
        }
    }))
    .unwrap();
    let scene = build_scene(&spec, &view(), &style(scheme.clone())).unwrap();
    let expected = scheme.category_colors(["A", "B"]).unwrap();
    let fills: Vec<Color> = scene
        .elements
        .iter()
        .filter_map(|element| match element {
            Element::Rect {
                fill: Some(fill), ..
            } => Some(*fill),
            _ => None,
        })
        .collect();
    assert_eq!(fills.len(), 2);
    assert_eq!(
        fills[0],
        Color {
            a: 77,
            ..expected["A"]
        }
    );
    assert_eq!(
        fills[1],
        Color {
            a: 77,
            ..expected["B"]
        }
    );
    assert_eq!(scene.controls.legend.len(), 2);
    assert_eq!(scene.controls.legend[0].color, Some(expected["A"]));
    assert_eq!(scene.controls.legend[1].color, Some(expected["B"]));
}

#[test]
fn scheme_drives_continuous_fills_and_highlight() {
    let scheme = ColorScheme::morandi();
    let spec: fof::Spec = serde_json::from_value(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "r1", "fields": {"x": 1, "y": 1, "score": 0}},
            {"id": "r2", "fields": {"x": 2, "y": 2, "score": 10}}
        ]},
        "mark": "point",
        "encoding": {
            "x": {"field": "x", "scale": "linear"},
            "y": {"field": "y", "scale": "linear"},
            "color": {"field": "score", "scale": "linear"}
        }
    }))
    .unwrap();
    let base_scene = build_scene(&spec, &view(), &style(scheme.clone())).unwrap();
    let fills: Vec<Color> = base_scene
        .elements
        .iter()
        .filter_map(|element| match element {
            Element::Circle { fill, .. } => Some(*fill),
            _ => None,
        })
        .collect();
    assert_eq!(fills[0], scheme.data_color(0.0).unwrap());
    assert_eq!(fills[1], scheme.data_color(1.0).unwrap());

    let state = ReaderState {
        hover: Some("r1".to_string()),
        ..ReaderState::default()
    };
    let hovered = build_scene_with(
        &spec,
        &spec.data,
        &state,
        &view(),
        &style(scheme.clone()),
    )
    .unwrap();
    let hover_fills: Vec<Color> = hovered
        .elements
        .iter()
        .filter_map(|element| match element {
            Element::Circle { fill, .. } => Some(*fill),
            _ => None,
        })
        .collect();
    assert_eq!(
        hover_fills[0],
        scheme
            .highlight(scheme.data_color(0.0).unwrap(), HighlightKind::Hover)
            .unwrap()
    );
    assert_eq!(hover_fills[1], scheme.data_color(1.0).unwrap());
}

#[test]
fn invalid_color_scheme_is_reported_as_style_error() {
    let mut scheme = ColorScheme::morandi();
    scheme.hue_range.end = 100.0;
    scheme.hue_range.start = 300.0;
    let spec: fof::Spec = serde_json::from_value(json!({
        "coordinate": "cartesian",
        "data": {"rows": [{"id": "r1", "fields": {"x": 1, "y": 1}}]},
        "mark": "point",
        "encoding": {
            "x": {"field": "x", "scale": "linear"},
            "y": {"field": "y", "scale": "linear"}
        }
    }))
    .unwrap();
    let error = build_scene(&spec, &view(), &style(scheme)).unwrap_err();
    assert!(error.to_string().contains("style.color_scheme"), "{error}");
}
