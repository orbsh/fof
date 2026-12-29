//! V2 tooltip guide-line (auxiliary axis) tests.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::{Color, Margin, Style, TooltipLayout, View, build_scene, tooltip_layout};
use serde_json::json;

fn style() -> Style {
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
        color_scheme: fof::ColorScheme::morandi(),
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
fn line_tooltip_exposes_vertical_guide_and_intersections() {
    let spec: fof::Spec = serde_json::from_value(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "r1", "fields": {"month": "Jan", "sales": 10}},
            {"id": "r2", "fields": {"month": "Feb", "sales": 20}}
        ]},
        "mark": "point",
        "encoding": {
            "x": {"field": "sales", "scale": "linear"},
            "y": {"field": "sales", "scale": "linear"}
        },
        "interaction": {"hover": true, "tooltip": {"fields": ["month", "sales"]}}
    }))
    .unwrap();
    let scene = build_scene(&spec, &view(), &style()).unwrap();
    let layout: TooltipLayout = tooltip_layout(&scene, &style(), "r1", (100.0, 80.0)).unwrap();
    let guide = layout.guide.as_ref().unwrap();
    match &guide.shape {
        fof::GuideShape::Vertical { x, y0, y1 } => {
            assert_eq!(*x, scene.pixel_at_value("x", 10.0).unwrap());
            assert!(y0 < y1);
        }
        other => panic!("expected vertical guide, got {other:?}"),
    }
    assert_eq!(guide.points.len(), 1);
    assert_eq!(guide.points[0].row_id, "r1");
    assert_eq!(layout.comparison.len(), 1);
    assert_eq!(layout.row_id, "r1");
    assert_eq!(layout.row_fields.len(), 2);
    assert!(
        layout
            .row_fields
            .iter()
            .any(|entry| entry.field == "sales" && entry.value == "10")
    );
}

#[test]
fn polar_bar_tooltip_uses_concentric_ring_guide() {
    let spec: fof::Spec = serde_json::from_value(json!({
        "coordinate": "polar",
        "data": {"rows": [
            {"id": "r1", "fields": {"cat": "A", "value": 10}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "cat", "scale": "band"},
            "y": {"field": "value", "scale": "linear"}
        },
        "interaction": {"hover": true, "tooltip": {"fields": ["cat", "value"]}}
    }))
    .unwrap();
    let scene = build_scene(&spec, &view(), &style()).unwrap();
    let layout = tooltip_layout(&scene, &style(), "r1", (100.0, 80.0)).unwrap();
    match &layout.guide.as_ref().unwrap().shape {
        fof::GuideShape::Ring { r, .. } => assert!(*r > 0.0),
        other => panic!("expected ring guide for polar bar, got {other:?}"),
    }
}

#[test]
fn polar_bar_guide_hits_near_outer_ring() {
    let spec: fof::Spec = serde_json::from_value(json!({
        "coordinate": "polar",
        "data": {"rows": [
            {"id": "r1", "fields": {"cat": "A", "value": 10}},
            {"id": "r2", "fields": {"cat": "B", "value": 8}},
            {"id": "r3", "fields": {"cat": "C", "value": 6}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "cat", "scale": "band"},
            "y": {"field": "value", "scale": "linear"}
        },
        "interaction": {"hover": true, "tooltip": {"fields": ["cat", "value"]}}
    }))
    .unwrap();
    let scene = build_scene(&spec, &view(), &style()).unwrap();
    let wedge = scene
        .marks
        .iter()
        .find_map(|mark| match &mark.geometry {
            fof::Geometry::Wedge {
                cx,
                cy,
                r_outer,
                angle_start,
                angle_end,
                ..
            } => Some((*cx, *cy, *r_outer, (*angle_start + *angle_end) / 2.0)),
            _ => None,
        })
        .unwrap();
    let (cx, cy, r_outer, mid) = wedge;
    let px = cx + r_outer * mid.cos();
    let py = cy + r_outer * mid.sin();
    let (state, events) = fof::events(
        &scene,
        &fof::PointerEvent::Move { x: px, y: py },
        &fof::ReaderState::default(),
    );
    assert!(state.hover.is_some());
    assert!(matches!(events[0], fof::Event::Hover { row: Some(_), .. }));
}

#[test]
fn cartesian_line_guide_hovers_between_series_and_compares_all_series() {
    let spec: fof::Spec = serde_json::from_value(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a1", "fields": {"month": "Jan", "sales": 10, "region": "east"}},
            {"id": "b1", "fields": {"month": "Jan", "sales": 14, "region": "west"}},
            {"id": "a2", "fields": {"month": "Feb", "sales": 12, "region": "east"}},
            {"id": "b2", "fields": {"month": "Feb", "sales": 16, "region": "west"}}
        ]},
        "series": {"field": "region"},
        "mark": "line",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "sales", "scale": "linear"},
            "color": {"field": "region", "scale": "band"}
        },
        "interaction": {"hover": true, "tooltip": {"title": "month", "fields": ["sales"]}}
    }))
    .unwrap();
    let scene = build_scene(&spec, &view(), &style()).unwrap();
    let guide_x = scene.pixel_at_label("x", "Jan").unwrap();
    let y_mid = scene.pixel_at_value("y", 12.0).unwrap();
    let (state, events) = fof::events(
        &scene,
        &fof::PointerEvent::Move {
            x: guide_x + 1.0,
            y: y_mid,
        },
        &fof::ReaderState::default(),
    );
    assert!(state.hover.is_some());
    let row_id = match &events[0] {
        fof::Event::Hover { row: Some(row), .. } => row.id.clone(),
        other => panic!("expected guide hover, got {other:?}"),
    };
    let layout = tooltip_layout(&scene, &style(), &row_id, (guide_x, y_mid)).unwrap();
    let guide = layout.guide.as_ref().unwrap();
    match &guide.shape {
        fof::GuideShape::Vertical { x, .. } => assert_eq!(*x, guide_x),
        other => panic!("expected vertical guide, got {other:?}"),
    }
    assert_eq!(guide.points.len(), 2);
    assert!(guide.points.iter().all(|point| point.color.is_some()));
    assert_eq!(layout.comparison.len(), 2);
    assert!(layout.comparison.iter().all(|entry| entry.color.is_some()));
    assert_eq!(guide.points.iter().filter(|point| point.hollow).count(), 1);
    // Title + one entry + two comparison lines: the box must contain every drawn line.
    let expected_height = 4.0 * 1.4 * 12.0 + 16.0;
    assert!((layout.height - expected_height).abs() < 1e-6, "height {}", layout.height);
    // Longest line is the coloured comparison "east · sales: 10": 16 chars + swatch offset.
    let expected_width = 16.0 * 0.6 * 12.0 + 12.0 * 1.1 + 16.0;
    assert!((layout.width - expected_width).abs() < 1e-6, "width {}", layout.width);
}

#[test]
fn polar_line_guide_is_radial_and_compares_series() {
    let spec: fof::Spec = serde_json::from_value(json!({
        "coordinate": "polar",
        "data": {"rows": [
            {"id": "a1", "fields": {"dim": "A", "value": 10, "name": "s1"}},
            {"id": "b1", "fields": {"dim": "A", "value": 6, "name": "s2"}},
            {"id": "a2", "fields": {"dim": "B", "value": 8, "name": "s1"}},
            {"id": "b2", "fields": {"dim": "B", "value": 9, "name": "s2"}}
        ]},
        "series": {"field": "name"},
        "mark": "line",
        "encoding": {
            "x": {"field": "dim", "scale": "band"},
            "y": {"field": "value", "scale": "linear"},
            "color": {"field": "name", "scale": "band"}
        },
        "interaction": {"hover": true, "tooltip": {"title": "dim", "fields": ["value"]}}
    }))
    .unwrap();
    let scene = build_scene(&spec, &view(), &style()).unwrap();
    let angle = scene.pixel_at_label("x", "A").unwrap();
    let (px, py) = scene.polar_pixel_at(angle, 0.5).unwrap();
    let (state, events) = fof::events(
        &scene,
        &fof::PointerEvent::Move { x: px, y: py },
        &fof::ReaderState::default(),
    );
    assert!(state.hover.is_some());
    let row_id = match &events[0] {
        fof::Event::Hover { row: Some(row), .. } => row.id.clone(),
        other => panic!("expected polar guide hover, got {other:?}"),
    };
    let layout = tooltip_layout(&scene, &style(), &row_id, (px, py)).unwrap();
    let guide = layout.guide.as_ref().unwrap();
    match &guide.shape {
        fof::GuideShape::Radial { .. } => {}
        other => panic!("expected radial guide, got {other:?}"),
    }
    assert_eq!(guide.points.len(), 2);
    assert_eq!(layout.comparison.len(), 2);
}

#[test]
fn polar_closed_line_guide_follows_polygon_geometry() {
    let spec: fof::Spec = serde_json::from_value(json!({
        "coordinate": "polar",
        "data": {"rows": [
            {"id": "a1", "fields": {"dim": "A", "value": 10, "name": "s1"}},
            {"id": "b1", "fields": {"dim": "A", "value": 6, "name": "s2"}},
            {"id": "a2", "fields": {"dim": "B", "value": 8, "name": "s1"}},
            {"id": "b2", "fields": {"dim": "B", "value": 9, "name": "s2"}},
            {"id": "a3", "fields": {"dim": "C", "value": 7, "name": "s1"}},
            {"id": "b3", "fields": {"dim": "C", "value": 11, "name": "s2"}}
        ]},
        "series": {"field": "name"},
        "mark": "line",
        "line": {"closed": true, "fill": true},
        "encoding": {
            "x": {"field": "dim", "scale": "band"},
            "y": {"field": "value", "scale": "linear"},
            "color": {"field": "name", "scale": "band"}
        },
        "interaction": {"hover": true, "tooltip": {"title": "dim", "fields": ["value"]}}
    }))
    .unwrap();
    let scene = build_scene(&spec, &view(), &style()).unwrap();
    let layout = tooltip_layout(&scene, &style(), "a1", (100.0, 80.0)).unwrap();
    let guide = layout.guide.as_ref().unwrap();
    let (cx, cy) = match &guide.shape {
        fof::GuideShape::Radial { cx, cy, .. } => (*cx, *cy),
        other => panic!("expected radial guide, got {other:?}"),
    };
    assert_eq!(guide.points.len(), 2);
    assert!(guide.points.iter().all(|point| {
        let radius = ((point.x - cx).powi(2) + (point.y - cy).powi(2)).sqrt();
        radius.is_finite() && radius > 0.0
    }));
    assert!(layout.comparison.iter().all(|entry| entry.color.is_some()));
}

#[test]
fn time_scale_line_guide_resolves_the_time_domain() {
    let spec: fof::Spec = serde_json::from_value(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "r1", "fields": {"day": "2026-12-01", "value": 10, "series": "a"}},
            {"id": "r2", "fields": {"day": "2026-12-02", "value": 16, "series": "a"}},
            {"id": "r3", "fields": {"day": "2026-12-01", "value": 8, "series": "b"}},
            {"id": "r4", "fields": {"day": "2026-12-02", "value": 12, "series": "b"}}
        ]},
        "series": {"field": "series"},
        "mark": "line",
        "encoding": {
            "x": {"field": "day", "scale": "time"},
            "y": {"field": "value", "scale": "linear"},
            "color": {"field": "series", "scale": "band"}
        },
        "interaction": {"hover": true, "tooltip": {"title": "day", "fields": ["value"]}}
    }))
    .unwrap();
    let scene = build_scene(&spec, &view(), &style()).unwrap();
    let x = scene
        .pixel_at_value(
            "x",
            fof::parse_time_str("2026-12-01").unwrap(),
        )
        .unwrap();
    let y = scene.pixel_at_value("y", 12.0).unwrap();
    let (state, events) = fof::events(
        &scene,
        &fof::PointerEvent::Move { x: x + 1.0, y },
        &fof::ReaderState::default(),
    );
    assert!(state.hover.is_some());
    let row_id = match &events[0] {
        fof::Event::Hover { row: Some(row), .. } => row.id.clone(),
        other => panic!("expected time-scale guide hover, got {other:?}"),
    };
    let layout = tooltip_layout(&scene, &style(), &row_id, (x, y)).unwrap();
    let guide = layout.guide.as_ref().expect("time-scale guide");
    match &guide.shape {
        fof::GuideShape::Vertical { x: guide_x, .. } => {
            assert!((guide_x - x).abs() < 1e-6, "{guide_x} != {x}");
        }
        other => panic!("expected vertical guide, got {other:?}"),
    }
    assert_eq!(guide.points.len(), 2);
    assert_eq!(layout.comparison.len(), 2);
}

#[test]
fn cartesian_line_guide_snaps_to_nearest_category_across_plot() {
    let spec: fof::Spec = serde_json::from_value(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a1", "fields": {"month": "Jan", "sales": 10, "region": "east"}},
            {"id": "b1", "fields": {"month": "Jan", "sales": 14, "region": "west"}},
            {"id": "a2", "fields": {"month": "Feb", "sales": 12, "region": "east"}},
            {"id": "b2", "fields": {"month": "Feb", "sales": 16, "region": "west"}}
        ]},
        "series": {"field": "region"},
        "mark": "line",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "sales", "scale": "linear"},
            "color": {"field": "region", "scale": "band"}
        },
        "interaction": {"hover": true, "tooltip": {"title": "month", "fields": ["sales"]}}
    }))
    .unwrap();
    let scene = build_scene(&spec, &view(), &style()).unwrap();
    let jan = scene.pixel_at_label("x", "Jan").unwrap();
    let feb = scene.pixel_at_label("x", "Feb").unwrap();
    let pointer_x = jan + (feb - jan) * 0.25;
    let y_mid = scene.pixel_at_value("y", 12.0).unwrap();
    assert!((pointer_x - jan).abs() > 10.0);
    let (state, events) = fof::events(
        &scene,
        &fof::PointerEvent::Move {
            x: pointer_x,
            y: y_mid,
        },
        &fof::ReaderState::default(),
    );
    assert!(state.hover.is_some());
    let row_id = match &events[0] {
        fof::Event::Hover { row: Some(row), .. } => row.id.clone(),
        other => panic!("expected guide hover, got {other:?}"),
    };
    let layout = tooltip_layout(&scene, &style(), &row_id, (pointer_x, y_mid)).unwrap();
    match &layout.guide.as_ref().unwrap().shape {
        fof::GuideShape::Vertical { x, .. } => assert_eq!(*x, jan),
        other => panic!("expected vertical guide at Jan, got {other:?}"),
    }
}

#[test]
fn line_guide_intersection_follows_mark_geometry() {
    let spec: fof::Spec = serde_json::from_value(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "r1", "fields": {"month": "Jan", "sales": 10, "region": "east"}},
            {"id": "r2", "fields": {"month": "Feb", "sales": 20, "region": "east"}}
        ]},
        "series": {"field": "region"},
        "mark": "line",
        "line": {"smooth": true},
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "sales", "scale": "linear"},
            "color": {"field": "region", "scale": "band"}
        },
        "interaction": {"hover": true, "tooltip": {"title": "month", "fields": ["sales"]}}
    }))
    .unwrap();
    let scene = build_scene(&spec, &view(), &style()).unwrap();
    let x = scene.pixel_at_label("x", "Jan").unwrap();
    let layout = tooltip_layout(&scene, &style(), "r1", (x, 100.0)).unwrap();
    let guide = layout.guide.as_ref().unwrap();
    let point = guide
        .points
        .iter()
        .find(|point| point.row_id == "r1")
        .unwrap();
    let mark = scene
        .marks
        .iter()
        .find(|mark| mark.rows.iter().any(|id| id == "r1"))
        .unwrap();
    let fof::Geometry::Polyline { points } = &mark.geometry else {
        panic!("expected polyline geometry");
    };
    let nearest = points
        .iter()
        .min_by(|left, right| (left.0 - x).abs().total_cmp(&(right.0 - x).abs()))
        .unwrap();
    assert!((point.y - nearest.1).abs() < 1.0);
}

#[test]
fn cartesian_bar_guide_hits_near_top_extension() {
    let spec: fof::Spec = serde_json::from_value(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "b1", "fields": {"cat": "A", "value": 10}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "cat", "scale": "band"},
            "y": {"field": "value", "scale": "linear"}
        },
        "interaction": {"hover": true, "tooltip": {"title": "cat", "fields": ["value"]}}
    }))
    .unwrap();
    let scene = build_scene(&spec, &view(), &style()).unwrap();
    let bar = scene
        .marks
        .iter()
        .find(|mark| mark.rows.iter().any(|id| id == "b1"))
        .unwrap();
    let fof::Geometry::Rect { x, y, width, .. } = bar.geometry else {
        panic!("expected rect geometry");
    };
    let pointer_x = x + width + 20.0;
    let pointer_y = y - 3.0;
    let (state, events) = fof::events(
        &scene,
        &fof::PointerEvent::Move {
            x: pointer_x,
            y: pointer_y,
        },
        &fof::ReaderState::default(),
    );
    assert!(state.hover.is_some());
    match &events[0] {
        fof::Event::Hover { row: Some(row), .. } => assert_eq!(row.id, "b1"),
        other => panic!("expected bar guide hover, got {other:?}"),
    }
    let layout = tooltip_layout(&scene, &style(), "b1", (pointer_x, pointer_y)).unwrap();
    match &layout.guide.as_ref().unwrap().shape {
        fof::GuideShape::Horizontal { y: top, .. } => assert_eq!(*top, y),
        other => panic!("expected horizontal bar guide, got {other:?}"),
    }
    let (outside, _) = fof::events(
        &scene,
        &fof::PointerEvent::Move {
            x: 5.0,
            y: pointer_y,
        },
        &fof::ReaderState::default(),
    );
    assert!(outside.hover.is_none());
}

#[test]
fn discrete_color_channel_labels_guide_comparisons_without_series() {
    let spec: fof::Spec = serde_json::from_value(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a1", "fields": {"month": "Jan", "sales": 10, "region": "east"}},
            {"id": "b1", "fields": {"month": "Jan", "sales": 14, "region": "west"}}
        ]},
        "mark": "point",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "sales", "scale": "linear"},
            "color": {"field": "region", "scale": "band"}
        },
        "interaction": {"hover": true, "tooltip": {"title": "month", "fields": ["sales"]}}
    }))
    .unwrap();
    let scene = build_scene(&spec, &view(), &style()).unwrap();
    let layout = tooltip_layout(&scene, &style(), "a1", (100.0, 80.0)).unwrap();
    let labels: Vec<Option<&str>> = layout
        .comparison
        .iter()
        .map(|entry| entry.series.as_deref())
        .collect();
    assert_eq!(labels, vec![Some("east"), Some("west")]);
    assert!(layout.comparison.iter().all(|entry| entry.color.is_some()));
    assert!(
        layout
            .guide
            .as_ref()
            .unwrap()
            .points
            .iter()
            .all(|point| point.color.is_some())
    );
}
