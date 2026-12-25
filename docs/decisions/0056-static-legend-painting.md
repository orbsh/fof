# 0056 — Static legend painting

Status: **Accepted** (2026-12-24).

## Context

The legend is host-rendered from `Controls.legend` and `Scene::legend_layout` (ADR 0002/0019),
so static SVG/PNG exports contained only the paint list and no legend. Hosts exporting a figure
had to reconstruct legend primitives themselves from layout boxes and style tokens.

## Decision

- Core `Scene::legend_elements(style, origin, orientation) -> Vec<Element>` (`chrome.rs`) emits
  paint primitives for the laid-out legend using the same boxes/origin/orientation as
  `legend_layout`:
  - per entry: a `Rect` swatch at `swatch_x/swatch_y/swatch_size` and a `Text` label
    (`Start`-anchored at `swatch_x + swatch_size + font_size * 0.5`, vertically centred on the
    entry box, `size = font_size`);
  - visible entry: swatch filled with the entry colour (or `style.text_color` when absent),
    label `style.text_color`;
  - hidden entry: hollow swatch filled `None` with `style.axis_color` stroke and
    `style.axis_width` width, label `style.axis_color`.
- Core static exports with legend append these elements to the scene paint list:
  - `to_svg_with_legend(scene, style, origin, orientation) -> String` (reuses `elements_to_svg`);
  - `to_png_with_legend(scene, style, font_data, origin, orientation) -> Result<Vec<u8>, PngError>`
    (reuses `elements_to_png`, feature `png`).
- Wasm exports mirror the core:
  - `svg_legend(ctx, origin_x, origin_y, horizontal) -> string`;
  - `png_legend(ctx, fontData, origin_x, origin_y, horizontal) -> Uint8Array`;
  unknown context rejects and invalid font rejects as `png` does.
- Parity checks hidden/visible legend SVG labels and hollow swatch, PNG legend size/signature
  larger than plain PNG, and unknown-context rejection (156 checks total).
- Native tests `tests/m50.rs` cover layout/style equality for visible and hidden entries,
  vertical/empty cases, SVG inclusion/escaping and PNG rasterized swatch pixel plus invalid font
  (212 tests total).

## Consequences

- Static exports can match the canvas legend without duplicating layout metrics; existing
  `to_svg`/`to_png` remain unchanged (no legend) so callers choose whether to reserve space and
  place the legend.
- Workspace clippy, wasm32 clippy, wasm build and parity (156 checks) pass.
