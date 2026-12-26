//! M19 tests: persistent/remote linkage slots through the JSON carrier.
#![cfg(feature = "json")]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::{
    CarrierError, Color, Datum, LinkSlot, Margin, Spec, Style, View, build_scene,
    link_slot_from_json, link_slot_to_json, linked_rows,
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

#[test]
fn slots_round_trip_through_the_json_carrier() {
    let slot = LinkSlot {
        fields: vec!["country".to_string(), "year".to_string()],
        tuples: vec![
            vec![Datum::Str("A".to_string()), Datum::Number(2023.0)],
            vec![Datum::Str("B".to_string()), Datum::Number(2024.0)],
        ],
    };
    let text = link_slot_to_json(&slot).unwrap();
    assert!(text.starts_with("{\"fields\":[\"country\",\"year\"],\"tuples\":"));
    assert_eq!(link_slot_from_json(&text).unwrap(), slot);

    let mixed = LinkSlot {
        fields: vec!["flag".to_string(), "note".to_string()],
        tuples: vec![
            vec![Datum::Null, Datum::Bool(true)],
            vec![Datum::Str("x".to_string()), Datum::Number(1.5)],
        ],
    };
    let text = link_slot_to_json(&mixed).unwrap();
    assert_eq!(link_slot_from_json(&text).unwrap(), mixed);

    let empty = LinkSlot {
        fields: vec!["country".to_string()],
        tuples: Vec::new(),
    };
    let text = link_slot_to_json(&empty).unwrap();
    assert_eq!(link_slot_from_json(&text).unwrap(), empty);
}

#[test]
fn malformed_or_invalid_slot_text_is_refused() {
    for bad in [
        "not json",
        "{\"fields\":[\"a\"],\"tuples\":[],\"extra\":1}",
        "{\"fields\":[\"a\"],\"tuples\":[[{}]]}",
        "{\"fields\":[\"a\"],\"tuples\":[[[1]]]}",
        "{\"fields\":[],\"tuples\":[]}",
        "{\"fields\":[\"a\",\"a\"],\"tuples\":[]}",
        "{\"fields\":[\"a\",\"b\"],\"tuples\":[[1]]}",
        "{\"fields\":[\"a\"]}",
    ] {
        assert!(
            matches!(link_slot_from_json(bad), Err(CarrierError::Decode(_))),
            "expected decode error for {bad}"
        );
    }
}

#[test]
fn invalid_slots_and_non_finite_numbers_are_refused_on_encode() {
    let bad_tuple = LinkSlot {
        fields: vec!["a".to_string(), "b".to_string()],
        tuples: vec![vec![Datum::Number(1.0)]],
    };
    assert!(matches!(
        link_slot_to_json(&bad_tuple),
        Err(CarrierError::Encode(_))
    ));
    let empty_fields = LinkSlot {
        fields: Vec::new(),
        tuples: Vec::new(),
    };
    assert!(matches!(
        link_slot_to_json(&empty_fields),
        Err(CarrierError::Encode(_))
    ));
    let non_finite = LinkSlot {
        fields: vec!["a".to_string()],
        tuples: vec![vec![Datum::Number(f64::NAN)]],
    };
    assert!(matches!(
        link_slot_to_json(&non_finite),
        Err(CarrierError::Encode(message)) if message.contains("not finite")
    ));
    let infinite = LinkSlot {
        fields: vec!["a".to_string()],
        tuples: vec![vec![Datum::Number(f64::INFINITY)]],
    };
    assert!(matches!(
        link_slot_to_json(&infinite),
        Err(CarrierError::Encode(message)) if message.contains("not finite")
    ));
}

#[test]
fn a_parsed_slot_links_a_chart() {
    let text = r#"{"fields":["country","year"],"tuples":[["A",2023],["B",2024]]}"#;
    let slot = link_slot_from_json(text).unwrap();
    assert_eq!(
        slot.tuples,
        vec![
            vec![Datum::Str("A".to_string()), Datum::Number(2023.0)],
            vec![Datum::Str("B".to_string()), Datum::Number(2024.0)],
        ]
    );
    let spec: Spec = serde_json::from_value(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "t1", "fields": {"country": "A", "year": 2024, "value": 1}},
            {"id": "t2", "fields": {"country": "A", "year": 2023, "value": 2}},
            {"id": "t3", "fields": {"country": "B", "year": 2024, "value": 3}}
        ]},
        "mark": "point",
        "encoding": {
            "x": {"field": "year", "scale": "band"},
            "y": {"field": "value", "scale": "linear"}
        }
    }))
    .unwrap();
    let scene = build_scene(&spec, &view(), &style()).unwrap();
    assert_eq!(
        linked_rows(&scene, &slot).unwrap(),
        vec!["t2".to_string(), "t3".to_string()]
    );
}
