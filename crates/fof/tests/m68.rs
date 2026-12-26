//! M68 tests: wrapped horizontal legend layout, elements, hit testing and toggling.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::{
    Color, Event, LegendOrientation, Margin, ReaderState, Spec, Style, View, build_scene_with,
    toggle_legend_wrapped,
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
            Color::rgb(30, 160, 80),
            Color::rgb(160, 60, 160),
        ],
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

fn series_scene() -> fof::Scene {
    let spec: Spec = serde_json::from_value(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "a1", "fields": {"month": "Jan", "sales": 10, "region": "A"}},
            {"id": "b1", "fields": {"month": "Jan", "sales": 20, "region": "B"}},
            {"id": "c1", "fields": {"month": "Jan", "sales": 15, "region": "C"}},
            {"id": "d1", "fields": {"month": "Jan", "sales": 25, "region": "D"}},
            {"id": "a2", "fields": {"month": "Feb", "sales": 12, "region": "A"}},
            {"id": "b2", "fields": {"month": "Feb", "sales": 22, "region": "B"}},
            {"id": "c2", "fields": {"month": "Feb", "sales": 18, "region": "C"}},
            {"id": "d2", "fields": {"month": "Feb", "sales": 28, "region": "D"}}
        ]},
        "mark": "line",
        "encoding": {
            "x": {"field": "month", "scale": "point"},
            "y": {"field": "sales", "scale": "linear"},
        },
        "series": {"field": "region"}
    }))
    .unwrap();
    build_scene_with(
        &spec,
        &spec.data,
        &ReaderState::default(),
        &view(),
        &style(),
    )
    .unwrap()
}

#[test]
fn wrapped_layout_starts_new_rows_and_nonpositive_width_is_single_row() {
    let scene = series_scene();
    let style = style();
    // Each single-letter entry is 12 + 6 + 7.2 = 25.2 wide with 12 spacing, so a 60px limit
    // fits one entry per row and wraps the rest.
    let items = scene.legend_layout_wrapped(&style, (10.0, 20.0), 60.0);
    assert_eq!(items.len(), 4);
    assert_eq!((items[0].x, items[0].y), (10.0, 20.0));
    assert_eq!((items[1].x, items[1].y), (10.0, 44.0));
    assert_eq!((items[2].x, items[2].y), (10.0, 68.0));
    assert_eq!((items[3].x, items[3].y), (10.0, 92.0));

    let single = scene.legend_layout_wrapped(&style, (10.0, 20.0), 0.0);
    assert_eq!(single[0].y, 20.0);
    assert!(single.iter().skip(1).all(|item| item.y == 20.0));
    assert_eq!(
        SingleRow(&single).0,
        scene.legend_layout(&style, (10.0, 20.0), LegendOrientation::Horizontal)
    );
}

struct SingleRow<'a>(&'a [fof::LegendItemLayout]);

impl PartialEq for SingleRow<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.0.len() == other.0.len()
            && self.0.iter().zip(other.0).all(|(a, b)| {
                (a.x - b.x).abs() < 1e-9
                    && (a.y - b.y).abs() < 1e-9
                    && (a.width - b.width).abs() < 1e-9
            })
    }
}

#[test]
fn wrapped_elements_and_hit_test_follow_wrapped_boxes() {
    let scene = series_scene();
    let style = style();
    let items = scene.legend_layout_wrapped(&style, (0.0, 0.0), 60.0);
    let elements = scene.legend_elements_wrapped(&style, (0.0, 0.0), 60.0);
    assert_eq!(elements.len(), 8);
    let hit = scene
        .hit_test_legend_wrapped(
            items[1].x + 2.0,
            items[1].y + 2.0,
            &style,
            (0.0, 0.0),
            60.0,
            0.0,
        )
        .unwrap();
    assert_eq!(hit.index, 1);
    assert_eq!(hit.series, "B");
    assert!(!hit.hidden);
    assert!(
        scene
            .hit_test_legend_wrapped(
                items[1].x + 2.0,
                items[1].y - 8.0,
                &style,
                (0.0, 0.0),
                60.0,
                0.0
            )
            .is_none()
    );
}

#[test]
fn wrapped_toggle_hides_series_and_misses_leave_state_untouched() {
    let scene = series_scene();
    let style = style();
    let state = ReaderState::default();
    let items = scene.legend_layout_wrapped(&style, (0.0, 0.0), 60.0);
    let target = (items[2].x + 2.0, items[2].y + 2.0);
    let (next, event) =
        toggle_legend_wrapped(&scene, &style, (0.0, 0.0), 60.0, 0.0, target, &state);
    assert_eq!(next.hidden_series, vec!["C".to_string()]);
    assert_eq!(
        event,
        Some(Event::LegendToggle {
            series: "C".to_string(),
            hidden: true,
            hidden_series: vec!["C".to_string()],
        })
    );
    let (again, second) =
        toggle_legend_wrapped(&scene, &style, (0.0, 0.0), 60.0, 0.0, target, &state);
    assert_eq!(again, next);
    assert_eq!(second, event);

    let (missed_state, missed_event) = toggle_legend_wrapped(
        &scene,
        &style,
        (0.0, 0.0),
        60.0,
        0.0,
        (200.0, 200.0),
        &state,
    );
    assert_eq!(missed_state, state);
    assert_eq!(missed_event, None);
}
