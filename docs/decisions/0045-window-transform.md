# 0045 — Window data transform

Status: **Accepted** (2026-12-24).

## Context

ADR 0003 left `window` as a later transform. Rolling aggregates (moving sums/means/min/max/count
per series) are a standard grammar transform alongside the existing moving-average `smooth`.
M39 adds `window` to the closed transform set:
`{ "type": "window", "field": "...", "size": n, "op": "mean", "as": "..." }`.

## Decision

- Spec (`spec.rs`): `Transform::Window { field: String, size: f64, op: AggregateKind, output: String }`
  with serde rename `as` on `output`; JSON shape
  `{"type":"window","field":"sales","size":2,"op":"mean","as":"avg"}`; `op` reuses
  `AggregateKind` (`sum|mean|min|max|count`).
- Evaluation (`data.rs`): in transform order, rows are grouped by the declared `series` field
  when present (single group otherwise), preserving row order within each group. For each row
  the window is the current row plus up to `size - 1` preceding rows in the same group (size 1 =
  current row only; size larger than the group = all rows up to current). The chosen op is
  computed from the source field values, then written to `output` after all windows are
  computed (so `output == field` overwrites from original values, not sequentially mutated
  ones). Row ids, order and count are unchanged; values must be numeric; results must be finite.
- Validation (`validate.rs`): new codes `invalid_window_size` (`.size` when not a finite positive
  integer), `empty_window_output` (`as`), `duplicate_window_output` (`as` when `output != field`
  collides with an existing schema field), and `window_requires_numeric` (`field` when the input
  profile has non-numeric values); unknown/missing input fields use existing field diagnostics.
  The schema gains `output` as a numeric field (or overwrites when `output == field`).
- Wasm parity mounts a window spec on `#host6`, checking the scene snapshot rows and accessible
  table (126 checks total).

## Consequences

- Rolling statistics are expressible in the grammar and compose with `bin`, `aggregate` and
  encoding; `smooth` remains the dedicated moving-average convenience.
- Native tests `tests/m39.rs` cover per-series rolling mean, all five ops, in-place overwrite
  from original values, numeric profile feeding `bin`, JSON round-trip and validation diagnostics
  (176 tests total); workspace clippy, wasm32 clippy, wasm build and parity (126 checks) pass.
