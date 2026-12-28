//! M7 tests: log scales, continuous colour, shape channel, per-series mark overrides.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::{
    Code, Color, ColorScheme, Datum, Domain, Element, Geometry, Margin, Mark, ReaderState,
    SceneError, SeriesOverride, Shape, Spec, Style, View, build_scene, build_scene_with, validate,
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

fn approx(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "{a} != {b}");
}

#[test]
fn log_scale_maps_decades_and_refuses_non_positive_values() {
    let spec = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "r1", "fields": {"x": 1, "y": 1}},
            {"id": "r2", "fields": {"x": 2, "y": 10}},
            {"id": "r3", "fields": {"x": 3, "y": 100}}
        ]},
        "mark": "line",
        "line": {"smooth": false},
        "encoding": {
            "x": {"field": "x", "scale": "linear"},
            "y": {"field": "y", "scale": "log"}
        }
    }));
    let scene = build_scene(&spec, &view(), &style()).unwrap();
    let y_scale = scene
        .scales
        .iter()
        .find(|scale| scale.channel == "y")
        .unwrap();
    assert_eq!(y_scale.scale, fof::ScaleType::Log);
    assert_eq!(
        y_scale.domain,
        Domain::Continuous {
            min: 1.0,
            max: 100.0
        }
    );
    let tick_values: Vec<f64> = y_scale.ticks.iter().filter_map(|tick| tick.value).collect();
    assert_eq!(tick_values, vec![1.0, 10.0, 100.0]);
    let Geometry::Polyline { points } = &scene.marks[0].geometry else {
        panic!("expected polyline");
    };
    // Plot y range 260 (top) .. 20 (bottom).
    approx(points[0].1, 260.0);
    approx(points[1].1, 140.0);
    approx(points[2].1, 20.0);

    let bad = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [{"id": "r1", "fields": {"x": 1, "y": 0}}]},
        "mark": "line",
        "encoding": {
            "x": {"field": "x", "scale": "linear"},
            "y": {"field": "y", "scale": "log"}
        }
    }));
    let errors = validate(&bad).unwrap_err();
    assert!(
        errors
            .iter()
            .any(|diagnostic| diagnostic.code == Code::ScaleRequiresPositive
                && diagnostic.path.to_string() == "encoding.y.field")
    );
}

#[test]
fn continuous_colour_interpolates_the_palette() {
    let spec = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "r1", "fields": {"x": 1, "y": 1, "score": 0}},
            {"id": "r2", "fields": {"x": 2, "y": 2, "score": 10}},
            {"id": "r3", "fields": {"x": 3, "y": 3, "score": 20}}
        ]},
        "mark": "point",
        "encoding": {
            "x": {"field": "x", "scale": "linear"},
            "y": {"field": "y", "scale": "linear"},
            "color": {"field": "score", "scale": "linear"}
        }
    }));
    let scene = build_scene(&spec, &view(), &style()).unwrap();
    let fills: Vec<Color> = scene
        .elements
        .iter()
        .filter_map(|element| match element {
            Element::Circle { fill, .. } => Some(*fill),
            _ => None,
        })
        .collect();
    assert_eq!(fills.len(), 3);
    let scheme = ColorScheme::morandi();
    assert_eq!(fills[0], scheme.data_color(0.0).unwrap());
    assert_eq!(fills[1], scheme.data_color(0.5).unwrap());
    assert_eq!(fills[2], scheme.data_color(1.0).unwrap());
    let color_scale = scene
        .scales
        .iter()
        .find(|scale| scale.channel == "color")
        .unwrap();
    assert_eq!(color_scale.scale, fof::ScaleType::Linear);
    assert_eq!(
        color_scale.domain,
        Domain::Continuous {
            min: 0.0,
            max: 20.0
        }
    );
    assert!(!color_scale.ticks.is_empty());
}

#[test]
fn continuous_log_colour_interpolates_logarithmically() {
    let spec = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "r1", "fields": {"x": 1, "y": 1, "score": 1}},
            {"id": "r2", "fields": {"x": 2, "y": 2, "score": 10}},
            {"id": "r3", "fields": {"x": 3, "y": 3, "score": 100}}
        ]},
        "mark": "point",
        "encoding": {
            "x": {"field": "x", "scale": "linear"},
            "y": {"field": "y", "scale": "linear"},
            "color": {"field": "score", "scale": "log"}
        }
    }));
    let scene = build_scene(&spec, &view(), &style()).unwrap();
    let fills: Vec<Color> = scene
        .elements
        .iter()
        .filter_map(|element| match element {
            Element::Circle { fill, .. } => Some(*fill),
            _ => None,
        })
        .collect();
    let scheme = ColorScheme::morandi();
    assert_eq!(fills[0], scheme.data_color(0.0).unwrap());
    assert_eq!(fills[1], scheme.data_color(0.5).unwrap());
    assert_eq!(fills[2], scheme.data_color(1.0).unwrap());
}

#[test]
fn shape_channel_maps_four_first_appearance_values() {
    let spec = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "r1", "fields": {"x": 1, "y": 1, "kind": "alpha"}},
            {"id": "r2", "fields": {"x": 2, "y": 2, "kind": "beta"}},
            {"id": "r3", "fields": {"x": 3, "y": 3, "kind": "gamma"}},
            {"id": "r4", "fields": {"x": 4, "y": 4, "kind": "delta"}}
        ]},
        "mark": "point",
        "encoding": {
            "x": {"field": "x", "scale": "linear"},
            "y": {"field": "y", "scale": "linear"},
            "shape": {"field": "kind", "scale": "band"}
        }
    }));
    let scene = build_scene(&spec, &view(), &style()).unwrap();
    let shapes: Vec<(String, Shape)> = scene
        .shapes
        .iter()
        .map(|entry| (entry.label.clone(), entry.shape))
        .collect();
    assert_eq!(
        shapes,
        vec![
            ("alpha".to_string(), Shape::Circle),
            ("beta".to_string(), Shape::Square),
            ("gamma".to_string(), Shape::Triangle),
            ("delta".to_string(), Shape::Diamond),
        ]
    );
    assert!(matches!(scene.marks[0].geometry, Geometry::Circle { .. }));
    assert!(matches!(scene.marks[1].geometry, Geometry::Rect { .. }));
    match &scene.marks[2].geometry {
        Geometry::Polygon { points } => assert_eq!(points.len(), 3),
        other => panic!("expected triangle polygon: {other:?}"),
    }
    match &scene.marks[3].geometry {
        Geometry::Polygon { points } => assert_eq!(points.len(), 4),
        other => panic!("expected diamond polygon: {other:?}"),
    }
    assert_eq!(scene.hit_test(215.0 + 1.0 / 4.0 * 330.0, 0.0, 0.0), None);

    let mut too_many = spec.clone();
    if let fof::Value::Map(pairs) = &mut too_many.data.rows[0].fields
        && let Some((_, value)) = pairs.iter_mut().find(|(key, _)| key == "kind")
    {
        *value = fof::Value::Str("alpha".into());
    }
    let mut rows = too_many.data.rows.clone();
    rows.push(fof::Row {
        id: "r5".to_string(),
        fields: fof::Value::Map(vec![
            ("x".to_string(), fof::Value::Int(5)),
            ("y".to_string(), fof::Value::Int(5)),
            ("kind".to_string(), fof::Value::Str("epsilon".into())),
        ]),
    });
    too_many.data.rows = rows;
    assert!(matches!(
        build_scene(&too_many, &view(), &style()).unwrap_err(),
        SceneError::Render { ref path, .. } if path.to_string() == "encoding.shape.field"
    ));

    // Shape is a point-mark channel.
    let mut bar = spec.clone();
    bar.mark = Mark::Bar;
    bar.encoding.x.scale = fof::ScaleType::Band;
    assert!(matches!(
        build_scene(&bar, &view(), &style()).unwrap_err(),
        SceneError::Render { ref path, .. } if path.to_string() == "encoding.shape"
    ));
}

#[test]
fn series_mark_overrides_render_mixed_marks() {
    let spec = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "r1", "fields": {"month": "Jan", "value": 10, "kind": "trend"}},
            {"id": "r2", "fields": {"month": "Feb", "value": 20, "kind": "trend"}},
            {"id": "r3", "fields": {"month": "Mar", "value": 15, "kind": "trend"}},
            {"id": "r4", "fields": {"month": "Feb", "value": 30, "kind": "highlight"}}
        ]},
        "series": {"field": "kind"},
        "mark": "line",
        "line": {"smooth": false},
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "value", "scale": "linear"}
        }
    }));
    let mut state = ReaderState::default();
    state.overrides.push(SeriesOverride {
        series: "highlight".to_string(),
        color: None,
        mark: Some(Mark::Point),
    });
    let scene = build_scene_with(&spec, &spec.data, &state, &view(), &style()).unwrap();
    assert_eq!(scene.marks.len(), 2);
    assert_eq!(scene.marks[0].mark, Mark::Line);
    assert_eq!(scene.marks[0].series.as_deref(), Some("trend"));
    let Geometry::Polyline { points } = &scene.marks[0].geometry else {
        panic!("expected polyline");
    };
    assert_eq!(points.len(), 3);
    assert_eq!(scene.marks[1].mark, Mark::Point);
    assert_eq!(scene.marks[1].series.as_deref(), Some("highlight"));
    assert!(matches!(scene.marks[1].geometry, Geometry::Circle { .. }));

    // An override that needs a scale shape the spec lacks is refused at its own path.
    let linear = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "r1", "fields": {"x": 1, "y": 1, "kind": "a"}},
            {"id": "r2", "fields": {"x": 2, "y": 2, "kind": "b"}}
        ]},
        "series": {"field": "kind"},
        "mark": "point",
        "encoding": {
            "x": {"field": "x", "scale": "linear"},
            "y": {"field": "y", "scale": "linear"}
        }
    }));
    let mut bad_state = ReaderState::default();
    bad_state.overrides.push(SeriesOverride {
        series: "b".to_string(),
        color: None,
        mark: Some(Mark::Rect),
    });
    assert!(matches!(
        build_scene_with(&linear, &linear.data, &bad_state, &view(), &style()).unwrap_err(),
        SceneError::Render { ref path, .. }
            if path.to_string() == "state.overrides[0].mark"
    ));

    // Stacking and mark overrides are mutually exclusive in this revision.
    let stacked = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "r1", "fields": {"cat": "Jan", "value": 10, "kind": "a"}},
            {"id": "r2", "fields": {"cat": "Jan", "value": 20, "kind": "b"}}
        ]},
        "series": {"field": "kind"},
        "transforms": [{"type": "stack", "axis": "y"}],
        "mark": "bar",
        "encoding": {
            "x": {"field": "cat", "scale": "band"},
            "y": {"field": "value", "scale": "linear"}
        }
    }));
    let mut stack_state = ReaderState::default();
    stack_state.overrides.push(SeriesOverride {
        series: "b".to_string(),
        color: None,
        mark: Some(Mark::Point),
    });
    assert!(matches!(
        build_scene_with(&stacked, &stacked.data, &stack_state, &view(), &style()).unwrap_err(),
        SceneError::Render { ref path, .. }
            if path.to_string() == "state.overrides[0].mark"
    ));
    let _ = Datum::Null;
}
