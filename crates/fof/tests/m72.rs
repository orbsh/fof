//! M72 tests: `limit` transform with optional row offset.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::{
    Code, Color, Datum, Margin, ReaderState, Spec, Style, Transform, View, build_scene_with,
    validate,
};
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

fn rows_five() -> Value {
    json!([
        {"id": "a", "fields": {"month": "Jan", "sales": 10}},
        {"id": "b", "fields": {"month": "Feb", "sales": 20}},
        {"id": "c", "fields": {"month": "Mar", "sales": 30}},
        {"id": "d", "fields": {"month": "Apr", "sales": 40}},
        {"id": "e", "fields": {"month": "May", "sales": 50}}
    ])
}

#[test]
fn limit_offset_skips_rows_and_preserves_order() {
    let spec = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": rows_five()},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "sales", "scale": "linear"}
        },
        "transforms": [{"type": "limit", "count": 2, "offset": 1}]
    }));
    let scene = build_scene_with(
        &spec,
        &spec.data,
        &ReaderState::default(),
        &view(),
        &style(),
    )
    .unwrap();
    assert_eq!(scene.readout.rows_in, 5);
    assert_eq!(scene.readout.rows_out, 2);
    let ids: Vec<&str> = scene.rows.iter().map(|row| row.id.as_str()).collect();
    assert_eq!(ids, vec!["b", "c"]);
    assert_eq!(
        scene.rows[0].fields.get("sales"),
        Some(&Datum::Number(20.0))
    );
    assert_eq!(
        scene.rows[1].fields.get("sales"),
        Some(&Datum::Number(30.0))
    );
}

#[test]
fn limit_offset_serialization_omits_zero_absent_and_roundtrips() {
    let without_offset = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": rows_five()},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "sales", "scale": "linear"}
        },
        "transforms": [{"type": "limit", "count": 2}]
    }));
    let encoded = serde_json::to_value(&without_offset.transforms[0]).unwrap();
    assert_eq!(encoded, json!({"type": "limit", "count": 2}));
    let roundtrip: Transform = serde_json::from_value(encoded).unwrap();
    assert_eq!(roundtrip, without_offset.transforms[0]);

    let with_offset = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": rows_five()},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "sales", "scale": "linear"}
        },
        "transforms": [{"type": "limit", "count": 2, "offset": 1}]
    }));
    let encoded = serde_json::to_value(&with_offset.transforms[0]).unwrap();
    assert_eq!(encoded, json!({"type": "limit", "count": 2, "offset": 1}));
    let roundtrip: Transform = serde_json::from_value(encoded).unwrap();
    assert_eq!(roundtrip, with_offset.transforms[0]);

    let scene = build_scene_with(
        &without_offset,
        &without_offset.data,
        &ReaderState::default(),
        &view(),
        &style(),
    )
    .unwrap();
    let ids: Vec<&str> = scene.rows.iter().map(|row| row.id.as_str()).collect();
    assert_eq!(ids, vec!["a", "b"]);
}

#[test]
fn limit_offset_beyond_rows_is_empty_and_count_zero_still_invalid() {
    let spec = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": rows_five()},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "sales", "scale": "linear"}
        },
        "transforms": [{"type": "limit", "count": 2, "offset": 10}]
    }));
    assert_eq!(validate(&spec), Ok(()));
    let scene = build_scene_with(
        &spec,
        &spec.data,
        &ReaderState::default(),
        &view(),
        &style(),
    )
    .unwrap();
    assert!(scene.rows.is_empty());
    assert_eq!(scene.readout.rows_in, 5);
    assert_eq!(scene.readout.rows_out, 0);

    let invalid = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": rows_five()},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "sales", "scale": "linear"}
        },
        "transforms": [{"type": "limit", "count": 0, "offset": 1}]
    }));
    let diagnostics = validate(&invalid).unwrap_err();
    assert!(
        diagnostics
            .iter()
            .any(|item| item.code == Code::InvalidLimitCount
                && item.path.to_string() == "transforms[0].count"),
        "{diagnostics:?}"
    );
}
