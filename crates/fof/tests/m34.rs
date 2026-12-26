//! M34 tests: keyboard focus navigation, activation and accessible state pruning.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::{
    Color, Data, Event, Interaction, Key, Margin, ReaderState, SelectMode, Spec, Style, View,
    build_scene, build_scene_with, key_event,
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
        series_colors: vec![Color::rgb(30, 80, 200)],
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

fn interactive_spec(interaction: Interaction) -> Spec {
    let mut spec: Spec = serde_json::from_value(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "r1", "fields": {"month": "Jan", "sales": 12}},
            {"id": "r2", "fields": {"month": "Feb", "sales": 18}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "sales", "scale": "linear"}
        }
    }))
    .unwrap();
    spec.interaction = interaction;
    spec
}

fn scene_for(interaction: Interaction) -> fof::Scene {
    build_scene(&interactive_spec(interaction), &view(), &style()).unwrap()
}

#[test]
fn arrow_navigation_moves_and_clamps_focus_with_events() {
    let scene = scene_for(Interaction {
        select: Some(SelectMode::Single),
        hover: true,
        ..Interaction::default()
    });
    let (state, out) = key_event(&scene, Key::ArrowRight, false, &ReaderState::default());
    assert_eq!(state.focus.as_deref(), Some("r1"));
    assert_eq!(out.len(), 1);
    let Event::Focus { row: Some(row) } = &out[0] else {
        panic!("expected focus event");
    };
    assert_eq!(row.id, "r1");
    assert_eq!(row.fields.get("sales"), Some(&fof::Datum::Number(12.0)));

    let (state, out) = key_event(&scene, Key::ArrowDown, false, &state);
    assert_eq!(state.focus.as_deref(), Some("r2"));
    assert_eq!(out.len(), 1);

    // Clamped at the last row: nothing changes and no event is emitted.
    let (state, out) = key_event(&scene, Key::ArrowRight, false, &state);
    assert_eq!(state.focus.as_deref(), Some("r2"));
    assert!(out.is_empty());
    let (state, out) = key_event(&scene, Key::ArrowLeft, false, &state);
    assert_eq!(state.focus.as_deref(), Some("r1"));
    assert_eq!(out.len(), 1);
    let (state, out) = key_event(&scene, Key::ArrowUp, false, &state);
    assert_eq!(state.focus.as_deref(), Some("r1"));
    assert!(out.is_empty());

    let (state, out) = key_event(&scene, Key::End, false, &state);
    assert_eq!(state.focus.as_deref(), Some("r2"));
    assert_eq!(out.len(), 1);
    let (state, out) = key_event(&scene, Key::Home, false, &state);
    assert_eq!(state.focus.as_deref(), Some("r1"));
    assert_eq!(out.len(), 1);

    let (state, out) = key_event(&scene, Key::Escape, false, &state);
    assert_eq!(state.focus, None);
    assert!(matches!(&out[0], Event::Focus { row: None }));
    let (state, out) = key_event(&scene, Key::Escape, false, &state);
    assert_eq!(state.focus, None);
    assert!(out.is_empty());

    // Without focus, previous goes to the last row and next goes to the first.
    let (state, _) = key_event(&scene, Key::ArrowLeft, false, &ReaderState::default());
    assert_eq!(state.focus.as_deref(), Some("r2"));
    let (state, _) = key_event(&scene, Key::ArrowRight, false, &ReaderState::default());
    assert_eq!(state.focus.as_deref(), Some("r1"));
}

#[test]
fn enter_and_space_activate_focused_row_with_selection_modes() {
    let multi = scene_for(Interaction {
        select: Some(SelectMode::Multi),
        hover: true,
        ..Interaction::default()
    });
    let (focused, _) = key_event(&multi, Key::Home, false, &ReaderState::default());
    let (state, out) = key_event(&multi, Key::Enter, false, &focused);
    assert_eq!(state.selection, vec!["r1".to_string()]);
    let Event::Activate {
        row: Some(row),
        selection,
        extend,
    } = &out[0]
    else {
        panic!("expected activate event");
    };
    assert_eq!(row.id, "r1");
    assert_eq!(selection, &vec!["r1".to_string()]);
    assert!(!extend);

    let (focused, _) = key_event(&multi, Key::ArrowRight, false, &state);
    assert_eq!(focused.focus.as_deref(), Some("r2"));
    let (state, out) = key_event(&multi, Key::Space, true, &focused);
    assert_eq!(state.selection, vec!["r1".to_string(), "r2".to_string()]);
    let Event::Activate {
        selection, extend, ..
    } = &out[0]
    else {
        panic!("expected activate event");
    };
    assert_eq!(selection, &vec!["r1".to_string(), "r2".to_string()]);
    assert!(extend);

    // Extend on an already selected focused row toggles it off.
    let (toggled, _) = key_event(&multi, Key::Space, true, &state);
    assert_eq!(toggled.selection, vec!["r1".to_string()]);
    // Without extend, multi replaces selection with the focused row.
    let (replaced, _) = key_event(&multi, Key::Enter, false, &toggled);
    assert_eq!(replaced.selection, vec!["r2".to_string()]);

    let single = scene_for(Interaction {
        select: Some(SelectMode::Single),
        ..Interaction::default()
    });
    let (focused, _) = key_event(&single, Key::End, false, &ReaderState::default());
    let (state, _) = key_event(&single, Key::Enter, true, &focused);
    assert_eq!(state.selection, vec!["r2".to_string()]);
}

#[test]
fn keyboard_is_inert_without_offered_interaction_and_activation_without_select() {
    let hover_only = scene_for(Interaction {
        hover: true,
        ..Interaction::default()
    });
    let (focused, out) = key_event(&hover_only, Key::ArrowRight, false, &ReaderState::default());
    assert_eq!(focused.focus.as_deref(), Some("r1"));
    assert_eq!(out.len(), 1);
    let (after, out) = key_event(&hover_only, Key::Enter, false, &focused);
    assert_eq!(after, focused);
    assert!(out.is_empty());

    let inert = scene_for(Interaction::default());
    let state = ReaderState {
        focus: Some("r1".to_string()),
        ..ReaderState::default()
    };
    for key in [
        Key::ArrowRight,
        Key::ArrowLeft,
        Key::Home,
        Key::End,
        Key::Enter,
        Key::Space,
        Key::Escape,
    ] {
        let (next, out) = key_event(&inert, key, true, &state);
        assert_eq!(next, state);
        assert!(out.is_empty());
    }
}

#[test]
fn focus_is_pruned_retained_exported_and_round_trips_state_json() {
    let data = Data {
        rows: vec![
            serde_json::from_value(json!({
                "id": "r1", "fields": {"month": "Jan", "sales": 12}
            }))
            .unwrap(),
        ],
    };
    let stale = ReaderState {
        focus: Some("r2".to_string()),
        ..ReaderState::default()
    };
    assert_eq!(stale.retain_rows(&data).focus, None);

    let spec = interactive_spec(Interaction {
        hover: true,
        ..Interaction::default()
    });
    let scene = build_scene_with(&spec, &data, &stale, &view(), &style()).unwrap();
    assert_eq!(scene.controls.focus, None);
    let kept = ReaderState {
        focus: Some("r1".to_string()),
        ..ReaderState::default()
    };
    let scene = build_scene_with(&spec, &data, &kept, &view(), &style()).unwrap();
    assert_eq!(scene.controls.focus.as_deref(), Some("r1"));

    let text = serde_json::to_string(&stale).unwrap();
    assert!(text.contains("\"focus\":\"r2\""));
    let back: ReaderState = serde_json::from_str(&text).unwrap();
    assert_eq!(back, stale);
}
