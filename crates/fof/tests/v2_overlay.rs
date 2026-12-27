//! V2-5 overlay slot model tests.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use fof::{OverlayEvent, OverlayKind, OverlaySlot, mark_overlay_slots};

#[test]
fn overlay_slots_carry_anchor_and_identity_and_events_echo_slot() {
    let mut slot = OverlaySlot::new("tooltip:r1", OverlayKind::Tooltip, (120.0, 80.0));
    slot.data_anchor = Some((1.0, 2.0));
    slot.row_id = Some("r1".to_string());
    slot.series = Some("east".to_string());
    assert_eq!(slot.kind, OverlayKind::Tooltip);
    assert_eq!(slot.anchor, (120.0, 80.0));
    assert_eq!(slot.row_id.as_deref(), Some("r1"));
    let mut event = OverlayEvent::new("tooltip:r1", "click");
    event.row_id = Some("r1".to_string());
    assert_eq!(event.slot_id, "tooltip:r1");
    assert_eq!(event.kind, "click");
    assert_eq!(
        OverlayKind::Custom("image".to_string()),
        OverlayKind::Custom("image".to_string())
    );
}

#[test]
fn scene_marks_produce_anchored_overlay_slots() {
    use fof::{Color, Margin, Style, View, build_scene};
    use serde_json::json;
    let style = Style {
        font_family: "Test Sans".to_string(),
        font_size: 12.0,
        text_color: Color::rgb(20, 20, 20),
        axis_color: Color::rgb(100, 100, 100),
        axis_width: 1.0,
        tick_length: 4.0,
        label_gap: 5.0,
        series_colors: vec![Color::rgb(30, 80, 200)],
        stroke_width: 2.0,
        point_radius: 4.0,
        size_range: (3.0, 9.0),
        grid_color: None,
        grid_width: 1.0,
        donut_hole: 0.0,
        sequential_colors: None,
        background: None,
        selection_color: None,
        hover_color: None,
        focus_color: None,
        color_scheme: None,
    };
    let view = View {
        width: 400.0,
        height: 300.0,
        margin: Margin {
            top: 20.0,
            right: 20.0,
            bottom: 40.0,
            left: 50.0,
        },
    };
    let spec: fof::Spec = serde_json::from_value(json!({
        "coordinate": "cartesian",
        "data": {"rows": [{"id": "r1", "fields": {"x": 1, "y": 2}}]},
        "mark": "point",
        "encoding": {
            "x": {"field": "x", "scale": "linear"},
            "y": {"field": "y", "scale": "linear"}
        }
    }))
    .unwrap();
    let scene = build_scene(&spec, &view, &style).unwrap();
    let slots = mark_overlay_slots(&scene);
    assert_eq!(slots.len(), 1);
    assert_eq!(slots[0].kind, OverlayKind::Mark);
    assert_eq!(slots[0].id, "mark:0");
    assert_eq!(slots[0].row_id.as_deref(), Some("r1"));
    assert_eq!(slots[0].data_anchor, Some((1.0, 2.0)));
    assert!(slots[0].anchor.0.is_finite() && slots[0].anchor.1.is_finite());
}

#[test]
fn overlay_registry_collects_provider_slots_for_scene() {
    use fof::{
        Color, MarkOverlayProvider, OverlayRegistry, Spec, Style, View, build_scene,
        mark_overlay_slots,
    };
    use serde_json::json;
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
        }
    }))
    .unwrap();
    let style = Style {
        font_family: "Test Sans".to_string(),
        font_size: 12.0,
        text_color: Color::rgb(20, 20, 20),
        axis_color: Color::rgb(100, 100, 100),
        axis_width: 1.0,
        tick_length: 4.0,
        label_gap: 5.0,
        series_colors: vec![Color::rgb(30, 80, 200)],
        stroke_width: 2.0,
        point_radius: 4.0,
        size_range: (3.0, 9.0),
        grid_color: None,
        grid_width: 1.0,
        donut_hole: 0.0,
        sequential_colors: None,
        background: None,
        selection_color: None,
        hover_color: None,
        focus_color: None,
        color_scheme: None,
    };
    let view = View {
        width: 400.0,
        height: 300.0,
        margin: fof::Margin {
            top: 20.0,
            right: 20.0,
            bottom: 40.0,
            left: 50.0,
        },
    };
    let scene = build_scene(&spec, &view, &style).unwrap();
    let direct = mark_overlay_slots(&scene);
    let mut registry = OverlayRegistry::new();
    registry.add(MarkOverlayProvider);
    let slots = registry.slots(&scene);
    assert_eq!(slots.len(), direct.len());
    assert_eq!(slots, direct);
}

#[test]
fn overlay_slot_builders_carry_payload_and_placement_constraints() {
    use fof::{OverlayKind, OverlayPlacement, OverlaySlot};
    let slot = OverlaySlot::new("tip", OverlayKind::Tooltip, (10.0, 20.0))
        .with_data_anchor((0.25, 0.5))
        .with_row_id("r1")
        .with_series("s1")
        .with_placement(OverlayPlacement {
            min_width: 120.0,
            min_height: 40.0,
            max_width: Some(320.0),
            max_height: None,
        });
    assert_eq!(slot.data_anchor, Some((0.25, 0.5)));
    assert_eq!(slot.row_id.as_deref(), Some("r1"));
    assert_eq!(slot.series.as_deref(), Some("s1"));
    let placement = slot.placement.unwrap();
    assert_eq!(placement.min_width, 120.0);
    assert_eq!(placement.max_width, Some(320.0));
    let text = serde_json::to_string(&slot).unwrap();
    assert!(text.contains("placement"));
    let roundtrip: OverlaySlot = serde_json::from_str(&text).unwrap();
    assert_eq!(roundtrip, slot);
    let plain = OverlaySlot::new("plain", OverlayKind::Annotation, (0.0, 0.0));
    assert!(!serde_json::to_string(&plain).unwrap().contains("placement"));
}
