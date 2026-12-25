# 0089 — Window explicit group_by partitions

Status: **Accepted** (2026-12-24).

## Context

Rolling window transforms previously partitioned only by the spec-level `series` field; rolling
metrics grouped by another field (for example region) forced declaring a chart series. M83 adds
optional `group_by` to `Transform::Window`.

## Decision

- Spec (`spec.rs`): `Transform::Window` gains
  `#[serde(default, skip_serializing_if = "Vec::is_empty")] group_by: Vec<String>`; old JSON
  without the field is unchanged.
- Evaluation (`data.rs`): each row's partition key is `[series label if declared] ++ [labels
  of each group_by field]`, in row order; window slices/alignment operate within each partition;
  missing group fields are render errors.
- Validation (`validate.rs`): group_by fields use `require_field` per position `.group_by[i]`
  (empty/unknown/nullable errors); new code `duplicate_window_group_field` on `.group_by[i]`
  when a field repeats; schema output unchanged.
- Wasm parity mounts an interleaved six-row two-region line spec on `#host6` checking rolling
  sums (`10,100,30,300,50,500`) and a duplicate group_by validation diagnostic (228 checks
  total).
- Native tests `tests/m83.rs` cover group_by-only partitioning without series, combined
  series+group_by partitions, and duplicate/unknown group_by diagnostics (310 tests total).

## Consequences

- Rolling operations can partition by arbitrary present fields; series declaration remains
  independent.
- Workspace clippy, wasm32 clippy, wasm build and parity (228 checks) pass.
