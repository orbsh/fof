# 0039 — Axis and legend hit testing

Status: **Accepted** (2026-12-24).

## Context

ADR 0010 left axis/legend hit testing open. Axis chrome geometry already exists in
`Scene.axes` (baseline, tick marks, label anchor/anchor type), while legends are host-rendered
from `Controls.legend` without engine-drawn geometry. M33 adds axis outline hit tests and a
deterministic legend layout plus hit test.

## Decision

- Axis (`chrome.rs`, methods on `Scene`):
  - `hit_test_axis_all(x, y, style, tolerance) -> Vec<AxisHit>` and
    `hit_test_axis(...) -> Option<AxisHit>`;
  - `AxisHit { channel, part: AxisPart::{Line, Tick, Label}, label, value, position }`
    (label/value/position present for Tick/Label, absent for Line);
  - label boxes use the same text estimate as polar labels (`chars * font_size * 0.6`, height
    `font_size`, anchored Start/Middle/End around `AxisTick.label_at`), expanded by `tolerance`;
  - tick marks and baselines use point-to-segment distance `<= tolerance`; tolerance is clamped
    to `>= 0` (non-finite treated as 0); font size falls back to 12 if invalid;
  - result order is deterministic: axes in scene order; per axis tick labels then tick marks,
    then baseline; `hit_test_axis` returns the first hit.
- Legend (`chrome.rs`, methods on `Scene`):
  - `legend_layout(style, origin, orientation) -> Vec<LegendItemLayout>` lays out
    `Controls.legend` from a host-supplied top-left origin, horizontal or vertical; fixed metrics
    from style font size (fallback 12): swatch `font_size` square, swatch gap `font_size * 0.5`,
    text width `chars * font_size * 0.6`, entry height `font_size`, `font_size` spacing between
    entries; items expose `series`, `color`, `hidden`, box and swatch geometry;
  - `hit_test_legend(x, y, style, origin, orientation, tolerance) -> Option<LegendHit>` returns
    `{ index, series, hidden }` for the first entry box containing the point (expanded by
    tolerance).
- Wasm (`fof-wasm`):
  - `axis_hit(ctx, x, y, tolerance) -> { channel, part, label, value, position } | null`;
  - `legend_layout(ctx, x, y, horizontal) -> [{ series, color, hidden, x, y, width, height,
    swatch_x, swatch_y, swatch_size }]` (`color` is `{ r, g, b, a }` or `null`);
  - `legend_hit(ctx, x, y, origin_x, origin_y, horizontal, tolerance) -> { index, series, hidden } | null`;
  - parity adds legend layout/hit/gap and axis label hit/miss checks on `#host1` after the line
    update (111 checks total).

## Consequences

- Hosts can implement hover/click on axis tick labels, tick marks and baselines, and draw and
  hit-test legends using one deterministic layout without duplicating metrics.
- Native tests `tests/m33.rs` cover label/tick/line hits on both axes, horizontal/vertical legend
  metrics, gap/tolerance/hidden-entry behavior and empty legends (152 tests total); workspace
  clippy, wasm32 clippy, wasm build and parity (111 checks) pass.
- Remaining from ADR 0010: none (keyboard/accessibility interaction landed in M34, ADR 0040).
