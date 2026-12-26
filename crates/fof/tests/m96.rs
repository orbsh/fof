//! M96 tests: the `percent` group-share transform.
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

fn assert_close(left: &[f64], right: &[f64]) {
    assert_eq!(left.len(), right.len());
    for (a, b) in left.iter().zip(right) {
        assert!((a - b).abs() < 1e-9, "{left:?} vs {right:?}");
    }
}

#[test]
fn percent_group_by_share_and_serialization() {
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
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "share", "scale": "linear"}
        },
        "transforms": [{
            "type": "percent",
            "field": "sales",
            "as": "share",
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
    let third = 100.0 / 6.0;
    assert_close(
        &values(&scene, "share"),
        &[third, third, 200.0 / 6.0, 200.0 / 6.0, 50.0, 50.0],
    );
    assert_eq!(
        serde_json::to_value(&spec.transforms[0]).unwrap(),
        json!({
            "type": "percent",
            "field": "sales",
            "as": "share",
            "group_by": ["region"]
        })
    );
    let roundtrip: Transform = serde_json::from_value(json!({
        "type": "percent",
        "field": "sales",
        "as": "share"
    }))
    .unwrap();
    assert_eq!(
        serde_json::to_value(&roundtrip).unwrap(),
        json!({"type": "percent", "field": "sales", "as": "share"})
    );
}

#[test]
fn percent_zero_sum_and_in_place_whole_table() {
    let zero = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "Jan", "delta": -5}},
            {"id": "b", "fields": {"month": "Feb", "delta": 5}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "share", "scale": "linear"}
        },
        "transforms": [{"type": "percent", "field": "delta", "as": "share"}]
    }));
    assert_eq!(validate(&zero), Ok(()));
    let scene = build_scene_with(
        &zero,
        &zero.data,
        &ReaderState::default(),
        &view(),
        &style(),
    )
    .unwrap();
    assert_eq!(values(&scene, "share"), vec![0.0, 0.0]);

    let in_place = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "Jan", "sales": 1}},
            {"id": "b", "fields": {"month": "Feb", "sales": 1}},
            {"id": "c", "fields": {"month": "Mar", "sales": 2}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "sales", "scale": "linear"}
        },
        "transforms": [{"type": "percent", "field": "sales", "as": "sales"}]
    }));
    assert_eq!(validate(&in_place), Ok(()));
    let scene = build_scene_with(
        &in_place,
        &in_place.data,
        &ReaderState::default(),
        &view(),
        &style(),
    )
    .unwrap();
    assert_eq!(values(&scene, "sales"), vec![25.0, 25.0, 50.0]);
}

#[test]
fn percent_validation_diagnostics() {
    let base = json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "Jan", "region": "east", "sales": 10}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "share", "scale": "linear"}
        }
    });
    let non_numeric = {
        let mut spec = base.clone();
        spec["transforms"] = json!([{"type": "percent", "field": "region", "as": "share"}]);
        parse(spec)
    };
    let diagnostics = validate(&non_numeric).unwrap_err();
    assert!(
        diagnostics
            .iter()
            .any(|item| item.code == Code::PercentRequiresNumeric
                && item.path.to_string() == "transforms[0].field"),
        "{diagnostics:?}"
    );

    let duplicate_group = {
        let mut spec = base.clone();
        spec["transforms"] = json!([{
            "type": "percent",
            "field": "sales",
            "as": "share",
            "group_by": ["region", "region"]
        }]);
        parse(spec)
    };
    let diagnostics = validate(&duplicate_group).unwrap_err();
    assert!(
        diagnostics
            .iter()
            .any(|item| item.code == Code::DuplicateGroupByField
                && item.path.to_string() == "transforms[0].group_by[1]"),
        "{diagnostics:?}"
    );

    let empty = {
        let mut spec = base.clone();
        spec["transforms"] = json!([{"type": "percent", "field": "sales", "as": ""}]);
        parse(spec)
    };
    let diagnostics = validate(&empty).unwrap_err();
    assert!(
        diagnostics
            .iter()
            .any(|item| item.code == Code::EmptyPercentOutput
                && item.path.to_string() == "transforms[0].as"),
        "{diagnostics:?}"
    );

    let collision = {
        let mut spec = base;
        spec["transforms"] = json!([{"type": "percent", "field": "sales", "as": "month"}]);
        parse(spec)
    };
    let diagnostics = validate(&collision).unwrap_err();
    assert!(
        diagnostics
            .iter()
            .any(|item| item.code == Code::DuplicatePercentOutput
                && item.path.to_string() == "transforms[0].as"),
        "{diagnostics:?}"
    );
}
