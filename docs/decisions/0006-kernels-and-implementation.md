# 0006 — Kernels and implementation split

Status: **Accepted** (2026-12-24).

## Context

A visualization library needs both a model (the semantics of scales, marks, layout and
interaction) and lower-level geometry/raster/text primitives. Owning the model is what makes the
external interface wide and orthogonal; owning pixel rasterization and font shaping would add
large maintenance surface that good Rust crates already cover.

## Decision

- **Owned by FoF (the model):** scale and tick algorithms, layouts (stack, dodge, polar), mark
  geometry, hit testing, the state machine, the scene graph and the schema.
- **Borrowed kernels:** `kurbo` (paths/curves), `peniko` (colour), `tiny-skia` (CPU raster;
  settled 2026-12-24), `ab_glyph` (glyph raster; `cosmic-text` if complex shaping is needed),
  `image`/`png` (PNG output). `plotters` 0.3.7 is reference/fallback only.
- **Backends:** canvas 2D in the host (browser), an SVG text writer, a PNG raster for native/SSR
  and headless tests. Fonts and text measurement come in through the paint seam.
- **Tests:** native headless layout/scene snapshots, hit-test tests and PNG goldens; the core
  needs no browser.

The raster kernel is settled: `tiny-skia`. The text-shaping choice (`ab_glyph` alone vs
`cosmic-text`) stays open; the seam design does not depend on it.

## Consequences

- The spec, scene and interaction model can be implemented and tested before a raster/text kernel
  is pinned.
- Backends stay swappable because the scene and paint list are data contracts (ADR 0004).
- Kernel crates must remain wasm-compatible; a kernel that is native-only cannot be the only
  raster or text path.
