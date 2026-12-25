# 0057 — Limit data transform

Status: **Accepted** (2026-12-24).

## Context

Top-N and truncation charts need a way to keep the first `count` rows after `sort`/`filter`.
`filter` predicates operate on field values, not row position, so there was no grammar expression
for a limit. M51 adds `limit` to the closed transform set:
`{ "type": "limit", "count": 2 }`.

## Decision

- Spec (`spec.rs`): `Transform::Limit { count: usize }`.
- Evaluation (`data.rs`): in transform order, rows are truncated to the first `count` rows in
  their current order (identity, order and fields of kept rows unchanged; `rows_in`/`rows_out`
  readout follows). `count == 0` is a render error at `transforms[i].count`.
- Validation (`validate.rs`): code `invalid_limit_count` at `transforms[i].count` when
  `count == 0`; no schema change.
- Wasm parity mounts a sort-desc + limit-2 spec on `#host6`, checking snapshot rows/ids/readout
  and accessible table (158 checks total).

## Consequences

- Top-N topics compose naturally with `sort` and further transforms; no field is added or
  removed.
- Native tests `tests/m51.rs` cover sort+limit identity preservation, limit larger than row count
  plus zero rejection, and composition with `normalize`/`cumsum` (215 tests total); workspace
  clippy, wasm32 clippy, wasm build and parity (158 checks) pass.
