//! M32 tests: tooltip declaration validation and layout.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::{
    Color, Interaction, Margin, Style, Tooltip, TooltipEntry, TooltipSide, View, build_scene,
    tooltip_layout, validate,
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

fn tooltip_spec(interaction: serde_json::Value) -> fof::Spec {
    serde_json::from_value(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "r1", "fields": {"month": "Jan", "sales": 12}},
            {"id": "r2", "fields": {"month": "Feb", "sales": 18}}
        ]},
        "interaction": interaction,
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "sales", "scale": "linear"}
        }
    }))
    .unwrap()
}

fn approx(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "expected {b}, got {a}");
}

#[test]
fn declared_tooltip_lays_out_entries_and_placement() {
    let spec = tooltip_spec(json!({
        "hover": true,
        "tooltip": {"title": "month", "fields": ["month", "sales"]}
    }));
    validate(&spec).unwrap();
    let scene = build_scene(&spec, &view(), &style()).unwrap();
    let layout = tooltip_layout(&scene, &style(), "r1", (100.0, 80.0)).unwrap();
    assert_eq!(
        layout.title,
        Some(TooltipEntry {
            field: "month".to_string(),
            value: "Jan".to_string()
        })
    );
    assert_eq!(
        layout.entries,
        vec![
            TooltipEntry {
                field: "month".to_string(),
                value: "Jan".to_string()
            },
            TooltipEntry {
                field: "sales".to_string(),
                value: "12".to_string()
            }
        ]
    );
    // Longest entry is "month: Jan" (10 chars): 10 * 0.6 * 12 + 16 = 88.
    // Three lines (title + 2 entries): 3 * 1.4 * 12 + 16 = 66.4.
    approx(layout.width, 88.0);
    approx(layout.height, 66.4);
    approx(layout.x, 112.0);
    approx(layout.y, 92.0);
    assert_eq!(layout.side, TooltipSide::Right);
    assert_eq!(layout.anchor, (100.0, 80.0));
}

#[test]
fn tooltip_flips_left_above_and_clamps_to_scene() {
    let spec = tooltip_spec(json!({
        "tooltip": {"fields": ["month", "sales"]}
    }));
    let scene = build_scene(&spec, &view(), &style()).unwrap();
    let layout = tooltip_layout(&scene, &style(), "r2", (380.0, 280.0)).unwrap();
    assert_eq!(layout.side, TooltipSide::Left);
    approx(layout.x, 380.0 - 12.0 - layout.width);
    approx(layout.y, 280.0 - 12.0 - layout.height);
    assert!(layout.x >= 0.0 && layout.x + layout.width <= scene.width);
    assert!(layout.y >= 0.0 && layout.y + layout.height <= scene.height);

    let mut tiny = scene.clone();
    tiny.width = 20.0;
    tiny.height = 20.0;
    let clamped = tooltip_layout(&tiny, &style(), "r1", (10.0, 10.0)).unwrap();
    approx(clamped.x, 0.0);
    approx(clamped.y, 0.0);
}

#[test]
fn tooltip_layout_requires_declaration_and_visible_row() {
    let undeclared = tooltip_spec(json!({"hover": true}));
    let scene = build_scene(&undeclared, &view(), &style()).unwrap();
    assert!(tooltip_layout(&scene, &style(), "r1", (10.0, 10.0)).is_none());

    let declared = tooltip_spec(json!({"tooltip": {"fields": ["sales"]}}));
    let scene = build_scene(&declared, &view(), &style()).unwrap();
    assert!(tooltip_layout(&scene, &style(), "missing", (10.0, 10.0)).is_none());
}

#[test]
fn tooltip_validation_reports_empty_and_unknown_fields() {
    let empty = tooltip_spec(json!({"tooltip": {}}));
    let errors = validate(&empty).unwrap_err();
    assert!(errors.as_slice().iter().any(|diagnostic| {
        diagnostic.path.to_string() == "interaction.tooltip"
            && diagnostic.code == fof::Code::EmptyTooltipFields
    }));

    let unknown =
        tooltip_spec(json!({"tooltip": {"title": "nope", "fields": ["sales", "missing"]}}));
    let errors = validate(&unknown).unwrap_err();
    assert!(errors.as_slice().iter().any(|diagnostic| {
        diagnostic.path.to_string() == "interaction.tooltip.title"
            && diagnostic.code == fof::Code::UnknownField
    }));
    assert!(errors.as_slice().iter().any(|diagnostic| {
        diagnostic.path.to_string() == "interaction.tooltip.fields[1]"
            && diagnostic.code == fof::Code::UnknownField
    }));
}

#[test]
fn tooltip_declaration_round_trips_through_spec_json() {
    let spec = tooltip_spec(json!({
        "hover": true,
        "tooltip": {"title": "month", "fields": ["sales"]}
    }));
    assert_eq!(
        spec.interaction,
        Interaction {
            hover: true,
            tooltip: Some(Tooltip {
                fields: vec!["sales".to_string()],
                title: Some("month".to_string()),
            }),
            ..Interaction::default()
        }
    );
    let text = serde_json::to_string(&spec).unwrap();
    assert!(text.contains("\"tooltip\""));
    let parsed: fof::Spec = serde_json::from_str(&text).unwrap();
    assert_eq!(parsed, spec);
}
