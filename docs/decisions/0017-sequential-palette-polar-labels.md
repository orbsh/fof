# 0017 — Sequential palette token and polar label collision handling

Status: **Accepted** (2026-12-24).

## Context

Two open items from ADR 0013/0014: continuous colour gradients reused `Style.series_colors` as
their stops, forcing callers to mix categorical and sequential palettes; polar tick labels were
placed at a fixed radial offset with a middle anchor, so labels overlapped on dense rings or rays.
M11 adds an explicit sequential token and deterministic label placement reported in the readout.

## Decision

### Sequential palette token

- `Style.sequential_colors: Option<Vec<Color>>` (`#[serde(default)]`, default `None`) supplies
  the stops for continuous colour scales. When `None`, continuous scales keep using
  `Style.series_colors` as in ADR 0013.
- A present token must contain at least two colours; otherwise the scene refuses with
  `style.sequential_colors` ("sequential palette requires at least 2 colours").
- Discrete colour scales and series colours always use `Style.series_colors`; the sequential
  token never affects categorical colours. A continuous scale can build from
  `sequential_colors` even if `series_colors` is empty, but non-colour marks still need
  `series_colors`.
- Existing style payloads that omit the field deserialize unchanged.

### Polar label collision handling

- Label extents are approximated deterministically from the style: width =
  `chars * font_size * 0.6`, height = `font_size`. Boxes are aligned by the label anchor.
- Angular tick labels choose their anchor from the outward direction: `Start` when `cos > 0.35`,
  `End` when `cos < -0.35`, otherwise `Middle`; the label starts at the ring radius plus tick
  length and `label_gap`.
- Every label (angular first, then radial, sharing one placed-box list) is checked against all
  previously placed boxes. On overlap the angular label is pushed outward along its radial
  direction in steps of `0.75 * font_size`; a radial label is pushed along the east ray
  (positive x) in the same steps. Placement tries up to 8 pushes and then places the label at the
  last position; the algorithm is deterministic and depends only on style tokens, plot geometry
  and tick order.
- `PolarTick` gains `label_at: (f64, f64)` and `label_anchor: TextAnchor` reporting the placed
  label position and anchor; `at` remains the tick's ring/ray anchor. Paint elements use
  `label_at`/`label_anchor`.

## Consequences

- Callers can pass a dedicated continuous ramp without changing categorical colours, and polar
  chrome remains collision-free for dense rings/rays while exposing exactly where labels went.
- Label metrics are approximate (character-count based, not measured); host font width may differ
  and ellipse/plot-edge avoidance is not modelled. Cross-chart linkage landed in M13 (ADR 0019).
  Remaining open items: acc direct text bridge and row insertion/removal transitions.
