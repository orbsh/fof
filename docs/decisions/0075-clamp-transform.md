# 0075 — Clamp data transform

Status: **Accepted** (2026-12-24).

## Context

Numeric data often needs outlier bounds without rewriting source rows; M69 adds `clamp`,
`{ "type": "clamp", "field": "sales", "min": 0, "max": 100, "as": "sales" }`, with optional
one- or two-sided bounds and the usual output field convention.

## Decision

- Spec (`spec.rs`): `Transform::Clamp { field, min: Option<f64>, max: Option<f64>, output }`;
  `min`/`max` use `serde(default, skip_serializing_if = "Option::is_none")` so omitted bounds
  are omitted in JSON; `as` is the output field.
- Evaluation (`data.rs`): values are read before any write, clamped to `min` then `max`, and
  written to `output` (in-place allowed when `output == field`); row ids/order/count unchanged.
  Empty bounds (`min` and `max` both absent), non-finite bounds/results, inverted bounds
  (`min > max`) and non-numeric inputs are runtime render errors; validation reports them
  first.
- Validation (`validate.rs`): new codes `clamp_requires_numeric` (`field`),
  `clamp_requires_bound` (`min`), `invalid_clamp_bounds` (`min` for inverted bounds; `min`/`max`
  for non-finite bounds), `empty_clamp_output` (`as`) and `duplicate_clamp_output` (`as` when
  output collides with an existing field other than `field`); output profile is numeric.
- Wasm parity mounts a clamped bar spec on `#host6` checking `0,50,100` values and a bad-bounds
  `validate` diagnostic `invalid_clamp_bounds` (200 checks total).
- Native tests `tests/m69.rs` cover in-place clamping and omitted-bound serialization, one-sided
  bounds with a separate output field, and validation diagnostics (268 tests total).

## Consequences

- Specs can bound numeric fields (including creating a capped copy) without source changes.
- Workspace clippy, wasm32 clippy, wasm build and parity (200 checks) pass.
