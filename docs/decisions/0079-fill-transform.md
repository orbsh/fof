# 0079 — Fill data transform

Status: **Accepted** (2026-12-24).

## Context

Numeric rows may have `null` values or omit a field in some rows, which blocks numeric
encodings and scale validation. M73 adds `fill`,
`{ "type": "fill", "field": "sales", "value": 0, "as": "sales" }`, replacing null or missing
numeric values with a finite constant (in place or in a new output field).

## Decision

- Spec (`spec.rs`): `Transform::Fill { field, value: f64, output }` (`as` is the output field).
- Evaluation (`data.rs`): values are read before any write; finite `Number` values are kept,
  `Null` or missing values become `value`, and any other/non-finite input is a runtime render
  error; results are written to `output` (in-place allowed when `output == field`). Row ids,
  order and count are unchanged; row field keys are added when the source field was omitted.
- Validation (`validate.rs`): new codes `fill_requires_numeric` (`field`), `invalid_fill_value`
  (`value` non-finite), `empty_fill_output` (`as`) and `duplicate_fill_output` (`as` colliding
  with an existing field other than `field`); the input field lookup allows nulls/missing rows
  (they are what fill resolves) but unknown/empty field names use `unknown_field`/`empty_field_name`;
  the output profile is numeric for all rows.
- Wasm parity mounts a fill spec with null and missing rows on `#host6` checking values
  (`10,0,0`) and a non-numeric field validation diagnostic `fill_requires_numeric` (208 checks
  total).
- Native tests `tests/m73.rs` cover in-place fill plus JSON round-trip, separate output
  preserving the source field, validation diagnostics and non-finite value rejection (280 tests
  total).

## Consequences

- Specs can resolve nullable numeric columns before encodings/transforms; nullable fields become
  numeric profiles after fill.
- Workspace clippy, wasm32 clippy, wasm build and parity (208 checks) pass.
