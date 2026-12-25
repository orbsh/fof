# 0049 — Cumsum data transform

Status: **Accepted** (2026-12-24).

## Context

`window` (ADR 0045) computes bounded rolling aggregates; running totals need an unbounded prefix
accumulator, which cannot be expressed with a fixed window size. M43 adds `cumsum` to the closed
transform set: `{ "type": "cumsum", "field": "sales", "as": "total" }`.

## Decision

- Spec (`spec.rs`): `Transform::Cumsum { field: String, output: String }` with serde rename `as`
  on `output`.
- Evaluation (`data.rs`): in transform order, rows are grouped by the declared `series` field
  when present (single group otherwise), preserving row order within each group. Each row
  receives the running sum of the source field up to and including that row, written to `output`
  after all sums are computed from original values (so `output == field` overwrites with running
  totals). Row ids, order and count are unchanged; values must be numeric; every running sum must
  be finite.
- Validation (`validate.rs`): codes `empty_cumsum_output` (`as`), `duplicate_cumsum_output`
  (`as` when `output != field` collides with an existing field) and `cumsum_requires_numeric`
  (`field` when the input profile has non-numeric values); unknown/missing fields use existing
  field diagnostics. The output schema profile is numeric.
- Wasm parity mounts a cumsum spec on `#host6`, checking the scene snapshot rows/source
  preservation and accessible table (138 checks total).

## Consequences

- Running totals are expressible in the grammar and compose with later transforms such as `bin`
  and with encoding; bounded rolling statistics stay in `window`.
- Native tests `tests/m43.rs` cover per-series row-order accumulation with source preservation,
  in-place overwrite from original values and `bin` chaining, non-numeric and non-finite failures,
  JSON round-trip and validation diagnostics (191 tests total); workspace clippy, wasm32 clippy,
  wasm build and parity (138 checks) pass.
