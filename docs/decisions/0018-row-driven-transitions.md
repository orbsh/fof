# 0018 — Row-driven transitions (time in)

Status: **Accepted** (2026-12-24).

## Context

ADR 0004 lists "time in" as transitions driven by data and an injectable clock, and tests can
switch animation off. M12 adds a pure transition surface: the caller owns the clock, frames are
built from interpolated rows, and the library never reads wall time or holds timers.

## Decision

### Transition object

- `Transition` holds `from`/`to` specs, `view`, `style`, reader `state` and
  `TransitionTiming { duration_ms, easing }`.
- `Transition::new` requires:
  - `duration_ms` finite and non-negative (`transition.duration_ms`);
  - the two specs must match except for `data.rows` (`transition.spec`);
  - both frames must have unique identical row id sets (`transition.rows`);
  - every row must have identical field key sets, and non-numeric field values must match
    (`transition.fields`).
- `Transition::at(elapsed_ms)` returns `Result<Scene, SceneError>`:
  - non-finite elapsed time is refused (`transition.elapsed_ms`);
  - `duration_ms == 0` always returns the target frame (animation off, deterministic tests);
  - elapsed ≤ 0 returns the `from` frame built from `from` rows; elapsed ≥ duration returns the
    `to` frame built from `to` rows;
  - otherwise `progress = easing.apply(elapsed / duration)`.
- Easing: `Linear`, `EaseOutCubic` (`1 - (1 - t)^3`), `EaseInOutCubic` (4t³ below 0.5,
  `1 - (-2t + 2)^3 / 2` above).

### Row interpolation and frame construction

- Numeric scalar field values (`Int`, `Uint`, finite `Float`) interpolate as `Value::Float`
  `a + (b - a) * progress`. Non-numeric values must be equal and pass through unchanged.
- Each frame builds a fresh scene with `build_scene_with` using the target spec (except at
  progress 0, which uses the `from` spec), the interpolated rows, the stored view/style/state.
  Scales, axes, ticks and marks are recomputed from interpolated data; there is no element-list
  matching and no implicit easing of layouts.
- The library reads no system clock: a host supplies elapsed milliseconds from its own clock
  (or a fake clock in tests). The output is snapshot/replay-safe like every other pure function.

## Consequences

- Bar/point/line/etc. data updates animate by passing two specs that differ only in numeric
  fields; axes and marks follow the interpolated domain each frame, and labels/scales may snap
  when tick selection changes (same as a rebuild per frame).
- Row insertion/removal animates (M14, ADR 0020: entering rows grow numeric fields from zero,
  exiting rows shrink to zero and disappear at the target); time-string interpolation landed in
  M22 (ADR 0028: ISO date/time strings interpolate in UTC and emit canonical mid-frame strings);
  per-field enter/exit baselines landed in M20 (ADR 0026); path morphing across differing
  row/geometry structures and host-driven transition UI remain open. Cross-chart linkage landed
  in M13 (ADR 0019); the acc direct text bridge remains open.
