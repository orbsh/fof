//! M51 tests: the `limit` data transform.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::{
    Code, Color, Margin, ReaderState, Spec, Style, Transform, View, build_scene_with, validate,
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

#[test]
fn limit_keeps_first_rows_after_sort_and_preserves_identity() {
    let spec = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "A", "sales": 10}},
            {"id": "b", "fields": {"month": "B", "sales": 30}},
            {"id": "c", "fields": {"month": "C", "sales": 20}},
            {"id": "d", "fields": {"month": "D", "sales": 40}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "sales", "scale": "linear"}
        },
        "transforms": [
            {"type": "sort", "keys": [{"field": "sales", "order": "desc"}]},
            {"type": "limit", "count": 2}
        ]
    }));
    let scene = build_scene_with(
        &spec,
        &spec.data,
        &ReaderState::default(),
        &view(),
        &style(),
    )
    .unwrap();
    assert_eq!(scene.readout.rows_in, 4);
    assert_eq!(scene.readout.rows_out, 2);
    let ids: Vec<&str> = scene.rows.iter().map(|row| row.id.as_str()).collect();
    assert_eq!(ids, vec!["d", "b"]);
    assert_eq!(scene.marks.len(), 2);
    assert_eq!(
        scene.accessible_table().columns,
        vec!["id", "month", "sales"]
    );
    let encoded = serde_json::to_value(&spec.transforms[1]).unwrap();
    assert_eq!(encoded, json!({"type": "limit", "count": 2}));
    let roundtrip: Transform = serde_json::from_value(encoded).unwrap();
    assert_eq!(roundtrip, spec.transforms[1]);
}

#[test]
fn limit_larger_than_rows_keeps_all_rows_and_zero_is_rejected() {
    let spec = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "A", "sales": 10}},
            {"id": "b", "fields": {"month": "B", "sales": 20}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "sales", "scale": "linear"}
        },
        "transforms": [{"type": "limit", "count": 10}]
    }));
    let scene = build_scene_with(
        &spec,
        &spec.data,
        &ReaderState::default(),
        &view(),
        &style(),
    )
    .unwrap();
    assert_eq!(scene.rows.len(), 2);
    let ids: Vec<&str> = scene.rows.iter().map(|row| row.id.as_str()).collect();
    assert_eq!(ids, vec!["a", "b"]);

    let zero = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [{"id": "a", "fields": {"month": "A", "sales": 10}}]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "sales", "scale": "linear"}
        },
        "transforms": [{"type": "limit", "count": 0}]
    }));
    let diagnostics = validate(&zero).unwrap_err();
    assert!(
        diagnostics.iter().any(|item| {
            item.code == Code::InvalidLimitCount
                && item.path.to_string() == "transforms[0].count"
                && item.message.contains("at least 1")
        }),
        "{diagnostics:?}"
    );
}

#[test]
fn limit_composes_with_normalize_and_cumsum() {
    let spec = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "A", "sales": 10}},
            {"id": "b", "fields": {"month": "A", "sales": 30}},
            {"id": "c", "fields": {"month": "B", "sales": 20}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "total", "scale": "linear"}
        },
        "transforms": [
            {"type": "cumsum", "field": "sales", "as": "running"},
            {"type": "normalize", "field": "sales", "group_by": ["month"], "as": "share"},
            {"type": "limit", "count": 2},
            {"type": "cumsum", "field": "share", "as": "total"}
        ]
    }));
    let scene = build_scene_with(
        &spec,
        &spec.data,
        &ReaderState::default(),
        &view(),
        &style(),
    )
    .unwrap();
    let ids: Vec<&str> = scene.rows.iter().map(|row| row.id.as_str()).collect();
    assert_eq!(ids, vec!["a", "b"]);
    let totals: Vec<f64> = scene
        .rows
        .iter()
        .map(|row| match row.fields.get("total") {
            Some(fof::Datum::Number(value)) => *value,
            other => panic!("unexpected total {other:?}"),
        })
        .collect();
    assert_eq!(totals, vec![0.25, 1.0]);
}
