//! M3 tests: data deltas, reader state, canonical build from (spec, data, state), controls.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::{
    Code, Color, DataDelta, Geometry, Margin, Mark, ReaderState, SceneError, SeriesOverride, Spec,
    StackMode, Style, View, build_scene, build_scene_with,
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

fn parse(text: &str) -> Spec {
    serde_json::from_str(text).unwrap()
}

fn approx(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "{a} != {b}");
}

fn rect(geometry: &Geometry) -> (f64, f64, f64, f64) {
    match geometry {
        Geometry::Rect {
            x,
            y,
            width,
            height,
        } => (*x, *y, *width, *height),
        other => panic!("not a rect: {other:?}"),
    }
}

#[test]
fn data_delta_appends_updates_and_removes_by_id() {
    let mut spec = parse(include_str!("../../../examples/bar.json"));
    let delta: DataDelta = serde_json::from_value(json!({
        "append": [{"id": "r3", "fields": {"month": "Mar", "sales": 20}}],
        "update": [{"id": "r2", "fields": {"month": "Feb", "sales": 30}}],
        "remove": ["r1"]
    }))
    .unwrap();
    spec.data.apply_delta(&delta).unwrap();
    let ids: Vec<&str> = spec.data.rows.iter().map(|row| row.id.as_str()).collect();
    assert_eq!(ids, ["r2", "r3"]);
    let r2 = serde_json::to_value(&spec.data.rows[0]).unwrap();
    assert_eq!(r2["fields"]["sales"], 30);

    // Atomicity and diagnostics: unknown update/remove ids and append collisions.
    let before = spec.data.clone();
    let bad: DataDelta = serde_json::from_value(json!({
        "append": [
            {"id": "r2", "fields": {"month": "X", "sales": 1}},
            {"id": "r2", "fields": {"month": "Y", "sales": 2}}
        ],
        "update": [{"id": "nope", "fields": {"month": "Z", "sales": 3}}],
        "remove": ["missing"]
    }))
    .unwrap();
    let errors = spec.data.apply_delta(&bad).unwrap_err();
    assert_eq!(
        spec.data, before,
        "a failing delta leaves the table unchanged"
    );
    let all: Vec<String> = errors
        .iter()
        .map(|d| format!("{}:{}", d.path, d.code))
        .collect();
    assert!(
        all.contains(&"delta.append[0].id:duplicate_row_id".to_string()),
        "{all:?}"
    );
    assert!(
        all.contains(&"delta.append[1].id:duplicate_row_id".to_string()),
        "{all:?}"
    );
    assert!(
        all.contains(&"delta.update[0].id:unknown_row_id".to_string()),
        "{all:?}"
    );
    assert!(
        all.contains(&"delta.remove[0]:unknown_row_id".to_string()),
        "{all:?}"
    );

    // Section conflicts and row field validation.
    let bad: DataDelta = serde_json::from_value(json!({
        "append": [{"id": "new", "fields": ["not", "a", "map"]}],
        "remove": ["new"]
    }))
    .unwrap();
    let errors = spec.data.apply_delta(&bad).unwrap_err();
    let codes: Vec<Code> = errors.iter().map(|d| d.code).collect();
    assert!(codes.contains(&Code::ConflictingDeltaRow), "{codes:?}");
    assert!(codes.contains(&Code::RowFieldsNotMap), "{codes:?}");
}

#[test]
fn build_with_data_uses_the_supplied_table() {
    let spec = parse(include_str!("../../../examples/bar.json"));
    let mut data = spec.data.clone();
    data.apply_delta(
        &serde_json::from_value(json!({
            "update": [{"id": "r2", "fields": {"month": "Feb", "sales": 36}}]
        }))
        .unwrap(),
    )
    .unwrap();
    let scene = build_scene_with(&spec, &data, &ReaderState::default(), &view(), &style()).unwrap();
    // y domain 0..36 because bar includes zero; second bar now fills the plot height.
    let y_scale = scene
        .scales
        .iter()
        .find(|scale| scale.channel == "y")
        .unwrap();
    assert_eq!(
        y_scale.domain,
        fof::Domain::Continuous {
            min: 0.0,
            max: 36.0
        }
    );
    let (_, y, _, h) = rect(&scene.marks[1].geometry);
    approx(y, 20.0);
    approx(h, 240.0);
}

#[test]
fn mark_switch_needs_a_declared_switch_and_revalidates() {
    let base = parse(include_str!("../../../examples/bar.json"));
    let state = ReaderState {
        mark: Some(Mark::Point),
        ..ReaderState::default()
    };
    let error = build_scene_with(&base, &base.data, &state, &view(), &style()).unwrap_err();
    assert!(matches!(
        error,
        SceneError::Render { ref path, .. } if path.to_string() == "state.mark"
    ));

    let mut spec = base.clone();
    spec.presentation.marks = vec![Mark::Point, Mark::Line];
    let scene = build_scene_with(&spec, &spec.data, &state, &view(), &style()).unwrap();
    assert_eq!(scene.marks.len(), 2);
    assert_eq!(scene.marks[0].mark, Mark::Point);
    assert_eq!(scene.controls.mark, Mark::Point);
    assert_eq!(scene.controls.marks, vec![Mark::Point, Mark::Line]);

    // Switching to bar on the line example fails validation of the effective spec (bar wants band).
    let line = parse(include_str!("../../../examples/line-series.json"));
    let mut line_spec = line.clone();
    line_spec.presentation.marks = vec![Mark::Bar];
    let state = ReaderState {
        mark: Some(Mark::Bar),
        ..ReaderState::default()
    };
    assert!(matches!(
        build_scene_with(&line_spec, &line_spec.data, &state, &view(), &style()).unwrap_err(),
        SceneError::Invalid(_)
    ));
}

#[test]
fn hidden_series_are_skipped_while_legend_and_palette_stay_stable() {
    let spec = parse(include_str!("../../../examples/line-series.json"));
    let state = ReaderState {
        hidden_series: vec!["west".to_string()],
        ..ReaderState::default()
    };
    let scene = build_scene_with(&spec, &spec.data, &state, &view(), &style()).unwrap();
    assert_eq!(scene.marks.len(), 1);
    assert_eq!(scene.marks[0].series.as_deref(), Some("east"));
    assert_eq!(scene.readout.rows_out, 4);
    assert_eq!(scene.readout.rows_hidden, 2);
    assert_eq!(scene.controls.legend.len(), 2);
    let east = scene
        .controls
        .legend
        .iter()
        .find(|entry| entry.series == "east")
        .unwrap();
    let west = scene
        .controls
        .legend
        .iter()
        .find(|entry| entry.series == "west")
        .unwrap();
    assert!(!east.hidden);
    assert!(west.hidden);
    assert_eq!(east.color, Some(Color::rgb(30, 80, 200)));
    assert_eq!(west.color, Some(Color::rgb(200, 80, 30)));

    let unknown = ReaderState {
        hidden_series: vec!["north".to_string()],
        ..ReaderState::default()
    };
    let error = build_scene_with(&spec, &spec.data, &unknown, &view(), &style()).unwrap_err();
    assert!(matches!(
        error,
        SceneError::Render { ref path, .. } if path.to_string() == "state.hidden_series[0]"
    ));
}

#[test]
fn series_overrides_recolour_and_mark_override_is_refused() {
    let spec = parse(include_str!("../../../examples/line-series.json"));
    let state = ReaderState {
        overrides: vec![SeriesOverride {
            series: "east".to_string(),
            color: Some(Color::rgb(1, 2, 3)),
            mark: None,
        }],
        ..ReaderState::default()
    };
    let scene = build_scene_with(&spec, &spec.data, &state, &view(), &style()).unwrap();
    let strokes: Vec<Color> = scene
        .elements
        .iter()
        .filter_map(|element| match element {
            fof::Element::Polyline { stroke, .. } => Some(*stroke),
            _ => None,
        })
        .collect();
    assert_eq!(strokes, vec![Color::rgb(1, 2, 3), Color::rgb(200, 80, 30)]);
    let east = scene
        .controls
        .legend
        .iter()
        .find(|entry| entry.series == "east")
        .unwrap();
    assert_eq!(east.color, Some(Color::rgb(1, 2, 3)));

    let bad_mark = ReaderState {
        overrides: vec![SeriesOverride {
            series: "east".to_string(),
            color: None,
            mark: Some(Mark::Bar),
        }],
        ..ReaderState::default()
    };
    let error = build_scene_with(&spec, &spec.data, &bad_mark, &view(), &style()).unwrap_err();
    assert!(matches!(
        error,
        SceneError::Render { ref path, .. }
            if path.to_string() == "state.overrides[0].mark"
    ));

    let unknown = ReaderState {
        overrides: vec![SeriesOverride {
            series: "north".to_string(),
            color: None,
            mark: None,
        }],
        ..ReaderState::default()
    };
    let error = build_scene_with(&spec, &spec.data, &unknown, &view(), &style()).unwrap_err();
    assert!(matches!(
        error,
        SceneError::Render { ref path, .. }
            if path.to_string() == "state.overrides[0].series"
    ));
}

#[test]
fn stack_mode_is_declared_applied_and_restackable() {
    let spec_text = json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a1", "fields": {"month": "Jan", "sales": 10, "region": "east"}},
            {"id": "a2", "fields": {"month": "Jan", "sales": 14, "region": "west"}},
            {"id": "a3", "fields": {"month": "Feb", "sales": 12, "region": "east"}},
            {"id": "a4", "fields": {"month": "Feb", "sales": 16, "region": "west"}}
        ]},
        "series": {"field": "region"},
        "presentation": {"stack": ["y", "off"]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "sales", "scale": "linear"}
        }
    })
    .to_string();
    let spec = parse(&spec_text);

    let state = ReaderState {
        stack: Some(StackMode::Y),
        ..ReaderState::default()
    };
    let scene = build_scene_with(&spec, &spec.data, &state, &view(), &style()).unwrap();
    assert_eq!(scene.controls.stack_mode, StackMode::Y);
    assert_eq!(scene.controls.stack, vec![StackMode::Y, StackMode::Off]);
    // Stacked domain 0..28 (Jan: 10 + 14, Feb: 12 + 16).
    let y_scale = scene
        .scales
        .iter()
        .find(|scale| scale.channel == "y")
        .unwrap();
    assert_eq!(
        y_scale.domain,
        fof::Domain::Continuous {
            min: 0.0,
            max: 28.0
        }
    );
    // Row order: a1 (east Jan) 0..10, a2 (west Jan) 10..24, a3 (east Feb) 0..12, a4 (west Feb) 12..28.
    let heights: Vec<f64> = scene
        .marks
        .iter()
        .map(|mark| rect(&mark.geometry).3)
        .collect();
    approx(heights[0], 10.0 / 28.0 * 240.0);
    approx(heights[1], 14.0 / 28.0 * 240.0);
    approx(heights[2], 12.0 / 28.0 * 240.0);
    approx(heights[3], 16.0 / 28.0 * 240.0);
    // West Jan starts at map(10), not at the baseline.
    let (_, y_west_jan, _, _) = rect(&scene.marks[1].geometry);
    approx(y_west_jan, 260.0 - 24.0 / 28.0 * 240.0);
    let (_, y_west_feb, _, _) = rect(&scene.marks[3].geometry);
    approx(y_west_feb, 260.0 - 28.0 / 28.0 * 240.0);

    // Switching back to off via the declared presentation.
    let off = ReaderState {
        stack: Some(StackMode::Off),
        ..ReaderState::default()
    };
    let scene = build_scene_with(&spec, &spec.data, &off, &view(), &style()).unwrap();
    assert_eq!(scene.controls.stack_mode, StackMode::Off);
    let y_scale = scene
        .scales
        .iter()
        .find(|scale| scale.channel == "y")
        .unwrap();
    assert_eq!(
        y_scale.domain,
        fof::Domain::Continuous {
            min: 0.0,
            max: 16.0
        }
    );
    assert_eq!(scene.marks.len(), 4);

    // Undeclared switch.
    let mut undeclared_spec = spec.clone();
    undeclared_spec.presentation.stack.clear();
    let undeclared = ReaderState {
        stack: Some(StackMode::Y),
        ..ReaderState::default()
    };
    assert!(matches!(
        build_scene_with(&undeclared_spec, &undeclared_spec.data, &undeclared, &view(), &style())
            .unwrap_err(),
        SceneError::Render { ref path, .. } if path.to_string() == "state.stack"
    ));

    // Hidden series are not part of the stack and keep their legend colour slot.
    let hidden = ReaderState {
        stack: Some(StackMode::Y),
        hidden_series: vec!["west".to_string()],
        ..ReaderState::default()
    };
    let scene = build_scene_with(&spec, &spec.data, &hidden, &view(), &style()).unwrap();
    assert_eq!(scene.marks.len(), 2);
    assert_eq!(scene.readout.rows_hidden, 2);
    let y_scale = scene
        .scales
        .iter()
        .find(|scale| scale.channel == "y")
        .unwrap();
    assert_eq!(
        y_scale.domain,
        fof::Domain::Continuous {
            min: 0.0,
            max: 12.0
        }
    );
}

#[test]
fn stack_mode_refusals_and_defaults_carry_paths() {
    // A stack transform on a point mark is refused at the transform's path.
    let mut point = parse(include_str!("../../../examples/bar.json"));
    point.mark = Mark::Point;
    point.transforms = vec![fof::Transform::Stack {
        axis: fof::LayoutAxis::Y,
    }];
    let error = build_scene(&point, &view(), &style()).unwrap_err();
    assert!(matches!(
        error,
        SceneError::Render { ref path, .. } if path.to_string() == "transforms[0]"
    ));

    // A stack transform on a bar is the default stack mode and works without reader state.
    let mut bar = parse(include_str!("../../../examples/bar.json"));
    bar.transforms = vec![fof::Transform::Stack {
        axis: fof::LayoutAxis::Y,
    }];
    let scene = build_scene(&bar, &view(), &style()).unwrap();
    assert_eq!(scene.controls.stack_mode, StackMode::Y);
    assert_eq!(scene.marks.len(), 2);
}

#[test]
fn controls_export_current_choices_and_empty_presentation_offers_nothing() {
    let spec = parse(include_str!("../../../examples/bar.json"));
    let scene = build_scene(&spec, &view(), &style()).unwrap();
    assert!(scene.controls.coordinates.is_empty());
    assert!(scene.controls.marks.is_empty());
    assert!(scene.controls.stack.is_empty());
    assert_eq!(scene.controls.stack_mode, StackMode::Off);
    assert!(scene.controls.legend.is_empty());
    assert_eq!(scene.readout.rows_hidden, 0);
}

#[test]
fn reader_state_and_presentation_round_trip_json() {
    let state = ReaderState {
        coordinate: Some(fof::Coordinate::Cartesian),
        mark: Some(Mark::Point),
        stack: Some(StackMode::Off),
        selection: vec!["a1".to_string()],
        hover: Some("a2".to_string()),
        focus: None,
        brush: Some(fof::Brush {
            axis: fof::LayoutAxis::Y,
            min: 1.0,
            max: 2.0,
        }),
        hidden_series: vec!["west".to_string()],
        overrides: vec![SeriesOverride {
            series: "east".to_string(),
            color: Some(Color::rgba(1, 2, 3, 200)),
            mark: None,
        }],
    };
    let value = serde_json::to_value(&state).unwrap();
    let back: ReaderState = serde_json::from_value(value.clone()).unwrap();
    assert_eq!(back, state);
    assert_eq!(value["stack"], "off");
    assert_eq!(value["overrides"][0]["color"]["r"], 1);

    let mut spec = parse(include_str!("../../../examples/line-series.json"));
    spec.presentation.marks = vec![Mark::Point];
    spec.presentation.stack = vec![StackMode::Off];
    let text = serde_json::to_string(&spec).unwrap();
    let back: Spec = serde_json::from_str(&text).unwrap();
    assert_eq!(back.presentation.marks, vec![Mark::Point]);
    assert_eq!(back.presentation.stack, vec![StackMode::Off]);
}

#[cfg(feature = "schema")]
#[test]
fn state_schema_names_reader_state_fields() {
    let schema = fof::state_schema();
    let text = serde_json::to_string(&schema).unwrap();
    for needle in [
        "coordinate",
        "mark",
        "stack",
        "hidden_series",
        "overrides",
        "series",
        "color",
    ] {
        assert!(text.contains(needle), "state schema lacks {needle}: {text}");
    }
}
