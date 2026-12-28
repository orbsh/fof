//! M42 tests: keyboard focus highlight painting and focused mark geometry.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::{Color, Element, Margin, ReaderState, Spec, Style, View, build_scene_with, to_svg};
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
        background: Some(Color::rgb(255, 255, 255)),
        selection_color: Some(Color::rgb(255, 0, 0)),
        hover_color: Some(Color::rgb(0, 255, 0)),
        focus_color: Some(Color::rgb(0, 128, 255)),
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

fn bar_spec() -> Spec {
    serde_json::from_value(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "r1", "fields": {"month": "Jan", "sales": 12}},
            {"id": "r2", "fields": {"month": "Feb", "sales": 18}},
            {"id": "r3", "fields": {"month": "Mar", "sales": 9}}
        ]},
        "interaction": {"hover": true, "select": "multi"},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "sales", "scale": "linear"}
        }
    }))
    .unwrap()
}

fn line_spec() -> Spec {
    serde_json::from_str(include_str!("../../../examples/line-series.json")).unwrap()
}

fn fill_colors(scene: &fof::Scene) -> Vec<Color> {
    scene
        .elements
        .iter()
        .filter_map(|element| match element {
            Element::Rect {
                fill: Some(color), ..
            } => Some(Color::rgb(color.r, color.g, color.b)),
            Element::Polygon { fill: color, .. } | Element::Circle { fill: color, .. } => {
                Some(Color::rgb(color.r, color.g, color.b))
            }
            Element::Polyline { stroke, .. } | Element::Line { stroke, .. } => {
                Some(Color::rgb(stroke.r, stroke.g, stroke.b))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn focused_row_paints_with_focus_color_and_marks_geometry() {
    let spec = bar_spec();
    let state = ReaderState {
        focus: Some("r1".to_string()),
        ..ReaderState::default()
    };
    let scene = build_scene_with(&spec, &spec.data, &state, &view(), &style()).unwrap();
    assert_eq!(scene.marks.len(), 3);
    assert!(scene.marks[0].focused);
    assert!(!scene.marks[1].focused);
    assert!(!scene.marks[2].focused);
    let focus = Color::rgb(0, 128, 255);
    let colors = fill_colors(&scene);
    assert_eq!(
        colors.iter().filter(|color| **color == focus).count(),
        1,
        "{colors:?}"
    );
    let svg = to_svg(&scene, &style());
    assert!(svg.contains("fill=\"rgba(0,128,255,0.3)\""), "{svg}");
    let value = serde_json::to_value(&scene.marks[0]).unwrap();
    assert_eq!(value["focused"], true);
    assert_eq!(value["selected"], false);
    assert_eq!(value["hovered"], false);
}

#[test]
fn highlight_precedence_is_selection_then_hover_then_focus() {
    let spec = bar_spec();
    let style = style();
    let focus = Color::rgb(0, 128, 255);

    let selected = build_scene_with(
        &spec,
        &spec.data,
        &ReaderState {
            selection: vec!["r1".to_string()],
            focus: Some("r1".to_string()),
            ..ReaderState::default()
        },
        &view(),
        &style,
    )
    .unwrap();
    assert!(selected.marks[0].selected);
    assert!(selected.marks[0].focused);
    assert!(!fill_colors(&selected).contains(&focus));

    let hovered = build_scene_with(
        &spec,
        &spec.data,
        &ReaderState {
            hover: Some("r2".to_string()),
            focus: Some("r2".to_string()),
            ..ReaderState::default()
        },
        &view(),
        &style,
    )
    .unwrap();
    assert!(hovered.marks[1].hovered);
    assert!(hovered.marks[1].focused);
    assert!(!fill_colors(&hovered).contains(&focus));

    let only_focus = build_scene_with(
        &spec,
        &spec.data,
        &ReaderState {
            focus: Some("r3".to_string()),
            ..ReaderState::default()
        },
        &view(),
        &style,
    )
    .unwrap();
    assert!(only_focus.marks[2].focused);
    assert!(fill_colors(&only_focus).contains(&focus));

    let mut no_focus_style = style;
    no_focus_style.focus_color = None;
    let uncolored = build_scene_with(
        &spec,
        &spec.data,
        &ReaderState {
            focus: Some("r3".to_string()),
            ..ReaderState::default()
        },
        &view(),
        &no_focus_style,
    )
    .unwrap();
    assert!(uncolored.marks[2].focused);
    assert!(!fill_colors(&uncolored).contains(&focus));
}

#[test]
fn grouped_path_mark_is_focused_when_any_member_row_is_focused() {
    let spec = line_spec();
    let style = style();
    let state = ReaderState {
        focus: Some("a1".to_string()),
        ..ReaderState::default()
    };
    let scene = build_scene_with(&spec, &spec.data, &state, &view(), &style).unwrap();
    assert_eq!(scene.marks.len(), 2);
    assert_eq!(scene.marks[0].series.as_deref(), Some("east"));
    assert!(scene.marks[0].focused);
    assert_eq!(scene.marks[1].series.as_deref(), Some("west"));
    assert!(!scene.marks[1].focused);
    let svg = to_svg(&scene, &style);
    assert!(svg.contains("stroke=\"rgb(0,128,255)\""), "{svg}");
    assert!(!svg.contains("stroke=\"rgb(30,80,200)\""), "{svg}");
}

#[test]
fn style_focus_color_is_optional_in_json_and_point_focus_paints() {
    let mut value = serde_json::to_value(style()).unwrap();
    value.as_object_mut().unwrap().remove("focus_color");
    let decoded: Style = serde_json::from_value(value).unwrap();
    assert_eq!(decoded.focus_color, None);

    let point: Spec = serde_json::from_value(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "p1", "fields": {"month": "Jan", "sales": 5}},
            {"id": "p2", "fields": {"month": "Feb", "sales": 8}}
        ]},
        "interaction": {"hover": true},
        "mark": "point",
        "encoding": {
            "x": {"field": "month", "scale": "point"},
            "y": {"field": "sales", "scale": "linear"}
        }
    }))
    .unwrap();
    let scene = build_scene_with(
        &point,
        &point.data,
        &ReaderState {
            focus: Some("p2".to_string()),
            ..ReaderState::default()
        },
        &view(),
        &style(),
    )
    .unwrap();
    assert!(!scene.marks[0].focused);
    assert!(scene.marks[1].focused);
    let value = serde_json::to_value(&scene.marks[1]).unwrap();
    assert_eq!(value["focused"], true);
    assert_eq!(value["geometry"]["type"], "circle");
    assert!(fill_colors(&scene).contains(&Color::rgb(0, 128, 255)));
}
