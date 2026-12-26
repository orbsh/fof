//! M103 tests: the `quantile` aggregate and window op.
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

fn scene(value: Value) -> fof::Scene {
    let spec = parse(value);
    assert_eq!(validate(&spec), Ok(()));
    build_scene_with(
        &spec,
        &spec.data,
        &ReaderState::default(),
        &view(),
        &style(),
    )
    .unwrap()
}

fn number(scene: &fof::Scene, row: usize, field: &str) -> f64 {
    match scene.rows[row].fields.get(field) {
        Some(Datum::Number(value)) => *value,
        other => panic!("unexpected {field} {other:?}"),
    }
}

fn assert_close(left: f64, right: f64) {
    assert!((left - right).abs() < 1e-12, "{left} vs {right}");
}

#[test]
fn aggregate_quantile_interpolates_and_groups() {
    let result = scene(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a1", "fields": {"group": "A", "value": 1}},
            {"id": "a2", "fields": {"group": "A", "value": 2}},
            {"id": "a3", "fields": {"group": "A", "value": 3}},
            {"id": "a4", "fields": {"group": "A", "value": 4}},
            {"id": "a5", "fields": {"group": "A", "value": 5}},
            {"id": "b1", "fields": {"group": "B", "value": 10}},
            {"id": "b2", "fields": {"group": "B", "value": 20}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "group", "scale": "band"},
            "y": {"field": "q25", "scale": "linear"}
        },
        "transforms": [{
            "type": "aggregate",
            "group_by": ["group"],
            "ops": [
                {"op": "quantile", "field": "value", "q": 0.25, "as": "q25"},
                {"op": "quantile", "field": "value", "q": 0.75, "as": "q75"}
            ]
        }]
    }));
    assert_eq!(result.rows.len(), 2);
    assert_eq!(
        result.rows[0].fields.get("group").map(Datum::label),
        Some("A".into())
    );
    assert_close(number(&result, 0, "q25"), 2.0);
    assert_close(number(&result, 0, "q75"), 4.0);
    assert_eq!(
        result.rows[1].fields.get("group").map(Datum::label),
        Some("B".into())
    );
    assert_close(number(&result, 1, "q25"), 12.5);
    assert_close(number(&result, 1, "q75"), 17.5);
}

#[test]
fn window_quantile_uses_trailing_window_and_serializes_q() {
    let result = scene(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "r1", "fields": {"step": "1", "value": 1}},
            {"id": "r2", "fields": {"step": "2", "value": 2}},
            {"id": "r3", "fields": {"step": "3", "value": 3}},
            {"id": "r4", "fields": {"step": "4", "value": 4}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "step", "scale": "band"},
            "y": {"field": "median", "scale": "linear"}
        },
        "transforms": [{
            "type": "window",
            "field": "value",
            "size": 3,
            "op": "quantile",
            "q": 0.5,
            "as": "median"
        }]
    }));
    assert_eq!(
        result
            .rows
            .iter()
            .map(|row| match row.fields.get("median") {
                Some(Datum::Number(value)) => *value,
                other => panic!("unexpected median {other:?}"),
            })
            .collect::<Vec<_>>(),
        vec![1.0, 1.5, 2.0, 3.0]
    );

    let encoded = serde_json::to_value(parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [{"id": "r1", "fields": {"step": "1", "value": 1}}]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "step", "scale": "band"},
            "y": {"field": "value", "scale": "linear"}
        },
        "transforms": [{
            "type": "window",
            "field": "value",
            "size": 3,
            "op": "quantile",
            "q": 0.9,
            "as": "high"
        }]
    })))
    .unwrap();
    assert_eq!(encoded["transforms"][0]["q"], 0.9);
    let plain = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [{"id": "r1", "fields": {"step": "1", "value": 1}}]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "step", "scale": "band"},
            "y": {"field": "value", "scale": "linear"}
        },
        "transforms": [{
            "type": "aggregate",
            "group_by": ["step"],
            "ops": [{"op": "median", "field": "value", "as": "median"}]
        }]
    }));
    let plain_json = serde_json::to_value(&plain).unwrap();
    assert!(plain_json["transforms"][0]["ops"][0].get("q").is_none());
}

#[test]
fn quantile_q_validation_diagnostics() {
    let base = json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "r1", "fields": {"group": "A", "step": "1", "value": 1}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "group", "scale": "band"},
            "y": {"field": "value", "scale": "linear"}
        }
    });
    let invalid = {
        let mut spec = base.clone();
        spec["transforms"] = json!([{
            "type": "aggregate",
            "group_by": ["group"],
            "ops": [{"op": "quantile", "field": "value", "q": 1.5, "as": "q"}]
        }]);
        parse(spec)
    };
    let diagnostics = validate(&invalid).unwrap_err();
    assert!(
        diagnostics
            .iter()
            .any(|item| item.code == Code::InvalidQuantileQ
                && item.path.to_string() == "transforms[0].ops[0].q"),
        "{diagnostics:?}"
    );

    let unexpected = {
        let mut spec = base.clone();
        spec["transforms"] = json!([{
            "type": "aggregate",
            "group_by": ["group"],
            "ops": [{"op": "sum", "field": "value", "q": 0.5, "as": "total"}]
        }]);
        parse(spec)
    };
    let diagnostics = validate(&unexpected).unwrap_err();
    assert!(
        diagnostics
            .iter()
            .any(|item| item.code == Code::UnexpectedQuantileQ
                && item.path.to_string() == "transforms[0].ops[0].q"),
        "{diagnostics:?}"
    );

    let bad_window = {
        let mut spec = base;
        spec["transforms"] = json!([{
            "type": "window",
            "field": "value",
            "size": 2,
            "op": "quantile",
            "q": -0.1,
            "as": "w"
        }]);
        parse(spec)
    };
    let diagnostics = validate(&bad_window).unwrap_err();
    assert!(
        diagnostics
            .iter()
            .any(|item| item.code == Code::InvalidQuantileQ
                && item.path.to_string() == "transforms[0].q"),
        "{diagnostics:?}"
    );
}
