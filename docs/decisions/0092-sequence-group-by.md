# 0092 — Diff and lag explicit group_by partitions

Status: **Accepted** (2026-12-24).

## Context

`window` and cumulative transforms accept explicit `group_by` partitions (M83/M84); `diff` and
`lag` still partitioned only by the declared `series` field. M86 extends the same optional
`group_by` to both sequence transforms.

## Decision

- Spec (`spec.rs`): `Diff` and `Lag` gain
  `#[serde(default, skip_serializing_if = "Vec::is_empty")] group_by: Vec<String>`; JSON without
  `group_by` is unchanged and specs with it round-trip.
- Evaluation (`data.rs`): both use the shared `partition_indices` helper (series label followed
  by each `group_by` field label); difference/lag state resets per partition; row ids/order and
  other fields unchanged.
- Validation (`validate.rs`): shared `validate_group_fields` helper checks each field with
  `require_field` on `.group_by[i]` and emits new `duplicate_group_by_field` on `.group_by[i]`
  for repeats.
- Wasm parity mounts interleaved six-row two-region line specs on `#host6` checking `diff`
  (`0,0,10,100,10,100`) and `lag` offset 1 (`0,0,10,100,20,200`) with `group_by` (234 checks
  total).
- Native tests `tests/m86.rs` cover interleaved `diff`/`lag` group_by partitions, combined
  series+group_by partitions, JSON omission/round-trip, and duplicate/unknown group_by
  diagnostics (319 tests total).

## Consequences

- Sequence, cumulative and window operations share the same explicit partition model.
- Workspace clippy, wasm32 clippy, wasm build and parity (234 checks) pass.
