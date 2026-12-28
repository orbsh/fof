//! M35 tests: scene snapshot JSON export.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::{
    Color, DataRow, Datum, Margin, ReaderState, Spec, Style, View, build_scene, build_scene_with,
    scene_to_json,
};
use serde_json::Value;
use std::collections::BTreeMap;

fn style() -> Style {
    Style {
        color_scheme: fof::ColorScheme::morandi(),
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

fn line_scene() -> fof::Scene {
    let spec: Spec =
        serde_json::from_str(include_str!("../../../examples/line-series.json")).unwrap();
    build_scene(&spec, &view(), &style()).unwrap()
}

#[test]
fn line_scene_snapshot_has_scales_axes_marks_controls_readout_and_rows() {
    let scene = line_scene();
    let text = scene_to_json(&scene).unwrap();
    assert!(!text.contains(": "), "compact JSON: {text}");
    let value: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(value["width"], 400.0);
    assert_eq!(value["height"], 300.0);
    assert_eq!(value["readout"]["rows_in"], 4);
    assert_eq!(value["readout"]["rows_out"], 4);
    assert_eq!(value["readout"]["marks"], 2);
    assert!(value["readout"]["empty_reason"].is_null());

    let scales = value["scales"].as_array().unwrap();
    let x_scale = scales.iter().find(|scale| scale["channel"] == "x").unwrap();
    assert_eq!(x_scale["scale"], "point");
    assert_eq!(x_scale["domain"]["discrete"][0], "Jan");
    assert_eq!(x_scale["domain"]["discrete"][1], "Feb");

    let axes = value["axes"].as_array().unwrap();
    assert_eq!(axes.len(), 2);
    assert_eq!(axes[0]["channel"], "x");
    assert_eq!(axes[0]["line"][0], serde_json::json!([50.0, 260.0]));
    assert_eq!(axes[0]["ticks"][0]["label"], "Jan");

    let marks = value["marks"].as_array().unwrap();
    assert_eq!(marks.len(), 2);
    assert_eq!(marks[0]["mark"], "line");
    assert_eq!(marks[0]["rows"], serde_json::json!(["a1", "a3"]));
    assert_eq!(marks[0]["series"], "east");
    assert_eq!(marks[0]["geometry"]["type"], "polyline");
    assert_eq!(marks[0]["geometry"]["points"][0][0], 132.5);
    assert_eq!(marks[0]["selected"], false);
    assert_eq!(marks[0]["hovered"], false);

    assert_eq!(value["controls"]["coordinate"], "cartesian");
    assert_eq!(value["controls"]["mark"], "line");
    assert_eq!(value["controls"]["legend"][0]["series"], "east");
    let colors = style().color_scheme.category_colors(["east", "west"]).unwrap();
    assert_eq!(value["controls"]["legend"][0]["color"]["r"], colors["east"].r);
    assert_eq!(value["controls"]["legend"][1]["series"], "west");

    assert_eq!(value["rows"].as_array().unwrap().len(), 4);
    assert_eq!(value["rows"][0]["id"], "a1");
    assert_eq!(value["rows"][0]["fields"]["sales"], 10.0);
    assert_eq!(value["rows"][0]["fields"]["region"], "east");

    assert_eq!(value["encoding"]["x"]["field"], "month");
    assert_eq!(value["polar_axes"], Value::Null);
    let element_types: Vec<&str> = value["elements"]
        .as_array()
        .unwrap()
        .iter()
        .map(|element| element["type"].as_str().unwrap())
        .collect();
    assert!(element_types.contains(&"line"));
    assert!(element_types.contains(&"polyline"));
    assert!(element_types.contains(&"text"));
}

#[test]
fn bar_and_polar_mark_geometries_serialize_with_tagged_types() {
    let bar_spec: Spec = serde_json::from_str(include_str!("../../../examples/bar.json")).unwrap();
    let bar = build_scene(&bar_spec, &view(), &style()).unwrap();
    let bar_value: Value = serde_json::from_str(&scene_to_json(&bar).unwrap()).unwrap();
    assert_eq!(bar_value["marks"][0]["geometry"]["type"], "rect");
    assert!(bar_value["marks"][0]["geometry"]["width"].as_f64().unwrap() > 0.0);

    let theta_spec: Spec = serde_json::from_str(
        r#"{
            "coordinate": "polar",
            "data": {"rows": [
                {"id": "a", "fields": {"cat": "A", "v": 1}},
                {"id": "b", "fields": {"cat": "B", "v": 2}}
            ]},
            "mark": "bar",
            "encoding": {
                "x": {"field": "cat", "scale": "band"},
                "y": {"field": "v", "scale": "linear"}
            }
        }"#,
    )
    .unwrap();
    let theta = build_scene(&theta_spec, &view(), &style()).unwrap();
    let theta_value: Value = serde_json::from_str(&scene_to_json(&theta).unwrap()).unwrap();
    assert_eq!(theta_value["marks"][0]["geometry"]["type"], "wedge");
    assert!(theta_value["polar_axes"].is_object());
    assert!(
        theta_value["polar_axes"]["angular"]
            .as_array()
            .unwrap()
            .len()
            >= 2
    );
}

#[test]
fn snapshot_reflects_reader_state_and_selection_flags() {
    let spec: Spec =
        serde_json::from_str(include_str!("../../../examples/line-series.json")).unwrap();
    let state = ReaderState {
        selection: vec!["a2".to_string()],
        hover: Some("a1".to_string()),
        focus: Some("a3".to_string()),
        ..ReaderState::default()
    };
    let scene = build_scene_with(&spec, &spec.data, &state, &view(), &style()).unwrap();
    let value: Value = serde_json::from_str(&scene_to_json(&scene).unwrap()).unwrap();
    assert_eq!(value["controls"]["selection"], serde_json::json!(["a2"]));
    assert_eq!(value["controls"]["hover"], "a1");
    assert_eq!(value["controls"]["focus"], "a3");
    assert_eq!(value["marks"][0]["hovered"], true);
    assert_eq!(value["marks"][0]["selected"], false);
    assert_eq!(value["marks"][1]["selected"], true);
    assert_eq!(value["marks"][1]["hovered"], false);
}

#[test]
fn row_fields_serialize_as_plain_json_scalars() {
    let mut fields = BTreeMap::new();
    fields.insert("n".to_string(), Datum::Number(1.5));
    fields.insert("s".to_string(), Datum::Str("x".to_string()));
    fields.insert("b".to_string(), Datum::Bool(true));
    fields.insert("z".to_string(), Datum::Null);
    let row = DataRow {
        id: "r".to_string(),
        fields,
    };
    let value = serde_json::to_value(&row).unwrap();
    assert_eq!(value["id"], "r");
    assert_eq!(value["fields"]["n"], 1.5);
    assert_eq!(value["fields"]["s"], "x");
    assert_eq!(value["fields"]["b"], true);
    assert!(value["fields"]["z"].is_null());
}
