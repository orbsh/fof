//! M74 tests: accessible table CSV export.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::{Color, Margin, ReaderState, Spec, Style, View, build_scene_with};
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
fn csv_exports_header_and_visible_rows() {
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
        scene.to_csv(),
        "id,region,month,sales\na,east,Jan,10\nb,west,Feb,20\n"
    );
    let table = scene.accessible_table();
    assert_eq!(table.to_csv(), scene.to_csv());
}

#[test]
fn csv_escapes_commas_quotes_and_newlines() {
    let scene = make_scene(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "Jan, East", "sales": 10, "note": "say \"hi\""}},
            {"id": "b", "fields": {"month": "Feb", "sales": 20, "note": "line\nbreak"}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "sales", "scale": "linear"}
        }
    }));
    let csv = scene.to_csv();
    assert_eq!(
        csv,
        "id,month,note,sales\na,\"Jan, East\",\"say \"\"hi\"\"\",10\nb,Feb,\"line\nbreak\",20\n"
    );
}

#[test]
fn csv_renders_scalar_labels_and_empty_tables() {
    let scene = make_scene(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "Jan", "flag": true, "sales": 1.5, "opt": null}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "sales", "scale": "linear"}
        }
    }));
    assert_eq!(
        scene.to_csv(),
        "id,flag,month,opt,sales\na,true,Jan,null,1.5\n"
    );

    let empty = make_scene(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "Jan", "sales": 10}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "sales", "scale": "linear"}
        },
        "transforms": [{"type": "filter", "predicate": {
            "op": "compare", "field": "sales", "cmp": "gt", "value": 100
        }}]
    }));
    // With no rows there are no discovered fields; the table still has the id column.
    assert_eq!(empty.to_csv(), "id\n");
}
