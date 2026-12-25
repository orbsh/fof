# 0086 — Product aggregate and window op

Status: **Accepted** (2026-12-24).

## Context

Compound growth factors and multiplicative metrics need a product reduction, symmetric with
`range` (M77). M80 adds `{"op":"product"}` to `AggregateKind` for both aggregates and windows.

## Decision

- Spec (`spec.rs`): `AggregateKind::Product` (`"product"` in JSON).
- Evaluation (`data.rs`): aggregate `product` multiplies numeric values in each group (empty
  group returns 1); window `product` multiplies numeric values in each aligned window slice
  (1 when no values).
- Validation (`validate.rs`): aggregate `product` requires an input field and numeric values
  (`aggregate_field_required` / `aggregate_requires_numeric`) and produces a numeric output
  profile; window `product` uses `window_requires_numeric`.
- Wasm parity mounts product aggregate and window specs on `#host6` checking `6,4` and
  `2,6,12` (222 checks total).
- Native tests `tests/m80.rs` cover group product, trailing window product, and non-numeric
  diagnostics for both aggregate and window (301 tests total).

## Consequences

- Specs can compute compound products/rolling products declaratively alongside sum/range.
- Workspace clippy, wasm32 clippy, wasm build and parity (222 checks) pass.
