//! M94 tests: the `zscore` transform and shared group_by duplicate validation.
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
fn zscore_group_by_standardizes_each_group() {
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
            "y": {"field": "z", "scale": "linear"}
        },
        "transforms": [{
            "type": "zscore",
            "field": "sales",
            "as": "z",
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
    let root = (2.0_f64 / 3.0).sqrt();
    assert_close(
        &values(&scene, "z"),
        &[-1.0 / root, -1.0 / root, 0.0, 0.0, 1.0 / root, 1.0 / root],
    );
}

#[test]
fn zscore_whole_table_constant_group_and_in_place() {
    let constant = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "Jan", "sales": 5}},
            {"id": "b", "fields": {"month": "Feb", "sales": 5}},
            {"id": "c", "fields": {"month": "Mar", "sales": 5}}
        ]},
        "mark": "line",
        "encoding": {
            "x": {"field": "month", "scale": "point"},
            "y": {"field": "z", "scale": "linear"}
        },
        "transforms": [{"type": "zscore", "field": "sales", "as": "z"}]
    }));
    assert_eq!(validate(&constant), Ok(()));
    let scene = build_scene_with(
        &constant,
        &constant.data,
        &ReaderState::default(),
        &view(),
        &style(),
    )
    .unwrap();
    assert_eq!(values(&scene, "z"), vec![0.0, 0.0, 0.0]);

    let in_place = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "Jan", "sales": 1}},
            {"id": "b", "fields": {"month": "Feb", "sales": 2}},
            {"id": "c", "fields": {"month": "Mar", "sales": 3}}
        ]},
        "mark": "line",
        "encoding": {
            "x": {"field": "month", "scale": "point"},
            "y": {"field": "sales", "scale": "linear"}
        },
        "transforms": [{"type": "zscore", "field": "sales", "as": "sales"}]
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
    let root = 1.5_f64.sqrt();
    assert_close(&values(&scene, "sales"), &[-root, 0.0, root]);
    assert_eq!(
        serde_json::to_value(&in_place.transforms[0]).unwrap(),
        json!({"type": "zscore", "field": "sales", "as": "sales"})
    );
    let roundtrip: Transform = serde_json::from_value(json!({
        "type": "zscore",
        "field": "sales",
        "as": "z",
        "group_by": ["region"]
    }))
    .unwrap();
    assert_eq!(
        serde_json::to_value(&roundtrip).unwrap(),
        json!({"type": "zscore", "field": "sales", "as": "z", "group_by": ["region"]})
    );
}

#[test]
fn zscore_validation_and_shared_group_by_duplicate_diagnostics() {
    let base = json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "Jan", "region": "east", "sales": 10}}
        ]},
        "mark": "line",
        "encoding": {
            "x": {"field": "month", "scale": "point"},
            "y": {"field": "z", "scale": "linear"}
        }
    });
    let non_numeric = {
        let mut spec = base.clone();
        spec["transforms"] = json!([{"type": "zscore", "field": "region", "as": "z"}]);
        parse(spec)
    };
    let diagnostics = validate(&non_numeric).unwrap_err();
    assert!(
        diagnostics
            .iter()
            .any(|item| item.code == Code::ZScoreRequiresNumeric
                && item.path.to_string() == "transforms[0].field"),
        "{diagnostics:?}"
    );

    let duplicate_group = {
        let mut spec = base.clone();
        spec["transforms"] = json!([{
            "type": "zscore",
            "field": "sales",
            "as": "z",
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

    let normalize_duplicate = {
        let mut spec = base.clone();
        spec["transforms"] = json!([{
            "type": "normalize",
            "field": "sales",
            "as": "norm",
            "group_by": ["region", "region"]
        }]);
        parse(spec)
    };
    let diagnostics = validate(&normalize_duplicate).unwrap_err();
    assert!(
        diagnostics
            .iter()
            .any(|item| item.code == Code::DuplicateGroupByField
                && item.path.to_string() == "transforms[0].group_by[1]"),
        "{diagnostics:?}"
    );

    let rank_duplicate = {
        let mut spec = base;
        spec["transforms"] = json!([{
            "type": "rank",
            "field": "sales",
            "order": "desc",
            "as": "rank",
            "group_by": ["region", "region"]
        }]);
        parse(spec)
    };
    let diagnostics = validate(&rank_duplicate).unwrap_err();
    assert!(
        diagnostics
            .iter()
            .any(|item| item.code == Code::DuplicateGroupByField
                && item.path.to_string() == "transforms[0].group_by[1]"),
        "{diagnostics:?}"
    );

    let empty = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [{"id": "a", "fields": {"month": "Jan", "sales": 10}}]},
        "mark": "line",
        "encoding": {
            "x": {"field": "month", "scale": "point"},
            "y": {"field": "z", "scale": "linear"}
        },
        "transforms": [{"type": "zscore", "field": "sales", "as": ""}]
    }));
    let diagnostics = validate(&empty).unwrap_err();
    assert!(
        diagnostics
            .iter()
            .any(|item| item.code == Code::EmptyZScoreOutput
                && item.path.to_string() == "transforms[0].as"),
        "{diagnostics:?}"
    );

    let collision = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [{"id": "a", "fields": {"month": "Jan", "sales": 10}}]},
        "mark": "line",
        "encoding": {
            "x": {"field": "month", "scale": "point"},
            "y": {"field": "z", "scale": "linear"}
        },
        "transforms": [{"type": "zscore", "field": "sales", "as": "month"}]
    }));
    let diagnostics = validate(&collision).unwrap_err();
    assert!(
        diagnostics
            .iter()
            .any(|item| item.code == Code::DuplicateZScoreOutput
                && item.path.to_string() == "transforms[0].as"),
        "{diagnostics:?}"
    );
}
