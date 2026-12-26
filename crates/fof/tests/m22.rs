//! M22 tests: non-numeric (time string) interpolation in transitions.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::{
    Color, Datum, Easing, Margin, ReaderState, Scene, SceneError, Spec, Style, Transition,
    TransitionTiming, View,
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

fn spec(rows: Vec<(&str, &str, f64)>) -> Spec {
    let rows: Vec<_> = rows
        .into_iter()
        .map(|(id, date, value)| json!({"id": id, "fields": {"date": date, "value": value}}))
        .collect();
    serde_json::from_value(json!({
        "coordinate": "cartesian",
        "data": {"rows": rows},
        "mark": "point",
        "encoding": {
            "x": {"field": "date", "scale": "time"},
            "y": {"field": "value", "scale": "linear"}
        }
    }))
    .unwrap()
}

fn transition(from: Spec, to: Spec) -> Result<Transition, SceneError> {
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
}

fn date_of<'a>(scene: &'a Scene, row_id: &str) -> &'a str {
    match scene
        .rows
        .iter()
        .find(|row| row.id == row_id)
        .and_then(|row| row.fields.get("date"))
    {
        Some(Datum::Str(text)) => text,
        other => panic!("expected date string, got {other:?}"),
    }
}

#[test]
fn iso_time_strings_interpolate_linearly_in_utc() {
    let from = spec(vec![("a", "2024-01-01", 1.0)]);
    let to = spec(vec![("a", "2024-01-11", 1.0)]);
    let transition = transition(from, to).unwrap();

    assert_eq!(date_of(&transition.at(0.0).unwrap(), "a"), "2024-01-01");
    assert_eq!(
        date_of(&transition.at(250.0).unwrap(), "a"),
        "2024-01-03T12:00:00.000Z"
    );
    assert_eq!(
        date_of(&transition.at(500.0).unwrap(), "a"),
        "2024-01-06T00:00:00.000Z"
    );
    assert_eq!(date_of(&transition.at(1000.0).unwrap(), "a"), "2024-01-11");
}

#[test]
fn time_strings_with_offsets_interpolate_in_utc() {
    let from = spec(vec![("a", "2024-01-01T00:00:00+08:00", 1.0)]);
    let to = spec(vec![("a", "2024-01-02T00:00:00+08:00", 1.0)]);
    let transition = transition(from, to).unwrap();
    // +08:00 midnight is 16:00 UTC the previous day; halfway is 2024-01-01T04:00Z.
    assert_eq!(
        date_of(&transition.at(500.0).unwrap(), "a"),
        "2024-01-01T04:00:00.000Z"
    );
    assert_eq!(
        date_of(&transition.at(0.0).unwrap(), "a"),
        "2024-01-01T00:00:00+08:00"
    );
    assert_eq!(
        date_of(&transition.at(1000.0).unwrap(), "a"),
        "2024-01-02T00:00:00+08:00"
    );
}

#[test]
fn non_time_non_numeric_mismatches_are_still_refused() {
    let from = spec(vec![("a", "Jan", 1.0)]);
    let to = spec(vec![("a", "Feb", 1.0)]);
    assert!(matches!(
        transition(from, to).unwrap_err(),
        SceneError::Render { ref path, .. } if path.to_string() == "transition.fields"
    ));

    let from = spec(vec![("a", "2024-01-01", 1.0)]);
    let to = spec(vec![("a", "not a date", 1.0)]);
    assert!(matches!(
        transition(from, to).unwrap_err(),
        SceneError::Render { ref path, .. } if path.to_string() == "transition.fields"
    ));

    let bool_from: Spec = serde_json::from_value(json!({
        "coordinate": "cartesian",
        "data": {"rows": [{"id": "a", "fields": {"flag": true, "value": 1}}]},
        "mark": "point",
        "encoding": {
            "x": {"field": "flag", "scale": "band"},
            "y": {"field": "value", "scale": "linear"}
        }
    }))
    .unwrap();
    let bool_to: Spec = serde_json::from_value(json!({
        "coordinate": "cartesian",
        "data": {"rows": [{"id": "a", "fields": {"flag": false, "value": 1}}]},
        "mark": "point",
        "encoding": {
            "x": {"field": "flag", "scale": "band"},
            "y": {"field": "value", "scale": "linear"}
        }
    }))
    .unwrap();
    assert!(matches!(
        transition(bool_from, bool_to).unwrap_err(),
        SceneError::Render { ref path, .. } if path.to_string() == "transition.fields"
    ));
}

#[test]
fn entering_and_exiting_rows_keep_non_numeric_values_as_before() {
    let from = spec(vec![("a", "2024-01-01", 1.0)]);
    let to = spec(vec![("a", "2024-01-11", 1.0), ("b", "2024-03-01", 2.0)]);
    let transition = transition(from, to).unwrap();
    // Entering row keeps its target date for the whole transition rather than interpolating.
    let mid = transition.at(500.0).unwrap();
    assert_eq!(date_of(&mid, "a"), "2024-01-06T00:00:00.000Z");
    assert_eq!(date_of(&mid, "b"), "2024-03-01");
}
