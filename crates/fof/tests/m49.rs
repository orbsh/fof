//! M49 tests: accessible table interaction state fields.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::{Color, Margin, ReaderState, Spec, Style, View, build_scene_with};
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

fn series_spec() -> Spec {
    serde_json::from_value(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a1", "fields": {"month": "Jan", "sales": 10, "region": "east"}},
            {"id": "a2", "fields": {"month": "Jan", "sales": 14, "region": "west"}},
            {"id": "a3", "fields": {"month": "Feb", "sales": 12, "region": "east"}},
            {"id": "a4", "fields": {"month": "Feb", "sales": 16, "region": "west"}}
        ]},
        "series": {"field": "region"},
        "interaction": {"hover": true, "select": "multi"},
        "mark": "line",
        "encoding": {
            "x": {"field": "month", "scale": "point"},
            "y": {"field": "sales", "scale": "linear"},
            "color": {"field": "region", "scale": "band"}
        }
    }))
    .unwrap()
}

#[test]
fn accessible_table_exposes_selection_hover_focus_and_hidden_series() {
    let spec = series_spec();
    let scene = build_scene_with(
        &spec,
        &spec.data,
        &ReaderState {
            selection: vec!["a1".to_string(), "a3".to_string()],
            hover: Some("a2".to_string()),
            focus: Some("a4".to_string()),
            hidden_series: vec!["west".to_string()],
            ..ReaderState::default()
        },
        &view(),
        &style(),
    )
    .unwrap();
    let table = scene.accessible_table();
    assert_eq!(table.selected_row_ids, vec!["a1", "a3"]);
    assert_eq!(table.hovered_row_id.as_deref(), Some("a2"));
    assert_eq!(table.focused_row_id.as_deref(), Some("a4"));
    assert_eq!(table.hidden_series, vec!["west"]);
    let value = serde_json::to_value(&table).unwrap();
    assert_eq!(value["selected_row_ids"], json!(["a1", "a3"]));
    assert_eq!(value["hovered_row_id"], json!("a2"));
    assert_eq!(value["focused_row_id"], json!("a4"));
    assert_eq!(value["hidden_series"], json!(["west"]));
    assert_eq!(value["columns"], json!(["id", "region", "month", "sales"]));
}

#[test]
fn accessible_table_prunes_missing_state_ids_to_effective_controls() {
    let spec = series_spec();
    let scene = build_scene_with(
        &spec,
        &spec.data,
        &ReaderState {
            selection: vec!["missing".to_string(), "a2".to_string(), "a2".to_string()],
            hover: Some("missing".to_string()),
            focus: Some("missing".to_string()),
            ..ReaderState::default()
        },
        &view(),
        &style(),
    )
    .unwrap();
    let table = scene.accessible_table();
    assert_eq!(table.selected_row_ids, vec!["a2"]);
    assert_eq!(table.hovered_row_id, None);
    assert_eq!(table.focused_row_id, None);
    assert!(table.hidden_series.is_empty());
}

#[test]
fn accessible_table_state_fields_default_for_legacy_json() {
    let spec = series_spec();
    let scene = build_scene_with(
        &spec,
        &spec.data,
        &ReaderState::default(),
        &view(),
        &style(),
    )
    .unwrap();
    let table = scene.accessible_table();
    assert!(table.selected_row_ids.is_empty());
    assert_eq!(table.hovered_row_id, None);
    assert_eq!(table.focused_row_id, None);
    assert!(table.hidden_series.is_empty());

    let legacy = json!({
        "columns": ["id", "month"],
        "rows": [["a", "Jan"]],
        "row_ids": ["a"],
        "summary": "bar chart in cartesian coordinates: 1 rows"
    });
    let decoded: fof::AccessibleTable = serde_json::from_value(legacy).unwrap();
    assert_eq!(decoded.columns, vec!["id", "month"]);
    assert!(decoded.selected_row_ids.is_empty());
    assert_eq!(decoded.hovered_row_id, None);
    assert_eq!(decoded.focused_row_id, None);
    assert!(decoded.hidden_series.is_empty());
}
