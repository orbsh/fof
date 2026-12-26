//! M86 tests: explicit `group_by` partitions on `diff` and `lag`.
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
        {"id": "a", "fields": {"month": "Jan", "region": "east", "sales": 10}},
        {"id": "b", "fields": {"month": "Jan", "region": "west", "sales": 100}},
        {"id": "c", "fields": {"month": "Feb", "region": "east", "sales": 20}},
        {"id": "d", "fields": {"month": "Feb", "region": "west", "sales": 200}},
        {"id": "e", "fields": {"month": "Mar", "region": "east", "sales": 30}},
        {"id": "f", "fields": {"month": "Mar", "region": "west", "sales": 300}}
    ])
}

#[test]
fn diff_and_lag_group_by_partition_interleaved_rows() {
    let diff = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": interleaved_rows()},
        "mark": "line",
        "encoding": {
            "x": {"field": "month", "scale": "point"},
            "y": {"field": "delta", "scale": "linear"}
        },
        "transforms": [{
            "type": "diff",
            "field": "sales",
            "as": "delta",
            "group_by": ["region"]
        }]
    }));
    assert_eq!(validate(&diff), Ok(()));
    let scene = build_scene_with(
        &diff,
        &diff.data,
        &ReaderState::default(),
        &view(),
        &style(),
    )
    .unwrap();
    assert_eq!(
        values(&scene, "delta"),
        vec![0.0, 0.0, 10.0, 100.0, 10.0, 100.0]
    );

    let lag = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": interleaved_rows()},
        "mark": "line",
        "encoding": {
            "x": {"field": "month", "scale": "point"},
            "y": {"field": "previous", "scale": "linear"}
        },
        "transforms": [{
            "type": "lag",
            "field": "sales",
            "offset": 1,
            "as": "previous",
            "group_by": ["region"]
        }]
    }));
    assert_eq!(validate(&lag), Ok(()));
    let scene =
        build_scene_with(&lag, &lag.data, &ReaderState::default(), &view(), &style()).unwrap();
    assert_eq!(
        values(&scene, "previous"),
        vec![0.0, 0.0, 10.0, 100.0, 20.0, 200.0]
    );
}

#[test]
fn diff_and_lag_group_by_combine_with_series_partition() {
    let rows = json!([
        {"id": "a", "fields": {"month": "Jan", "region": "east", "tier": "low", "sales": 10}},
        {"id": "b", "fields": {"month": "Jan", "region": "east", "tier": "high", "sales": 50}},
        {"id": "c", "fields": {"month": "Feb", "region": "east", "tier": "low", "sales": 20}},
        {"id": "d", "fields": {"month": "Feb", "region": "east", "tier": "high", "sales": 60}},
        {"id": "e", "fields": {"month": "Feb", "region": "west", "tier": "low", "sales": 70}}
    ]);
    let diff = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": rows},
        "mark": "line",
        "encoding": {
            "x": {"field": "month", "scale": "point"},
            "y": {"field": "delta", "scale": "linear"}
        },
        "series": {"field": "region"},
        "transforms": [{
            "type": "diff",
            "field": "sales",
            "as": "delta",
            "group_by": ["tier"]
        }]
    }));
    assert_eq!(validate(&diff), Ok(()));
    let scene = build_scene_with(
        &diff,
        &diff.data,
        &ReaderState::default(),
        &view(),
        &style(),
    )
    .unwrap();
    // east/low: 10 then 10; east/high: 50 then 10; west/low: 70 first.
    assert_eq!(values(&scene, "delta"), vec![0.0, 0.0, 10.0, 10.0, 0.0]);

    let lag = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": rows},
        "mark": "line",
        "encoding": {
            "x": {"field": "month", "scale": "point"},
            "y": {"field": "previous", "scale": "linear"}
        },
        "series": {"field": "region"},
        "transforms": [{
            "type": "lag",
            "field": "sales",
            "offset": 1,
            "as": "previous",
            "group_by": ["tier"]
        }]
    }));
    assert_eq!(validate(&lag), Ok(()));
    let scene =
        build_scene_with(&lag, &lag.data, &ReaderState::default(), &view(), &style()).unwrap();
    assert_eq!(values(&scene, "previous"), vec![0.0, 0.0, 10.0, 50.0, 0.0]);
}

#[test]
fn sequence_group_by_validation_and_serialization_shape() {
    let without = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": interleaved_rows()},
        "mark": "line",
        "encoding": {
            "x": {"field": "month", "scale": "point"},
            "y": {"field": "delta", "scale": "linear"}
        },
        "transforms": [{"type": "diff", "field": "sales", "as": "delta"}]
    }));
    assert_eq!(
        serde_json::to_value(&without.transforms[0]).unwrap(),
        json!({"type": "diff", "field": "sales", "as": "delta"})
    );
    let roundtrip: Transform = serde_json::from_value(json!({
        "type": "lag",
        "field": "sales",
        "offset": 2,
        "as": "previous",
        "group_by": ["region"]
    }))
    .unwrap();
    assert_eq!(
        serde_json::to_value(&roundtrip).unwrap(),
        json!({
            "type": "lag",
            "field": "sales",
            "offset": 2.0,
            "as": "previous",
            "group_by": ["region"]
        })
    );

    let duplicate = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": interleaved_rows()},
        "mark": "line",
        "encoding": {
            "x": {"field": "month", "scale": "point"},
            "y": {"field": "delta", "scale": "linear"}
        },
        "transforms": [{
            "type": "diff",
            "field": "sales",
            "as": "delta",
            "group_by": ["region", "region"]
        }]
    }));
    let diagnostics = validate(&duplicate).unwrap_err();
    assert!(
        diagnostics
            .iter()
            .any(|item| item.code == Code::DuplicateGroupByField
                && item.path.to_string() == "transforms[0].group_by[1]"),
        "{diagnostics:?}"
    );

    let unknown = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": interleaved_rows()},
        "mark": "line",
        "encoding": {
            "x": {"field": "month", "scale": "point"},
            "y": {"field": "previous", "scale": "linear"}
        },
        "transforms": [{
            "type": "lag",
            "field": "sales",
            "offset": 1,
            "as": "previous",
            "group_by": ["missing"]
        }]
    }));
    let diagnostics = validate(&unknown).unwrap_err();
    assert!(
        diagnostics
            .iter()
            .any(|item| item.code == Code::UnknownField
                && item.path.to_string() == "transforms[0].group_by[0]"),
        "{diagnostics:?}"
    );
}
