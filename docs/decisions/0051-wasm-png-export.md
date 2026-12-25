# 0051 — Wasm PNG export

Status: **Accepted** (2026-12-24).

## Context

M41 exposed SVG export through the wasm carrier, and core `to_png` has rasterized scenes via
`tiny-skia` + `ab_glyph` since M19, but browsers could still only read canvas pixels. M45 adds a
wasm `png(ctx, fontData)` export over the core rasterizer so hosts can download or upload PNG
bytes without re-rasterizing the paint list.

## Decision

- `fof-wasm` enables the core `png` feature and exports
  `png(ctx, fontData) -> Uint8Array`:
  - takes caller-supplied font bytes (same contract as core `to_png(scene, font_data)`);
  - returns PNG bytes as `js_sys::Uint8Array`;
  - rasterizes the context's current scene (including selection/hover/focus colours, hidden
    series and style/background);
  - invalid font data rejects with `fof: invalid font: ...`; unknown context rejects with
    `fof: unknown context {id}`.
- Parity decodes a tiny embedded 400-byte test font, rasterizes the line-series scene, and checks
  the PNG signature, IHDR width/height (400×300), invalid-font rejection and unknown-context
  rejection (143 checks total).
- Native tests `tests/m45.rs` check PNG signature and IHDR dimensions plus decode round-trip,
  focus-colour pixels in the rasterized output and `PngError::InvalidFont` for bad font bytes
  (195 tests total).

## Consequences

- Browser hosts get the same export modes as core (`svg`, `png`, `scene_json`), with fonts
  supplied by the host rather than bundled into the module.
- The wasm bundle grows from ~1.5 MB to ~2.2 MB due to `tiny-skia`/`ab_glyph`/`png`; workspace
  clippy, wasm32 clippy, wasm build and parity (143 checks) pass.
