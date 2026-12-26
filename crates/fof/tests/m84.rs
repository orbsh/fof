//! M84 tests: explicit `group_by` partitions on cumulative transforms.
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

fn values(scene: &fof::Scene, field: &str) -> Vec<f64> {
    scene
        .rows
        .iter()
        .map(|row| match row.fields.get(field) {
            Some(Datum::Number(value)) => *value,
            other => panic!("unexpected {field} {other:?}"),
        })
        .collect()
}

fn interleaved_rows() -> Value {
    json!([
        {"id": "a", "fields": {"month": "Jan", "region": "east", "sales": 2}},
        {"id": "b", "fields": {"month": "Jan", "region": "west", "sales": 10}},
        {"id": "c", "fields": {"month": "Feb", "region": "east", "sales": 3}},
        {"id": "d", "fields": {"month": "Feb", "region": "west", "sales": 20}},
        {"id": "e", "fields": {"month": "Mar", "region": "east", "sales": 4}},
        {"id": "f", "fields": {"month": "Mar", "region": "west", "sales": 30}}
    ])
}

#[test]
fn cumsum_and_cumprod_group_by_partition_interleaved_rows() {
    let cumsum = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": interleaved_rows()},
        "mark": "line",
        "encoding": {
            "x": {"field": "month", "scale": "point"},
            "y": {"field": "running", "scale": "linear"}
        },
        "transforms": [{
            "type": "cumsum",
            "field": "sales",
            "as": "running",
            "group_by": ["region"]
        }]
    }));
    assert_eq!(validate(&cumsum), Ok(()));
    let scene = build_scene_with(
        &cumsum,
        &cumsum.data,
        &ReaderState::default(),
        &view(),
        &style(),
    )
    .unwrap();
    assert_eq!(
        values(&scene, "running"),
        vec![2.0, 10.0, 5.0, 30.0, 9.0, 60.0]
    );
    let encoded = serde_json::to_value(&cumsum.transforms[0]).unwrap();
    assert_eq!(encoded["group_by"], json!(["region"]));

    let cumprod = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": interleaved_rows()},
        "mark": "line",
        "encoding": {
            "x": {"field": "month", "scale": "point"},
            "y": {"field": "running", "scale": "linear"}
        },
        "transforms": [{
            "type": "cumprod",
            "field": "sales",
            "as": "running",
            "group_by": ["region"]
        }]
    }));
    assert_eq!(validate(&cumprod), Ok(()));
    let scene = build_scene_with(
        &cumprod,
        &cumprod.data,
        &ReaderState::default(),
        &view(),
        &style(),
    )
    .unwrap();
    assert_eq!(
        values(&scene, "running"),
        vec![2.0, 10.0, 6.0, 200.0, 24.0, 6000.0]
    );
}

#[test]
fn cummax_and_cummin_group_by_partition_interleaved_rows() {
    let cummax = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": interleaved_rows()},
        "mark": "line",
        "encoding": {
            "x": {"field": "month", "scale": "point"},
            "y": {"field": "running", "scale": "linear"}
        },
        "transforms": [{
            "type": "cummax",
            "field": "sales",
            "as": "running",
            "group_by": ["region"]
        }]
    }));
    assert_eq!(validate(&cummax), Ok(()));
    let scene = build_scene_with(
        &cummax,
        &cummax.data,
        &ReaderState::default(),
        &view(),
        &style(),
    )
    .unwrap();
    assert_eq!(
        values(&scene, "running"),
        vec![2.0, 10.0, 3.0, 20.0, 4.0, 30.0]
    );

    let cummin = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": interleaved_rows()},
        "mark": "line",
        "encoding": {
            "x": {"field": "month", "scale": "point"},
            "y": {"field": "running", "scale": "linear"}
        },
        "transforms": [{
            "type": "cummin",
            "field": "sales",
            "as": "running",
            "group_by": ["region"]
        }]
    }));
    assert_eq!(validate(&cummin), Ok(()));
    let scene = build_scene_with(
        &cummin,
        &cummin.data,
        &ReaderState::default(),
        &view(),
        &style(),
    )
    .unwrap();
    // east: 2, min(2,3)=2, min(2,4)=2; west: 10, min(10,20)=10, min(10,30)=10.
    assert_eq!(
        values(&scene, "running"),
        vec![2.0, 10.0, 2.0, 10.0, 2.0, 10.0]
    );
}

#[test]
fn cumulative_group_by_validation_and_serialization_shape() {
    let without = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": interleaved_rows()},
        "mark": "line",
        "encoding": {
            "x": {"field": "month", "scale": "point"},
            "y": {"field": "running", "scale": "linear"}
        },
        "transforms": [{"type": "cumsum", "field": "sales", "as": "running"}]
    }));
    assert_eq!(
        serde_json::to_value(&without.transforms[0]).unwrap(),
        json!({"type": "cumsum", "field": "sales", "as": "running"})
    );
    let roundtrip: Transform = serde_json::from_value(json!({
        "type": "cummax",
        "field": "sales",
        "as": "running",
        "group_by": ["region"]
    }))
    .unwrap();
    assert_eq!(
        serde_json::to_value(&roundtrip).unwrap(),
        json!({
            "type": "cummax",
            "field": "sales",
            "as": "running",
            "group_by": ["region"]
        })
    );

    let duplicate = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": interleaved_rows()},
        "mark": "line",
        "encoding": {
            "x": {"field": "month", "scale": "point"},
            "y": {"field": "running", "scale": "linear"}
        },
        "transforms": [{
            "type": "cumprod",
            "field": "sales",
            "as": "running",
            "group_by": ["region", "region"]
        }]
    }));
    let diagnostics = validate(&duplicate).unwrap_err();
    assert!(
        diagnostics
            .iter()
            .any(|item| item.code == Code::DuplicateCumulativeGroupField
                && item.path.to_string() == "transforms[0].group_by[1]"),
        "{diagnostics:?}"
    );
}
