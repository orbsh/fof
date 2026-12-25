# 0014 — Axes and grid chrome: cartesian grid, polar axes and theta donut hole

Status: **Accepted** (2026-12-24).

## Context

M8 fills the visual chrome gap left after the coordinate work in M6: cartesian figures had axes but
no optional grid, theta/polar figures had geometry but no axes, grid or labels, and theta bars had
no donut control. All chrome is controlled through `Style`, keeping the paint seam (ADR 0004)
free of host-specific tokens.

## Decision

### Style tokens

- `Style.grid_color: Option<Color>` (default `None`) and `Style.grid_width: f64` (default `1.0`).
  A grid is drawn only when `grid_color` is set; `grid_width` must be finite and positive in that
  case (error path `style.grid_width`).
- `Style.donut_hole: f64` (default `0.0`) is the inner hole fraction of theta bar rings and must
  be finite in `[0, 1]` (error path `style.donut_hole`).
- The new fields carry serde defaults so existing style payloads (wasm/JSON boundary) remain valid.

### Cartesian grid

When `grid_color` is set, cartesian scenes emit a grid line per position tick inside the plot
(`x` ticks as vertical lines, `y` ticks as horizontal lines) with `grid_width`, behind the axes and
marks. Without `grid_color`, no grid elements are emitted.

### Polar axes and chrome

- Non-cartesian scenes draw an outer ring at the plot radius in `axis_color`/`axis_width`.
- Angular ticks are placed around the ring in the coordinate's angular direction: `polar` uses the
  `x` scale ticks, `theta` uses the `y` scale ticks (both normalised `0..1`, starting at the top,
  clockwise). Each tick gets a short radial tick mark and a label just outside the ring.
- Radial ticks run along the east ray (angle 0): `polar` uses the `y` scale ticks, `theta` uses
  the `x` scale ticks. Each tick gets a short perpendicular mark and a label to its right.
- When `grid_color` is set, polar scenes additionally draw spokes at angular ticks and concentric
  grid rings at non-zero radial ticks using `grid_width`.
- The readout is exported as `Scene.polar_axes: Option<PolarAxes>` (`center`, `radius`,
  `angular: Vec<PolarTick>`, `radial: Vec<PolarTick>` with label, optional numeric value,
  normalised position and anchor point). `Scene.axes` remains empty for non-cartesian scenes and
  `Scene.polar_axes` is `None` for cartesian scenes.

### Theta donut hole

For `theta` bar marks the radial band edges are compressed into `[donut_hole, 1]` of the plot
radius: `r = (hole + fraction * (1 - hole)) * radius`. With `donut_hole = 0` the geometry is the
M6 pie/rose band; a non-zero hole leaves a ring around the centre. Other coordinates ignore the
token.

## Consequences

- Grid lines and polar chrome are optional, style-driven and part of the paint list, so SVG, PNG
  and the canvas carrier inherit them without backend changes.
- Polar label anchor placement is a simple middle-anchor rule; label collision avoidance and
  radial-label angle selection are added in M11 (ADR 0017: direction-aware anchors, deterministic
  outward/ray pushes with placed label positions reported on `PolarTick`); radial-label angle
  selection beyond the east ray remains open.
- Theta slice labels beyond the `x` category/radial mapping and `rect`/`rule`/`text` marks remain
  outside the current surface.
