# 0083 — Range aggregate and window op

Status: **Accepted** (2026-12-24).

## Context

Aggregates and rolling windows cover count/sum/mean/median/min/max/first/last/variance/stddev/
count_distinct/mode; M77 adds `range` (max − min) as a numeric op in both places.

## Decision

- Spec (`spec.rs`): `AggregateKind::Range` (`"range"` in JSON).
- Evaluation (`data.rs`): aggregate `range` reads numeric values in each group and returns
  `max − min` (0 for an empty group); window `range` returns `max − min` over each aligned
  window slice (existing trailing/leading/centered alignment rules; 0 when no values).
- Validation (`validate.rs`): aggregate `range` requires an input field and numeric values
  (`aggregate_field_required` / `aggregate_requires_numeric`) and produces a numeric output
  profile; window `range` uses the existing numeric check (`window_requires_numeric`).
- Wasm parity mounts aggregate-range and window-range specs on `#host6` checking `20,20` and
  `0,10,20,15` (216 checks total).
- Native tests `tests/m77.rs` cover per-group aggregate range, trailing window range, and
  non-numeric field diagnostics for both aggregate and window (292 tests total).

## Consequences

- Specs can compute spread/band ranges per group or rolling window with one vocabulary word.
- Workspace clippy, wasm32 clippy, wasm build and parity (216 checks) pass.
