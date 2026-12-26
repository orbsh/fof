//! M76 tests: the `reverse` data transform.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::{
    Color, Datum, Margin, ReaderState, Spec, Style, Transform, View, build_scene_with, validate,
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

fn rows_four() -> Value {
    json!([
        {"id": "a", "fields": {"month": "Jan", "sales": 10}},
        {"id": "b", "fields": {"month": "Feb", "sales": 20}},
        {"id": "c", "fields": {"month": "Mar", "sales": 30}},
        {"id": "d", "fields": {"month": "Apr", "sales": 40}}
    ])
}

#[test]
fn reverse_flips_row_order_and_preserves_identity_and_fields() {
    let spec = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": rows_four()},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "sales", "scale": "linear"}
        },
        "transforms": [{"type": "reverse"}]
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
    assert_eq!(scene.readout.rows_in, 4);
    assert_eq!(scene.readout.rows_out, 4);
    let ids: Vec<&str> = scene.rows.iter().map(|row| row.id.as_str()).collect();
    assert_eq!(ids, vec!["d", "c", "b", "a"]);
    assert_eq!(
        scene.rows[0].fields.get("sales"),
        Some(&Datum::Number(40.0))
    );
    assert_eq!(
        scene.rows[3].fields.get("sales"),
        Some(&Datum::Number(10.0))
    );
    let encoded = serde_json::to_value(&spec.transforms[0]).unwrap();
    assert_eq!(encoded, json!({"type": "reverse"}));
    let roundtrip: Transform = serde_json::from_value(json!({"type": "reverse"})).unwrap();
    assert_eq!(roundtrip, spec.transforms[0]);
    let parsed: Transform = serde_json::from_str(r#"{"type":"reverse"}"#).unwrap();
    assert_eq!(parsed, spec.transforms[0]);
}

#[test]
fn reverse_composes_with_sort_and_limit_offset() {
    let spec = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": rows_four()},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "sales", "scale": "linear"}
        },
        "transforms": [
            {"type": "sort", "keys": [{"field": "sales", "order": "asc"}]},
            {"type": "reverse"},
            {"type": "limit", "count": 2, "offset": 1}
        ]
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
    let ids: Vec<&str> = scene.rows.iter().map(|row| row.id.as_str()).collect();
    assert_eq!(ids, vec!["c", "b"]);
}

#[test]
fn reverse_twice_is_identity_and_handles_small_tables() {
    let base = json!({
        "coordinate": "cartesian",
        "data": {"rows": rows_four()},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "sales", "scale": "linear"}
        }
    });
    let once = parse({
        let mut value = base.clone();
        value["transforms"] = json!([{"type": "reverse"}]);
        value
    });
    let twice = parse({
        let mut value = base.clone();
        value["transforms"] = json!([{"type": "reverse"}, {"type": "reverse"}]);
        value
    });
    let forward = parse(base.clone());
    let forward_scene = build_scene_with(
        &forward,
        &forward.data,
        &ReaderState::default(),
        &view(),
        &style(),
    )
    .unwrap();
    let once_scene = build_scene_with(
        &once,
        &once.data,
        &ReaderState::default(),
        &view(),
        &style(),
    )
    .unwrap();
    let twice_scene = build_scene_with(
        &twice,
        &twice.data,
        &ReaderState::default(),
        &view(),
        &style(),
    )
    .unwrap();
    assert_eq!(
        twice_scene
            .rows
            .iter()
            .map(|row| row.id.as_str())
            .collect::<Vec<_>>(),
        forward_scene
            .rows
            .iter()
            .map(|row| row.id.as_str())
            .collect::<Vec<_>>()
    );
    assert_eq!(
        once_scene
            .rows
            .iter()
            .map(|row| row.id.as_str())
            .collect::<Vec<_>>(),
        vec!["d", "c", "b", "a"]
    );

    let single = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [{"id": "only", "fields": {"month": "Jan", "sales": 5}}]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "sales", "scale": "linear"}
        },
        "transforms": [{"type": "reverse"}]
    }));
    let scene = build_scene_with(
        &single,
        &single.data,
        &ReaderState::default(),
        &view(),
        &style(),
    )
    .unwrap();
    assert_eq!(scene.rows.len(), 1);
    assert_eq!(scene.rows[0].id, "only");
}
