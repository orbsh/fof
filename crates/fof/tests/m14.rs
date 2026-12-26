//! M14 tests: entering and exiting rows in row-driven transitions.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::{
    Color, Datum, Easing, Margin, ReaderState, Spec, Style, Transition, TransitionTiming, View,
    build_scene,
};
use serde_json::json;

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

fn parse(value: serde_json::Value) -> Spec {
    serde_json::from_value(value).unwrap()
}

fn spec(rows: &[(&str, &str, i64)]) -> Spec {
    let rows: Vec<serde_json::Value> = rows
        .iter()
        .map(|(id, cat, value)| {
            json!({
                "id": id,
                "fields": {"cat": cat, "value": value}
            })
        })
        .collect();
    parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": rows},
        "mark": "bar",
        "encoding": {
            "x": {"field": "cat", "scale": "band"},
            "y": {"field": "value", "scale": "linear"}
        }
    }))
}

fn transition(from: Spec, to: Spec) -> Transition {
    Transition::new(
        from,
        to,
        view(),
        style(),
        ReaderState::default(),
        TransitionTiming {
            duration_ms: 1000.0,
            easing: Easing::Linear,
        },
    )
    .unwrap()
}

fn value_of(scene: &fof::Scene, row_id: &str) -> f64 {
    scene
        .rows
        .iter()
        .find(|row| row.id == row_id)
        .and_then(|row| row.fields.get("value"))
        .and_then(Datum::as_number)
        .unwrap()
}

fn approx(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "{a} != {b}");
}

#[test]
fn entering_rows_grow_from_zero_target_values() {
    let from = spec(&[("r1", "A", 10)]);
    let to = spec(&[("r1", "A", 20), ("r2", "B", 40)]);
    let transition = transition(from, to.clone());

    let start = transition.at(0.0).unwrap();
    assert_eq!(
        start
            .rows
            .iter()
            .map(|row| row.id.as_str())
            .collect::<Vec<_>>(),
        vec!["r1", "r2"]
    );
    approx(value_of(&start, "r1"), 10.0);
    approx(value_of(&start, "r2"), 0.0);
    assert_eq!(
        start.rows[1].fields.get("cat"),
        Some(&Datum::Str("B".to_string()))
    );
    assert_eq!(start.marks.len(), 2);

    let middle = transition.at(500.0).unwrap();
    approx(value_of(&middle, "r1"), 15.0);
    approx(value_of(&middle, "r2"), 20.0);

    let end = transition.at(1000.0).unwrap();
    assert_eq!(end, build_scene(&to, &view(), &style()).unwrap());
    approx(value_of(&end, "r2"), 40.0);
}

#[test]
fn exiting_rows_shrink_to_zero_and_disappear_at_the_target() {
    let from = spec(&[("r1", "A", 10), ("r2", "B", 30)]);
    let to = spec(&[("r1", "A", 20)]);
    let transition = transition(from, to.clone());

    let start = transition.at(0.0).unwrap();
    assert_eq!(
        start
            .rows
            .iter()
            .map(|row| row.id.as_str())
            .collect::<Vec<_>>(),
        vec!["r1", "r2"]
    );
    approx(value_of(&start, "r1"), 10.0);
    approx(value_of(&start, "r2"), 30.0);

    let middle = transition.at(500.0).unwrap();
    approx(value_of(&middle, "r1"), 15.0);
    approx(value_of(&middle, "r2"), 15.0);
    assert_eq!(
        middle
            .rows
            .iter()
            .find(|row| row.id == "r2")
            .unwrap()
            .fields
            .get("cat"),
        Some(&Datum::Str("B".to_string()))
    );

    let end = transition.at(1000.0).unwrap();
    assert_eq!(end, build_scene(&to, &view(), &style()).unwrap());
    assert_eq!(
        end.rows
            .iter()
            .map(|row| row.id.as_str())
            .collect::<Vec<_>>(),
        vec!["r1"]
    );
}

#[test]
fn entering_and_exiting_rows_can_coexist_with_updated_rows() {
    let from = spec(&[("r1", "A", 10), ("r2", "B", 30)]);
    let to = spec(&[("r1", "A", 20), ("r3", "C", 40)]);
    let transition = transition(from, to.clone());

    let start = transition.at(0.0).unwrap();
    assert_eq!(
        start
            .rows
            .iter()
            .map(|row| row.id.as_str())
            .collect::<Vec<_>>(),
        vec!["r1", "r3", "r2"]
    );
    approx(value_of(&start, "r1"), 10.0);
    approx(value_of(&start, "r3"), 0.0);
    approx(value_of(&start, "r2"), 30.0);

    let middle = transition.at(500.0).unwrap();
    approx(value_of(&middle, "r1"), 15.0);
    approx(value_of(&middle, "r3"), 20.0);
    approx(value_of(&middle, "r2"), 15.0);
    assert_eq!(middle.marks.len(), 3);

    let end = transition.at(1000.0).unwrap();
    assert_eq!(end, build_scene(&to, &view(), &style()).unwrap());
    assert_eq!(
        end.rows
            .iter()
            .map(|row| row.id.as_str())
            .collect::<Vec<_>>(),
        vec!["r1", "r3"]
    );
}
