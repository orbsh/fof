//! M40 tests: legend click toggling of hidden series.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::{
    Color, Event, LegendOrientation, Margin, ReaderState, Spec, Style, View, build_scene,
    build_scene_with, toggle_legend,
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

fn spec() -> Spec {
    serde_json::from_str(include_str!("../../../examples/line-series.json")).unwrap()
}

fn legend_center(
    scene: &fof::Scene,
    style: &Style,
    origin: (f64, f64),
    index: usize,
) -> (f64, f64) {
    let item = &scene.legend_layout(style, origin, LegendOrientation::Horizontal)[index];
    (item.x + item.width / 2.0, item.y + item.height / 2.0)
}

fn scene_for(spec: &Spec, state: &ReaderState, style: &Style) -> fof::Scene {
    build_scene_with(spec, &spec.data, state, &view(), style).unwrap()
}

#[test]
fn legend_click_hides_and_restores_series_with_state_and_event() {
    let spec = spec();
    let style = style();
    let origin = (10.0, 10.0);
    let state = ReaderState::default();
    let scene = build_scene(&spec, &view(), &style).unwrap();
    let (x, y) = legend_center(&scene, &style, origin, 0);

    let (next, event) = toggle_legend(
        &scene,
        &style,
        origin,
        LegendOrientation::Horizontal,
        2.0,
        (x, y),
        &state,
    );
    assert_eq!(next.hidden_series, vec!["east"]);
    assert_eq!(
        event,
        Some(Event::LegendToggle {
            series: "east".to_string(),
            hidden: true,
            hidden_series: vec!["east".to_string()],
        })
    );
    let hidden_scene = scene_for(&spec, &next, &style);
    assert_eq!(hidden_scene.marks.len(), 1);
    assert_eq!(hidden_scene.marks[0].series.as_deref(), Some("west"));
    assert!(hidden_scene.controls.legend[0].hidden);
    assert!(!hidden_scene.controls.legend[1].hidden);

    let (restored, event) = toggle_legend(
        &hidden_scene,
        &style,
        origin,
        LegendOrientation::Horizontal,
        2.0,
        (x, y),
        &next,
    );
    assert!(restored.hidden_series.is_empty());
    assert_eq!(
        event,
        Some(Event::LegendToggle {
            series: "east".to_string(),
            hidden: false,
            hidden_series: vec![],
        })
    );
    let visible_scene = scene_for(&spec, &restored, &style);
    assert_eq!(visible_scene.marks.len(), 2);
}

#[test]
fn legend_click_misses_leave_state_and_events_unchanged() {
    let spec = spec();
    let style = style();
    let scene = build_scene(&spec, &view(), &style).unwrap();
    let state = ReaderState::default();
    let (next, event) = toggle_legend(
        &scene,
        &style,
        (10.0, 10.0),
        LegendOrientation::Horizontal,
        0.0,
        (390.0, 290.0),
        &state,
    );
    assert_eq!(next, state);
    assert!(event.is_none());

    let empty: Spec = serde_json::from_str(include_str!("../../../examples/bar.json")).unwrap();
    let empty_scene = build_scene(&empty, &view(), &style).unwrap();
    let (next, event) = toggle_legend(
        &empty_scene,
        &style,
        (10.0, 10.0),
        LegendOrientation::Horizontal,
        10.0,
        (12.0, 12.0),
        &state,
    );
    assert_eq!(next, state);
    assert!(event.is_none());
}

#[test]
fn legend_click_toggles_multiple_series_in_click_order_and_supports_vertical() {
    let spec = spec();
    let style = style();
    let origin = (20.0, 30.0);
    let state = ReaderState::default();
    let scene = build_scene(&spec, &view(), &style).unwrap();
    let items = scene.legend_layout(&style, origin, LegendOrientation::Vertical);
    let west = (
        items[1].x + items[1].width / 2.0,
        items[1].y + items[1].height / 2.0,
    );
    let east = (
        items[0].x + items[0].width / 2.0,
        items[0].y + items[0].height / 2.0,
    );

    let (first, event) = toggle_legend(
        &scene,
        &style,
        origin,
        LegendOrientation::Vertical,
        2.0,
        west,
        &state,
    );
    assert_eq!(first.hidden_series, vec!["west"]);
    assert!(matches!(
        event,
        Some(Event::LegendToggle { ref series, hidden: true, .. }) if series == "west"
    ));
    let first_scene = scene_for(&spec, &first, &style);
    let (second, event) = toggle_legend(
        &first_scene,
        &style,
        origin,
        LegendOrientation::Vertical,
        2.0,
        east,
        &first,
    );
    assert_eq!(second.hidden_series, vec!["west", "east"]);
    assert_eq!(
        event,
        Some(Event::LegendToggle {
            series: "east".to_string(),
            hidden: true,
            hidden_series: vec!["west".to_string(), "east".to_string()],
        })
    );
    let hidden_all = scene_for(&spec, &second, &style);
    assert!(hidden_all.marks.is_empty());
}

#[test]
fn legend_click_hit_test_respects_tolerance_and_cleans_duplicate_hidden_series() {
    let spec = spec();
    let style = style();
    let origin = (10.0, 10.0);
    let scene = build_scene(&spec, &view(), &style).unwrap();
    let item = scene.legend_layout(&style, origin, LegendOrientation::Horizontal)[0].clone();
    let state = ReaderState {
        hidden_series: vec!["east".to_string(), "east".to_string(), "stale".to_string()],
        ..ReaderState::default()
    };
    let (next, event) = toggle_legend(
        &scene,
        &style,
        origin,
        LegendOrientation::Horizontal,
        0.0,
        (item.x + 0.5, item.y + item.height / 2.0),
        &state,
    );
    assert!(next.hidden_series.contains(&"stale".to_string()));
    assert_eq!(
        event,
        Some(Event::LegendToggle {
            series: "east".to_string(),
            hidden: true,
            hidden_series: vec!["stale".to_string(), "east".to_string()],
        })
    );
    let outside = item.x - 5.0;
    let (unchanged, none) = toggle_legend(
        &scene,
        &style,
        origin,
        LegendOrientation::Horizontal,
        0.0,
        (outside, item.y + item.height / 2.0),
        &state,
    );
    assert_eq!(unchanged, state);
    assert!(none.is_none());
}
