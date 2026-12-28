//! v2 wheel zoom and continuous-axis hover: core geometry tests.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use fof::{
    AxisRange, AxisZoom, LayoutAxis, Margin, ReaderState, Spec, Style, View, WorkspaceAction,
    WorkspaceState, axis_at_pixel, build_scene_with, reset_axis_zoom, zoom_axis_at_pixel,
};
use serde_json::json;

fn view() -> View {
    View {
        width: 400.0,
        height: 300.0,
        margin: Margin {
            top: 50.0,
            right: 50.0,
            bottom: 50.0,
            left: 50.0,
        },
    }
}

fn style() -> Style {
    Style {
        font_family: "sans-serif".into(),
        font_size: 11.0,
        text_color: fof::Color::rgb(20, 20, 20),
        axis_color: fof::Color::rgb(120, 120, 120),
        axis_width: 1.0,
        tick_length: 4.0,
        label_gap: 3.0,
        color_scheme: fof::ColorScheme::morandi(),
        stroke_width: 2.0,
        point_radius: 3.0,
        size_range: (2.0, 8.0),
        grid_color: None,
        grid_width: 1.0,
        donut_hole: 0.0,
        background: None,
        selection_color: None,
        hover_color: Some(fof::Color::rgb(10, 120, 220)),
        focus_color: None,
    }
}

fn line_spec(x_scale: &str) -> Spec {
    serde_json::from_value(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"x": 0, "y": 1}},
            {"id": "b", "fields": {"x": 10, "y": 4}}
        ]},
        "mark": "line",
        "encoding": {
            "x": {"field": "x", "scale": x_scale},
            "y": {"field": "y", "scale": "linear"}
        }
    }))
    .unwrap()
}

#[test]
fn continuous_axis_hover_zones_are_the_margins() {
    let spec = line_spec("linear");
    let scene = build_scene_with(&spec, &spec.data, &ReaderState::default(), &view(), &style())
        .unwrap();
    assert_eq!(axis_at_pixel(&scene, 200.0, 270.0), Some(LayoutAxis::X));
    assert_eq!(axis_at_pixel(&scene, 20.0, 150.0), Some(LayoutAxis::Y));
    assert_eq!(axis_at_pixel(&scene, 200.0, 150.0), None);
    assert_eq!(axis_at_pixel(&scene, 200.0, 20.0), None);
}

#[test]
fn wheel_zoom_keeps_the_pointer_anchor_and_rebuilds_domain() {
    let spec = line_spec("linear");
    let base = build_scene_with(&spec, &spec.data, &ReaderState::default(), &view(), &style())
        .unwrap();
    let anchor_before = base.value_at_pixel("x", 100.0).unwrap();
    // factor 0.5 = zoom in to half the span around x=100.
    let zoomed = zoom_axis_at_pixel(
        &base,
        &ReaderState::default(),
        LayoutAxis::X,
        100.0,
        0.5,
    )
    .unwrap();
    let x_zoom = zoomed.zoom.as_ref().unwrap().x.unwrap();
    assert!((x_zoom.min - 0.833_333).abs() < 1e-4, "{}", x_zoom.min);
    assert!((x_zoom.max - 5.833_333).abs() < 1e-4, "{}", x_zoom.max);
    let scene = build_scene_with(&spec, &spec.data, &zoomed, &view(), &style()).unwrap();
    let anchor_after = scene.value_at_pixel("x", 100.0).unwrap();
    assert!(
        (anchor_before - anchor_after).abs() < 1e-6,
        "anchor {anchor_before} -> {anchor_after}"
    );
    let pixel_after = scene.pixel_at_value("x", anchor_before).unwrap();
    assert!((pixel_after - 100.0).abs() < 1e-6, "pixel {pixel_after}");
}

#[test]
fn zoom_is_per_axis_and_reset_clears_one_axis() {
    let spec = line_spec("linear");
    let base = build_scene_with(&spec, &spec.data, &ReaderState::default(), &view(), &style())
        .unwrap();
    let x = zoom_axis_at_pixel(&base, &ReaderState::default(), LayoutAxis::X, 200.0, 0.5).unwrap();
    let scene = build_scene_with(&spec, &spec.data, &x, &view(), &style()).unwrap();
    let xy = zoom_axis_at_pixel(&scene, &x, LayoutAxis::Y, 150.0, 0.5).unwrap();
    let zoom = xy.zoom.as_ref().unwrap();
    assert!(zoom.x.is_some() && zoom.y.is_some());
    let x_reset = reset_axis_zoom(&xy, LayoutAxis::X);
    let zoom = x_reset.zoom.as_ref().unwrap();
    assert!(zoom.x.is_none() && zoom.y.is_some());
    let y_reset = reset_axis_zoom(&x_reset, LayoutAxis::Y);
    assert!(y_reset.zoom.is_none());
}

#[test]
fn band_axes_are_not_zoomable() {
    let spec = line_spec("band");
    let scene = build_scene_with(&spec, &spec.data, &ReaderState::default(), &view(), &style())
        .unwrap();
    assert_eq!(axis_at_pixel(&scene, 200.0, 270.0), None);
    assert!(
        zoom_axis_at_pixel(&scene, &ReaderState::default(), LayoutAxis::X, 200.0, 0.5).is_none()
    );
}

#[test]
fn workspace_set_zoom_binds_the_chart_reader_state() {
    let spec = line_spec("linear");
    let workspace = WorkspaceState::new(spec.data.clone());
    let zoom = AxisZoom {
        x: Some(AxisRange { min: 2.0, max: 8.0 }),
        y: None,
    };
    let updated = workspace
        .reduce(WorkspaceAction::SetZoom {
            zoom: Some(zoom.clone()),
        })
        .unwrap()
        .state;
    let reader = updated.chart_reader_state(&ReaderState::default());
    assert_eq!(reader.zoom, Some(zoom));
    let cleared = updated
        .reduce(WorkspaceAction::SetZoom { zoom: None })
        .unwrap()
        .state;
    assert_eq!(
        cleared.chart_reader_state(&ReaderState::default()).zoom,
        None
    );
}

#[test]
fn zoom_state_omits_the_default_and_round_trips_when_present() {
    let state = ReaderState::default();
    let wire = serde_json::to_value(&state).unwrap();
    assert!(wire.get("zoom").is_none(), "absent zoom stays off the wire");
    let parsed: ReaderState = serde_json::from_value(json!({
        "zoom": {"x": {"min": 2, "max": 8}}
    }))
    .unwrap();
    assert_eq!(parsed.zoom.unwrap().x.unwrap().min, 2.0);
}
