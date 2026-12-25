# 0104 — TopN per-partition transform

Status: **Accepted** (2026-12-25).

## Context

Dashboards commonly need the top (or bottom) N rows per series or group — for example the best
months per region. `sort` + `limit` cannot express per-group limits, while `rank` + `filter`
works only for numeric fields and takes two transforms. M98 adds `top_n` as a row-reducing
transform returning up to `count` ranked rows per series/group partition.

## Decision

- Spec (`spec.rs`): `Transform::TopN { field, count, order, group_by }`, JSON `"type":"top_n"`
  with `field`, `count`, optional `order` (`asc`/`desc`, omitted defaults to `desc`) and optional
  `group_by` (defaults empty and omitted). `order` omitted means largest first.
- Evaluation (`data.rs`): `count == 0` rejects at runtime; partitions use the shared
  `partition_indices` helper (declared series label plus `group_by` labels); within each
  partition rows are sorted by `field` using total ordering on `Datum` (`cmp_total`; missing acts
  as `Null`), ties broken by original row index ascending, and the first `count` indices are
  selected. Selected rows are emitted in original input order with ids and fields untouched;
  partitions that have fewer rows than `count` keep all rows.
- Validation (`validate.rs`): `field` checked with `require_field` at `.field`; `group_by` uses
  shared `validate_group_fields` producing `duplicate_group_by_field`; new `invalid_top_n_count`
  at `.count` when zero. The field may be any orderable datum.
- Wasm parity mounts three rows on `#host6` with `count: 2` checking retained ids `b,c` and a
  zero-count validation diagnostic (256 checks total).
- Native tests `tests/m98.rs` cover interleaved `group_by` selection and original-order output,
  default descending and tie behavior, ascending order, combined series+group_by partitions,
  JSON omission/round-trip, and count/unknown-field/duplicate-group diagnostics (352 tests
  total).

## Consequences

- Specs can express per-series/per-group top N without composing rank and filter.
- Row selection is deterministic through total ordering and original-order ties.
- Workspace clippy, wasm32 clippy, wasm build and parity (256 checks) pass.
