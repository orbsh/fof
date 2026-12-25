# 0087 — Running extrema transforms

Status: **Accepted** (2026-12-24).

## Context

`cumsum` provides running totals per series; M81 adds its non-additive extreme counterparts
`cummax` and `cummin` for high-water marks and running lows.

## Decision

- Spec (`spec.rs`): `Transform::Cummax { field, output }` and
  `Transform::Cummin { field, output }`, JSON `{"type":"cummax","field":"sales","as":"high"}` /
  `{"type":"cummin",...}`.
- Evaluation (`data.rs`): rows are grouped by the declared `series` field (whole table when no
  series) in row order; each row writes a running maximum (`cummax`) or minimum (`cummin`) of
  the numeric input values, checked finite; row ids, order and other fields are unchanged;
  `as` may equal `field`.
- Validation (`validate.rs`): new shared codes `cumulative_extreme_requires_numeric` (`field`),
  `empty_cumulative_extreme_output` (`as`), `duplicate_cumulative_extreme_output` (`as`); output
  profile is numeric for all rows.
- Wasm parity mounts six-row two-series line specs on `#host6` checking `cummax`
  (`10,30,25,30,25,40`) and `cummin` (`10,30,10,15,10,15`) (224 checks total).
- Native tests `tests/m81.rs` cover per-series running extrema plus JSON round-trip, whole-table
  cummax with in-place output, and numeric/empty/duplicate diagnostics for both variants (304
  tests total).

## Consequences

- Specs can draw running maxima/minima overlays without a custom transform host.
- Workspace clippy, wasm32 clippy, wasm build and parity (224 checks) pass.
