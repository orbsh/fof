//! M4 tests: hit testing, selection/hover/brush events, state in/out, interaction declarations.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::{
    Brush, Color, ColorScheme, Datum, Event, EventRow, Geometry, HIT_TOLERANCE, HighlightKind,
    Interaction, LayoutAxis, Margin, Mark, PointerEvent, ReaderState, SceneError, SelectMode, Spec,
    StackMode, Style, View, build_scene, build_scene_with, events, validate,
};
use serde_json::json;

fn style() -> Style {
    Style {
        color_scheme: fof::ColorScheme::morandi(),
        font_family: "Test Sans".to_string(),
        font_size: 12.0,
        text_color: Color::rgb(20, 20, 20),
        axis_color: Color::rgb(100, 100, 100),
        axis_width: 1.0,
        tick_length: 4.0,
        label_gap: 5.0,
        stroke_width: 2.0,
        point_radius: 4.0,
        size_range: (3.0, 9.0),
        grid_color: None,
        grid_width: 1.0,
        donut_hole: 0.0,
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
    assert!((a - b).abs() < 1e-6, "{a} != {b}");
}

fn row_ids(rows: &[EventRow]) -> Vec<&str> {
    rows.iter().map(|row| row.id.as_str()).collect()
}

#[test]
fn hit_test_resolves_bar_and_point_rows_with_explicit_tolerance() {
    let bar = parse(include_str!("../../../examples/bar.json"));
    let scene = build_scene(&bar, &view(), &style()).unwrap();
    let hit = scene.hit_test(100.0, 150.0, 0.0).unwrap();
    assert_eq!(hit.row, "r1");
    assert_eq!(hit.mark, 0);
    assert_eq!(hit.series, None);
    assert_eq!(scene.marks[hit.mark].rows, vec!["r1".to_string()]);
    assert_eq!(scene.hit_test(300.0, 150.0, 0.0).unwrap().row, "r2");
    assert!(scene.hit_test(10.0, 10.0, 0.0).is_none());
    // 3.25 px left of the Jan band: misses strictly, hits with tolerance 4.
    assert!(scene.hit_test(55.0, 150.0, 0.0).is_none());
    assert_eq!(scene.hit_test(55.0, 150.0, 4.0).unwrap().row, "r1");
    assert_eq!(scene.hit_test_all(100.0, 150.0, 0.0).len(), 1);

    let point: Spec = serde_json::from_value(json!({
        "coordinate": "cartesian",
        "data": {"rows": [{"id": "p1", "fields": {"x": 1, "y": 10}}]},
        "mark": "point",
        "encoding": {
            "x": {"field": "x", "scale": "linear"},
            "y": {"field": "y", "scale": "linear"}
        }
    }))
    .unwrap();
    let scene = build_scene(&point, &view(), &style()).unwrap();
    // Domain expands to 0.5..1.5 -> 215; y 9.5..10.5 -> 140; radius 4.
    assert_eq!(scene.hit_test(215.0, 140.0, 0.0).unwrap().row, "p1");
    assert!(scene.hit_test(220.0, 140.0, 0.0).is_none());
    assert_eq!(scene.hit_test(220.0, 140.0, 1.0).unwrap().row, "p1");
}

#[test]
fn hit_test_resolves_line_and_area_marks_to_nearest_row() {
    let line = parse(include_str!("../../../examples/line-series.json"));
    let scene = build_scene(&line, &view(), &style()).unwrap();
    let hit = scene.hit_test(132.5, 260.0, 2.0).unwrap();
    assert_eq!(hit.row, "a1");
    assert_eq!(hit.series.as_deref(), Some("east"));
    assert_eq!(hit.mark, 0);
    // A point far from both lines misses.
    assert!(scene.hit_test(50.0, 250.0, 2.0).is_none());

    let area: Spec = serde_json::from_value(json!({
        "coordinate": "cartesian",
        "data": line.data.clone(),
        "series": {"field": "region"},
        "mark": "line",
        "line": {"fill": true},
        "encoding": {
            "x": {"field": "month", "scale": "point"},
            "y": {"field": "sales", "scale": "linear"},
            "color": {"field": "region", "scale": "band"}
        }
    }))
    .unwrap();
    let scene = build_scene(&area, &view(), &style()).unwrap();
    let hits = scene.hit_test_all(200.0, 200.0, 0.0);
    assert_eq!(hits.len(), 2);
    assert_eq!(hits[0].mark, 0);
    assert_eq!(hits[0].row, "a1");
    assert_eq!(hits[0].series.as_deref(), Some("east"));
    let hit = scene.hit_test(200.0, 200.0, 0.0).unwrap();
    assert_eq!(hit.mark, 1);
    assert_eq!(hit.row, "a2");
    assert_eq!(hit.series.as_deref(), Some("west"));
}

#[test]
fn data_pixel_mapping_round_trips_linear_channels() {
    let bar = parse(include_str!("../../../examples/bar.json"));
    let scene = build_scene(&bar, &view(), &style()).unwrap();
    // y domain 0..18, range 260..20.
    approx(scene.pixel_at_value("y", 9.0).unwrap(), 140.0);
    approx(scene.value_at_pixel("y", 140.0).unwrap(), 9.0);
    approx(scene.value_at_pixel("y", 999.0).unwrap(), 0.0);
    assert!(scene.value_at_pixel("x", 100.0).is_none());
    assert!(scene.pixel_at_value("x", 1.0).is_none());
}

#[test]
fn hover_reports_row_identity_and_needs_declaration() {
    let mut spec = parse(include_str!("../../../examples/bar.json"));
    let state = ReaderState::default();

    // No hover declared: pointer move does nothing.
    let scene = build_scene(&spec, &view(), &style()).unwrap();
    let (next, out) = events(&scene, &PointerEvent::Move { x: 100.0, y: 150.0 }, &state);
    assert_eq!(next, state);
    assert!(out.is_empty());

    spec.interaction = Interaction {
        hover: true,
        ..Interaction::default()
    };
    let scene = build_scene(&spec, &view(), &style()).unwrap();
    let (next, out) = events(&scene, &PointerEvent::Move { x: 100.0, y: 150.0 }, &state);
    assert_eq!(next.hover.as_deref(), Some("r1"));
    assert_eq!(out.len(), 1);
    let Event::Hover {
        row: Some(row),
        x,
        y,
    } = &out[0]
    else {
        panic!("expected hover event: {:?}", out[0]);
    };
    assert_eq!(row.id, "r1");
    assert_eq!(row.series, None);
    assert_eq!(
        row.fields.get("month"),
        Some(&Datum::Str("Jan".to_string()))
    );
    assert_eq!(row.fields.get("sales"), Some(&Datum::Number(12.0)));
    assert_eq!((*x, *y), (100.0, 150.0));

    let (next, out) = events(&scene, &PointerEvent::Move { x: 10.0, y: 10.0 }, &next);
    assert_eq!(next.hover, None);
    assert!(matches!(&out[0], Event::Hover { row: None, .. }));

    let (next, out) = events(
        &scene,
        &PointerEvent::Leave,
        &ReaderState {
            hover: Some("r1".to_string()),
            ..ReaderState::default()
        },
    );
    assert_eq!(next.hover, None);
    assert!(matches!(out.as_slice(), [Event::Leave]));
}

#[test]
fn click_selection_single_and_multi_modes() {
    let mut spec = parse(include_str!("../../../examples/bar.json"));
    spec.interaction = Interaction {
        select: Some(SelectMode::Single),
        ..Interaction::default()
    };
    let scene = build_scene(&spec, &view(), &style()).unwrap();
    let state = ReaderState::default();

    let (state, out) = events(
        &scene,
        &PointerEvent::Click {
            x: 100.0,
            y: 150.0,
            extend: false,
        },
        &state,
    );
    assert_eq!(state.selection, vec!["r1".to_string()]);
    let Event::Select { row, selection, .. } = &out[0] else {
        panic!("expected select event");
    };
    assert_eq!(row.as_ref().map(|row| row.id.as_str()), Some("r1"));
    assert_eq!(selection, &vec!["r1".to_string()]);

    let (state, _) = events(
        &scene,
        &PointerEvent::Click {
            x: 300.0,
            y: 150.0,
            extend: true,
        },
        &state,
    );
    assert_eq!(state.selection, vec!["r2".to_string()]);

    let (state, out) = events(
        &scene,
        &PointerEvent::Click {
            x: 10.0,
            y: 10.0,
            extend: false,
        },
        &state,
    );
    assert!(state.selection.is_empty());
    assert!(matches!(
        &out[0],
        Event::Select { row: None, selection, .. } if selection.is_empty()
    ));

    // Multi select.
    spec.interaction = Interaction {
        select: Some(SelectMode::Multi),
        ..Interaction::default()
    };
    let scene = build_scene(&spec, &view(), &style()).unwrap();
    let mut state = ReaderState::default();
    for (x, extend, expected) in [
        (100.0, false, vec!["r1"]),
        (300.0, true, vec!["r1", "r2"]),
        (100.0, true, vec!["r2"]),
        (300.0, false, vec!["r2"]),
    ] {
        let (next, _) = events(
            &scene,
            &PointerEvent::Click {
                x,
                y: 150.0,
                extend,
            },
            &state,
        );
        state = next;
        assert_eq!(state.selection, expected);
    }
    let (state, _) = events(
        &scene,
        &PointerEvent::Click {
            x: 300.0,
            y: 150.0,
            extend: true,
        },
        &state,
    );
    assert!(state.selection.is_empty());
    let (state, _) = events(
        &scene,
        &PointerEvent::Click {
            x: 10.0,
            y: 10.0,
            extend: false,
        },
        &ReaderState {
            selection: vec!["r1".to_string()],
            ..ReaderState::default()
        },
    );
    assert!(state.selection.is_empty());
}

#[test]
fn selection_and_hover_highlight_marks_and_are_pruned_to_data() {
    let spec = parse(include_str!("../../../examples/bar.json"));
    let state = ReaderState {
        selection: vec!["r1".to_string(), "ghost".to_string(), "r1".to_string()],
        hover: Some("r2".to_string()),
        ..ReaderState::default()
    };
    let scene = build_scene_with(&spec, &spec.data, &state, &view(), &style()).unwrap();
    assert_eq!(scene.controls.selection, vec!["r1".to_string()]);
    assert_eq!(scene.controls.hover.as_deref(), Some("r2"));
    assert!(scene.marks[0].selected);
    assert!(!scene.marks[0].hovered);
    assert!(!scene.marks[1].selected);
    assert!(scene.marks[1].hovered);
    let bar_fills: Vec<Option<Color>> = scene
        .elements
        .iter()
        .filter_map(|element| match element {
            fof::Element::Rect {
                fill,
                stroke_width,
                height,
                ..
            } if *stroke_width == 0.0 && *height < 300.0 => Some(*fill),
            _ => None,
        })
        .collect();
    assert_eq!(
        bar_fills,
        vec![Some(Color::rgba(255, 0, 0, 77)), Some(Color::rgba(0, 255, 0, 77))]
    );

    // Selection wins over hover on the same row.
    let both = ReaderState {
        selection: vec!["r1".to_string()],
        hover: Some("r1".to_string()),
        ..ReaderState::default()
    };
    let scene = build_scene_with(&spec, &spec.data, &both, &view(), &style()).unwrap();
    assert!(scene.marks[0].selected);
    assert!(scene.marks[0].hovered);
    let first_fill = scene.elements.iter().find_map(|element| match element {
        fof::Element::Rect {
            fill,
            stroke_width,
            height,
            ..
        } if *stroke_width == 0.0 && *height < 300.0 => *fill,
        _ => None,
    });
    assert_eq!(first_fill, Some(Color::rgba(255, 0, 0, 77)));

    // Without highlight tokens the mark keeps its series colour.
    let mut plain = style();
    plain.selection_color = None;
    plain.hover_color = None;
    let scene = build_scene_with(&spec, &spec.data, &both, &view(), &plain).unwrap();
    let first_fill = scene.elements.iter().find_map(|element| match element {
        fof::Element::Rect {
            fill,
            stroke_width,
            height,
            ..
        } if *stroke_width == 0.0 && *height < 300.0 => *fill,
        _ => None,
    });
    let scheme = ColorScheme::morandi();
    let base = scheme.category_colors(["series"]).unwrap()["series"];
    let expected = scheme.highlight(base, HighlightKind::Selected).unwrap();
    assert_eq!(
        first_fill,
        Some(Color {
            a: 77,
            ..expected
        })
    );

    // Pruning rule: ids not in the table are dropped; surviving ids stay (whole replacement too).
    assert_eq!(
        state.retain_rows(&spec.data).selection,
        vec!["r1".to_string()]
    );
    let mut data = spec.data.clone();
    data.apply_delta(&serde_json::from_value(json!({"remove": ["r1"]})).unwrap())
        .unwrap();
    let after = state.retain_rows(&data);
    assert!(after.selection.is_empty());
    assert_eq!(after.hover.as_deref(), Some("r2"));

    // Programmatic selection from state works without any pointer event.
    let programmatic = ReaderState {
        selection: vec!["r2".to_string()],
        ..ReaderState::default()
    };
    let scene = build_scene_with(&spec, &spec.data, &programmatic, &view(), &style()).unwrap();
    assert!(scene.marks[1].selected);
}

#[test]
fn brush_selects_rows_in_range_and_is_declared_on_a_linear_axis() {
    let mut line = parse(include_str!("../../../examples/line-series.json"));
    // No brush declared: drag is ignored.
    let scene = build_scene(&line, &view(), &style()).unwrap();
    let (state, out) = events(
        &scene,
        &PointerEvent::Brush {
            start: (0.0, 140.0),
            end: (0.0, 10.0),
        },
        &ReaderState::default(),
    );
    assert_eq!(state, ReaderState::default());
    assert!(out.is_empty());

    line.interaction = Interaction {
        brush: Some(LayoutAxis::Y),
        ..Interaction::default()
    };
    let scene = build_scene(&line, &view(), &style()).unwrap();
    let (state, out) = events(
        &scene,
        &PointerEvent::Brush {
            start: (0.0, 140.0),
            end: (0.0, 10.0),
        },
        &ReaderState::default(),
    );
    // y domain 10..16, range 260..20: pixel 140 -> 13.0, pixel 10 clamps to 16.
    let Event::Brush {
        axis,
        min,
        max,
        rows,
        ..
    } = &out[0]
    else {
        panic!("expected brush event");
    };
    assert_eq!(*axis, LayoutAxis::Y);
    approx(*min, 13.0);
    approx(*max, 16.0);
    assert_eq!(row_ids(rows), vec!["a2", "a4"]);
    assert_eq!(rows[0].series.as_deref(), Some("west"));
    assert_eq!(state.selection, vec!["a2".to_string(), "a4".to_string()]);
    let brush = state.brush.unwrap();
    assert_eq!(brush.axis, LayoutAxis::Y);
    approx(brush.min, *min);
    approx(brush.max, *max);

    let built = build_scene_with(&line, &line.data, &state, &view(), &style()).unwrap();
    assert_eq!(built.controls.brush, Some(brush));
    // Marks are per series: east (a1, a3) is not selected; west (a2, a4) is.
    assert!(!built.marks[0].selected);
    assert!(built.marks[1].selected);

    // Reversed drag normalizes the range.
    let (_, out) = events(
        &scene,
        &PointerEvent::Brush {
            start: (0.0, 10.0),
            end: (0.0, 140.0),
        },
        &ReaderState::default(),
    );
    let Event::Brush { min, max, .. } = &out[0] else {
        panic!("expected brush event");
    };
    assert!(*min <= *max);
}

#[test]
fn brush_state_needs_declaration_and_valid_range() {
    let mut line = parse(include_str!("../../../examples/line-series.json"));
    line.interaction = Interaction {
        brush: Some(LayoutAxis::Y),
        ..Interaction::default()
    };
    let brush = Brush {
        axis: LayoutAxis::Y,
        min: 10.0,
        max: 14.0,
    };
    let state = ReaderState {
        brush: Some(brush),
        ..ReaderState::default()
    };
    build_scene_with(&line, &line.data, &state, &view(), &style()).unwrap();

    // Axis not offered.
    let wrong_axis = ReaderState {
        brush: Some(Brush {
            axis: LayoutAxis::X,
            ..brush
        }),
        ..ReaderState::default()
    };
    assert!(matches!(
        build_scene_with(&line, &line.data, &wrong_axis, &view(), &style()).unwrap_err(),
        SceneError::Render { ref path, .. } if path.to_string() == "state.brush"
    ));

    // Undeclared brush on a spec with no brush.
    let bare = parse(include_str!("../../../examples/line-series.json"));
    assert!(matches!(
        build_scene_with(&bare, &bare.data, &state, &view(), &style()).unwrap_err(),
        SceneError::Render { ref path, .. } if path.to_string() == "state.brush"
    ));

    // Invalid range.
    let reversed = ReaderState {
        brush: Some(Brush {
            axis: LayoutAxis::Y,
            min: 14.0,
            max: 10.0,
        }),
        ..ReaderState::default()
    };
    assert!(matches!(
        build_scene_with(&line, &line.data, &reversed, &view(), &style()).unwrap_err(),
        SceneError::Render { ref path, .. } if path.to_string() == "state.brush"
    ));
}

#[test]
fn brush_axis_must_be_linear_at_validation() {
    let mut bar = parse(include_str!("../../../examples/bar.json"));
    bar.interaction = Interaction {
        brush: Some(LayoutAxis::X),
        ..Interaction::default()
    };
    let errors = validate(&bar).unwrap_err();
    let found = errors.iter().any(|diagnostic| {
        diagnostic.path.to_string() == "interaction.brush"
            && diagnostic.code == fof::Code::BrushRequiresLinear
    });
    assert!(found, "{errors:?}");
}

#[test]
fn unoffered_interaction_changes_nothing() {
    let spec = parse(include_str!("../../../examples/bar.json"));
    let scene = build_scene(&spec, &view(), &style()).unwrap();
    let state = ReaderState::default();
    for pointer in [
        PointerEvent::Click {
            x: 100.0,
            y: 150.0,
            extend: false,
        },
        PointerEvent::Brush {
            start: (0.0, 140.0),
            end: (0.0, 10.0),
        },
        PointerEvent::Leave,
    ] {
        let (next, out) = events(&scene, &pointer, &state);
        assert_eq!(next, state);
        assert!(out.is_empty());
    }
    assert_eq!(HIT_TOLERANCE, 4.0);
}

#[cfg(feature = "schema")]
#[test]
fn schemas_cover_interaction_and_reader_interaction_fields() {
    let spec_schema = serde_json::to_string(&fof::spec_schema()).unwrap();
    for needle in ["interaction", "select", "hover", "brush"] {
        assert!(spec_schema.contains(needle), "spec schema lacks {needle}");
    }
    let state_schema = serde_json::to_string(&fof::state_schema()).unwrap();
    for needle in ["selection", "hover", "brush", "axis", "min", "max"] {
        assert!(state_schema.contains(needle), "state schema lacks {needle}");
    }
}

#[test]
fn reader_state_interaction_fields_round_trip_json() {
    let state = ReaderState {
        selection: vec!["a1".to_string()],
        hover: Some("a2".to_string()),
        brush: Some(Brush {
            axis: LayoutAxis::X,
            min: 1.5,
            max: 4.5,
        }),
        ..ReaderState::default()
    };
    let value = serde_json::to_value(&state).unwrap();
    assert_eq!(value["selection"][0], "a1");
    assert_eq!(value["hover"], "a2");
    assert_eq!(value["brush"]["axis"], "x");
    let back: ReaderState = serde_json::from_value(value).unwrap();
    assert_eq!(back, state);

    let mut spec = parse(include_str!("../../../examples/line-series.json"));
    spec.interaction = Interaction {
        select: Some(SelectMode::Multi),
        hover: true,
        brush: Some(LayoutAxis::Y),
        ..Interaction::default()
    };
    let text = serde_json::to_string(&spec).unwrap();
    let back: Spec = serde_json::from_str(&text).unwrap();
    assert_eq!(back.interaction, spec.interaction);
    let _ = (
        Mark::Line,
        Geometry::Polyline { points: vec![] },
        StackMode::Off,
    );
}
