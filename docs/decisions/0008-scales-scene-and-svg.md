# 0008 — Scales, layout, scene graph and the SVG backend (M2)

Status: **Accepted** (2026-12-24, implemented in `crates/fof`). Implemented in `data.rs`,
`scale.rs`, `scene.rs`, `svg.rs`, `png.rs`; verified by `cargo test --features schema,png` (33
tests) and clippy clean.

## Context

With the typed spec (ADR 0007) in place, a figure can be computed. The model must stay readable
from outside: scale domains, ticks, axes and every mark's geometry are data in the scene, not
private state. The engine derives domains and pixel positions from the evaluated rows, so every
such derivation is a fixed rule in this contract and is reported in the scene readout.

## Decision

**Evaluation.** `build_scene(spec, view, style)` first validates the spec, then evaluates the
transform pipeline on the inline rows:

- `filter`, `sort` (stable, keys applied in order) and `aggregate` are executed. Group order is
  first-appearance order; `aggregate` output rows take deterministic ids (`group` value labels
  joined by U+001F, or `all` for no `group_by`).
- `stack`, `dodge` and `smooth` are typed in the grammar but not implemented in this revision;
  the scene builder refuses them with a render error at `transforms[i]` instead of ignoring them.
- Field values become `Datum` (null / bool / number / string); numbers are `f64` for geometry.
  Ordering across kinds is null < bool < number < string.

**Scales.**

- Linear domains are the exact data extent; `bar` (on its linear position axis) and `area`
  (on `y`) include zero in the domain. A zero-width linear domain expands by ±0.5. The range maps
  linearly onto the plot rectangle (`x` left→right, `y` bottom→top).
- Linear ticks are multiples of a nice 1/2/5 step inside the domain, five steps target; labels
  drop trailing zeros.
- Band scale: `step = span / n`, the band occupies 90% of its step centred in it (constant
  `BAND_OCCUPANCY = 0.9`), no outer padding.
- Point scale: `n` categories at equal steps with half-step margins, each centred in its step.
- Discrete domains keep first-appearance order from the evaluated rows.
- A linear `size` scale maps its data extent onto `Style::size_range` (point radius).

**Layout.** The caller supplies the view (`width`, `height`) and margins (`Margin`); M2 does not
measure label text to derive margins. The plot rectangle is the view minus the margins. There are
no hidden layout constants.

**Marks and marks' requirements.**

- `bar`: exactly one of `x`/`y` is `band` and the other is `linear` (vertical or horizontal bars);
  the rectangle spans the band and runs from zero to the value.
- `line` and `area`: `y` must be linear. Rows are grouped by the declared `series` field when
  present (first-appearance group order; row order inside a group is the evaluated order);
  without `series` all rows form one path. `area` is closed to the `y = 0` baseline.
- `point`: `x` and `y` may use any position scale; radius comes from `style.point_radius`, or
  from the `size` channel when declared (its linear scale maps onto `style.size_range`).
- `color`: a `band` channel maps categories in first-appearance order cyclically onto
  `style.series_colors`; when no `color` channel is declared, the declared `series` field assigns
  the palette instead, and with neither the first palette colour is used. For `line`/`area` the
  colour field must be the declared series field. A linear `color` scale is refused.
- `shape` is refused in this revision; `size` on non-point marks is refused.
- Every refusal is a `SceneError::Render { path, message }`; invalid specs return
  `SceneError::Invalid` with all validation diagnostics.

**Style tokens.** All colours, font family, font size, stroke widths, tick length, label gap,
point radius/size range and background come from `Style`; the core contains no colour literals.
Elements carry resolved `Color` values from those tokens.

**Scene and paint list.** `Scene` carries `width`, `height`, `scales` (`ScaleInfo` with channel,
scale type, domain, optional numeric range and ticks), `axes` (`AxisInfo` with line and tick
geometry/labels), `marks` (`MarkGeometry` with mark kind, row ids, series and `Geometry`), the
flat paint list `elements` (`Rect`, `Line`, `Polyline`, `Polygon`, `Circle`, `Text`), and a
`Readout` (`rows_in`, `rows_out`, `marks`, `empty_reason`).

**Axes.** The x axis runs along the plot bottom with ticks from the x scale (category centres for
band/point); the y axis runs along the left edge with ticks from the y scale. Tick marks have
`Style::tick_length`; labels sit `Style::label_gap` past the tick end, middle-anchored on x and
end-anchored on y. Axis titles and grid lines are not part of this revision.

**SVG backend.** `to_svg(scene, style)` paints `scene.elements` as an SVG document: background
rect, axis lines/ticks/labels, then marks; font family comes from `Style`; coordinates round to
two decimals; text and attributes are XML-escaped; text uses `dominant-baseline="central"`.

**PNG backend.** `to_png(scene, font_data)` (behind the `png` feature) rasterizes the same
`scene.elements` with `tiny-skia` to an RGBA PNG via `Pixmap::encode_png`. Shapes are filled or
stroked with anti-aliasing (round caps and joins for lines/polylines). Text glyphs are rasterized
with `ab_glyph` — the caller supplies the font bytes (the host resolves the font token); the
layout applies per-char advances and kerning, anchors text at start/middle/end using the measured
text width, and treats the element's `y` as the vertical centre (matching SVG's
`dominant-baseline="central"`); glyph coverage is alpha-blended over the premultiplied pixmap.
No background element means a transparent canvas. `font_family` is not consulted in PNG; the
font bytes are the resolved font. A non-font byte slice returns `PngError::InvalidFont`, an
out-of-range scene dimension returns `PngError::InvalidSize`, and encoder failures return
`PngError::Encode`.

## Consequences

- Scales, ticks, axes and mark geometry can be asserted without pixels; SVG and PNG output are
  thin deterministic projections of the same paint list.
- Fixed rules (zero inclusion, ±0.5 degenerate domain, 90% band, category order, palette cycle)
  are contract, not preferences; swapping them is an ADR change.
- PNG text depends on the caller's font bytes; `ab_glyph` rasterizes glyphs without complex
  shaping (CJK and Latin labels work with a font that has the glyphs; Arabic/Indic shaping would
  need `cosmic-text`).
- Layout transforms (`stack`, `dodge`, `smooth`) and `shape`/continuous colour wait for later
  milestones; until then they fail loudly.
