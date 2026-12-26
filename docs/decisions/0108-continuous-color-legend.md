# 0108 — Continuous colour legend data

Status: **Accepted** (2026-12-26).

## Context

Series legends cover discrete series labels, and the browser Addon renders them from
`legend_layout_wrapped`. A linear/log `color` channel has no legend data at all: hosts had to
re-discover the colour domain, palette stops and tick positions from the spec and style
themselves, and `scene_json` carried no colour-scale legend. M102 exposes deterministic
continuous colour legend data on `Controls` so a host can paint a gradient legend without
recomputing the scale.

## Decision

- Core (`scene.rs`): `ColorLegend { field, min, max, log, stops: Vec<ColorLegendStop>, ticks:
  Vec<ColorLegendTick> }`; stops carry `position` 0..1 and `color`, ticks carry `position` 0..1,
  numeric `value` and formatted `label`. `Controls.color_legend: Option<ColorLegend>` is `Some`
  only for a continuous (`linear`/`log`) colour channel; it is omitted from serialization when
  absent (`skip_serializing_if`), so existing discrete/no-colour scenes keep their JSON shape.
  Stops come from `style.sequential_colors` (falling back to `series_colors`) with equal positions;
  ticks reuse the same scale ticks as the colour `ScaleInfo` entry.
- Wasm (`fof-wasm`): `color_legend(ctx) -> { field, min, max, log, stops, ticks } | null` returns
  the same data; `scene_json` also carries it under `controls.color_legend`.
- Fluxen Addon (`assets/modules/fof/index.js`): a `[data-fof-color-legend]` overlay paints the
  field name, a CSS `linear-gradient` from the stops, and the tick labels at their positions;
  hidden when absent or when `options.color_legend = false`. `scene_json`/`color_legend` are
  queried on mount, update, apply and resize alongside the series legend.
- Tests/parity: `tests/m102.rs` covers linear stops/ticks, log positions and absence for
  discrete/no-colour channels with serialization; parity adds a linear and a log colour-legend
  check (262 checks total, 361 native tests).

## Consequences

- Hosts can paint continuous colour legends from one deterministic data structure instead of
  recalculating domain, stops and tick positions.
- Fluxen charts with a continuous colour channel get a top-right gradient legend without FoF
  owning DOM or styling; discrete series legends stay unchanged.
