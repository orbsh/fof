//! M90 tests: the `between` numeric range filter predicate.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::{
    Code, Color, Margin, Predicate, ReaderState, Spec, Style, View, build_scene_with, validate,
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

fn base_spec(predicate: Value) -> Value {
    json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "Jan", "sales": 5, "value": 1}},
            {"id": "b", "fields": {"month": "Feb", "sales": 10, "value": 1}},
            {"id": "c", "fields": {"month": "Mar", "sales": 20, "value": 1}},
            {"id": "d", "fields": {"month": "Apr", "sales": 30, "value": 1}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "value", "scale": "linear"}
        },
        "transforms": [{"type": "filter", "predicate": predicate}]
    })
}

fn ids(spec: &Spec) -> Vec<String> {
    let scene =
        build_scene_with(spec, &spec.data, &ReaderState::default(), &view(), &style()).unwrap();
    scene.rows.into_iter().map(|row| row.id).collect()
}

#[test]
fn between_predicate_matches_inclusive_range() {
    let spec = parse(base_spec(json!({
        "op": "between",
        "field": "sales",
        "low": 10,
        "high": 20
    })));
    assert_eq!(validate(&spec), Ok(()));
    assert_eq!(ids(&spec), vec!["b", "c"]);

    let all = parse(base_spec(json!({
        "op": "between",
        "field": "sales",
        "low": 5,
        "high": 30
    })));
    assert_eq!(validate(&all), Ok(()));
    assert_eq!(ids(&all), vec!["a", "b", "c", "d"]);

    let exact = parse(base_spec(json!({
        "op": "between",
        "field": "sales",
        "low": 20,
        "high": 20
    })));
    assert_eq!(validate(&exact), Ok(()));
    assert_eq!(ids(&exact), vec!["c"]);

    let empty = parse(base_spec(json!({
        "op": "between",
        "field": "sales",
        "low": 100,
        "high": 200
    })));
    assert_eq!(validate(&empty), Ok(()));
    assert!(ids(&empty).is_empty());
}

#[test]
fn between_predicate_roundtrip_and_boolean_composition() {
    let predicate: Predicate =
        serde_json::from_str(r#"{"op":"between","field":"sales","low":10.5,"high":20}"#).unwrap();
    assert_eq!(
        serde_json::to_value(&predicate).unwrap(),
        json!({"op": "between", "field": "sales", "low": 10.5, "high": 20.0})
    );

    let combined = parse(base_spec(json!({
        "op": "and",
        "clauses": [
            {"op": "between", "field": "sales", "low": 10, "high": 30},
            {"op": "not", "clause": {"op": "compare", "field": "sales", "cmp": "eq", "value": 20}}
        ]
    })));
    assert_eq!(validate(&combined), Ok(()));
    assert_eq!(ids(&combined), vec!["b", "d"]);
}

#[test]
fn between_predicate_validation_diagnostics() {
    let reversed = parse(base_spec(json!({
        "op": "between",
        "field": "sales",
        "low": 20,
        "high": 10
    })));
    let diagnostics = validate(&reversed).unwrap_err();
    assert!(
        diagnostics
            .iter()
            .any(|item| item.code == Code::InvalidBetweenRange
                && item.path.to_string() == "transforms[0].predicate"),
        "{diagnostics:?}"
    );

    let text_field = parse(base_spec(json!({
        "op": "between",
        "field": "month",
        "low": 1,
        "high": 2
    })));
    let diagnostics = validate(&text_field).unwrap_err();
    assert!(
        diagnostics
            .iter()
            .any(|item| item.code == Code::BetweenRequiresNumeric
                && item.path.to_string() == "transforms[0].predicate.field"),
        "{diagnostics:?}"
    );

    let missing = parse(base_spec(json!({
        "op": "between",
        "field": "missing",
        "low": 1,
        "high": 2
    })));
    let diagnostics = validate(&missing).unwrap_err();
    assert!(
        diagnostics
            .iter()
            .any(|item| item.code == Code::UnknownField
                && item.path.to_string() == "transforms[0].predicate.field"),
        "{diagnostics:?}"
    );
}
