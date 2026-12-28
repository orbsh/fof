//! Universal fill/stroke surface options: mark defaults, reader overrides, controls and rendering.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::{
    ChartControls, Color, ColorScheme, Element, Geometry, Margin, Mark, ReaderState, Spec, Style,
    View, WorkspaceAction, WorkspaceState, WorkspaceEffect, build_scene_with,
};
use serde_json::json;

fn style() -> Style {
    Style {
        color_scheme: ColorScheme::morandi(),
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

fn line_spec() -> Spec {
    serde_json::from_value(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "r1", "fields": {"x": "A", "y": 1}},
            {"id": "r2", "fields": {"x": "B", "y": 3}},
            {"id": "r3", "fields": {"x": "C", "y": 2}}
        ]},
        "mark": "line",
        "encoding": {
            "x": {"field": "x", "scale": "band"},
            "y": {"field": "y", "scale": "linear"}
        }
    }))
    .unwrap()
}

fn bar_spec() -> Spec {
    let mut spec = line_spec();
    spec.mark = Mark::Bar;
    spec
}

fn rect_spec() -> Spec {
    serde_json::from_value(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "r1", "fields": {"col": "A", "row": 1, "v": 0.2}},
            {"id": "r2", "fields": {"col": "B", "row": 1, "v": 0.8}}
        ]},
        "mark": "rect",
        "encoding": {
            "x": {"field": "col", "scale": "band"},
            "y": {"field": "row", "scale": "band"},
            "color": {"field": "v", "scale": "linear"}
        }
    }))
    .unwrap()
}

#[test]
fn surface_controls_default_by_mark_and_accept_reader_overrides() {
    let scheme = ColorScheme::morandi();
    let bar = ChartControls::for_spec(&bar_spec(), &ReaderState::default(), &scheme).unwrap();
    assert_eq!(bar.fill.as_ref().map(|toggle| toggle.value), Some(true));
    assert_eq!(bar.stroke.as_ref().map(|toggle| toggle.value), Some(false));

    let line = ChartControls::for_spec(&line_spec(), &ReaderState::default(), &scheme).unwrap();
    assert_eq!(line.fill.as_ref().map(|toggle| toggle.value), Some(false));
    assert_eq!(line.stroke.as_ref().map(|toggle| toggle.value), Some(true));

    let overridden = ReaderState {
        fill: Some(true),
        stroke: Some(false),
        ..ReaderState::default()
    };
    let line = ChartControls::for_spec(&line_spec(), &overridden, &scheme).unwrap();
    assert_eq!(line.fill.as_ref().map(|toggle| toggle.value), Some(true));
    assert_eq!(line.stroke.as_ref().map(|toggle| toggle.value), Some(false));

    let rule_state = ReaderState {
        mark: Some(Mark::Rule),
        ..ReaderState::default()
    };
    let rule = ChartControls::for_spec(&bar_spec(), &rule_state, &scheme).unwrap();
    assert!(rule.fill.is_none());
    assert_eq!(rule.stroke.as_ref().map(|toggle| toggle.value), Some(true));

    let point_state = ReaderState {
        mark: Some(Mark::Point),
        ..ReaderState::default()
    };
    let point = ChartControls::for_spec(&line_spec(), &point_state, &scheme).unwrap();
    assert_eq!(point.fill.as_ref().map(|toggle| toggle.value), Some(true));
    assert!(point.stroke.is_none());
}

#[test]
fn workspace_fill_and_stroke_actions_flow_to_reader_state() {
    let base = bar_spec();
    let state = WorkspaceState::new(base.data.clone());
    assert!(state.controls(&base, &ReaderState::default()).unwrap().fill.unwrap().value);
    let update = state
        .reduce(WorkspaceAction::SetFill { fill: Some(false) })
        .unwrap();
    assert_eq!(update.effects, vec![WorkspaceEffect::PresentationChanged]);
    let update = update
        .state
        .reduce(WorkspaceAction::SetStroke {
            stroke: Some(true),
        })
        .unwrap();
    let view = update.state.chart_view(&base, &ReaderState::default());
    assert_eq!(view.reader.fill, Some(false));
    assert_eq!(view.reader.stroke, Some(true));
    let controls = update
        .state
        .controls(&base, &ReaderState::default())
        .unwrap();
    assert!(!controls.fill.unwrap().value);
    assert!(controls.stroke.unwrap().value);
}

#[test]
fn line_fill_can_turn_off_the_stroke() {
    let spec = line_spec();
    let state = ReaderState {
        fill: Some(true),
        stroke: Some(false),
        ..ReaderState::default()
    };
    let scene = build_scene_with(&spec, &spec.data, &state, &view(), &style()).unwrap();
    let polygon = scene.elements.iter().find_map(|element| match element {
        Element::Polygon { fill, .. } => Some(*fill),
        _ => None,
    });
    assert_eq!(polygon.map(|color| color.a), Some(77));
    assert!(matches!(scene.marks[0].geometry, Geometry::Polygon { .. }));
    assert!(
        !scene
            .elements
            .iter()
            .any(|element| matches!(element, Element::Polyline { .. }))
    );
}

#[test]
fn bar_defaults_to_fill_only_and_stroke_is_optional() {
    let spec = bar_spec();
    let scene = build_scene_with(&spec, &spec.data, &ReaderState::default(), &view(), &style())
        .unwrap();
    let rect = scene
        .elements
        .iter()
        .find_map(|element| match element {
            Element::Rect {
                fill,
                stroke,
                stroke_width,
                ..
            } => Some((*fill, *stroke, *stroke_width)),
            _ => None,
        })
        .unwrap();
    assert_eq!(rect.0.map(|color| color.a), Some(77));
    assert_eq!(rect.1, None);
    assert_eq!(rect.2, 0.0);

    let outline = ReaderState {
        stroke: Some(true),
        ..ReaderState::default()
    };
    let scene = build_scene_with(&spec, &spec.data, &outline, &view(), &style()).unwrap();
    let rect = scene
        .elements
        .iter()
        .find_map(|element| match element {
            Element::Rect {
                fill,
                stroke,
                stroke_width,
                ..
            } => Some((*fill, *stroke, *stroke_width)),
            _ => None,
        })
        .unwrap();
    assert_eq!(rect.0.map(|color| color.a), Some(77));
    assert_eq!(rect.1.map(|color| color.a), Some(255));
    assert_eq!(rect.2, 1.0);
}

#[test]
fn rect_supports_fill_and_optional_stroke() {
    let spec = rect_spec();
    let scene = build_scene_with(&spec, &spec.data, &ReaderState::default(), &view(), &style())
        .unwrap();
    let fill = scene.elements.iter().find_map(|element| match element {
        Element::Rect { fill, .. } => *fill,
        _ => None,
    });
    assert_eq!(fill.map(|color| color.a), Some(77));
    let outline = ReaderState {
        stroke: Some(true),
        ..ReaderState::default()
    };
    let scene = build_scene_with(&spec, &spec.data, &outline, &view(), &style()).unwrap();
    assert!(scene.elements.iter().any(|element| matches!(
        element,
        Element::Rect { stroke: Some(_), stroke_width, .. } if *stroke_width == 1.0
    )));
}

#[test]
fn rule_is_stroke_only_and_can_turn_stroke_off() {
    let mut spec = bar_spec();
    spec.mark = Mark::Rule;
    let scene = build_scene_with(&spec, &spec.data, &ReaderState::default(), &view(), &style())
        .unwrap();
    assert!(
        scene
            .elements
            .iter()
            .any(|element| matches!(element, Element::Polyline { .. }))
    );
    let off = ReaderState {
        stroke: Some(false),
        ..ReaderState::default()
    };
    let scene = build_scene_with(&spec, &spec.data, &off, &view(), &style()).unwrap();
    assert!(
        !scene
            .elements
            .iter()
            .any(|element| matches!(element, Element::Polyline { .. }))
    );
}
