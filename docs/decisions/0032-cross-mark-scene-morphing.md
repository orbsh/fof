# 0032 — Cross-mark scene morphing

Status: **Accepted** (2026-12-24).

## Context

M25 added the `Geometry::morph` primitive. M26 wires it into paint elements and built scenes so
a host can render a cross-mark frame (for example a bar chart morphing into a point chart) from
two built scenes.

## Decision

- `Element::morph(&self, other: &Element, t: f64) -> Element`:
  - same-kind elements interpolate geometry: `Rect`/`Line`/`Circle`/`Text` fieldwise (text
    content, anchor, size and paint tokens follow `other`), `Polyline`/`Polygon` pointwise when
    counts match and by arc-length resampling otherwise, then painted with `other`'s tokens;
  - cross-kind elements convert both sides to `Geometry` and use `Geometry::morph`; the result
    uses `other`'s fill (falling back to its stroke or black), stroke and stroke width, with a
    minimum stroke width of 1 for stroked results.
- `Scene::morph(&self, other: &Scene, t: f64) -> Result<Scene, SceneError>`:
  - refuses with `SceneError::Render` when width/height differ (path `morph`), mark counts differ
    (`morph.marks`), or element counts differ (`morph.elements`);
  - pairs marks and elements by index, morphs every mark geometry with `Geometry::morph` and
    every paint element with `Element::morph`;
  - the returned renderable `Scene` takes `other`'s metadata (scales, axes, shapes, controls,
    readout, rows, encoding, coordinate, mark kinds, selection/hover flags and paint tokens) so
    SVGs/PNGs consume it directly.
- `Transition` still requires identical non-data spec structure and remains the row-driven
  data transition; cross-mark animation is host-driven: build the two scenes and call
  `Scene::morph(from_scene, to_scene, t)` per frame.

## Consequences

- Bar→point scenes with matching mark/element counts morph both mark geometries and all paint
  elements (including axis chrome) into a renderable intermediate scene; identical scenes return
  unchanged.
- Scenes with different mark or element counts (for example line-vs-bar where one side has one
  polyline and the other one rect per row, or different tick counts) are refused with explicit
  `morph.marks`/`morph.elements` diagnostics instead of silently mispairing elements.
- `tests/m26.rs` covers bar→point scene morphing, error paths for dimension/mark/element
  mismatches, element-level same-kind/cross-kind morphing and identical-scene stability
  (136 native tests total); wasm parity remains 75 checks.
- A `Transition`-level wrapper for different non-data specs and the fluxen wasm build step
  remain open.
