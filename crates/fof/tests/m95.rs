//! M95 tests: `ignore_case` option on the `like` wildcard predicate.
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
            {"id": "a", "fields": {"name": "Apple", "value": 1}},
            {"id": "b", "fields": {"name": "apricot", "value": 1}},
            {"id": "c", "fields": {"name": "Banana", "value": 1}},
            {"id": "d", "fields": {"name": "berry", "value": 1}},
            {"id": "e", "fields": {"name": 42, "value": 1}}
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
fn like_ignore_case_matches_mixed_case_strings() {
    let insensitive = parse(base_spec(json!({
        "op": "like",
        "field": "name",
        "pattern": "a*",
        "ignore_case": true
    })));
    assert_eq!(validate(&insensitive), Ok(()));
    assert_eq!(ids(&insensitive), vec!["a", "b"]);

    let sensitive = parse(base_spec(json!({
        "op": "like",
        "field": "name",
        "pattern": "a*"
    })));
    assert_eq!(validate(&sensitive), Ok(()));
    assert_eq!(ids(&sensitive), vec!["b"]);

    let uppercase_pattern = parse(base_spec(json!({
        "op": "like",
        "field": "name",
        "pattern": "BAN*",
        "ignore_case": true
    })));
    assert_eq!(validate(&uppercase_pattern), Ok(()));
    assert_eq!(ids(&uppercase_pattern), vec!["c"]);
}

#[test]
fn like_ignore_case_keeps_wildcards_and_non_string_exclusion() {
    let single = parse(base_spec(json!({
        "op": "like",
        "field": "name",
        "pattern": "?ERRY",
        "ignore_case": true
    })));
    assert_eq!(validate(&single), Ok(()));
    assert_eq!(ids(&single), vec!["d"]);

    let contains = parse(base_spec(json!({
        "op": "like",
        "field": "name",
        "pattern": "*an*",
        "ignore_case": true
    })));
    assert_eq!(validate(&contains), Ok(()));
    assert_eq!(ids(&contains), vec!["c"]);

    let any_string = parse(base_spec(json!({
        "op": "like",
        "field": "name",
        "pattern": "*",
        "ignore_case": true
    })));
    assert_eq!(validate(&any_string), Ok(()));
    assert_eq!(ids(&any_string), vec!["a", "b", "c", "d"]);
}

#[test]
fn like_ignore_case_serialization_and_validation() {
    let default_false = parse(base_spec(json!({
        "op": "like",
        "field": "name",
        "pattern": "a*"
    })));
    assert_eq!(
        serde_json::to_value(&default_false.transforms[0]).unwrap()["predicate"],
        json!({"op": "like", "field": "name", "pattern": "a*"})
    );
    let predicate: Predicate =
        serde_json::from_str(r#"{"op":"like","field":"name","pattern":"A*","ignore_case":true}"#)
            .unwrap();
    assert_eq!(
        serde_json::to_value(&predicate).unwrap(),
        json!({"op": "like", "field": "name", "pattern": "A*", "ignore_case": true})
    );

    let unknown = parse(base_spec(json!({
        "op": "like",
        "field": "missing",
        "pattern": "A*",
        "ignore_case": true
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
