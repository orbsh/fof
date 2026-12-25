# 0090 — Cumulative transforms explicit group_by partitions

Status: **Accepted** (2026-12-24).

## Context

M83 gave `window` explicit `group_by` partitions; cumulative transforms still partitioned only
by the spec-level `series` field. M84 extends the same optional `group_by` to `cumsum`,
`cumprod`, `cummax` and `cummin`, and factors shared partition/validation helpers.

## Decision

- Spec (`spec.rs`): `Cumsum`, `Cumprod`, `Cummax`, `Cummin` gain
  `#[serde(default, skip_serializing_if = "Vec::is_empty")] group_by: Vec<String>`; JSON without
  `group_by` is unchanged and parsed specs with it round-trip.
- Evaluation (`data.rs`): shared `partition_indices` helper builds row partitions from the
  declared `series` label (if any) followed by each `group_by` field label; all four cumulative
  transforms and `window` use it. Running state resets per partition; row order/ids preserved.
- Validation (`validate.rs`): shared `validate_group_fields` helper checks each `group_by` field
  with `require_field` on `.group_by[i]` and emits `duplicate_window_group_field` or new
  `duplicate_cumulative_group_field` for repeats; output schema unchanged.
- Wasm parity mounts an interleaved six-row two-region line spec with `cumsum` + `group_by` on
  `#host6` checking running sums (`2,10,5,30,9,60`) and a duplicate group_by validation
  diagnostic `duplicate_cumulative_group_field` (230 checks total).
- Native tests `tests/m84.rs` cover `cumsum`/`cumprod` and `cummax`/`cummin` group_by partitions
  on interleaved rows, JSON omission/round-trip shape, and duplicate group_by diagnostics (313
  tests total).

## Consequences

- Cumulative and window operations share one partition model; charts can group by arbitrary
  present fields without declaring a series.
- Workspace clippy, wasm32 clippy, wasm build and parity (230 checks) pass.
