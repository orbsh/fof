# 0100 — ZScore transform and shared group_by validation

Status: **Accepted** (2026-12-25).

## Context

Statistical charts frequently want a standardized column (zero mean, unit population standard
deviation) within caller-chosen groups; `normalize` only offers min-max scaling. While adding
the standardization transform, `normalize` and `rank` were found to validate `group_by` fields
without reporting duplicates. M94 adds `zscore` and routes all group_by field validation through
the shared `validate_group_fields` helper.

## Decision

- Spec (`spec.rs`): `Transform::ZScore { field, group_by, output }` serialized as `"type":
  "zscore"`; `group_by` defaults to empty and is omitted when empty; `output` uses the `as` key.
- Evaluation (`data.rs`): rows are grouped by `group_by` labels through a shared
  `partition_by_fields` helper (also used by `normalize` and `rank`). For each group the mean and
  population variance (divide by group size) are computed from finite numeric values; when the
  standard deviation is zero every z-score in the group is `0`; otherwise
  `z = (value - mean) / deviation`. Results must be finite; ids and row order stay unchanged;
  `as == field` replaces in place after reading original values.
- Validation (`validate.rs`): `group_by` uses shared `validate_group_fields` producing
  `duplicate_group_by_field` on `.group_by[i]` (now also for `normalize` and `rank`); field is
  checked with `require_field`; non-numeric profiles emit new `zscore_requires_numeric` at
  `.field`; empty output emits new `empty_zscore_output` at `.as`; a non-in-place colliding
  output emits new `duplicate_zscore_output` at `.as`; output profile is numeric.
- Wasm parity mounts a three-row line spec with `zscore` on `#host6` checking
  `-sqrt(1.5), 0, sqrt(1.5)` within tolerance and a `normalize` duplicate-group_by diagnostic
  (248 checks total).
- Native tests `tests/m94.rs` cover interleaved group_by standardization, whole-table constant
  group (all zero), in-place standardizing, JSON omission/round-trip, non-numeric/duplicate/
  empty/collision diagnostics, and duplicate group_by diagnostics on `normalize` and `rank`
  (340 tests total).

## Consequences

- Specs can standardize numeric fields per group in one transform; zero-variance groups produce
  zeros instead of NaN.
- Group_by validation is uniform across `normalize`, `rank` and `zscore`.
- Workspace clippy, wasm32 clippy, wasm build and parity (248 checks) pass.
