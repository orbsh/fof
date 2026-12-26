//! M83 tests: `window` explicit `group_by` partitions.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::{Code, Color, Datum, Margin, ReaderState, Spec, Style, View, build_scene_with, validate};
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

#[test]
fn window_group_by_partitions_without_declared_series() {
    let spec = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "Jan", "region": "east", "sales": 10}},
            {"id": "b", "fields": {"month": "Jan", "region": "west", "sales": 100}},
            {"id": "c", "fields": {"month": "Feb", "region": "east", "sales": 20}},
            {"id": "d", "fields": {"month": "Feb", "region": "west", "sales": 200}},
            {"id": "e", "fields": {"month": "Mar", "region": "east", "sales": 30}},
            {"id": "f", "fields": {"month": "Mar", "region": "west", "sales": 300}}
        ]},
        "mark": "line",
        "encoding": {
            "x": {"field": "month", "scale": "point"},
            "y": {"field": "rolling", "scale": "linear"}
        },
        "transforms": [{
            "type": "window",
            "field": "sales",
            "size": 2,
            "op": "sum",
            "as": "rolling",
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
        values(&scene, "rolling"),
        vec![10.0, 100.0, 30.0, 300.0, 50.0, 500.0]
    );
    let ids: Vec<&str> = scene.rows.iter().map(|row| row.id.as_str()).collect();
    assert_eq!(ids, vec!["a", "b", "c", "d", "e", "f"]);
    let encoded = serde_json::to_value(&spec.transforms[0]).unwrap();
    assert_eq!(encoded["group_by"], json!(["region"]));
}

#[test]
fn window_group_by_combines_with_series_partition() {
    let spec = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "Jan", "region": "east", "tier": "low", "sales": 10}},
            {"id": "b", "fields": {"month": "Jan", "region": "east", "tier": "high", "sales": 50}},
            {"id": "c", "fields": {"month": "Feb", "region": "east", "tier": "low", "sales": 20}},
            {"id": "d", "fields": {"month": "Feb", "region": "east", "tier": "high", "sales": 60}},
            {"id": "e", "fields": {"month": "Feb", "region": "west", "tier": "low", "sales": 70}}
        ]},
        "mark": "line",
        "encoding": {
            "x": {"field": "month", "scale": "point"},
            "y": {"field": "rolling", "scale": "linear"}
        },
        "series": {"field": "region"},
        "transforms": [{
            "type": "window",
            "field": "sales",
            "size": 2,
            "op": "sum",
            "as": "rolling",
            "group_by": ["tier"]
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
    // east/low: 10, then 10+20=30; east/high: 50, then 50+60=110; west/low: 70.
    assert_eq!(
        values(&scene, "rolling"),
        vec![10.0, 50.0, 30.0, 110.0, 70.0]
    );
}

#[test]
fn window_group_by_validation_reports_duplicate_and_unknown_fields() {
    let duplicate = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "Jan", "region": "east", "sales": 10}}
        ]},
        "mark": "line",
        "encoding": {
            "x": {"field": "month", "scale": "point"},
            "y": {"field": "rolling", "scale": "linear"}
        },
        "transforms": [{
            "type": "window",
            "field": "sales",
            "size": 2,
            "op": "sum",
            "as": "rolling",
            "group_by": ["region", "region"]
        }]
    }));
    let diagnostics = validate(&duplicate).unwrap_err();
    assert!(
        diagnostics
            .iter()
            .any(|item| item.code == Code::DuplicateWindowGroupField
                && item.path.to_string() == "transforms[0].group_by[1]"),
        "{diagnostics:?}"
    );

    let unknown = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "Jan", "region": "east", "sales": 10}}
        ]},
        "mark": "line",
        "encoding": {
            "x": {"field": "month", "scale": "point"},
            "y": {"field": "rolling", "scale": "linear"}
        },
        "transforms": [{
            "type": "window",
            "field": "sales",
            "size": 2,
            "op": "sum",
            "as": "rolling",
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
