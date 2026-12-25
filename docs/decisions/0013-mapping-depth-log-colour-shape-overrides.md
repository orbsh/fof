# 0013 — Mapping depth: log scales, continuous colour, shape channel and per-series mark overrides

Status: **Accepted** (2026-12-24).

## Context

M7 closes the remaining data-mapping seams left open by earlier milestones: the `log` scale
promised by ADR 0003, the linear colour scale and `shape` channel accepted by validation since
M1/M6, and the per-series `mark` override carried in `ReaderState::overrides` since M3 (refused
loudly there). Time scales, extra marks and polar chrome remain later work.

## Decision

### Log scale

- `ScaleType::Log` is available on `x`, `y` and continuous `color` channels. It requires numeric,
  strictly positive values; validation reports `scale_requires_numeric` or
  `scale_requires_positive` at the channel's `field` path.
- Mapping is natural-log over the positive domain, with the same range endpoints as linear axes.
  A zero-width domain expands to `[min/10, max*10]`. Ticks are powers of ten inside the domain
  (thinned to about ten when the domain spans more than ten decades), formatted by the shared
  number formatter.
- Bars, areas, stacking, dodging, brushes and theta/polar coordinates keep requiring linear
  positional axes; their existing rules refuse a log positional scale rather than silently
  approximating it. `line` accepts a linear or log `y`; `point` accepts log on either position.
  Data↔pixel mapping remains linear-only (`pixel_at_value`/`value_at_pixel` return `None` on a
  log channel).

### Continuous colour

- A `color` channel with `linear` or `log` scale builds a continuous colour scale over the
  numeric field, using `Style.sequential_colors` when set (M11, ADR 0017) or `Style.series_colors`
  as evenly spaced gradient stops (RGB interpolated,
  endpoints exact). The colour domain is computed over all rows (hidden series do not shift the
  gradient), and `Scene.scales` reports `Continuous` domain plus ticks (normalised `0..1` position).
- A discrete `color` channel (or the declared series field when no colour channel is present)
  keeps the M2 categorical palette behaviour, now also built from all rows so hiding a series
  does not recolour the others.
- Line/area still require the colour field to be the declared series field.

### Shape channel

- The `shape` channel is a band scale on `point` marks only; using it on any other mark (including
  through a per-series mark override) is refused at `encoding.shape`.
- Distinct field values are assigned in first-appearance order to the fixed shape sequence
  `circle`, `square`, `triangle`, `diamond`. More than four distinct values are refused at
  `encoding.shape.field` in this revision (no silent cycling). The mapping is exported as
  `Scene.shapes` (`ShapeEntry { label, shape }`) and as a `shape` `ScaleInfo`; points emit the
  corresponding `Circle`/`Rect`/`Polygon` geometry and paint elements. Polar point marks use the
  same mapping.

### Per-series mark overrides

- `SeriesOverride.mark` differing from the effective mark now renders a mixed-mark figure: rows
  are grouped by their effective mark and each group is rendered by the matching renderer with
  the shared position scales, colour scale and shape map.
- Each override mark is checked against the shared scales with the same rules as a base mark
  (e.g. `bar` needs one band and one linear position, `line` needs linear/log y and series-field
  colour); failures point at `state.overrides[i].mark`.
- Mixed mark overrides are refused together with stacking and in non-cartesian coordinates in
  this revision (both refusals point at the override path). Dodge and smooth remain usable with
  overrides. `Controls.mark` still reports the effective base mark.

## Consequences

- The grammar's declared channels and scales are all usable: only time scales, the future mark
  vocabulary (`rect`, `rule`, `text`), polar grid/label chrome and animation remain outside the
  current surface.
- Continuous colour uses the existing series palette as stops, so hosts control gradient colours
  through the same `Style` token; a dedicated sequential-palette token is not added yet.
- Shape mapping is a fixed four-shape vocabulary; extending it means extending the sequence and
  the contract.
