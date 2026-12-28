# 0015 — Mark vocabulary completion: rect, rule, text and the text channel

Status: **Accepted** (2026-12-24); the `rect` and `rule` sections are **superseded by ADR 0111** (removed from the 2D mark vocabulary; the `text` mark and text channel stand).

## Context

ADR 0003 left `rect`, `rule` and `text` for later, alongside a `text` channel. M9 adds them to
the closed vocabulary and to the renderer, keeping the same orthogonal seams: marks stay
coordinate/mark/scale driven, channels stay typed and validated, and unsupported combinations are
refused with paths.

## Decision

- `Mark` gains `Rect`, `Rule` and `Text`.
- `Encoding` gains `text: Option<Channel>` (`scale` must be `band`, like `shape`). Validation
  checks the field like any other channel; `Scene.scales` reports a `text` `ScaleInfo` with the
  field's discrete domain. A `text` channel is accepted only on the `Text` mark; a `Text` mark
  requires one (errors at `encoding.text` and `mark` respectively).

### rect

- `rect` draws one band cell per row: both `x` and `y` must be `band` scales; the cell spans the
  two band edges (the heatmap case). Colour uses the normal colour scale (discrete or continuous),
  series overrides, selection/hover highlighting; geometry is `Geometry::Rect` and hit testing is
  rectangle-based.
- Non-band axes are refused at `mark` ("rect requires band scales on both x and y"). Stacking,
  dodge (refused with `transforms[i]`), non-cartesian coordinates, `shape` and `size` are refused
  by the existing rules.

### rule

- `rule` draws a reference/threshold line spanning the full plot: one position axis must be
  `band` or `point`, the other must be `linear` or `log`. With a linear/log `y` and band/point
  `x` each row draws a horizontal line across the plot at its `y` value; with a linear/log `x`
  and band/point `y` it draws a vertical line across the plot height at its `x` value.
- Both-continuous or both-discrete position axes are refused at `mark`. The line uses the row's
  colour/stroke token (`Style.stroke_width`), honours series overrides and selection/hover flags,
  and emits `Geometry::Polyline` (two points) for hit testing.

### text

- `text` places a label at the row's position: `x` and `y` accept any position scale, the label
  string comes from the `text` channel's field (`Datum::label`). The paint element is
  `Element::Text` with `TextAnchor::Middle` and `Style.font_size`; fill uses the normal colour
  scale/series overrides and selection/hover highlighting.
- Dodge offsets apply as for points; `shape`/`size`/stacking/non-cartesian coordinates are refused
  by the existing rules. The geometry is `Geometry::Text { x, y }`; hit testing accepts a hit
  within the explicit tolerance of the anchor.

### Shared plumbing

- Renderer dispatch groups rows by effective mark as in M7, so per-series mark overrides can mix
  `rect`/`rule`/`text` with other cartesian marks (subject to each mark's scale rules and the
  dodge/stack refusal rules).
- `Geometry::Text` is translated by small-multiples composition like the other geometry.
- All three marks emit ordinary `MarkGeometry` records with row ids, series, selection/hover
  flags, so events, readouts and paint backends keep the same contract.

## Consequences

- The mark vocabulary declared in ADR 0003 is complete for the cartesian surface; non-cartesian
  coordinates still support only bar/point/line/area.
- Time scales, an explicit sequential colour palette token and polar label collision handling
  landed in M10/M11; cross-chart linkage landed in M13 (ADR 0019). The acc direct text bridge
  and row insertion/removal transitions remain open.
