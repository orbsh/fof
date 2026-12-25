# 0053 — Normalize data transform

Status: **Accepted** (2026-12-24).

## Context

Percent-of-total and 100%-stacked charts need each numeric value divided by the sum of its
denominator group. `aggregate` can sum but replaces rows; `window`/`cumsum` are series-ordered.
M47 adds `normalize` to the closed transform set:
`{ "type": "normalize", "field": "sales", "group_by": ["month"], "as": "share" }`.

## Decision

- Spec (`spec.rs`): `Transform::Normalize { field: String, group_by: Vec<String>, output: String }`
  with serde rename `as` on `output`; `group_by` partitions denominator groups (empty =
  whole table).
- Evaluation (`data.rs`): in transform order, rows are grouped by the `group_by` field labels
  (first row order determines group order); each row receives `value / sum(group)`, computed from
  original source values before writing `output` (so `output == field` overwrites with shares).
  A zero group sum yields `0.0` for each row; non-numeric values and non-finite sums/results are
  render errors. Row ids, order and count are unchanged.
- Validation (`validate.rs`): codes `empty_normalize_output` (`as`), `duplicate_normalize_output`
  (`as` when `output != field` collides with an existing field), `normalize_requires_numeric`
  (`field` when the input profile has non-numeric values); unknown/missing `field` and `group_by`
  entries use existing field diagnostics at `transforms[i].field` / `transforms[i].group_by[j]`.
  The output schema profile is numeric.
- Wasm parity mounts a normalize spec on `#host6`, checking the scene snapshot shares/source
  preservation and accessible table (148 checks total).

## Consequences

- Group shares are expressible in the grammar and compose with `stack`, encoding and later
  transforms; percent labels remain a host formatting choice (values are fractions).
- Native tests `tests/m47.rs` cover per-group shares with source preservation, whole-table and
  zero-sum behavior, in-place overwrite, overflow and missing group-field diagnostics,
  JSON round-trip and validation codes (201 tests total); workspace clippy, wasm32 clippy, wasm
  build and parity (148 checks) pass.
