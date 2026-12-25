//! M44 tests: schema export surface (wasm `spec_schema` / `state_schema` over core schemars).
#![cfg(feature = "schema")]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use serde_json::Value;

#[test]
fn schema_exports_cover_the_current_grammar_and_state_fields() {
    let spec_text = serde_json::to_string(&fof::spec_schema()).unwrap();
    for needle in [
        r#""transforms""#,
        r#""cumsum""#,
        r#""window""#,
        r#""fold""#,
        r#""bin""#,
        r#""interaction""#,
    ] {
        assert!(spec_text.contains(needle), "spec schema lacks {needle}");
    }
    let state_text = serde_json::to_string(&fof::state_schema()).unwrap();
    for needle in [
        r#""selection""#,
        r#""hover""#,
        r#""focus""#,
        r#""hidden_series""#,
        r#""overrides""#,
        r#""brush""#,
    ] {
        assert!(state_text.contains(needle), "state schema lacks {needle}");
    }
}

#[test]
fn schema_export_text_parses_as_json_documents() {
    let spec_text = serde_json::to_string(&fof::spec_schema()).unwrap();
    let spec: Value = serde_json::from_str(&spec_text).unwrap();
    assert!(spec["$schema"].is_string(), "{spec_text}");
    assert!(spec["properties"]["mark"].is_object(), "{spec_text}");
    assert!(spec["properties"]["encoding"].is_object(), "{spec_text}");
    assert!(spec["properties"]["transforms"].is_object(), "{spec_text}");

    let state_text = serde_json::to_string(&fof::state_schema()).unwrap();
    let state: Value = serde_json::from_str(&state_text).unwrap();
    assert!(state["$schema"].is_string(), "{state_text}");
    assert!(state["properties"]["focus"].is_object(), "{state_text}");
    assert!(state["properties"]["selection"].is_object(), "{state_text}");
    assert!(
        state["properties"]["hidden_series"].is_object(),
        "{state_text}"
    );
}
