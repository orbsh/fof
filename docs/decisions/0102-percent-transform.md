# 0102 — Percent group-share transform

Status: **Accepted** (2026-12-25).

## Context

Composition labels and 100%-stacked displays need each row expressed as a percentage of its
group total. M96 adds a `percent` transform that converts a numeric field into its group share
in one step, using the same explicit group_by field model as `normalize` and `zscore`.

## Decision

- Spec (`spec.rs`): `Transform::Percent { field, group_by, output }`, JSON `{"type":"percent",
  "field":"sales","as":"share","group_by":["region"]}`; `group_by` defaults to empty (whole
  table) and is omitted from serialization when empty; `output` uses the `as` key.
- Evaluation (`data.rs`): rows are grouped by `group_by` labels through the shared
  `partition_by_fields` helper; values must be finite numbers; for each group the finite sum is
  computed and each row becomes `value / sum * 100`, or `0` when the group sum is zero; results
  must be finite; ids and row order stay unchanged; `as == field` replaces in place after reading
  original values.
- Validation (`validate.rs`): `group_by` uses shared `validate_group_fields` producing
  `duplicate_group_by_field` on `.group_by[i]`; field is checked with `require_field`;
  non-numeric profiles emit new `percent_requires_numeric` at `.field`; empty output emits new
  `empty_percent_output` at `.as`; a non-in-place colliding output emits new
  `duplicate_percent_output` at `.as`; output profile is numeric.
- Wasm parity mounts a three-row bar spec with `percent` on `#host6` checking `25,25,50` and a
  non-numeric field emitting `percent_requires_numeric` (252 checks total).
- Native tests `tests/m96.rs` cover interleaved region group shares, zero-sum groups producing
  zeros, whole-table in-place shares, JSON omission/round-trip, and non-numeric/duplicate-group/
  empty/collision diagnostics (346 tests total).

## Consequences

- Specs can express group shares without precomputing totals or manual aggregation.
- Workspace clippy, wasm32 clippy, wasm build and parity (252 checks) pass.
