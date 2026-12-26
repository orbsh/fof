//! M97 tests: accessible table HTML export.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::{AccessibleTable, Color, Margin, ReaderState, Spec, Style, View, build_scene_with};
use serde_json::{Value, json};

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

fn parse(value: Value) -> Spec {
    serde_json::from_value(value).unwrap()
}

fn make_scene(value: Value) -> fof::Scene {
    let spec = parse(value);
    build_scene_with(
        &spec,
        &spec.data,
        &ReaderState::default(),
        &view(),
        &style(),
    )
    .unwrap()
}

#[test]
fn html_escapes_special_characters_and_newlines() {
    let table = AccessibleTable {
        columns: vec!["id".to_string(), "label <x>".to_string()],
        rows: vec![vec![
            "a".to_string(),
            "<b>\"A&B\"</b>\nline2\rit's".to_string(),
        ]],
        row_ids: vec!["a".to_string()],
        selected_row_ids: Vec::new(),
        hovered_row_id: None,
        focused_row_id: None,
        hidden_series: Vec::new(),
        summary: String::new(),
    };
    let html = table.to_html();
    assert_eq!(
        html,
        "<table>\n<thead>\n<tr><th>id</th><th>label &lt;x&gt;</th></tr>\n</thead>\n<tbody>\n<tr><td>a</td><td>&lt;b&gt;&quot;A&amp;B&quot;&lt;/b&gt;<br>line2<br>it&#39;s</td></tr>\n</tbody>\n</table>\n"
    );
}

#[test]
fn html_exports_header_and_visible_rows() {
    let scene = make_scene(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "Jan", "sales": 10, "region": "east"}},
            {"id": "b", "fields": {"month": "Feb", "sales": 20, "region": "west"}}
        ]},
        "mark": "line",
        "encoding": {
            "x": {"field": "month", "scale": "point"},
            "y": {"field": "sales", "scale": "linear"}
        },
        "series": {"field": "region"}
    }));
    assert_eq!(
        scene.to_html(),
        "<table>\n<thead>\n<tr><th>id</th><th>region</th><th>month</th><th>sales</th></tr>\n</thead>\n<tbody>\n<tr><td>a</td><td>east</td><td>Jan</td><td>10</td></tr>\n<tr><td>b</td><td>west</td><td>Feb</td><td>20</td></tr>\n</tbody>\n</table>\n"
    );
}

#[test]
fn html_renders_empty_table_and_scalar_labels() {
    let empty = AccessibleTable {
        columns: vec!["id".to_string(), "note".to_string()],
        rows: Vec::new(),
        row_ids: Vec::new(),
        selected_row_ids: Vec::new(),
        hovered_row_id: None,
        focused_row_id: None,
        hidden_series: Vec::new(),
        summary: String::new(),
    };
    assert_eq!(
        empty.to_html(),
        "<table>\n<thead>\n<tr><th>id</th><th>note</th></tr>\n</thead>\n<tbody>\n</tbody>\n</table>\n"
    );

    let scene = make_scene(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "Jan", "flag": true, "sales": 10, "note": null}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "sales", "scale": "linear"}
        }
    }));
    assert_eq!(
        scene.to_html(),
        "<table>\n<thead>\n<tr><th>id</th><th>flag</th><th>month</th><th>note</th><th>sales</th></tr>\n</thead>\n<tbody>\n<tr><td>a</td><td>true</td><td>Jan</td><td>null</td><td>10</td></tr>\n</tbody>\n</table>\n"
    );
}
