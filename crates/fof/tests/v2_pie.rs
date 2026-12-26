//! V2-3 weighted category bands and pie B (unit radial extent) tests.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::{Color, Element, Geometry, Margin, Spec, Style, View, build_scene, validate};
use serde_json::json;

fn style(donut_hole: f64) -> Style {
    Style {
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
        grid_color: None,
        grid_width: 1.0,
        donut_hole,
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

fn approx(left: f64, right: f64) {
    assert!((left - right).abs() < 1e-6, "{left} vs {right}");
}

#[test]
fn weighted_categories_and_unit_extent_build_a_pie() {
    let spec: Spec = serde_json::from_value(json!({
        "coordinate": "polar",
        "data": {"rows": [
            {"id": "a", "fields": {"cat": "A", "share": 30}},
            {"id": "b", "fields": {"cat": "B", "share": 70}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "cat", "scale": "band"},
            "y": {"field": "share", "scale": "linear"}
        },
        "axis_layout": {"category_weights": "share", "unit_extent": true}
    }))
    .unwrap();
    assert_eq!(validate(&spec), Ok(()));
    let scene = build_scene(&spec, &view(), &style(0.2)).unwrap();
    assert_eq!(scene.marks.len(), 2);
    let Geometry::Wedge {
        cx: _,
        cy: _,
        r_inner: inner_a,
        r_outer: outer_a,
        angle_start: start_a,
        angle_end: end_a,
    } = scene.marks[0].geometry
    else {
        panic!("expected wedge");
    };
    let Geometry::Wedge {
        r_inner: inner_b,
        r_outer: outer_b,
        angle_start: start_b,
        angle_end: end_b,
        ..
    } = scene.marks[1].geometry
    else {
        panic!("expected wedge");
    };
    // Outer radius is 120; donut hole 0.2 -> inner radius 24. Both slices span full radius.
    approx(inner_a, 24.0);
    approx(outer_a, 120.0);
    approx(inner_b, 24.0);
    approx(outer_b, 120.0);
    // A gets 30% of the circle and B the remaining 70%, contiguous.
    approx((end_a - start_a) / std::f64::consts::TAU, 0.3);
    approx((end_b - start_b) / std::f64::consts::TAU, 0.7);
    approx(start_b, end_a);
    let polygon_count = scene
        .elements
        .iter()
        .filter(|element| matches!(element, Element::Polygon { .. }))
        .count();
    assert_eq!(polygon_count, 2);
}

#[test]
fn unit_extent_requires_polar_bar() {
    let spec: Spec = serde_json::from_value(json!({
        "coordinate": "cartesian",
        "data": {"rows": [{"id": "a", "fields": {"x": 1, "y": 2}}]},
        "mark": "point",
        "encoding": {
            "x": {"field": "x", "scale": "linear"},
            "y": {"field": "y", "scale": "linear"}
        },
        "axis_layout": {"unit_extent": true}
    }))
    .unwrap();
    let error = build_scene(&spec, &view(), &style(0.0)).unwrap_err();
    assert!(
        error.to_string().contains("axis_layout.unit_extent"),
        "{error}"
    );
}

#[test]
fn weighted_band_axis_layout_roundtrips_json() {
    let spec: Spec = serde_json::from_value(json!({
        "coordinate": "polar",
        "data": {"rows": []},
        "mark": "bar",
        "encoding": {
            "x": {"field": "cat", "scale": "band"},
            "y": {"field": "share", "scale": "linear"}
        },
        "axis_layout": {"category_weights": "share", "unit_extent": true}
    }))
    .unwrap();
    let value = serde_json::to_value(&spec).unwrap();
    assert_eq!(
        value["axis_layout"],
        json!({"category_weights": "share", "unit_extent": true})
    );
}

#[test]
fn band_occupancy_opens_gaps_between_category_bands() {
    let spec: Spec = serde_json::from_value(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"cat": "A", "value": 1}},
            {"id": "b", "fields": {"cat": "B", "value": 2}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "cat", "scale": "band"},
            "y": {"field": "value", "scale": "linear"}
        },
        "axis_layout": {"band_occupancy": 0.5}
    }))
    .unwrap();
    let scene = build_scene(&spec, &view(), &style(0.0)).unwrap();
    let Geometry::Rect { x, width, .. } = &scene.marks[0].geometry else {
        panic!("expected rect");
    };
    approx(*width, 82.5);
    approx(*x, 91.25);
    let Geometry::Rect { x, .. } = &scene.marks[1].geometry else {
        panic!("expected rect");
    };
    approx(*x, 256.25);
}

#[test]
fn stacked_polar_bar_with_unit_extent_normalizes_each_category_stack() {
    let spec: Spec = serde_json::from_value(json!({
        "coordinate": "polar",
        "data": {"rows": [
            {"id": "a1", "fields": {"cat": "A", "series": "s1", "share": 10}},
            {"id": "a2", "fields": {"cat": "A", "series": "s2", "share": 20}},
            {"id": "b1", "fields": {"cat": "B", "series": "s1", "share": 15}},
            {"id": "b2", "fields": {"cat": "B", "series": "s2", "share": 5}}
        ]},
        "series": {"field": "series"},
        "mark": "bar",
        "encoding": {
            "x": {"field": "cat", "scale": "band"},
            "y": {"field": "share", "scale": "linear"}
        },
        "axis_layout": {"category_weights": "share", "unit_extent": true},
        "transforms": [{"type": "stack", "axis": "y"}]
    }))
    .unwrap();
    let scene = build_scene(&spec, &view(), &style(0.0)).unwrap();
    let Geometry::Wedge {
        r_inner: a1_inner,
        r_outer: a1_outer,
        ..
    } = &scene.marks[0].geometry
    else {
        panic!("expected wedge");
    };
    let Geometry::Wedge {
        r_inner: a2_inner,
        r_outer: a2_outer,
        ..
    } = &scene.marks[1].geometry
    else {
        panic!("expected wedge");
    };
    // Category A total 30: s1 spans 0..1/3, s2 spans 1/3..1 of the radius.
    approx(*a1_inner, 0.0);
    approx(*a1_outer, 40.0);
    approx(*a2_inner, 40.0);
    approx(*a2_outer, 120.0);
    let Geometry::Wedge {
        r_outer: b1_outer, ..
    } = &scene.marks[2].geometry
    else {
        panic!("expected wedge");
    };
    let Geometry::Wedge {
        r_outer: b2_outer, ..
    } = &scene.marks[3].geometry
    else {
        panic!("expected wedge");
    };
    // Category B total 20: s1 spans 0..3/4, s2 spans 3/4..1.
    approx(*b1_outer, 90.0);
    approx(*b2_outer, 120.0);
}

#[test]
fn polar_pie_wedge_hit_testing_uses_angle_and_radius() {
    let spec: Spec = serde_json::from_value(json!({
        "coordinate": "polar",
        "data": {"rows": [
            {"id": "a", "fields": {"cat": "A", "value": 30}},
            {"id": "b", "fields": {"cat": "B", "value": 70}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "cat", "scale": "band"},
            "y": {"field": "value", "scale": "linear"}
        },
        "axis_layout": {"category_weights": "value", "unit_extent": true}
    }))
    .unwrap();
    let scene = build_scene(&spec, &view(), &style(0.2)).unwrap();
    let Geometry::Wedge {
        cx,
        cy,
        r_inner,
        r_outer,
        angle_start,
        angle_end,
    } = &scene.marks[0].geometry
    else {
        panic!("expected wedge");
    };
    let mid = (angle_start + angle_end) / 2.0;
    let radius = (r_inner + r_outer) / 2.0;
    let hit = scene
        .hit_test(cx + mid.cos() * radius, cy + mid.sin() * radius, 0.0)
        .expect("wedge hit");
    assert_eq!(hit.row, "a");
    let inside_hole = scene.hit_test(*cx, *cy, 0.0);
    assert!(inside_hole.is_none());
}

#[test]
fn explicit_category_intervals_give_unequal_widths_and_gaps() {
    let spec: Spec = serde_json::from_value(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"cat": "A", "value": 1}},
            {"id": "b", "fields": {"cat": "B", "value": 2}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "cat", "scale": "band"},
            "y": {"field": "value", "scale": "linear"}
        },
        "axis_layout": {"category_intervals": [
            {"start": 0.0, "end": 0.2},
            {"start": 0.5, "end": 0.9}
        ]}
    }))
    .unwrap();
    let scene = build_scene(&spec, &view(), &style(0.0)).unwrap();
    let Geometry::Rect { x, width, .. } = &scene.marks[0].geometry else {
        panic!("expected rect");
    };
    approx(*x, 50.0);
    approx(*width, 66.0);
    let Geometry::Rect { x, width, .. } = &scene.marks[1].geometry else {
        panic!("expected rect");
    };
    approx(*x, 215.0);
    approx(*width, 132.0);
}

#[test]
fn explicit_category_intervals_reject_wrong_length() {
    let spec: Spec = serde_json::from_value(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"cat": "A", "value": 1}},
            {"id": "b", "fields": {"cat": "B", "value": 2}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "cat", "scale": "band"},
            "y": {"field": "value", "scale": "linear"}
        },
        "axis_layout": {"category_intervals": [{"start": 0.0, "end": 0.2}]}
    }))
    .unwrap();
    let error = build_scene(&spec, &view(), &style(0.0)).unwrap_err();
    assert!(format!("{error:?}").contains("category_intervals"));
}

#[test]
fn polar_data_to_pixel_mapping_handles_angle_and_radius() {
    let spec: Spec = serde_json::from_value(json!({
        "coordinate": "polar",
        "data": {"rows": [
            {"id": "a", "fields": {"cat": "A", "value": 10}},
            {"id": "b", "fields": {"cat": "B", "value": 20}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "cat", "scale": "band"},
            "y": {"field": "value", "scale": "linear"}
        }
    }))
    .unwrap();
    let scene = build_scene(&spec, &view(), &style(0.0)).unwrap();
    let axes = scene.polar_axes.as_ref().unwrap();
    let point = scene.polar_pixel_at_label("A", 10.0).unwrap();
    let angle = -std::f64::consts::FRAC_PI_2 + 0.25 * std::f64::consts::TAU;
    let radius = 0.5 * axes.radius;
    approx(point.0, axes.center.0 + angle.cos() * radius);
    approx(point.1, axes.center.1 + angle.sin() * radius);
    // The mapped point falls on the A wedge (angle and radius).
    let Geometry::Wedge {
        cx,
        cy,
        r_inner,
        r_outer,
        angle_start,
        angle_end,
    } = &scene.marks[0].geometry
    else {
        panic!("expected wedge");
    };
    let distance = (point.0 - cx).hypot(point.1 - cy);
    assert!(distance >= *r_inner - 1e-6 && distance <= *r_outer + 1e-6);
    let hit = scene.hit_test(point.0, point.1, 0.0).unwrap();
    assert_eq!(hit.row, "a");
    assert!((angle_start + angle_end) / 2.0 - angle < 1e-6);
    // Cartesian-only output is None for polar scenes.
    assert_eq!(scene.pixel_at_value("y", 10.0), Some(0.5));
}

#[test]
fn validation_rejects_unsupported_polar_combinations() {
    let base = |mark: &str, x_scale: &str, y_scale: &str| {
        serde_json::from_value::<Spec>(json!({
            "coordinate": "polar",
            "data": {"rows": [
                {"id": "a", "fields": {"cat": "A", "value": 10}}
            ]},
            "mark": mark,
            "encoding": {
                "x": {"field": "cat", "scale": x_scale},
                "y": {"field": "value", "scale": y_scale}
            }
        }))
        .unwrap()
    };
    let rect = base("rect", "band", "linear");
    let errors = fof::validate(&rect).unwrap_err();
    assert_eq!(
        errors.as_slice()[0].code,
        fof::Code::UnsupportedCoordinateMark
    );
    let linear_bar = base("bar", "linear", "linear");
    let errors = fof::validate(&linear_bar).unwrap_err();
    assert!(
        errors
            .as_slice()
            .iter()
            .any(|diagnostic| diagnostic.code == fof::Code::BarNeedsBandScale)
    );
    let log_radius = base("bar", "band", "log");
    let errors = fof::validate(&log_radius).unwrap_err();
    assert!(
        errors
            .as_slice()
            .iter()
            .any(|diagnostic| diagnostic.code == fof::Code::ScaleNotAllowed)
    );
}
