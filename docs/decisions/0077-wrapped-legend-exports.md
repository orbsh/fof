# 0077 — Static exports with wrapped legend layout

Status: **Accepted** (2026-12-24).

## Context

M68 added wrapped horizontal legend layout (`legend_layout_wrapped` / `legend_elements_wrapped`),
but static SVG/PNG exports still accepted only the single-row/vertical `legend_*` helpers. M71
adds wrapped legend variants for static exports so exported images match the wrapped layout
used on screen.

## Decision

- Core SVG (`svg.rs`): `to_svg_with_legend_wrapped(scene, style, origin, max_width)` appends
  `legend_elements_wrapped` to the scene elements and serializes as SVG; re-exported from the
  crate root.
- Core PNG (`png.rs`, `png` feature): `to_png_with_legend_wrapped(scene, style, font_data,
  origin, max_width)` and `to_png_with_legend_wrapped_scaled(..., max_width, scale)` append the
  wrapped legend elements and reuse the existing PNG rasterizer (scale validated by the
  existing scale rules); re-exported from the crate root.
- Wasm (`crates/fof-wasm/src/lib.rs`): `svg_legend_wrapped(id, origin_x, origin_y, max_width)`,
  `png_legend_wrapped(id, font_data, origin_x, origin_y, max_width)` and
  `png_legend_wrapped_scaled(id, font_data, origin_x, origin_y, max_width, scale)`; unknown
  contexts reject like the existing export functions.
- Native tests `tests/m71.rs` verify wrapped SVG row placement versus the single-row export,
  wrapped PNG second-row swatch pixels, scaled wrapped PNG dimensions/pixels and invalid scale
  rejection (274 tests total).
- Wasm parity mounts the four-series wrapped legend spec on `#host6` and checks the wrapped SVG
  row text and wrapped/scaled PNG dimensions/signature (204 checks total).

## Consequences

- Hosts exporting SVG/PNG can use the same wrapped legend geometry as interactive rendering;
  existing export functions keep their signatures and behavior.
- Workspace clippy, wasm32 clippy, wasm build and parity (204 checks) pass.
