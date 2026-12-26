//! M36 tests: accessible data table readout.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::{Color, Margin, ReaderState, Spec, Style, View, build_scene, build_scene_with};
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

fn parse(text: &str) -> Spec {
    serde_json::from_str(text).unwrap()
}

#[test]
fn table_lists_visible_rows_columns_and_summary_for_series_line() {
    let spec = parse(include_str!("../../../examples/line-series.json"));
    let scene = build_scene(&spec, &view(), &style()).unwrap();
    let table = scene.accessible_table();
    assert_eq!(table.columns, vec!["id", "region", "month", "sales"]);
    assert_eq!(table.row_ids, vec!["a1", "a2", "a3", "a4"]);
    assert_eq!(table.rows.len(), 4);
    assert_eq!(table.rows[0], vec!["a1", "east", "Jan", "10"]);
    assert_eq!(table.rows[1], vec!["a2", "west", "Jan", "14"]);
    assert_eq!(table.rows[3], vec!["a4", "west", "Feb", "16"]);
    assert_eq!(
        table.summary,
        "line chart in cartesian coordinates: 4 rows; series: east, west; x=month, y=sales, color=region"
    );
}

#[test]
fn table_omits_hidden_series_rows_and_reports_them_in_summary() {
    let spec = parse(include_str!("../../../examples/line-series.json"));
    let state = ReaderState {
        hidden_series: vec!["west".to_string()],
        ..ReaderState::default()
    };
    let scene = build_scene_with(&spec, &spec.data, &state, &view(), &style()).unwrap();
    let table = scene.accessible_table();
    assert_eq!(table.row_ids, vec!["a1", "a3"]);
    assert_eq!(table.rows.len(), 2);
    assert_eq!(table.rows[0], vec!["a1", "east", "Jan", "10"]);
    assert_eq!(table.rows[1], vec!["a3", "east", "Feb", "12"]);
    assert_eq!(
        table.summary,
        "line chart in cartesian coordinates: 2 rows (2 hidden); series: east, west; x=month, y=sales, color=region"
    );
}

#[test]
fn table_without_series_uses_sorted_fields_and_plain_labels() {
    let spec = parse(include_str!("../../../examples/bar.json"));
    let scene = build_scene(&spec, &view(), &style()).unwrap();
    let table = scene.accessible_table();
    assert_eq!(table.columns, vec!["id", "month", "sales"]);
    assert_eq!(table.row_ids, vec!["r1", "r2"]);
    assert_eq!(table.rows[0], vec!["r1", "Jan", "12"]);
    assert_eq!(table.rows[1], vec!["r2", "Feb", "18"]);
    assert_eq!(
        table.summary,
        "bar chart in cartesian coordinates: 2 rows; x=month, y=sales"
    );
}

#[test]
fn accessible_table_serializes_for_host_and_agent_consumers() {
    let spec = parse(include_str!("../../../examples/line-series.json"));
    let scene = build_scene(&spec, &view(), &style()).unwrap();
    let value = serde_json::to_value(scene.accessible_table()).unwrap();
    assert_eq!(value["columns"], json!(["id", "region", "month", "sales"]));
    assert_eq!(value["row_ids"], json!(["a1", "a2", "a3", "a4"]));
    assert_eq!(value["rows"][2], json!(["a3", "east", "Feb", "12"]));
    assert_eq!(
        value["summary"],
        "line chart in cartesian coordinates: 4 rows; series: east, west; x=month, y=sales, color=region"
    );
}
