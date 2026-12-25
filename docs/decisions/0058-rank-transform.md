# 0058 — Rank data transform

Status: **Accepted** (2026-12-24).

## Context

Rankings (position of each row within a group by a numeric field) are common in reporting and
cannot be expressed with `sort` (reorders rows), `window` (bounded aggregates) or `limit` (keeps
a prefix). M52 adds `rank` to the closed transform set:
`{ "type": "rank", "field": "sales", "order": "desc", "group_by": ["region"], "as": "rank" }`.

## Decision

- Spec (`spec.rs`): `Transform::Rank { field: String, order: SortOrder, group_by: Vec<String>,
  output: String }` with serde rename `as` on `output`; `group_by` empty means whole table.
- Evaluation (`data.rs`): in transform order, rows are grouped by the `group_by` field labels
  (first-appearance group order); within each group rows are sorted by `field` values
  (`total_cmp`, `asc`/`desc`) with ties broken by original row index; each row receives an
  ordinal rank `1..=group_len` as a number. Ranks are computed from original values before
  writing `output` (so `output == field` overwrites with ranks). Row ids, order and count are
  unchanged; values must be numeric.
- Validation (`validate.rs`): codes `empty_rank_output` (`as`), `duplicate_rank_output` (`as`
  when `output != field` collides with an existing field), `rank_requires_numeric` (`field` when
  the input profile has non-numeric values); unknown/missing `field` and `group_by` entries use
  existing field diagnostics at `transforms[i].field` / `transforms[i].group_by[j]`. The output
  schema profile is numeric.
- Wasm parity mounts a per-region descending rank spec on `#host6`, checking snapshot ranks
  and the accessible table (160 checks total).

## Consequences

- Ordinal ranking is expressible in the grammar and composes with `sort`, `filter` and
  encoding; ties are deterministic (no dense/min competition ranking).
- Native tests `tests/m52.rs` cover per-group descending ranks with source/row preservation,
  ascending tie handling with in-place overwrite, non-numeric and unknown-group diagnostics,
  output collision/empty/missing diagnostics and JSON round-trip (219 tests total); workspace
  clippy, wasm32 clippy, wasm build and parity (160 checks) pass.
