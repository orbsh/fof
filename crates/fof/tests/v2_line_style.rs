//! v2 line display-style tests: fill, visual smoothing and closing.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::{Color, Element, Geometry, Margin, ReaderState, Spec, Style, View, build_scene, build_scene_with};
use serde_json::json;

fn style() -> Style {
    Style {
        color_scheme: {
            let mut scheme = fof::ColorScheme::morandi();
            scheme.overrides.insert(
                "series".to_string(),
                Color::rgba(30, 80, 200, 128),
            );
            scheme
        },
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

fn spec(line: serde_json::Value) -> Spec {
    serde_json::from_value(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "r1", "fields": {"x": 0, "y": 1}},
            {"id": "r2", "fields": {"x": 1, "y": 2}},
            {"id": "r3", "fields": {"x": 2, "y": 3}},
            {"id": "r4", "fields": {"x": 3, "y": 4}}
        ]},
        "mark": "line",
        "line": line,
        "encoding": {
            "x": {"field": "x", "scale": "linear"},
            "y": {"field": "y", "scale": "linear"}
        }
    }))
    .unwrap()
}

#[test]
fn line_fill_paints_a_transparent_polygon_to_the_zero_baseline() {
    let spec = spec(json!({"fill": true, "smooth": false}));
    let scene = build_scene(&spec, &view(), &style()).unwrap();
    let polygon = scene
        .elements
        .iter()
        .find_map(|element| match element {
            Element::Polygon { points, fill } => Some((points, fill)),
            _ => None,
        })
        .expect("filled line polygon");
    assert_eq!(polygon.0.len(), 6);
    assert_eq!(polygon.1.a, 38);
    assert!(matches!(
        &scene.marks[0].geometry,
        Geometry::Polygon { points } if points.len() == 6
    ));
    let stroke = scene
        .elements
        .iter()
        .find_map(|element| match element {
            Element::Polyline {
                stroke,
                stroke_width,
                ..
            } => Some((*stroke, *stroke_width)),
            _ => None,
        })
        .expect("filled line keeps a visible stroke");
    assert_eq!(stroke.0, Color::rgba(30, 80, 200, 128));
    assert_eq!(stroke.1, 2.0);
}

#[test]
fn line_smoothing_is_enabled_by_default() {
    let default_scene = build_scene(&spec(json!({})), &view(), &style()).unwrap();
    let Geometry::Polyline { points: default_points } = &default_scene.marks[0].geometry else {
        panic!("expected polyline");
    };
    assert!(default_points.len() > 4);

    let straight_scene = build_scene(&spec(json!({"smooth": false})), &view(), &style()).unwrap();
    let Geometry::Polyline { points: straight_points } = &straight_scene.marks[0].geometry else {
        panic!("expected polyline");
    };
    assert_eq!(straight_points.len(), 4);
}

#[test]
fn line_smoothing_densifies_the_visual_path_only() {
    let spec = spec(json!({"smooth": true}));
    let scene = build_scene(&spec, &view(), &style()).unwrap();
    let points = match &scene.marks[0].geometry {
        Geometry::Polyline { points } => points,
        other => panic!("expected polyline: {other:?}"),
    };
    assert!(points.len() > 4);
    assert_eq!(scene.rows.len(), 4);
    let first = points.first().copied().unwrap();
    let last = points.last().copied().unwrap();
    assert!((first.0 - 50.0).abs() < 1e-6);
    assert!((last.0 - 380.0).abs() < 1e-6);
}

#[test]
fn closed_line_returns_to_its_first_point() {
    let spec = spec(json!({"closed": true, "smooth": false}));
    let scene = build_scene(&spec, &view(), &style()).unwrap();
    let Geometry::Polyline { points } = &scene.marks[0].geometry else {
        panic!("expected polyline");
    };
    assert_eq!(points.len(), 5);
    assert_eq!(points.first(), points.last());
}


#[test]
fn bars_default_to_translucent_fill_and_optional_outline() {
    let spec: Spec = serde_json::from_value(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "r1", "fields": {"month": "Jan", "sales": 12}},
            {"id": "r2", "fields": {"month": "Feb", "sales": 18}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "sales", "scale": "linear"}
        }
    }))
    .unwrap();
    let scene = build_scene(&spec, &view(), &style()).unwrap();
    let rects: Vec<(Color, Option<Color>, f64)> = scene
        .elements
        .iter()
        .filter_map(|element| match element {
            Element::Rect {
                fill: Some(fill),
                stroke,
                stroke_width,
                ..
            } => Some((*fill, *stroke, *stroke_width)),
            _ => None,
        })
        .collect();
    assert_eq!(rects.len(), 2);
    for (fill, stroke, stroke_width) in &rects {
        assert_eq!(fill.a, 38);
        assert_eq!(*stroke, None);
        assert_eq!(*stroke_width, 0.0);
    }
    let outline = ReaderState {
        stroke: Some(true),
        ..ReaderState::default()
    };
    let scene = build_scene_with(&spec, &spec.data, &outline, &view(), &style()).unwrap();
    let outlined: Vec<(Color, Option<Color>, f64)> = scene
        .elements
        .iter()
        .filter_map(|element| match element {
            Element::Rect {
                fill: Some(fill),
                stroke,
                stroke_width,
                ..
            } => Some((*fill, *stroke, *stroke_width)),
            _ => None,
        })
        .collect();
    assert_eq!(outlined.len(), 2);
    for (fill, stroke, stroke_width) in outlined {
        assert_eq!(fill.a, 38);
        assert_eq!(stroke, Some(Color::rgba(fill.r, fill.g, fill.b, 128)));
        assert_eq!(stroke_width, 1.0);
    }
}


#[test]
fn polar_closed_line_uses_smoothed_catmull_rom_by_default() {
    let spec: Spec = serde_json::from_value(json!({
        "coordinate": "polar",
        "data": {"rows": [
            {"id": "r1", "fields": {"dim": "A", "value": 10}},
            {"id": "r2", "fields": {"dim": "B", "value": 14}},
            {"id": "r3", "fields": {"dim": "C", "value": 9}},
            {"id": "r4", "fields": {"dim": "D", "value": 12}}
        ]},
        "mark": "line",
        "line": {"closed": true},
        "encoding": {
            "x": {"field": "dim", "scale": "band"},
            "y": {"field": "value", "scale": "linear"}
        }
    }))
    .unwrap();
    let scene = build_scene(&spec, &view(), &style()).unwrap();
    let Geometry::Polyline { points } = &scene.marks[0].geometry else {
        panic!("expected closed polar polyline");
    };
    assert_eq!(points.len(), 4 * 8 + 1);
    assert_eq!(points.first(), points.last());
    assert!(points.iter().all(|(x, y)| x.is_finite() && y.is_finite()));
}


#[test]
fn polar_closed_filled_line_smooths_its_outline() {
    let spec: Spec = serde_json::from_value(json!({
        "coordinate": "polar",
        "data": {"rows": [
            {"id": "r1", "fields": {"dim": "A", "value": 82}},
            {"id": "r2", "fields": {"dim": "B", "value": 74}},
            {"id": "r3", "fields": {"dim": "C", "value": 58}}
        ]},
        "mark": "line",
        "line": {"closed": true, "fill": true},
        "encoding": {
            "x": {"field": "dim", "scale": "band"},
            "y": {"field": "value", "scale": "linear"}
        }
    }))
    .unwrap();
    let scene = build_scene(&spec, &view(), &style()).unwrap();
    let Geometry::Polygon { points } = &scene.marks[0].geometry else {
        panic!("expected filled polar polygon");
    };
    assert_eq!(points.len(), 3 * 8);
}


#[cfg(feature = "acc-carrier")]
#[test]
fn line_style_defaults_survive_acc_carrier_round_trip() {
    let spec = spec(json!({"closed": true, "fill": true}));
    let bytes = fof::encode_spec(&spec).unwrap();
    let round: Spec = fof::decode_spec(&bytes).unwrap();
    assert!(round.line.smooth, "smooth default lost through acc");
    assert!(round.line.closed && round.line.fill);
}
