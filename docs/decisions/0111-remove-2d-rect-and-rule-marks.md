# 0111 — Remove rect and rule from the 2D mark vocabulary

Status: **Accepted** (2026-12-28).

## Context

ADR 0015 added `rect` (band × band heatmap cell) and `rule` (full-plot threshold line) to the
2D mark vocabulary. In practice neither is a 2D chart mark:

- A 2D dataset has two position dimensions. A heatmap needs a third value dimension (x × y →
  colour/size); the `rect` cell is only its discrete grid renderer and belongs to a future 3D
  data mark (where discrete/dense data can use grid cells and continuous/sparse data can use
  decaying radial kernels).
- A `rule` draws a constant reference/threshold line across the plot; it carries no series
  relationship. It is an annotation/reference line, not a data mark.
- Because ordinary bar/line specs cannot satisfy the scale requirements of `rect`/`rule`,
  the universal mark picker silently fell back to `bar`/`line`, making the options look
  identical to the user.

## Decision

Remove `Rect` and `Rule` from the 2D `Mark` enum and all 2D mark surfaces:

- `Mark` is now `bar`, `line`, `point`, `text`.
- Delete `render_rect` / `render_rule`, their validation branches, `choose_mark` fallbacks,
  `ChartControls`/`Scene.controls` options and wasm handling (wasm follows the enum).
- Heatmap/grid cells are deferred to the future 3D data mark; reference lines are deferred to
  an annotation/overlay layer rather than being marks.
- `line`/`bar` keep their surface options; `point`/`text` support fill only, `bar`/`line`
  support fill and stroke.

## Consequences

- The 2D mark picker no longer advertises options that always fall back to another mark.
- Existing specs using `mark: rect` or `mark: rule` no longer parse; no gallery example or
  production spec used them (only removal tests).
- ADR 0015's `rect`/`rule` sections are superseded for the 2D grammar; its `text` mark and
  text channel decision stands.
- Three-dimensional data marks are not limited to heatmaps; when 3D data support lands, the
  mark set can cover tile grids/density kernels, coloured/sized 3D scatter, surfaces and 3D bars.
