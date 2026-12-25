# 0099 — EWMA transform

Status: **Accepted** (2026-12-25).

## Context

`smooth` computes a fixed three-row moving average; time-series charts often need an
exponential moving average with a caller-selected decay, optionally partitioned by extra
fields. M93 adds `ewma` as a sequence transform.

## Decision

- Spec (`spec.rs`): `Transform::Ewma { field, alpha, output, group_by }`, JSON
  `{"type":"ewma","field":"sales","alpha":0.5,"as":"smoothed","group_by":["region"]}`;
  `group_by` defaults to empty and is omitted from serialization when empty.
- Evaluation (`data.rs`): validates `alpha` finite in `(0, 1]`; partitions rows with the shared
  `partition_indices` helper (series label plus `group_by` labels); within each partition in row
  order the first row seeds the average and later rows use
  `next = alpha * value + (1 - alpha) * previous`; results must be finite; rows keep ids/order;
  `as == field` replaces in place after computing from original values.
- Validation (`validate.rs`): `group_by` uses shared `validate_group_fields` with
  `duplicate_group_by_field`; field checked with `require_field`; non-numeric profiles emit new
  `ewma_requires_numeric` at `.field`; `alpha` outside finite `(0, 1]` emits new
  `invalid_ewma_alpha` at `.alpha`; empty output emits new `empty_ewma_output` at `.as`; a
  non-in-place colliding output emits new `duplicate_ewma_output` at `.as`; output profile is
  numeric.
- Wasm parity mounts an interleaved six-row two-region line spec on `#host6` checking EWMA
  values (`10,100,15,150,22.5,225`) and an invalid-alpha validation diagnostic (246 checks
  total).
- Native tests `tests/m93.rs` cover interleaved `group_by` partitions, `alpha = 1` in-place
  identity, combined series+group_by partition, JSON omission/round-trip, and alpha/non-numeric/
  duplicate-group/output diagnostics (337 tests total).

## Consequences

- Specs can express exponential smoothing without manual recursive transforms; partition
  semantics match `window`, cumulative transforms, `diff`/`lag` and `smooth`.
- Workspace clippy, wasm32 clippy, wasm build and parity (246 checks) pass.
