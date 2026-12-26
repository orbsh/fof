//! M93 tests: the `ewma` exponential moving average transform.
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
fn ewma_group_by_partitions_interleaved_rows() {
    let spec = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": interleaved_rows()},
        "mark": "line",
        "encoding": {
            "x": {"field": "month", "scale": "point"},
            "y": {"field": "smoothed", "scale": "linear"}
        },
        "transforms": [{
            "type": "ewma",
            "field": "sales",
            "alpha": 0.5,
            "as": "smoothed",
            "group_by": ["region"]
        }]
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
    assert_eq!(
        values(&scene, "smoothed"),
        vec![10.0, 100.0, 15.0, 150.0, 22.5, 225.0]
    );
    assert_eq!(
        serde_json::to_value(&spec.transforms[0]).unwrap(),
        json!({
            "type": "ewma",
            "field": "sales",
            "alpha": 0.5,
            "as": "smoothed",
            "group_by": ["region"]
        })
    );
}

#[test]
fn ewma_alpha_bounds_and_combined_series_partition() {
    let identity = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": interleaved_rows()},
        "mark": "line",
        "encoding": {
            "x": {"field": "month", "scale": "point"},
            "y": {"field": "sales", "scale": "linear"}
        },
        "transforms": [{
            "type": "ewma",
            "field": "sales",
            "alpha": 1,
            "as": "sales",
            "group_by": ["region"]
        }]
    }));
    assert_eq!(validate(&identity), Ok(()));
    let scene = build_scene_with(
        &identity,
        &identity.data,
        &ReaderState::default(),
        &view(),
        &style(),
    )
    .unwrap();
    assert_eq!(
        values(&scene, "sales"),
        vec![10.0, 100.0, 20.0, 200.0, 30.0, 300.0]
    );

    let rows = json!([
        {"id": "a", "fields": {"month": "Jan", "region": "east", "tier": "low", "sales": 10}},
        {"id": "b", "fields": {"month": "Jan", "region": "east", "tier": "high", "sales": 50}},
        {"id": "c", "fields": {"month": "Feb", "region": "east", "tier": "low", "sales": 20}},
        {"id": "d", "fields": {"month": "Feb", "region": "east", "tier": "high", "sales": 60}},
        {"id": "e", "fields": {"month": "Feb", "region": "west", "tier": "low", "sales": 70}}
    ]);
    let combined = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": rows},
        "mark": "line",
        "encoding": {
            "x": {"field": "month", "scale": "point"},
            "y": {"field": "smoothed", "scale": "linear"}
        },
        "series": {"field": "region"},
        "transforms": [{
            "type": "ewma",
            "field": "sales",
            "alpha": 0.5,
            "as": "smoothed",
            "group_by": ["tier"]
        }]
    }));
    assert_eq!(validate(&combined), Ok(()));
    let scene = build_scene_with(
        &combined,
        &combined.data,
        &ReaderState::default(),
        &view(),
        &style(),
    )
    .unwrap();
    assert_eq!(
        values(&scene, "smoothed"),
        vec![10.0, 50.0, 15.0, 55.0, 70.0]
    );
}

#[test]
fn ewma_validation_and_serialization_diagnostics() {
    let without = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": interleaved_rows()},
        "mark": "line",
        "encoding": {
            "x": {"field": "month", "scale": "point"},
            "y": {"field": "smoothed", "scale": "linear"}
        },
        "transforms": [{"type": "ewma", "field": "sales", "alpha": 0.5, "as": "smoothed"}]
    }));
    assert_eq!(
        serde_json::to_value(&without.transforms[0]).unwrap(),
        json!({"type": "ewma", "field": "sales", "alpha": 0.5, "as": "smoothed"})
    );
    let roundtrip: Transform = serde_json::from_value(json!({
        "type": "ewma",
        "field": "sales",
        "alpha": 0.25,
        "as": "smoothed",
        "group_by": ["region"]
    }))
    .unwrap();
    assert_eq!(
        serde_json::to_value(&roundtrip).unwrap(),
        json!({
            "type": "ewma",
            "field": "sales",
            "alpha": 0.25,
            "as": "smoothed",
            "group_by": ["region"]
        })
    );

    let bad_alpha = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": interleaved_rows()},
        "mark": "line",
        "encoding": {
            "x": {"field": "month", "scale": "point"},
            "y": {"field": "smoothed", "scale": "linear"}
        },
        "transforms": [{
            "type": "ewma",
            "field": "sales",
            "alpha": 1.5,
            "as": "smoothed"
        }]
    }));
    let diagnostics = validate(&bad_alpha).unwrap_err();
    assert!(
        diagnostics
            .iter()
            .any(|item| item.code == Code::InvalidEwmaAlpha
                && item.path.to_string() == "transforms[0].alpha"),
        "{diagnostics:?}"
    );

    let non_numeric = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": interleaved_rows()},
        "mark": "line",
        "encoding": {
            "x": {"field": "month", "scale": "point"},
            "y": {"field": "smoothed", "scale": "linear"}
        },
        "transforms": [{
            "type": "ewma",
            "field": "region",
            "alpha": 0.5,
            "as": "smoothed"
        }]
    }));
    let diagnostics = validate(&non_numeric).unwrap_err();
    assert!(
        diagnostics
            .iter()
            .any(|item| item.code == Code::EwmaRequiresNumeric
                && item.path.to_string() == "transforms[0].field"),
        "{diagnostics:?}"
    );

    let duplicate_group = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": interleaved_rows()},
        "mark": "line",
        "encoding": {
            "x": {"field": "month", "scale": "point"},
            "y": {"field": "smoothed", "scale": "linear"}
        },
        "transforms": [{
            "type": "ewma",
            "field": "sales",
            "alpha": 0.5,
            "as": "smoothed",
            "group_by": ["region", "region"]
        }]
    }));
    let diagnostics = validate(&duplicate_group).unwrap_err();
    assert!(
        diagnostics
            .iter()
            .any(|item| item.code == Code::DuplicateGroupByField
                && item.path.to_string() == "transforms[0].group_by[1]"),
        "{diagnostics:?}"
    );

    let empty = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": interleaved_rows()},
        "mark": "line",
        "encoding": {
            "x": {"field": "month", "scale": "point"},
            "y": {"field": "smoothed", "scale": "linear"}
        },
        "transforms": [{"type": "ewma", "field": "sales", "alpha": 0.5, "as": ""}]
    }));
    let diagnostics = validate(&empty).unwrap_err();
    assert!(
        diagnostics
            .iter()
            .any(|item| item.code == Code::EmptyEwmaOutput
                && item.path.to_string() == "transforms[0].as"),
        "{diagnostics:?}"
    );

    let collision = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": interleaved_rows()},
        "mark": "line",
        "encoding": {
            "x": {"field": "month", "scale": "point"},
            "y": {"field": "smoothed", "scale": "linear"}
        },
        "transforms": [{"type": "ewma", "field": "sales", "alpha": 0.5, "as": "month"}]
    }));
    let diagnostics = validate(&collision).unwrap_err();
    assert!(
        diagnostics
            .iter()
            .any(|item| item.code == Code::DuplicateEwmaOutput
                && item.path.to_string() == "transforms[0].as"),
        "{diagnostics:?}"
    );
}
