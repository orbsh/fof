//! M6 tests: smooth, dodge, stacked area/negatives, theta/polar geometry, small multiples.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::{
    Color, Coordinate, Geometry, LayoutAxis, Margin, ReaderState, SceneError, Spec, StackMode,
    Style, Transform, View, build_scene, build_scene_with,
};
use serde_json::json;

fn style() -> Style {
    Style {
        color_scheme: None,
        font_family: "Test Sans".to_string(),
        font_size: 12.0,
        text_color: Color::rgb(20, 20, 20),
        axis_color: Color::rgb(100, 100, 100),
        axis_width: 1.0,
        tick_length: 4.0,
        label_gap: 5.0,
        series_colors: vec![
            Color::rgb(30, 80, 200),
            Color::rgb(200, 80, 30),
            Color::rgb(40, 160, 90),
        ],
        stroke_width: 2.0,
        point_radius: 4.0,
        size_range: (3.0, 9.0),
        grid_color: None,
        grid_width: 1.0,
        donut_hole: 0.0,
        sequential_colors: None,
        background: Some(Color::rgb(255, 255, 255)),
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

fn rect(geometry: &Geometry) -> (f64, f64, f64, f64) {
    match geometry {
        Geometry::Rect {
            x,
            y,
            width,
            height,
        } => (*x, *y, *width, *height),
        other => panic!("not a rect: {other:?}"),
    }
}

#[test]
fn smooth_transform_averages_neighbours_and_rejects_non_numeric() {
    let spec = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "r1", "fields": {"cat": "A", "sales": 3}},
            {"id": "r2", "fields": {"cat": "B", "sales": 6}},
            {"id": "r3", "fields": {"cat": "C", "sales": 9}}
        ]},
        "transforms": [{"type": "smooth", "field": "sales"}],
        "mark": "bar",
        "encoding": {
            "x": {"field": "cat", "scale": "band"},
            "y": {"field": "sales", "scale": "linear"}
        }
    }));
    let scene = build_scene(&spec, &view(), &style()).unwrap();
    let values: Vec<f64> = scene
        .rows
        .iter()
        .map(|row| match row.fields.get("sales") {
            Some(fof::Datum::Number(value)) => *value,
            other => panic!("not a number: {other:?}"),
        })
        .collect();
    assert_eq!(values, vec![4.5, 6.0, 7.5]);
    let y_scale = scene
        .scales
        .iter()
        .find(|scale| scale.channel == "y")
        .unwrap();
    assert_eq!(
        y_scale.domain,
        fof::Domain::Continuous { min: 0.0, max: 7.5 }
    );

    let bad = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [{"id": "r1", "fields": {"cat": "A", "sales": 1, "raw": "text"}}]},
        "transforms": [{"type": "smooth", "field": "raw"}],
        "mark": "bar",
        "encoding": {
            "x": {"field": "cat", "scale": "band"},
            "y": {"field": "sales", "scale": "linear"}
        }
    }));
    let error = build_scene(&bad, &view(), &style()).unwrap_err();
    assert!(matches!(
        error,
        SceneError::Render { ref path, .. } if path.to_string() == "transforms[0].field"
    ));
}

#[test]
fn dodge_places_bar_series_side_by_side() {
    let spec = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a1", "fields": {"month": "Jan", "sales": 10, "region": "east"}},
            {"id": "a2", "fields": {"month": "Jan", "sales": 14, "region": "west"}},
            {"id": "a3", "fields": {"month": "Feb", "sales": 12, "region": "east"}},
            {"id": "a4", "fields": {"month": "Feb", "sales": 16, "region": "west"}}
        ]},
        "series": {"field": "region"},
        "transforms": [{"type": "dodge", "axis": "x"}],
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "sales", "scale": "linear"}
        }
    }));
    let scene = build_scene(&spec, &view(), &style()).unwrap();
    let rects: Vec<(f64, f64, f64, f64)> = scene
        .marks
        .iter()
        .map(|mark| rect(&mark.geometry))
        .collect();
    // Band width 148.5 split in two; Jan band 58.25..206.75, Feb 223.25..371.75.
    approx(rects[0].0, 58.25);
    approx(rects[0].2, 74.25);
    approx(rects[1].0, 132.5);
    approx(rects[1].2, 74.25);
    approx(rects[2].0, 223.25);
    approx(rects[3].0, 297.5);
    assert!(rects.iter().all(|(_, _, width, _)| *width > 0.0));

    let mut combo = spec.clone();
    combo.transforms.push(Transform::Stack {
        axis: LayoutAxis::Y,
    });
    let error = build_scene(&combo, &view(), &style()).unwrap_err();
    assert!(matches!(
        error,
        SceneError::Render { ref path, .. } if path.to_string() == "transforms[0]"
    ));
}

#[test]
fn stacked_area_spans_base_to_top_curves() {
    let spec = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a1", "fields": {"month": "Jan", "sales": 10, "region": "east"}},
            {"id": "a2", "fields": {"month": "Jan", "sales": 14, "region": "west"}},
            {"id": "a3", "fields": {"month": "Feb", "sales": 12, "region": "east"}},
            {"id": "a4", "fields": {"month": "Feb", "sales": 16, "region": "west"}}
        ]},
        "series": {"field": "region"},
        "transforms": [{"type": "stack", "axis": "y"}],
        "mark": "line",
        "line": {"fill": true},
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "sales", "scale": "linear"}
        }
    }));
    let scene = build_scene(&spec, &view(), &style()).unwrap();
    // Domain 0..28, range 260..20.
    let east = match &scene.marks[0].geometry {
        Geometry::Polygon { points } => points,
        other => panic!("not a polygon: {other:?}"),
    };
    assert_eq!(east.len(), 4);
    approx(east[0].1, 260.0 - 10.0 / 28.0 * 240.0);
    approx(east[1].1, 260.0 - 12.0 / 28.0 * 240.0);
    approx(east[2].1, 260.0);
    approx(east[3].1, 260.0);
    let west = match &scene.marks[1].geometry {
        Geometry::Polygon { points } => points,
        other => panic!("not a polygon: {other:?}"),
    };
    approx(west[0].1, 260.0 - 24.0 / 28.0 * 240.0);
    approx(west[1].1, 20.0);
    approx(west[2].1, 260.0 - 12.0 / 28.0 * 240.0);
    approx(west[3].1, 260.0 - 10.0 / 28.0 * 240.0);
}

#[test]
fn stack_handles_negative_values_below_zero() {
    let spec = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "r1", "fields": {"month": "Jan", "sales": 10}},
            {"id": "r2", "fields": {"month": "Jan", "sales": -4}}
        ]},
        "transforms": [{"type": "stack", "axis": "y"}],
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "sales", "scale": "linear"}
        }
    }));
    let scene = build_scene(&spec, &view(), &style()).unwrap();
    let y_scale = scene
        .scales
        .iter()
        .find(|scale| scale.channel == "y")
        .unwrap();
    assert_eq!(
        y_scale.domain,
        fof::Domain::Continuous {
            min: -4.0,
            max: 10.0
        }
    );
    let (_, y1, _, h1) = rect(&scene.marks[0].geometry);
    approx(y1, 20.0);
    approx(h1, 10.0 / 14.0 * 240.0);
    let (_, y2, _, h2) = rect(&scene.marks[1].geometry);
    approx(y2, 260.0 - 4.0 / 14.0 * 240.0);
    approx(h2, 4.0 / 14.0 * 240.0);
}

#[test]
fn polar_bar_is_a_sector_ring_around_the_plot_centre() {
    let spec = parse(json!({
        "coordinate": "polar",
        "data": {"rows": [{"id": "r1", "fields": {"cat": "A", "value": 5}}]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "cat", "scale": "band"},
            "y": {"field": "value", "scale": "linear"}
        }
    }));
    let scene = build_scene(&spec, &view(), &style()).unwrap();
    assert_eq!(scene.coordinate, Coordinate::Polar);
    assert!(scene.axes.is_empty());
    let Geometry::Wedge {
        cx,
        cy,
        r_inner,
        r_outer,
        angle_start,
        angle_end,
    } = scene.marks[0].geometry
    else {
        panic!("expected wedge: {:?}", scene.marks[0].geometry);
    };
    approx(cx, 215.0);
    approx(cy, 140.0);
    approx(r_inner, 0.0);
    approx(r_outer, 120.0);
    approx(
        angle_start,
        -std::f64::consts::FRAC_PI_2 + 0.05 * std::f64::consts::TAU,
    );
    approx(
        angle_end,
        -std::f64::consts::FRAC_PI_2 + 0.95 * std::f64::consts::TAU,
    );
    assert!(
        scene
            .elements
            .iter()
            .any(|element| matches!(element, fof::Element::Polygon { .. }))
    );
    assert_eq!(
        scene.hit_test(215.0 + 30.0, 140.0 - 30.0, 0.0).unwrap().row,
        "r1"
    );
    assert!(scene.hit_test(215.0 + 130.0, 140.0, 0.0).is_none());
    // Polar data↔pixel mapping uses normalised angle/radius fractions.
    let radius_fraction = scene.pixel_at_value("y", 3.0).unwrap();
    assert!((radius_fraction - 0.6).abs() < 1e-6);
    let value = scene.value_at_pixel("y", radius_fraction).unwrap();
    assert!((value - 3.0).abs() < 1e-6);
    assert!(scene.polar_pixel_at(0.25, radius_fraction).is_some());
}

#[test]
fn polar_stacked_bars_partition_the_radius() {
    let spec = parse(json!({
        "coordinate": "polar",
        "data": {"rows": [
            {"id": "r1", "fields": {"cat": "A", "value": 3}},
            {"id": "r2", "fields": {"cat": "A", "value": 5}}
        ]},
        "transforms": [{"type": "stack", "axis": "y"}],
        "mark": "bar",
        "encoding": {
            "x": {"field": "cat", "scale": "band"},
            "y": {"field": "value", "scale": "linear"}
        }
    }));
    let scene = build_scene(&spec, &view(), &style()).unwrap();
    let Geometry::Wedge {
        r_inner: a0,
        r_outer: a1,
        angle_start: aa0,
        angle_end: aa1,
        ..
    } = scene.marks[0].geometry
    else {
        panic!("expected wedge");
    };
    let Geometry::Wedge {
        r_inner: b0,
        r_outer: b1,
        angle_start: ba0,
        angle_end: ba1,
        ..
    } = scene.marks[1].geometry
    else {
        panic!("expected wedge");
    };
    approx(a0, 0.0);
    approx(a1, 3.0 / 8.0 * 120.0);
    approx(b0, a1);
    approx(b1, 120.0);
    approx(aa0, ba0);
    approx(aa1, ba1);
}

#[test]
fn polar_maps_x_to_angle_and_y_to_radius() {
    let spec = parse(json!({
        "coordinate": "polar",
        "data": {"rows": [
            {"id": "r1", "fields": {"cat": "A", "value": 1}},
            {"id": "r2", "fields": {"cat": "B", "value": 3}}
        ]},
        "mark": "point",
        "encoding": {
            "x": {"field": "cat", "scale": "band"},
            "y": {"field": "value", "scale": "linear"}
        }
    }));
    let scene = build_scene(&spec, &view(), &style()).unwrap();
    assert_eq!(scene.coordinate, Coordinate::Polar);
    assert!(scene.axes.is_empty());
    // Band A centre at 0.25 → angle 0 (right); B centre at 0.75 → angle π (left).
    let Geometry::Circle { cx, cy, r, .. } = scene.marks[0].geometry else {
        panic!("expected circle");
    };
    approx(cx, 215.0 + 1.0 / 3.0 * 120.0);
    approx(cy, 140.0);
    approx(r, 4.0);
    let Geometry::Circle { cx, cy, .. } = scene.marks[1].geometry else {
        panic!("expected circle");
    };
    approx(cx, 215.0 - 120.0);
    approx(cy, 140.0);
    assert_eq!(scene.hit_test(255.0, 140.0, 1.0).unwrap().row, "r1");
    assert_eq!(scene.hit_test(95.0, 140.0, 1.0).unwrap().row, "r2");
}

#[test]
fn polar_line_and_area_follow_radial_points() {
    let spec = parse(json!({
        "coordinate": "polar",
        "data": {"rows": [
            {"id": "a1", "fields": {"month": "Jan", "sales": 10, "region": "east"}},
            {"id": "a2", "fields": {"month": "Jan", "sales": 14, "region": "west"}},
            {"id": "a3", "fields": {"month": "Feb", "sales": 12, "region": "east"}},
            {"id": "a4", "fields": {"month": "Feb", "sales": 16, "region": "west"}}
        ]},
        "series": {"field": "region"},
        "mark": "line",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "sales", "scale": "linear"},
            "color": {"field": "region", "scale": "band"}
        }
    }));
    let scene = build_scene(&spec, &view(), &style()).unwrap();
    let Geometry::Polyline { points } = &scene.marks[0].geometry else {
        panic!("expected polyline");
    };
    // East: Jan at angle 0 radius 10/16*120=75; Feb at angle π radius 12/16*120=90.
    approx(points[0].0, 215.0 + 75.0);
    approx(points[0].1, 140.0);
    approx(points[1].0, 215.0 - 90.0);
    approx(points[1].1, 140.0);

    let mut area = spec.clone();
    area.line.fill = true;
    let scene = build_scene(&area, &view(), &style()).unwrap();
    let Geometry::Polygon { points } = &scene.marks[0].geometry else {
        panic!("expected polygon");
    };
    assert_eq!(points.len(), 2);
    approx(points[0].0, 290.0);
    approx(points[1].0, 125.0);
}

#[test]
fn polar_bar_and_coordinate_refusals() {
    let spec = parse(json!({
        "coordinate": "polar",
        "data": {"rows": [
            {"id": "r1", "fields": {"cat": "A", "value": 10}},
            {"id": "r2", "fields": {"cat": "B", "value": 20}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "cat", "scale": "band"},
            "y": {"field": "value", "scale": "linear"}
        }
    }));
    let scene = build_scene(&spec, &view(), &style()).unwrap();
    let Geometry::Wedge {
        r_inner, r_outer, ..
    } = scene.marks[0].geometry
    else {
        panic!("expected wedge");
    };
    approx(r_inner, 0.0);
    approx(r_outer, 60.0);
    let Geometry::Wedge { r_outer, .. } = scene.marks[1].geometry else {
        panic!("expected wedge");
    };
    approx(r_outer, 120.0);

    // Negative radial values are allowed: zero becomes an inner/outer ring.
    let negative = parse(json!({
        "coordinate": "polar",
        "data": {"rows": [{"id": "r1", "fields": {"cat": "A", "value": -1}}]},
        "mark": "point",
        "encoding": {
            "x": {"field": "cat", "scale": "band"},
            "y": {"field": "value", "scale": "linear"}
        }
    }));
    let scene = build_scene(&negative, &view(), &style()).unwrap();
    let Geometry::Circle { cx, cy, .. } = scene.marks[0].geometry else {
        panic!("expected circle");
    };
    approx(cx, 215.0);
    approx(cy, 140.0);

    // theta is no longer a coordinate value.
    assert!(
        serde_json::from_value::<Spec>(json!({
            "coordinate": "theta",
            "data": {"rows": [{"id": "r1", "fields": {"cat": "A", "value": 1}}]},
            "mark": "line",
            "encoding": {
                "x": {"field": "cat", "scale": "band"},
                "y": {"field": "value", "scale": "linear"}
            }
        }))
        .is_err()
    );
}

#[test]
fn coordinate_switch_through_reader_state() {
    let mut spec = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [{"id": "r1", "fields": {"cat": "A", "value": 5}}]},
        "presentation": {"coordinates": ["polar"]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "cat", "scale": "band"},
            "y": {"field": "value", "scale": "linear"}
        }
    }));
    let state = ReaderState {
        coordinate: Some(Coordinate::Polar),
        ..ReaderState::default()
    };
    let scene = build_scene_with(&spec, &spec.data, &state, &view(), &style()).unwrap();
    assert_eq!(scene.coordinate, Coordinate::Polar);
    assert!(matches!(scene.marks[0].geometry, Geometry::Wedge { .. }));
    assert_eq!(scene.controls.coordinate, Coordinate::Polar);

    spec.presentation.coordinates.clear();
    assert!(matches!(
        build_scene_with(&spec, &spec.data, &state, &view(), &style()).unwrap_err(),
        SceneError::Render { ref path, .. } if path.to_string() == "state.coordinate"
    ));
    let _ = StackMode::Off;
}

#[test]
fn small_multiples_partition_translate_and_render() {
    let spec = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a1", "fields": {"city": "A", "cat": "Jan", "sales": 10}},
            {"id": "b1", "fields": {"city": "B", "cat": "Jan", "sales": 20}},
            {"id": "a2", "fields": {"city": "A", "cat": "Feb", "sales": 12}},
            {"id": "b2", "fields": {"city": "B", "cat": "Feb", "sales": 8}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "cat", "scale": "band"},
            "y": {"field": "sales", "scale": "linear"}
        }
    }));
    let state = ReaderState::default();
    let layout = fof::GridLayout {
        columns: 2,
        gap: 10.0,
    };
    let composition =
        fof::small_multiples(&spec, &spec.data, &state, "city", view(), layout, &style()).unwrap();
    assert_eq!(composition.panels.len(), 2);
    assert_eq!(composition.panels[0].key, "A");
    assert_eq!(composition.panels[1].key, "B");
    assert_eq!(
        (composition.panels[0].x, composition.panels[0].y),
        (0.0, 0.0)
    );
    assert_eq!(
        (composition.panels[1].x, composition.panels[1].y),
        (410.0, 0.0)
    );
    assert_eq!(composition.width, 810.0);
    assert_eq!(composition.height, 300.0);
    assert_eq!(composition.marks.len(), 4);
    // Second panel's marks are translated by 410px relative to its local scene.
    let local = match &composition.panels[1].scene.marks[0].geometry {
        Geometry::Rect {
            x,
            y,
            width,
            height,
        } => (*x, *y, *width, *height),
        other => panic!("not a rect: {other:?}"),
    };
    let global = rect(&composition.marks[2].geometry);
    approx(global.0, local.0 + 410.0);
    approx(global.1, local.1);
    assert_eq!(global.2, local.2);
    assert_eq!(global.3, local.3);
    let svg = composition.to_svg(&style());
    assert!(svg.starts_with("<svg"));
    assert!(svg.contains("width=\"810\""));
    assert!(svg.contains("height=\"300\""));

    // Bad layouts are refused with paths.
    let error = fof::small_multiples(
        &spec,
        &spec.data,
        &state,
        "city",
        view(),
        fof::GridLayout {
            columns: 0,
            gap: 0.0,
        },
        &style(),
    )
    .unwrap_err();
    assert!(matches!(
        error,
        SceneError::Render { ref path, .. } if path.to_string() == "layout.columns"
    ));
    let error = fof::small_multiples(
        &spec,
        &spec.data,
        &state,
        "city",
        view(),
        fof::GridLayout {
            columns: 2,
            gap: -1.0,
        },
        &style(),
    )
    .unwrap_err();
    assert!(matches!(
        error,
        SceneError::Render { ref path, .. } if path.to_string() == "layout.gap"
    ));
    let error = fof::small_multiples(
        &spec,
        &spec.data,
        &state,
        "missing",
        view(),
        layout,
        &style(),
    )
    .unwrap_err();
    assert!(matches!(
        error,
        SceneError::Render { ref path, .. } if path.to_string() == "facet.missing"
    ));
}
