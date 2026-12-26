//! M12 tests: row-driven transitions with a caller-supplied clock.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::{
    Color, Datum, Easing, Margin, ReaderState, SceneError, Spec, Style, Transition,
    TransitionTiming, View, build_scene,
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

fn spec(values: [i64; 2]) -> Spec {
    parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "r1", "fields": {"cat": "A", "value": values[0]}},
            {"id": "r2", "fields": {"cat": "B", "value": values[1]}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "cat", "scale": "band"},
            "y": {"field": "value", "scale": "linear"}
        }
    }))
}

fn transition(from: Spec, to: Spec, duration_ms: f64, easing: Easing) -> Transition {
    Transition::new(
        from,
        to,
        view(),
        style(),
        ReaderState::default(),
        TransitionTiming {
            duration_ms,
            easing,
        },
    )
    .unwrap()
}

fn value_at(scene: &fof::Scene, row_index: usize) -> f64 {
    scene.rows[row_index]
        .fields
        .get("value")
        .and_then(|datum| datum.as_number())
        .unwrap()
}

fn approx(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "{a} != {b}");
}

#[test]
fn transition_interpolates_numeric_fields_and_builds_frames() {
    let from = spec([10, 20]);
    let to = spec([30, 40]);
    let transition = transition(from.clone(), to.clone(), 1000.0, Easing::Linear);

    let start = transition.at(0.0).unwrap();
    let start_scene = build_scene(&from, &view(), &style()).unwrap();
    assert_eq!(start, start_scene);

    let middle = transition.at(500.0).unwrap();
    approx(value_at(&middle, 0), 20.0);
    approx(value_at(&middle, 1), 30.0);
    assert_eq!(middle.marks.len(), 2);
    assert_eq!(middle.coordinate, start.coordinate);

    let end = transition.at(1000.0).unwrap();
    let end_scene = build_scene(&to, &view(), &style()).unwrap();
    assert_eq!(end, end_scene);
    assert_eq!(
        end.rows[0].fields.get("cat"),
        Some(&Datum::Str("A".to_string()))
    );
}

#[test]
fn easing_and_clamping_follow_the_timing_contract() {
    for (easing, expected_at_quarter) in [
        (Easing::Linear, 25.0),
        (Easing::EaseOutCubic, 57.8125),
        (Easing::EaseInOutCubic, 6.25),
    ] {
        let transition = transition(spec([0, 0]), spec([100, 100]), 1000.0, easing);
        let quarter = transition.at(250.0).unwrap();
        approx(value_at(&quarter, 0), expected_at_quarter);
        approx(value_at(&quarter, 1), expected_at_quarter);
    }
    let transition = transition(
        spec([0, 0]),
        spec([100, 100]),
        1000.0,
        Easing::EaseInOutCubic,
    );
    let midpoint = transition.at(500.0).unwrap();
    approx(value_at(&midpoint, 0), 50.0);
    let before = transition.at(-250.0).unwrap();
    approx(value_at(&before, 0), 0.0);
    let after = transition.at(5000.0).unwrap();
    approx(value_at(&after, 0), 100.0);
    assert!(matches!(
        transition.at(f64::NAN).unwrap_err(),
        SceneError::Render { ref path, .. } if path.to_string() == "transition.elapsed_ms"
    ));
}

#[test]
fn zero_duration_disables_animation_and_returns_the_target() {
    let transition = transition(spec([10, 20]), spec([30, 40]), 0.0, Easing::Linear);
    for elapsed in [0.0, 500.0, -10.0] {
        let scene = transition.at(elapsed).unwrap();
        approx(value_at(&scene, 0), 30.0);
        approx(value_at(&scene, 1), 40.0);
    }
}

#[test]
fn transition_refuses_schema_and_timing_mismatches() {
    let base = spec([10, 20]);

    let duplicate_rows = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "r1", "fields": {"cat": "A", "value": 30}},
            {"id": "r1", "fields": {"cat": "C", "value": 40}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "cat", "scale": "band"},
            "y": {"field": "value", "scale": "linear"}
        }
    }));
    let err = Transition::new(
        base.clone(),
        duplicate_rows,
        view(),
        style(),
        ReaderState::default(),
        TransitionTiming {
            duration_ms: 1000.0,
            easing: Easing::Linear,
        },
    )
    .unwrap_err();
    assert!(
        matches!(err, SceneError::Render { ref path, .. } if path.to_string() == "transition.rows")
    );

    let changed_category = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "r1", "fields": {"cat": "Z", "value": 30}},
            {"id": "r2", "fields": {"cat": "B", "value": 40}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "cat", "scale": "band"},
            "y": {"field": "value", "scale": "linear"}
        }
    }));
    let err = Transition::new(
        base.clone(),
        changed_category,
        view(),
        style(),
        ReaderState::default(),
        TransitionTiming {
            duration_ms: 1000.0,
            easing: Easing::Linear,
        },
    )
    .unwrap_err();
    assert!(
        matches!(err, SceneError::Render { ref path, .. } if path.to_string() == "transition.fields")
    );

    let missing_field = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "r1", "fields": {"cat": "A", "value": 30, "extra": 1}},
            {"id": "r2", "fields": {"cat": "B", "value": 40}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "cat", "scale": "band"},
            "y": {"field": "value", "scale": "linear"}
        }
    }));
    let err = Transition::new(
        base.clone(),
        missing_field,
        view(),
        style(),
        ReaderState::default(),
        TransitionTiming {
            duration_ms: 1000.0,
            easing: Easing::Linear,
        },
    )
    .unwrap_err();
    assert!(
        matches!(err, SceneError::Render { ref path, .. } if path.to_string() == "transition.fields")
    );

    let mut different_spec = base.clone();
    different_spec.mark = fof::Mark::Line;
    let err = Transition::new(
        base.clone(),
        different_spec,
        view(),
        style(),
        ReaderState::default(),
        TransitionTiming {
            duration_ms: 1000.0,
            easing: Easing::Linear,
        },
    )
    .unwrap_err();
    assert!(
        matches!(err, SceneError::Render { ref path, .. } if path.to_string() == "transition.spec")
    );

    let err = Transition::new(
        base.clone(),
        spec([30, 40]),
        view(),
        style(),
        ReaderState::default(),
        TransitionTiming {
            duration_ms: -1.0,
            easing: Easing::Linear,
        },
    )
    .unwrap_err();
    assert!(
        matches!(err, SceneError::Render { ref path, .. } if path.to_string() == "transition.duration_ms")
    );
}
