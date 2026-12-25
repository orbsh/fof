# 0088 — Running product transform

Status: **Accepted** (2026-12-24).

## Context

`cumsum`/`cummax`/`cummin` cover additive and extrema running values per series; M82 adds
`cumprod`, `{"type":"cumprod","field":"factor","as":"compound"}`, for compound growth factors.

## Decision

- Spec (`spec.rs`): `Transform::Cumprod { field, output }`.
- Evaluation (`data.rs`): rows are grouped by the declared `series` field (whole table when no
  series) in row order; each row writes a running product of numeric inputs, checked finite;
  row ids, order and other fields unchanged; `as` may equal `field`.
- Validation (`validate.rs`): new codes `cumprod_requires_numeric` (`field`),
  `empty_cumprod_output` (`as`), `duplicate_cumprod_output` (`as`); output profile numeric for
  all rows.
- Wasm parity mounts a five-row two-series line spec on `#host6` checking products
  (`2,4,6,8,3`) and a non-numeric validation diagnostic `cumprod_requires_numeric` (226 checks
  total).
- Native tests `tests/m82.rs` cover per-series running product plus JSON round-trip, whole-table
  in-place output, and numeric/empty/duplicate diagnostics (307 tests total).

## Consequences

- Specs can draw compounded series directly without host-side transform code.
- Workspace clippy, wasm32 clippy, wasm build and parity (226 checks) pass.
