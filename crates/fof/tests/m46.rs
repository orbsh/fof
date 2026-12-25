//! M46 tests: spec validation surface (wasm `validate(spec)` over core `validate`).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use fof::{Code, Spec, validate};
use serde_json::{Value, json};

fn parse(value: Value) -> Spec {
    serde_json::from_value(value).unwrap()
}

#[test]
fn validate_reports_machine_readable_paths_codes_and_messages() {
    let spec = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [{"id": "", "fields": {"month": "A", "sales": 10}}]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "total", "scale": "linear"}
        },
        "transforms": [{"type": "cumsum", "field": "month", "as": "total"}]
    }));
    let errors = validate(&spec).unwrap_err();
    let diagnostics: Vec<(String, &str, &str)> = errors
        .iter()
        .map(|d| (d.path.to_string(), d.code.as_str(), d.message.as_str()))
        .collect();
    assert!(
        diagnostics
            .iter()
            .any(|(path, code, _)| path == "data.rows[0].id" && *code == "empty_row_id"),
        "{diagnostics:?}"
    );
    assert!(
        diagnostics.iter().any(|(path, code, message)| {
            path == "transforms[0].field"
                && *code == Code::CumsumRequiresNumeric.as_str()
                && message.contains("month")
        }),
        "{diagnostics:?}"
    );
}

#[test]
fn validate_accepts_specs_without_diagnostics() {
    let spec = parse(json!({
        "coordinate": "cartesian",
        "data": {"rows": [
            {"id": "r1", "fields": {"month": "Jan", "sales": 10}},
            {"id": "r2", "fields": {"month": "Feb", "sales": 20}}
        ]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "month", "scale": "band"},
            "y": {"field": "sales", "scale": "linear"}
        },
        "transforms": [{"type": "cumsum", "field": "sales", "as": "total"}]
    }));
    assert!(validate(&spec).is_ok());
}
