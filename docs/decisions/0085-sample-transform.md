# 0085 — Sample data transform

Status: **Accepted** (2026-12-24).

## Context

Large tables drawn as lines/areas need deterministic downsampling. M79 adds `sample`,
`{"type":"sample","stride":2}`, keeping every `stride`-th row from the first row.

## Decision

- Spec (`spec.rs`): `Transform::Sample { stride: usize }`.
- Evaluation (`data.rs`): rows are filtered by 0-based position `index % stride == 0`, preserving
  order, ids, fields and row contents; stride 0 is a runtime render error. Row count becomes
  `ceil(rows / stride)`.
- Validation (`validate.rs`): code `invalid_sample_stride` on `.stride` when `stride == 0`;
  schema is unchanged.
- Wasm parity samples a five-row line spec on `#host6` checking retained ids/values
  (`a,c,e` / `10,30,50`) and reports the zero-stride validation diagnostic (220 checks total).
- Native tests `tests/m79.rs` cover stride-2 sampling plus JSON round-trip, stride 1 and stride
  larger than the table, and the zero-stride diagnostic (298 tests total).

## Consequences

- Specs can decimate ordered tables without adding data fields or mutating row identity.
- Workspace clippy, wasm32 clippy, wasm build and parity (220 checks) pass.
