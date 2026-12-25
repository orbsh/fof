# 0054 — Diff data transform

Status: **Accepted** (2026-12-24).

## Context

Period-over-period deltas (new rows minus the previous row in the same series) are a common
chart transformation and are not expressible with `window` (bounded aggregates), `cumsum`
(running sum) or `normalize` (shares). M48 adds `diff` to the closed transform set:
`{ "type": "diff", "field": "sales", "as": "delta" }`.

## Decision

- Spec (`spec.rs`): `Transform::Diff { field: String, output: String }` with serde rename `as`
  on `output`.
- Evaluation (`data.rs`): in transform order, rows are grouped by the declared `series` field
  when present (single group otherwise), preserving row order within each group. For each row
  after the first, `output = current - previous` source value; the first row of each group is
  `0.0`. All deltas are computed from original values before writing `output` (so
  `output == field` overwrites with deltas). Row ids, order and count are unchanged; values must
  be numeric and every delta must be finite.
- Validation (`validate.rs`): codes `empty_diff_output` (`as`), `duplicate_diff_output` (`as`
  when `output != field` collides with an existing field), `diff_requires_numeric` (`field` when
  the input profile has non-numeric values); unknown/missing fields use existing diagnostics.
  The output schema profile is numeric.
- Wasm parity mounts a diff spec on `#host6`, checking snapshot deltas/source preservation and
  the accessible table (150 checks total).

## Consequences

- Deltas are expressible in the grammar and compose with other transforms and encoding; the
  leading row's `0.0` is deterministic so charts do not need null handling.
- Native tests `tests/m48.rs` cover per-series deltas with source preservation, in-place
  overwrite and single-row groups, non-finite difference failure, JSON round-trip and validation
  diagnostics (205 tests total); workspace clippy, wasm32 clippy, wasm build and parity (150
  checks) pass.
