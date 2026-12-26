//! M88 tests: the `like` wildcard filter predicate.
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
            {"id": "a", "fields": {"name": "apple", "value": 1}},
            {"id": "b", "fields": {"name": "apricot", "value": 1}},
            {"id": "c", "fields": {"name": "banana", "value": 1}},
            {"id": "d", "fields": {"name": "berry", "value": 1}},
            {"id": "e", "fields": {"name": "a.bc", "value": 1}},
            {"id": "f", "fields": {"name": "[a]", "value": 1}},
            {"id": "g", "fields": {"name": 42, "value": 1}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "name", "scale": "band"},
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
fn like_predicate_matches_anchored_wildcards() {
    let prefix = parse(base_spec(json!({
        "op": "like",
        "field": "name",
        "pattern": "a*"
    })));
    assert_eq!(validate(&prefix), Ok(()));
    assert_eq!(ids(&prefix), vec!["a", "b", "e"]);

    let middle = parse(base_spec(json!({
        "op": "like",
        "field": "name",
        "pattern": "*an*"
    })));
    assert_eq!(validate(&middle), Ok(()));
    assert_eq!(ids(&middle), vec!["c"]);

    let single = parse(base_spec(json!({
        "op": "like",
        "field": "name",
        "pattern": "?erry"
    })));
    assert_eq!(validate(&single), Ok(()));
    assert_eq!(ids(&single), vec!["d"]);

    let exact = parse(base_spec(json!({
        "op": "like",
        "field": "name",
        "pattern": "banana"
    })));
    assert_eq!(validate(&exact), Ok(()));
    assert_eq!(ids(&exact), vec!["c"]);
}

#[test]
fn like_predicate_is_literal_and_rejects_non_strings() {
    let regex_meta = parse(base_spec(json!({
        "op": "like",
        "field": "name",
        "pattern": "a.b*"
    })));
    assert_eq!(validate(&regex_meta), Ok(()));
    assert_eq!(ids(&regex_meta), vec!["e"]);

    let bracket = parse(base_spec(json!({
        "op": "like",
        "field": "name",
        "pattern": "[a]"
    })));
    assert_eq!(validate(&bracket), Ok(()));
    assert_eq!(ids(&bracket), vec!["f"]);

    let any_string = parse(base_spec(json!({
        "op": "like",
        "field": "name",
        "pattern": "*"
    })));
    assert_eq!(validate(&any_string), Ok(()));
    assert_eq!(ids(&any_string), vec!["a", "b", "c", "d", "e", "f"]);

    let empty = parse(base_spec(json!({
        "op": "like",
        "field": "name",
        "pattern": ""
    })));
    assert_eq!(validate(&empty), Ok(()));
    assert!(ids(&empty).is_empty());
}

#[test]
fn like_predicate_roundtrip_and_unknown_field_validation() {
    let predicate: Predicate =
        serde_json::from_str(r#"{"op":"like","field":"name","pattern":"?er*"}"#).unwrap();
    assert_eq!(
        serde_json::to_value(&predicate).unwrap(),
        json!({"op": "like", "field": "name", "pattern": "?er*"})
    );

    let unknown = parse(base_spec(json!({
        "op": "like",
        "field": "missing",
        "pattern": "*"
    })));
    let diagnostics = validate(&unknown).unwrap_err();
    assert!(
        diagnostics
            .iter()
            .any(|item| item.code == Code::UnknownField
                && item.path.to_string() == "transforms[0].predicate.field"),
        "{diagnostics:?}"
    );
}
