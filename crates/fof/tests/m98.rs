//! M98 tests: the `top_n` per-partition row selection transform.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::{Code, Color, Margin, ReaderState, Spec, Style, View, build_scene_with, validate};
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

fn ids(spec: &Spec) -> Vec<String> {
    let scene =
        build_scene_with(spec, &spec.data, &ReaderState::default(), &view(), &style()).unwrap();
    scene.rows.into_iter().map(|row| row.id).collect()
}

#[test]
fn top_n_group_by_keeps_top_rows_in_original_order() {
    let spec = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "Jan", "region": "east", "sales": 10}},
            {"id": "b", "fields": {"month": "Jan", "region": "west", "sales": 100}},
            {"id": "c", "fields": {"month": "Feb", "region": "east", "sales": 30}},
            {"id": "d", "fields": {"month": "Feb", "region": "west", "sales": 300}},
            {"id": "e", "fields": {"month": "Mar", "region": "east", "sales": 20}},
            {"id": "f", "fields": {"month": "Mar", "region": "west", "sales": 200}}
        ]},
        "mark": "line",
        "encoding": {
            "x": {"field": "month", "scale": "point"},
            "y": {"field": "sales", "scale": "linear"}
        },
        "transforms": [{
            "type": "top_n",
            "field": "sales",
            "count": 2,
            "group_by": ["region"]
        }]
    }));
    assert_eq!(validate(&spec), Ok(()));
    assert_eq!(ids(&spec), vec!["c", "d", "e", "f"]);
}

#[test]
fn top_n_default_desc_asc_ties_and_series_partitions() {
    let tie = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "Jan", "sales": 5}},
            {"id": "b", "fields": {"month": "Feb", "sales": 7}},
            {"id": "c", "fields": {"month": "Mar", "sales": 7}},
            {"id": "d", "fields": {"month": "Apr", "sales": 3}}
        ]},
        "mark": "line",
        "encoding": {
            "x": {"field": "month", "scale": "point"},
            "y": {"field": "sales", "scale": "linear"}
        },
        "transforms": [{"type": "top_n", "field": "sales", "count": 2}]
    }));
    assert_eq!(validate(&tie), Ok(()));
    assert_eq!(ids(&tie), vec!["b", "c"]);
    assert_eq!(
        serde_json::to_value(&tie.transforms[0]).unwrap(),
        json!({"type": "top_n", "field": "sales", "count": 2})
    );

    let asc = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "Jan", "sales": 5}},
            {"id": "b", "fields": {"month": "Feb", "sales": 7}},
            {"id": "c", "fields": {"month": "Mar", "sales": 7}},
            {"id": "d", "fields": {"month": "Apr", "sales": 3}}
        ]},
        "mark": "line",
        "encoding": {
            "x": {"field": "month", "scale": "point"},
            "y": {"field": "sales", "scale": "linear"}
        },
        "transforms": [{
            "type": "top_n",
            "field": "sales",
            "count": 2,
            "order": "asc"
        }]
    }));
    assert_eq!(validate(&asc), Ok(()));
    assert_eq!(ids(&asc), vec!["a", "d"]);
    assert_eq!(
        serde_json::to_value(&asc.transforms[0]).unwrap(),
        json!({"type": "top_n", "field": "sales", "count": 2, "order": "asc"})
    );

    let combined = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "Jan", "region": "east", "tier": "low", "sales": 10}},
            {"id": "b", "fields": {"month": "Jan", "region": "east", "tier": "high", "sales": 100}},
            {"id": "c", "fields": {"month": "Feb", "region": "east", "tier": "low", "sales": 30}},
            {"id": "d", "fields": {"month": "Feb", "region": "east", "tier": "high", "sales": 300}},
            {"id": "e", "fields": {"month": "Feb", "region": "west", "tier": "low", "sales": 50}}
        ]},
        "mark": "line",
        "encoding": {
            "x": {"field": "month", "scale": "point"},
            "y": {"field": "sales", "scale": "linear"}
        },
        "series": {"field": "region"},
        "transforms": [{
            "type": "top_n",
            "field": "sales",
            "count": 1,
            "group_by": ["tier"]
        }]
    }));
    assert_eq!(validate(&combined), Ok(()));
    assert_eq!(ids(&combined), vec!["c", "d", "e"]);
}

#[test]
fn top_n_validation_diagnostics() {
    let base = json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"month": "Jan", "region": "east", "sales": 10}}
        ]},
        "mark": "line",
        "encoding": {
            "x": {"field": "month", "scale": "point"},
            "y": {"field": "sales", "scale": "linear"}
        }
    });
    let zero = {
        let mut spec = base.clone();
        spec["transforms"] = json!([{"type": "top_n", "field": "sales", "count": 0}]);
        parse(spec)
    };
    let diagnostics = validate(&zero).unwrap_err();
    assert!(
        diagnostics
            .iter()
            .any(|item| item.code == Code::InvalidTopNCount
                && item.path.to_string() == "transforms[0].count"),
        "{diagnostics:?}"
    );

    let unknown = {
        let mut spec = base.clone();
        spec["transforms"] = json!([{"type": "top_n", "field": "missing", "count": 1}]);
        parse(spec)
    };
    let diagnostics = validate(&unknown).unwrap_err();
    assert!(
        diagnostics
            .iter()
            .any(|item| item.code == Code::UnknownField
                && item.path.to_string() == "transforms[0].field"),
        "{diagnostics:?}"
    );

    let duplicate_group = {
        let mut spec = base;
        spec["transforms"] = json!([{
            "type": "top_n",
            "field": "sales",
            "count": 1,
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
}
