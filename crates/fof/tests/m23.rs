//! M23 tests: acc direct JSON text bridge (`TypeDesc` -> `acc::typed::Spec`).
#![cfg(feature = "acc-carrier")]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use acc::Schema;
use fof::{ReaderState, Spec, acc_typed_spec, acc_typed_state_spec};
use serde_json::{Value as JsonValue, json};

fn assert_json_round_trip(spec: &acc::Spec, text: &str) {
    let bytes = acc::encode_json_with_spec(spec, text, None).unwrap();
    let decoded = acc::decode_json_with_spec(spec, &bytes, None).unwrap();
    let original: JsonValue = serde_json::from_str(text).unwrap();
    let round_tripped: JsonValue = serde_json::from_str(&decoded).unwrap();
    assert_eq!(round_tripped, original, "decoded JSON differs for {text}");
}

#[test]
fn spec_descriptor_bridges_to_acc_typed_spec_and_round_trips_json() {
    let typed = acc_typed_spec();
    let bar = include_str!("../../../examples/bar.json");
    assert_json_round_trip(&typed, bar);

    let complex = json!({
        "coordinate": "polar",
        "data": {
            "ids": ["r1", "r2"],
            "columns": {
                "month": ["Jan", "Feb"],
                "sales": [12, 18.5],
                "ok": [true, false]
            }
        },
        "transforms": [
            {"type": "filter", "predicate": {"op": "compare", "field": "sales", "cmp": "ge", "value": 10}},
            {"type": "sort", "keys": [{"field": "sales", "order": "desc"}]},
            {"type": "aggregate", "group_by": ["month"], "ops": [{"op": "sum", "field": "sales", "output": "total"}]},
            {"type": "stack", "axis": "x"},
            {"type": "dodge", "axis": "x"},
            {"type": "smooth", "field": "sales"}
        ],
        "series": {"field": "month"},
        "presentation": {"coordinates": ["polar", "cartesian"], "marks": ["bar"], "stack": ["stack"]},
        "interaction": {"select": "multi", "hover": true, "brush": "y"},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "sales", "scale": "linear"},
            "color": {"field": "month", "scale": "band"}
        }
    })
    .to_string();
    assert_json_round_trip(&typed, &complex);

    // The bridge carries the real field schema: required fields are enforced by acc.
    assert!(acc::encode_json_with_spec(&typed, "{}", None).is_err());
    let missing_mark = json!({
        "coordinate": "cartesian",
        "data": {"ids": [], "columns": {}},
        "encoding": {
            "x": {"field": "a", "scale": "band"},
            "y": {"field": "b", "scale": "linear"}
        }
    })
    .to_string();
    assert!(acc::encode_json_with_spec(&typed, &missing_mark, None).is_err());
}

#[test]
fn state_descriptor_bridges_to_acc_typed_spec_and_round_trips_json() {
    let typed = acc_typed_state_spec();
    let state = json!({
        "coordinate": "polar",
        "mark": "line",
        "stack": "normalize",
        "selection": ["r1", "r2"],
        "hover": "r1",
        "brush": {"axis": "x", "min": 1.0, "max": 4.0},
        "hidden_series": ["B"],
        "overrides": [{"series": "A", "color": {"r": 1, "g": 2, "b": 3, "a": 255}, "mark": "point"}]
    })
    .to_string();
    assert_json_round_trip(&typed, &state);
    assert_json_round_trip(&typed, "{}");

    // A bad enum/field shape is refused by acc's schema-driven parser.
    let bad = json!({"selection": "not-a-list"}).to_string();
    assert!(acc::encode_json_with_spec(&typed, &bad, None).is_err());
}

#[test]
fn bridged_specs_cover_fof_closed_types() {
    let typed = acc_typed_spec();
    let foo = format!("{:?}", typed);
    assert!(foo.contains("\"coordinate\""));
    assert!(foo.contains("\"encoding\""));
    assert!(foo.contains("\"data\""));
    assert!(foo.contains("\"mark\""));

    let state = format!("{:?}", acc_typed_state_spec());
    assert!(state.contains("\"selection\""));
    assert!(state.contains("\"overrides\""));
}

#[test]
fn descriptor_entries_are_stable_for_the_same_grammar() {
    let once = acc_typed_spec();
    let twice = acc_typed_spec();
    assert_eq!(once, twice);
    assert_ne!(
        acc_typed_spec(),
        acc_typed_state_spec(),
        "Spec and ReaderState descriptors must not collapse to the same typed spec"
    );
    let _ = Spec::desc();
    let _ = ReaderState::desc();
}
