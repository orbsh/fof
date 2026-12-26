//! M17 tests: multi-field linkage slots as key tuples.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::{
    Brush, Color, Datum, LinkSlot, Margin, ReaderState, SceneError, Spec, Style, View, build_scene,
    build_scene_with, link_slot_from_selection, linked_rows, state_with_link,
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
        series_colors: vec![Color::rgb(30, 80, 200), Color::rgb(200, 80, 30)],
        sequential_colors: None,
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

fn source_spec() -> Spec {
    parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "r1", "fields": {"country": "A", "year": 2023, "value": 1}},
            {"id": "r2", "fields": {"country": "B", "year": 2024, "value": 2}},
            {"id": "r3", "fields": {"country": "A", "year": 2024, "value": 3}},
            {"id": "r4", "fields": {"country": "A", "year": 2023, "value": 4}}
        ]},
        "interaction": {"select": "multi", "brush": "y"},
        "mark": "point",
        "encoding": {
            "x": {"field": "year", "scale": "band"},
            "y": {"field": "value", "scale": "linear"},
            "color": {"field": "country", "scale": "band"}
        }
    }))
}

fn target_spec() -> Spec {
    parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "t1", "fields": {"country": "A", "year": 2024, "value": 1}},
            {"id": "t2", "fields": {"country": "A", "year": 2023, "value": 2}},
            {"id": "t3", "fields": {"country": "B", "year": 2024, "value": 3}},
            {"id": "t4", "fields": {"country": "C", "year": 2023, "value": 4}}
        ]},
        "interaction": {"select": "multi"},
        "mark": "point",
        "encoding": {
            "x": {"field": "year", "scale": "band"},
            "y": {"field": "value", "scale": "linear"},
            "color": {"field": "country", "scale": "band"}
        }
    }))
}

fn fields(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| (*name).to_string()).collect()
}

#[test]
fn multi_field_slots_match_whole_tuples_not_cartesian_products() {
    let source = source_spec();
    let state = ReaderState {
        selection: vec!["r1".to_string(), "r2".to_string()],
        ..ReaderState::default()
    };
    let source_scene = build_scene_with(&source, &source.data, &state, &view(), &style()).unwrap();
    let slot = link_slot_from_selection(&source_scene, &state, &fields(&["country", "year"]))
        .unwrap()
        .unwrap();
    assert_eq!(slot.fields, fields(&["country", "year"]));
    assert_eq!(
        slot.tuples,
        vec![
            vec![Datum::Str("A".to_string()), Datum::Number(2023.0)],
            vec![Datum::Str("B".to_string()), Datum::Number(2024.0)],
        ]
    );

    let target = target_spec();
    let target_scene = build_scene(&target, &view(), &style()).unwrap();
    // (A, 2024) exists in both charts, but only (A, 2023) and (B, 2024) are selected tuples.
    assert_eq!(
        linked_rows(&target_scene, &slot).unwrap(),
        vec!["t2".to_string(), "t3".to_string()]
    );
    let target_state = ReaderState {
        brush: Some(Brush {
            axis: fof::LayoutAxis::Y,
            min: 1.0,
            max: 2.0,
        }),
        ..ReaderState::default()
    };
    let linked = state_with_link(&target_scene, &target_state, Some(&slot)).unwrap();
    assert_eq!(linked.selection, vec!["t2".to_string(), "t3".to_string()]);
    assert_eq!(linked.brush, None);
}

#[test]
fn tuples_are_deduplicated_in_source_row_order() {
    let source = source_spec();
    let state = ReaderState {
        selection: vec!["r4".to_string(), "r1".to_string(), "r3".to_string()],
        ..ReaderState::default()
    };
    let source_scene = build_scene_with(&source, &source.data, &state, &view(), &style()).unwrap();
    let slot = link_slot_from_selection(&source_scene, &state, &fields(&["country", "year"]))
        .unwrap()
        .unwrap();
    // r1 and r4 share (A, 2023); row order is r1, r3, r4 so the tuple keeps first-appearance order.
    assert_eq!(
        slot.tuples,
        vec![
            vec![Datum::Str("A".to_string()), Datum::Number(2023.0)],
            vec![Datum::Str("A".to_string()), Datum::Number(2024.0)],
        ]
    );
}

#[test]
fn invalid_slots_and_fields_are_refused() {
    let source = source_spec();
    let state = ReaderState {
        selection: vec!["r1".to_string()],
        ..ReaderState::default()
    };
    let source_scene = build_scene_with(&source, &source.data, &state, &view(), &style()).unwrap();
    assert!(matches!(
        link_slot_from_selection(&source_scene, &state, &[]).unwrap_err(),
        SceneError::Render { ref path, .. } if path.to_string() == "link.fields"
    ));
    assert!(matches!(
        link_slot_from_selection(&source_scene, &state, &fields(&["year", "year"])).unwrap_err(),
        SceneError::Render { ref path, .. } if path.to_string() == "link.fields"
    ));
    assert!(matches!(
        link_slot_from_selection(&source_scene, &state, &fields(&["year", "missing"])).unwrap_err(),
        SceneError::Render { ref path, .. } if path.to_string() == "link.field"
    ));

    let target = target_spec();
    let target_scene = build_scene(&target, &view(), &style()).unwrap();
    let bad_tuple = LinkSlot {
        fields: fields(&["country", "year"]),
        tuples: vec![vec![Datum::Str("A".to_string())]],
    };
    assert!(matches!(
        linked_rows(&target_scene, &bad_tuple).unwrap_err(),
        SceneError::Render { ref path, .. } if path.to_string() == "link.tuples"
    ));
    let empty_fields = LinkSlot {
        fields: Vec::new(),
        tuples: Vec::new(),
    };
    assert!(matches!(
        linked_rows(&target_scene, &empty_fields).unwrap_err(),
        SceneError::Render { ref path, .. } if path.to_string() == "link.fields"
    ));
}

#[test]
fn single_field_slots_keep_working_through_the_general_form() {
    let target = target_spec();
    let target_scene = build_scene(&target, &view(), &style()).unwrap();
    let slot = LinkSlot::single("country", vec![Datum::Str("B".to_string())]);
    assert_eq!(slot.fields, fields(&["country"]));
    assert_eq!(slot.tuples, vec![vec![Datum::Str("B".to_string())]]);
    assert_eq!(
        linked_rows(&target_scene, &slot).unwrap(),
        vec!["t3".to_string()]
    );

    let source = source_spec();
    let empty = ReaderState::default();
    let source_scene = build_scene(&source, &view(), &style()).unwrap();
    assert_eq!(
        link_slot_from_selection(&source_scene, &empty, &fields(&["country", "year"])).unwrap(),
        None
    );
}
