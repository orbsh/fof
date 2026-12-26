//! M27 tests: scene morph transition wrapper for different non-data specs.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::{
    Color, Easing, Margin, MorphTransition, ReaderState, SceneError, Spec, Style, TransitionTiming,
    View, build_scene,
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

fn spec(mark: &str) -> Spec {
    serde_json::from_value(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a", "fields": {"cat": "A", "value": 0}},
            {"id": "b", "fields": {"cat": "B", "value": 20}}
        ]},
        "mark": mark,
        "encoding": {
            "x": {"field": "cat", "scale": "band"},
            "y": {"field": "value", "scale": "linear"}
        }
    }))
    .unwrap()
}

fn timing(duration_ms: f64, easing: Easing) -> TransitionTiming {
    TransitionTiming {
        duration_ms,
        easing,
    }
}

fn morph(from: &Spec, to: &Spec) -> MorphTransition {
    MorphTransition::new(
        from.clone(),
        to.clone(),
        view(),
        style(),
        ReaderState::default(),
        timing(1000.0, Easing::Linear),
    )
    .unwrap()
}

#[test]
fn morph_transition_interpolates_bar_to_point_scenes() {
    let bar = spec("bar");
    let point = spec("point");
    let transition = morph(&bar, &point);
    let from_scene = build_scene(&bar, &view(), &style()).unwrap();
    let to_scene = build_scene(&point, &view(), &style()).unwrap();

    assert_eq!(transition.at(0.0).unwrap(), from_scene);
    assert_eq!(transition.at(1000.0).unwrap(), to_scene);
    assert_eq!(
        transition.at(500.0).unwrap(),
        from_scene.morph(&to_scene, 0.5).unwrap()
    );
    assert_eq!(
        transition.at(-5.0).unwrap(),
        from_scene,
        "negative elapsed clamps to the start"
    );
    assert_eq!(
        transition.at(5000.0).unwrap(),
        to_scene,
        "past the duration clamps to the target"
    );
}

#[test]
fn morph_transition_uses_easing_and_zero_duration_target() {
    let bar = spec("bar");
    let point = spec("point");
    let to_scene = build_scene(&point, &view(), &style()).unwrap();
    let from_scene = build_scene(&bar, &view(), &style()).unwrap();
    let eased = MorphTransition::new(
        bar.clone(),
        point.clone(),
        view(),
        style(),
        ReaderState::default(),
        timing(1000.0, Easing::EaseOutCubic),
    )
    .unwrap();
    let expected = from_scene
        .morph(&to_scene, Easing::EaseOutCubic.apply(0.25))
        .unwrap();
    assert_eq!(eased.at(250.0).unwrap(), expected);

    let immediate = MorphTransition::new(
        bar,
        point,
        view(),
        style(),
        ReaderState::default(),
        timing(0.0, Easing::Linear),
    )
    .unwrap();
    assert_eq!(immediate.at(0.0).unwrap(), to_scene);
    assert_eq!(immediate.at(999.0).unwrap(), to_scene);
}

#[test]
fn morph_transition_reports_elapsed_and_timing_errors() {
    let transition = morph(&spec("bar"), &spec("point"));
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let err = transition.at(bad).unwrap_err();
        assert!(
            matches!(err, SceneError::Render { ref path, .. } if path.to_string() == "transition.elapsed_ms")
        );
    }
    for bad in [-1.0, f64::NAN, f64::INFINITY] {
        let err = MorphTransition::new(
            spec("bar"),
            spec("point"),
            view(),
            style(),
            ReaderState::default(),
            timing(bad, Easing::Linear),
        )
        .unwrap_err();
        assert!(
            matches!(err, SceneError::Render { ref path, .. } if path.to_string() == "transition.duration_ms")
        );
    }
}

#[test]
fn morph_transition_rejects_incompatible_endpoint_scenes() {
    let err = MorphTransition::new(
        spec("bar"),
        spec("line"),
        view(),
        style(),
        ReaderState::default(),
        timing(1000.0, Easing::Linear),
    )
    .unwrap_err();
    assert!(
        matches!(err, SceneError::Render { ref path, .. } if path.to_string() == "morph.marks")
    );
}
