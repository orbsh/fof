# 0061 — Lag data transform

Status: **Accepted** (2026-12-24).

## Context

Charts comparing a value with an earlier row in the same series (lead/lag comparisons) need the
shifted value itself, not only the difference (`diff`). `window` aggregates a trailing window
but cannot echo a single prior row. M55 adds `lag` to the closed transform set:
`{ "type": "lag", "field": "sales", "offset": 1, "as": "previous" }`.

## Decision

- Spec (`spec.rs`): `Transform::Lag { field: String, offset: f64, output: String }` with serde
  rename `as` on `output`; `offset` follows the window-size numeric convention (finite positive
  integer).
- Evaluation (`data.rs`): in transform order, rows are grouped by the declared `series` field
  when present (single group otherwise), preserving row order within each group. Each row
  receives the `field` value from `offset` positions earlier in the group, or `0.0` when the
  position is before the group start. Values are read from the original rows before writing
  `output` (so `output == field` overwrites with lagged values). Row ids, order and count are
  unchanged; values must be numeric; invalid offset is a render error.
- Validation (`validate.rs`): codes `invalid_lag_offset` (`offset` not a positive integer),
  `empty_lag_output` (`as`), `duplicate_lag_output` (`as` when `output != field` collides with
  an existing field), `lag_requires_numeric` (`field` when the input profile has non-numeric
  values); unknown fields use existing diagnostics. Output schema profile is numeric.
- Wasm parity mounts a per-region lag spec on `#host6`, checking snapshot lagged values/source
  preservation and the accessible table (167 checks total).

## Consequences

- Lagged comparisons are expressible in the grammar and compose with `diff`, `window` and
  encoding; the leading `0.0` convention matches `diff`.
- Native tests `tests/m55.rs` cover per-series lag with source/row preservation, offset-2
  in-place overwrite using original values, invalid offset/output/numeric/field diagnostics and
  JSON round-trip (228 tests total); workspace clippy, wasm32 clippy, wasm build and parity
  (167 checks) pass.
