# 0095 — Smooth explicit group_by partitions

Status: **Accepted** (2026-12-24).

## Context

`window`, cumulative transforms, `diff` and `lag` accept explicit `group_by` partitions; `smooth`
still partitioned only by the declared `series` field. M89 extends the same optional `group_by`
to `smooth`.

## Decision

- Spec (`spec.rs`): `Smooth { field, group_by }` where `group_by` has
  `#[serde(default, skip_serializing_if = "Vec::is_empty")]`; JSON without `group_by` is
  unchanged and specs with it round-trip.
- Evaluation (`data.rs`): smooth uses the shared `partition_indices` helper (series label
  followed by each `group_by` field label) and computes the moving average inside each
  partition; row ids/order unchanged; field updated in place.
- Validation (`validate.rs`): shared `validate_group_fields` helper checks each field with
  `require_field` on `.group_by[i]` and emits `duplicate_group_by_field` on `.group_by[i]` for
  repeats.
- Wasm parity mounts an interleaved six-row two-region line spec on `#host6` checking smoothed
  values (`15,150,20,200,25,250`) and a duplicate group_by validation diagnostic (240 checks
  total).
- Native tests `tests/m89.rs` cover interleaved `smooth` group_by partitions, combined
  series+group_by partitions, JSON omission/round-trip, and duplicate/unknown group_by
  diagnostics (328 tests total).

## Consequences

- All row-sequence transforms share the same explicit partition model.
- Workspace clippy, wasm32 clippy, wasm build and parity (240 checks) pass.
