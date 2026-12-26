//! M13 tests: cross-chart linkage through a local slot.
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
            {"id": "s1", "fields": {"country": "A", "population": 10}},
            {"id": "s2", "fields": {"country": "B", "population": 20}},
            {"id": "s3", "fields": {"country": "C", "population": 30}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "country", "scale": "band"},
            "y": {"field": "population", "scale": "linear"}
        }
    }))
}

fn target_spec() -> Spec {
    parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "t1", "fields": {"country": "A", "year": "2023", "value": 1}},
            {"id": "t2", "fields": {"country": "B", "year": "2023", "value": 2}},
            {"id": "t3", "fields": {"country": "C", "year": "2024", "value": 3}},
            {"id": "t4", "fields": {"country": "A", "year": "2024", "value": 4}}
        ]},
        "mark": "point",
        "encoding": {
            "x": {"field": "year", "scale": "band"},
            "y": {"field": "value", "scale": "linear"},
            "color": {"field": "country", "scale": "band"}
        },
        "interaction": {"select": "multi", "hover": true, "brush": "y"}
    }))
}

#[test]
fn selection_derives_a_slot_and_projects_onto_another_chart() {
    let source = source_spec();
    let source_state = ReaderState {
        selection: vec!["s1".to_string(), "s3".to_string()],
        hover: Some("s2".to_string()),
        ..ReaderState::default()
    };
    let source_scene =
        build_scene_with(&source, &source.data, &source_state, &view(), &style()).unwrap();
    let fields = vec!["country".to_string()];
    let slot = link_slot_from_selection(&source_scene, &source_state, &fields)
        .unwrap()
        .unwrap();
    assert_eq!(slot.fields, fields);
    assert_eq!(
        slot.tuples,
        vec![
            vec![Datum::Str("A".to_string())],
            vec![Datum::Str("C".to_string())]
        ]
    );

    let target = target_spec();
    let target_state = ReaderState {
        brush: Some(Brush {
            axis: fof::LayoutAxis::Y,
            min: 1.0,
            max: 3.0,
        }),
        hover: Some("t2".to_string()),
        ..ReaderState::default()
    };
    let target_scene =
        build_scene_with(&target, &target.data, &target_state, &view(), &style()).unwrap();
    assert_eq!(
        linked_rows(&target_scene, &slot).unwrap(),
        vec!["t1".to_string(), "t3".to_string(), "t4".to_string()]
    );
    let linked_state = state_with_link(&target_scene, &target_state, Some(&slot)).unwrap();
    assert_eq!(
        linked_state.selection,
        vec!["t1".to_string(), "t3".to_string(), "t4".to_string()]
    );
    assert_eq!(linked_state.brush, None);
    assert_eq!(linked_state.hover.as_deref(), Some("t2"));

    let linked_scene =
        build_scene_with(&target, &target.data, &linked_state, &view(), &style()).unwrap();
    let selected: Vec<&str> = linked_scene
        .marks
        .iter()
        .filter(|mark| mark.selected)
        .flat_map(|mark| mark.rows.iter().map(String::as_str))
        .collect();
    assert_eq!(selected, vec!["t1", "t3", "t4"]);
}

#[test]
fn brush_selection_feeds_the_same_slot_and_clearing_clears_targets() {
    let source = source_spec();
    let source_state = ReaderState {
        selection: vec!["s2".to_string()],
        ..ReaderState::default()
    };
    let source_scene =
        build_scene_with(&source, &source.data, &source_state, &view(), &style()).unwrap();
    let fields = vec!["country".to_string()];
    let slot = link_slot_from_selection(&source_scene, &source_state, &fields)
        .unwrap()
        .unwrap();
    assert_eq!(slot.tuples, vec![vec![Datum::Str("B".to_string())]]);

    let target = target_spec();
    let target_state = ReaderState {
        selection: vec!["t1".to_string(), "t4".to_string()],
        ..ReaderState::default()
    };
    let target_scene =
        build_scene_with(&target, &target.data, &target_state, &view(), &style()).unwrap();
    assert_eq!(
        linked_rows(&target_scene, &slot).unwrap(),
        vec!["t2".to_string()]
    );

    let cleared = state_with_link(&target_scene, &target_state, None).unwrap();
    assert_eq!(cleared.selection, Vec::<String>::new());
}

#[test]
fn empty_selection_yields_none_and_numeric_values_link() {
    let source = source_spec();
    let empty_state = ReaderState::default();
    let source_scene = build_scene(&source, &view(), &style()).unwrap();
    assert_eq!(
        link_slot_from_selection(&source_scene, &empty_state, &["country".to_string()]).unwrap(),
        None
    );

    let numeric_state = ReaderState {
        selection: vec!["s2".to_string()],
        ..ReaderState::default()
    };
    let numeric_scene =
        build_scene_with(&source, &source.data, &numeric_state, &view(), &style()).unwrap();
    let slot =
        link_slot_from_selection(&numeric_scene, &numeric_state, &["population".to_string()])
            .unwrap()
            .unwrap();
    assert_eq!(slot.tuples, vec![vec![Datum::Number(20.0)]]);
    let target = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"population": 20, "v": 1}},
            {"id": "b", "fields": {"population": 10, "v": 2}}
        ]},
        "mark": "point",
        "encoding": {
            "x": {"field": "v", "scale": "linear"},
            "y": {"field": "population", "scale": "linear"}
        }
    }));
    let scene = build_scene(&target, &view(), &style()).unwrap();
    assert_eq!(linked_rows(&scene, &slot).unwrap(), vec!["a".to_string()]);
}

#[test]
fn unknown_link_field_is_refused() {
    let source = source_spec();
    let state = ReaderState {
        selection: vec!["s1".to_string()],
        ..ReaderState::default()
    };
    let source_scene = build_scene_with(&source, &source.data, &state, &view(), &style()).unwrap();
    assert!(matches!(
        link_slot_from_selection(&source_scene, &state, &["missing".to_string()]).unwrap_err(),
        SceneError::Render { ref path, .. } if path.to_string() == "link.field"
    ));

    let slot = LinkSlot::single("missing", vec![Datum::Str("A".to_string())]);
    let target = target_spec();
    let target_scene = build_scene(&target, &view(), &style()).unwrap();
    assert!(matches!(
        linked_rows(&target_scene, &slot).unwrap_err(),
        SceneError::Render { ref path, .. } if path.to_string() == "link.field"
    ));
}
