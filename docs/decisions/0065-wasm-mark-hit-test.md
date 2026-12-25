# 0065 — Wasm mark hit testing export

Status: **Accepted** (2026-12-24).

## Context

Core `Scene::hit_test` / `Scene::hit_test_all` resolve view-space pointer positions against mark
geometry, and wasm already exposed `axis_hit` and `legend_hit` for chrome. There was no wasm
export for mark hits, so browser hosts had to reimplement geometry tests to find the hovered
row (for selection, tooltips or keyboard focus). M59 adds `mark_hit` and `mark_hits` to the wasm
carrier.

## Decision

- Wasm (`crates/fof-wasm/src/lib.rs`):
  - `mark_hit(id, x, y, tolerance) -> { mark, row_id, series } | null` forwards
    `Scene::hit_test` (topmost hit, later marks on top);
  - `mark_hits(id, x, y, tolerance) -> [{ mark, row_id, series }]` forwards
    `Scene::hit_test_all` (all hits in draw order); tolerance is clamped to non-negative by core;
  - unknown context errors with `fof: unknown context {id}` like other queries.
- No core API changes: the export is a thin JSON bridge over existing hit-test methods.
- Native tests `tests/m59.rs` cover overlapping point marks (draw order with per-mark series
  labels and topmost selection) and explicit tolerance behavior (miss outside radius plus
  widened tolerance hit).
- Wasm parity mounts an overlapping two-series point spec on `#host6` and checks topmost hit,
  all-hits order, miss/empty list and unknown-context rejection (176 checks total).

## Consequences

- Hosts can implement mark hover/click directly from `mark_hit`/`mark_hits` without duplicating
  geometry logic; tooltips stay explicit (`tooltip(ctx, row_id, x, y)` takes the resolved row).
- Workspace clippy, wasm32 clippy, wasm build and parity (176 checks) pass; native 239 tests.
