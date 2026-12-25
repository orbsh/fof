# 0043 — Bin data transform

Status: **Accepted** (2026-12-24).

## Context

ADR 0003 named `bin`, `fold` and `window` as transforms that would come later. Histograms need
a way to quantise a numeric field before aggregating counts or sums. M37 adds `bin` to the closed
transform set: `{ "type": "bin", "field": "...", "step": n, "as": "..." }`.

## Decision

- Spec (`spec.rs`): `Transform::Bin { field: String, step: f64, output: String }` with serde
  rename `as` on `output`; JSON shape `{"type":"bin","field":"sales","step":5,"as":"bucket"}`.
  `step` must be a finite positive number.
- Evaluation (`data.rs`): in transform order, each row receives `output` = lower bin edge
  `floor(value / step) * step` of the numeric `field`; the source field is preserved when
  `output != field` (when `output == field`, the field is overwritten). `-0.0` normalises to
  `0.0`; row ids, order and row count are unchanged, and non-finite results are refused.
- Validation (`validate.rs`): new codes `invalid_bin_step` (step `.step`),
  `empty_bin_output` (`as`), `duplicate_bin_output` (`as`, when `output != field` collides with an
  existing schema field), and `bin_requires_numeric` (`field`, when the input profile has
  non-numeric values); missing/empty input fields use the existing field diagnostics. The schema
  gains `output` as a numeric field (same type as input), so following transforms, encoding and
  aggregation validate against it.
- Wasm parity mounts a `bin` + `aggregate` histogram spec (`bin sales step 5 as bucket`, then
  `group_by [bucket]` count `as n`), checks the scene snapshot rows/marks and accessible table
  (122 checks total).

## Consequences

- Histograms are expressible in the grammar (`bin` then `aggregate`), and bins can feed any
  encoding or later `bin`/`aggregate` step without changing existing transforms or schemas.
- Native tests `tests/m37.rs` cover lower-edge binning with preserved originals and JSON spelling
  round-trip, negative/zero floor and in-place overwrite, histogram aggregation and bar scene,
  and validation diagnostics (168 tests total); workspace clippy, wasm32 clippy, wasm build and
  parity (122 checks) pass.
