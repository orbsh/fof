# 0012 — Carriers, non-cartesian coordinates, layout polish and small multiples

Status: **Accepted** (2026-12-24).

## Context

M6 closes the remaining layout and carrier seams on the typed core: serialization carriers from
ADR 0005, coordinate systems declared in ADR 0003 (`cartesian`; `theta` and `polar` come later),
the layout transforms deferred from M2/M3 (`smooth`, `dodge`, stacked area), and small multiples
as composition of figures rather than a grammar feature.

## Decision

### Carriers

- **acc binary** is the optional `acc-carrier` feature. Closed grammar types derive
  `acc_derive::AccWire` beside the serde derive and travel through `acc::encode_frame` /
  `acc::decode_frame`; open row records keep using the self-describing `acc::Value` layer, so a
  generic decoder can read rows without FoF's schema. Exports cover spec, data, delta, reader
  state and color.
- **JSON text** is the optional `json` feature, producing compact JSON text for the same typed
  values (spec, data, delta, state, color, style, margin). It uses `serde_json` only inside that
  feature; the core crate and the acc carrier stay `serde_json`-free. Row fields are `acc::Value`
  and serialize through acc's optional serde bridge.
- acc's direct JSON text converter (`encode_json_with_spec` / `decode_json_with_spec`) consumes
  `acc::typed::Spec`; the bridge from FoF's `AccWire` descriptor landed in M23 (ADR 0029:
  `acc_json_spec_from_descriptor` / `acc_json_spec` / `acc_json_state_spec`; enums, tuples and
  open values map to `variant`). JSON text still serializes the typed values directly with
  `serde_json`; the acc binary frame remains the canonical wire.

### Non-cartesian coordinates

- `Coordinate` gains `theta` and `polar`; reader state can switch coordinates when the spec's
  `presentation.coordinates` lists them (ADR 0009).
- **`theta`** is the pie/rose coordinate for `bar`: `x` is a band scale laid out radially from the
  plot centre (each band occupies its band edges, so a single category is an annular sector with
  the standard band padding), and `y` is a linear scale turned into angle, starting at the top
  (`-π/2`) and running clockwise for a full turn. Stacking on `y` splits a band's angle span into
  consecutive sectors.
- **`polar`** turns `x` into angle (band or point positions, or linear fractional positions) and
  `y` into radius: `bar` uses a band `x` and linear `y` (annular sectors), `point` places a circle
  at the radial point, `line` draws a radial polyline, `area` fills the radial polygon (stacked
  area fills between the top and base radial curves).
- Both coordinates require a linear `y` scale, non-negative `y` values, and include zero in the
  `y` domain; scales are built with normalized `0..1` ranges and the plot radius is half the
  smaller plot side. There is no polar grid or axis chrome in this revision (`Scene.axes` is
  empty); data↔pixel linear mapping stays cartesian-only and returns `None` here.
- Bar marks gain `Geometry::Wedge` (centre, inner/outer radius, angle span); the paint list emits
  the wedge as a polygon, and hit testing tests the annular sector with the explicit tolerance.
  `Scene.coordinate` exposes the effective coordinate.

### Layout polish

- **Smooth** evaluates as a per-series three-row moving average in row order (across all rows when
  no series is declared); non-numeric values are rejected with `transforms[i].field`.
- **Dodge** places bars side by side inside the band (or shifts point/line/area positions inside
  the band/point step) using the visible series order; it requires a band or point position scale,
  refuses combination with stack, and is cartesian-only (a non-cartesian dodge is rejected with
  the transform path).
- Bar stacking supports positive and negative values (negatives stack below zero); line and area
  may be stacked too, with area polygons spanning the top and base curves. Only one stack axis
  applies and the category axis must be a band/point scale.

### Small multiples

`small_multiples(spec, data, state, facet_field, view, layout, style)` partitions rows by the
first-appearance order of a scalar facet field, builds one complete scene per panel with the same
spec, state, view and style, and lays panels into a `GridLayout { columns, gap }`. The result is a
`Composition` with panel records (key, cell, local scene), translated elements and translated
marks; `Composition::to_svg(style)` and `Composition::to_png(font_data)` reuse the existing
backends through the shared paint-list writers. Facets remain outside the grammar.

## Consequences

- A single typed model is serializable through acc frames, JSON text and the wasm JS-value
  boundary without a second state model; the direct acc text path is the one outstanding carrier
  optimization.
- Theta/polar have geometry and hit testing but no axis/grid chrome yet; donut inner radius and
  label placement remain open layout work.
- Smooth is a simple moving average, not a curve fit; dodge is a deterministic cell split, not a
  general collision solver.
