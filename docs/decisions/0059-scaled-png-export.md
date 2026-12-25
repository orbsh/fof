# 0059 — Scaled PNG export

Status: **Accepted** (2026-12-24).

## Context

Print and high-DPI hosts need PNG output larger than the logical view size, while the paint list
and style tokens stay in view pixels. M53 adds a multiplicative export scale to the PNG backend
without changing scene geometry, hit testing or the existing unscaled exports.

## Decision

- Core `Element::scaled(factor)` (`scene.rs`) returns a copy with every coordinate, length
  (rect width/height, circle radius), stroke width and text size multiplied by `factor`; colours,
  anchors and text content are unchanged.
- Core PNG backend (`png.rs`, feature `png`):
  - `to_png_scaled(scene, font_data, scale) -> Result<Vec<u8>, PngError>` — scales each scene
    paint element and rasterizes at `scene.width * scale` × `scene.height * scale`;
  - `to_png_with_legend_scaled(scene, style, font_data, origin, orientation, scale)` — appends
    `legend_elements` at the unscaled origin, then scales the combined paint list;
  - `scale` must be finite and positive; otherwise `PngError::InvalidSize("export scale {scale}
    must be a positive finite number")`. Unscaled `to_png`/`to_png_with_legend` are unchanged.
- Wasm exports:
  - `png_scaled(ctx, fontData, scale) -> Uint8Array`;
  - `png_legend_scaled(ctx, fontData, origin_x, origin_y, horizontal, scale) -> Uint8Array`;
  invalid scale, invalid font and unknown context reject consistently with `png`.
- Parity checks 2× scaling (800×600 IHDR), scaled legend export larger than scaled plain export,
  invalid-scale rejection and unknown-context rejection (163 checks total).
- Native tests `tests/m53.rs` cover 2× rasterized bar dimensions/pixels, scaled legend swatch
  pixels plus invalid scale errors (`0`, negative, NaN, infinity), and `Element::scaled` across
  every element variant including stroke widths and text size (222 tests total).

## Consequences

- Hosts can request 2×/3× PNG exports without changing view geometry or spec margins; SVG stays
  vector-scalable and needs no scale parameter.
- Workspace clippy, wasm32 clippy, wasm build and parity (163 checks) pass.
