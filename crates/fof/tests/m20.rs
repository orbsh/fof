//! M20 tests: per-field enter/exit baselines for transitions.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::{
    Color, Datum, Easing, Margin, ReaderState, Scene, SceneError, Spec, Style, Transition,
    TransitionBaselines, TransitionTiming, View,
};
use serde_json::json;
use std::collections::BTreeMap;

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
        .map(|(id, cat, value)| json!({"id": id, "fields": {"cat": cat, "value": value}}))
        .collect();
    serde_json::from_value(json!({
        "coordinate": "cartesian",
        "data": {"rows": rows},
        "mark": "bar",
        "encoding": {
            "x": {"field": "cat", "scale": "band"},
            "y": {"field": "value", "scale": "linear"}
        }
    }))
    .unwrap()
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

fn value_of(scene: &Scene, row_id: &str) -> f64 {
    scene
        .rows
        .iter()
        .find(|row| row.id == row_id)
        .and_then(|row| row.fields.get("value"))
        .and_then(Datum::as_number)
        .unwrap()
}

fn baselines(enter: &[(&str, f64)], exit: &[(&str, f64)]) -> TransitionBaselines {
    TransitionBaselines {
        enter: enter
            .iter()
            .map(|(field, value)| ((*field).to_string(), *value))
            .collect::<BTreeMap<_, _>>(),
        exit: exit
            .iter()
            .map(|(field, value)| ((*field).to_string(), *value))
            .collect::<BTreeMap<_, _>>(),
    }
}

#[test]
fn entering_rows_use_enter_baselines_and_default_to_zero() {
    let from = spec(vec![("a", "A", 10.0)]);
    let to = spec(vec![("a", "A", 10.0), ("b", "B", 30.0)]);
    let base = transition(from.clone(), to.clone());

    // Default: entering row grows from zero, so at halfway it is 15.
    let default_mid = base.at(500.0).unwrap();
    assert_eq!(value_of(&default_mid, "b"), 15.0);

    // With baseline 20 it starts at 20 and halfway is 25.
    let with_baseline = base
        .clone()
        .with_baselines(baselines(&[("value", 20.0)], &[]))
        .unwrap();
    assert_eq!(value_of(&with_baseline.at(0.0).unwrap(), "b"), 20.0);
    assert_eq!(value_of(&with_baseline.at(500.0).unwrap(), "b"), 25.0);
    assert_eq!(value_of(&with_baseline.at(1000.0).unwrap(), "b"), 30.0);
}

#[test]
fn exiting_rows_use_exit_baselines_and_disappear_at_target() {
    let from = spec(vec![("a", "A", 10.0), ("b", "B", 30.0)]);
    let to = spec(vec![("a", "A", 10.0)]);
    let base = transition(from.clone(), to.clone());

    let default_mid = base.at(500.0).unwrap();
    assert_eq!(value_of(&default_mid, "b"), 15.0);

    let with_baseline = base
        .with_baselines(baselines(&[], &[("value", 10.0)]))
        .unwrap();
    assert_eq!(value_of(&with_baseline.at(0.0).unwrap(), "b"), 30.0);
    assert_eq!(value_of(&with_baseline.at(500.0).unwrap(), "b"), 20.0);
    assert_eq!(value_of(&with_baseline.at(800.0).unwrap(), "b"), 14.0);
    let target = with_baseline.at(1000.0).unwrap();
    assert!(target.rows.iter().all(|row| row.id != "b"));
}

#[test]
fn invalid_baselines_are_refused() {
    let from = spec(vec![("a", "A", 10.0)]);
    let to = spec(vec![("a", "A", 10.0), ("b", "B", 30.0)]);
    let base = transition(from.clone(), to.clone());

    assert!(matches!(
        base.clone()
            .with_baselines(baselines(&[("value", f64::NAN)], &[]))
            .unwrap_err(),
        SceneError::Render { ref path, .. } if path.to_string() == "transition.baselines"
    ));
    assert!(matches!(
        base.clone()
            .with_baselines(baselines(&[], &[("value", f64::INFINITY)]))
            .unwrap_err(),
        SceneError::Render { ref path, .. } if path.to_string() == "transition.baselines"
    ));
    assert!(matches!(
        base.clone()
            .with_baselines(baselines(&[("missing", 1.0)], &[]))
            .unwrap_err(),
        SceneError::Render { ref path, .. } if path.to_string() == "transition.baselines"
    ));
    assert!(matches!(
        base.clone()
            .with_baselines(baselines(&[("cat", 1.0)], &[]))
            .unwrap_err(),
        SceneError::Render { ref path, .. } if path.to_string() == "transition.baselines"
    ));

    let exit_to = spec(vec![("a", "A", 10.0)]);
    let exit_base = transition(spec(vec![("a", "A", 10.0), ("b", "B", 30.0)]), exit_to);
    assert!(matches!(
        exit_base
            .with_baselines(baselines(&[], &[("missing", 1.0)]))
            .unwrap_err(),
        SceneError::Render { ref path, .. } if path.to_string() == "transition.baselines"
    ));
}

#[test]
fn baselines_without_matching_rows_only_check_finiteness() {
    let from = spec(vec![("a", "A", 10.0)]);
    let to = spec(vec![("a", "A", 20.0)]);
    let base = transition(from, to);
    assert!(
        base.clone()
            .with_baselines(baselines(&[("value", 5.0)], &[("value", 5.0)]))
            .is_ok()
    );
    assert!(matches!(
        base.with_baselines(baselines(&[("value", f64::NAN)], &[]))
            .unwrap_err(),
        SceneError::Render { ref path, .. } if path.to_string() == "transition.baselines"
    ));
}
