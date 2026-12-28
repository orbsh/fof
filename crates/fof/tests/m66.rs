//! M66 tests: effective reader state serialization (wasm state_json export).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::{Brush, LayoutAxis, ReaderState};
use serde_json::json;

#[test]
fn reader_state_serializes_effective_fields_and_omits_defaults() {
    let state = ReaderState {
        coordinate: None,
        mark: None,
        stack: None,
        fill: None,
        stroke: None,
        selection: vec!["r2".to_string(), "r1".to_string()],
        hover: Some("r1".to_string()),
        focus: Some("r2".to_string()),
        brush: Some(Brush {
            axis: LayoutAxis::X,
            min: 1.0,
            max: 5.0,
        }),
        hidden_series: vec!["west".to_string()],
        overrides: Vec::new(),
        zoom: None,
    };
    let value = serde_json::to_value(&state).unwrap();
    assert_eq!(
        value,
        json!({
            "selection": ["r2", "r1"],
            "hover": "r1",
            "focus": "r2",
            "brush": {"axis": "x", "min": 1.0, "max": 5.0},
            "hidden_series": ["west"]
        })
    );
    let roundtrip: ReaderState = serde_json::from_value(value).unwrap();
    assert_eq!(roundtrip, state);
}

#[test]
fn default_reader_state_serializes_as_empty_object_and_roundtrips() {
    let state = ReaderState::default();
    let value = serde_json::to_value(&state).unwrap();
    assert_eq!(value, json!({}));
    let roundtrip: ReaderState = serde_json::from_value(value).unwrap();
    assert_eq!(roundtrip, state);
}
