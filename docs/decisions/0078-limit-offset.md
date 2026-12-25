# 0078 — Limit transform row offset

Status: **Accepted** (2026-12-24).

## Context

M51 added `limit` to keep the first `count` rows. Pagination needs the same slice operation
after skipping rows; M72 adds an optional `offset` to `limit` while keeping the old JSON shape
when omitted.

## Decision

- Spec (`spec.rs`): `Transform::Limit { count: usize, offset: Option<usize> }`; `offset` uses
  `serde(default, skip_serializing_if = "Option::is_none")`, so `{"type":"limit","count":2}`
  still parses/serializes without `offset` and `{"type":"limit","count":2,"offset":1}` carries
  it.
- Evaluation (`data.rs`): after validating `count >= 1`, rows are skipped by `offset.unwrap_or(0)`
  (clamped to row count), then the next `count` rows are kept; row ids, fields and order are
  preserved. An offset at or beyond the end yields zero rows.
- Validation (`validate.rs`): only the existing `invalid_limit_count` rule for `count == 0`
  remains; offsets are non-negative `usize` and produce no validation error.
- Wasm parity mounts a `limit` with `offset: 1` on `#host6` checking retained ids/values
  (`b,c` / `20,30`) and zero-count validation diagnostics (206 checks total).
- Native tests `tests/m72.rs` cover offset ordering/readout counts, omitted/present offset JSON
  round-trip, offset beyond rows producing an empty scene, and zero-count validation (277 tests
  total).

## Consequences

- Specs can paginate row tables with `limit` + `offset`; existing limit specs are unchanged.
- Workspace clippy, wasm32 clippy, wasm build and parity (206 checks) pass.
