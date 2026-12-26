//! M31 tests: in-progress brush preview events and live reader state.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::{
    Brush, Color, Event, Interaction, LayoutAxis, Margin, PointerEvent, ReaderState, Spec, Style,
    View, build_scene, build_scene_with, events,
};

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
        series_colors: vec![
            Color::rgb(30, 80, 200),
            Color::rgb(200, 80, 30),
            Color::rgb(40, 160, 90),
        ],
        stroke_width: 2.0,
        point_radius: 4.0,
        size_range: (3.0, 9.0),
        grid_color: None,
        grid_width: 1.0,
        donut_hole: 0.0,
        sequential_colors: None,
        background: Some(Color::rgb(255, 255, 255)),
        selection_color: Some(Color::rgb(255, 0, 0)),
        hover_color: Some(Color::rgb(0, 255, 0)),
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

fn parse(text: &str) -> Spec {
    serde_json::from_str(text).unwrap()
}

fn approx(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "expected {b}, got {a}");
}

fn row_ids(rows: &[fof::EventRow]) -> Vec<&str> {
    rows.iter().map(|row| row.id.as_str()).collect()
}

fn brushed_line() -> Spec {
    let mut line = parse(include_str!("../../../examples/line-series.json"));
    line.interaction = Interaction {
        brush: Some(LayoutAxis::Y),
        ..Interaction::default()
    };
    line
}

#[test]
fn brush_preview_updates_state_and_emits_preview_event() {
    let line = brushed_line();
    let scene = build_scene(&line, &view(), &style()).unwrap();
    let start = (0.0, 140.0);
    let end = (0.0, 10.0);
    let (state, out) = events(
        &scene,
        &PointerEvent::BrushPreview { start, end },
        &ReaderState::default(),
    );
    assert_eq!(out.len(), 1);
    let Event::BrushPreview {
        axis,
        min,
        max,
        rows,
        start: event_start,
        end: event_end,
    } = &out[0]
    else {
        panic!("expected brush_preview event");
    };
    assert_eq!(*axis, LayoutAxis::Y);
    approx(*min, 13.0);
    approx(*max, 16.0);
    assert_eq!(row_ids(rows), vec!["a2", "a4"]);
    assert_eq!(rows[0].series.as_deref(), Some("west"));
    assert_eq!(*event_start, start);
    assert_eq!(*event_end, end);
    assert_eq!(state.selection, vec!["a2".to_string(), "a4".to_string()]);
    let brush = state.brush.unwrap();
    assert_eq!(brush.axis, LayoutAxis::Y);
    approx(brush.min, *min);
    approx(brush.max, *max);

    let built = build_scene_with(&line, &line.data, &state, &view(), &style()).unwrap();
    assert_eq!(built.controls.brush, Some(brush));
    assert!(!built.marks[0].selected);
    assert!(built.marks[1].selected);

    // Releasing commits the same brush as a completed Brush event.
    let (committed_state, committed) = events(&scene, &PointerEvent::Brush { start, end }, &state);
    assert_eq!(committed_state, state);
    assert!(matches!(
        &committed[0],
        Event::Brush {
            axis: LayoutAxis::Y,
            min: m,
            max: x,
            rows,
            ..
        } if (*m - *min).abs() < 1e-6 && (*x - *max).abs() < 1e-6 && row_ids(rows) == vec!["a2", "a4"]
    ));
}

#[test]
fn brush_preview_is_ignored_without_a_declared_brush() {
    let line = parse(include_str!("../../../examples/line-series.json"));
    let scene = build_scene(&line, &view(), &style()).unwrap();
    let (state, out) = events(
        &scene,
        &PointerEvent::BrushPreview {
            start: (0.0, 140.0),
            end: (0.0, 10.0),
        },
        &ReaderState::default(),
    );
    assert_eq!(state, ReaderState::default());
    assert!(out.is_empty());
}

#[test]
fn brush_preview_sequence_normalizes_and_narrows_live_selection() {
    let line = brushed_line();
    let scene = build_scene(&line, &view(), &style()).unwrap();
    let (first_state, first_events) = events(
        &scene,
        &PointerEvent::BrushPreview {
            start: (0.0, 10.0),
            end: (0.0, 140.0),
        },
        &ReaderState::default(),
    );
    let Event::BrushPreview {
        min: first_min,
        max: first_max,
        rows: first_rows,
        ..
    } = &first_events[0]
    else {
        panic!("expected brush_preview event");
    };
    assert!(first_min <= first_max);
    assert_eq!(row_ids(first_rows), vec!["a2", "a4"]);

    let (second_state, second_events) = events(
        &scene,
        &PointerEvent::BrushPreview {
            start: (0.0, 140.0),
            end: (0.0, 110.0),
        },
        &first_state,
    );
    let Event::BrushPreview { min, max, rows, .. } = &second_events[0] else {
        panic!("expected brush_preview event");
    };
    assert!(min <= max);
    assert!(rows.len() <= 1);
    assert_eq!(
        second_state.selection,
        rows.iter().map(|row| row.id.clone()).collect::<Vec<_>>()
    );
    assert_eq!(
        second_state.brush,
        Some(Brush {
            axis: LayoutAxis::Y,
            min: *min,
            max: *max
        })
    );
}
