# 0082 — Reverse data transform

Status: **Accepted** (2026-12-24).

## Context

Row order matters for line/area paths, band categories and pagination windows; M76 adds
`{"type":"reverse"}` to flip the current row order without touching fields or ids.

## Decision

- Spec (`spec.rs`): unit variant `Transform::Reverse` (internally tagged JSON
  `{"type":"reverse"}`).
- Evaluation (`data.rs`): reverses the row vector in place; row ids, fields and counts are
  unchanged. Composes with other transforms in declaration order (for example after `sort` and
  before `limit` with `offset`).
- Validation (`validate.rs`): no checks or codes; row schema is unchanged.
- Wasm parity mounts a four-row bar spec with `reverse` on `#host6` checking reversed ids/values
  (`d,c,b,a` / `40,30,20,10`) and `reverse` followed by `limit`/`offset` (`c,b`) (214 checks
  total).
- Native tests `tests/m76.rs` cover row order/identity and JSON round-trip (value and string
  parsing), composition with `sort` + `limit` offset, double-reverse identity and single-row
  no-op behavior (289 tests total).

## Consequences

- Specs can draw series right-to-left or reverse sorted/paged slices without duplicating data.
- Workspace clippy, wasm32 clippy, wasm build and parity (214 checks) pass.
