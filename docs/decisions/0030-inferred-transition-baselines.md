# 0030 — Automatic transition baselines from scene geometry

Status: **Accepted** (2026-12-24).

## Context

M20 added explicit `TransitionBaselines`, but hosts had to know the scale domain of each numeric
field to pick useful entering/exiting baselines. M24 infers the baseline edge from a built scene
so entering points and lines can start at the plot's low domain edge instead of zero.

## Decision

- `TransitionBaselines::from_scene(scene: &Scene) -> Self` inspects `scene.scales`:
  - only scales whose domain is `Domain::Continuous { min, .. }` participate; the baseline is the
    domain minimum;
  - only the `x`, `y` and `size` channels participate (resolved through `scene.encoding`);
    colour/shape/text scales and discrete-band domains are skipped;
  - the field must be numeric (finite `Datum::Number`) in the scene's visible rows, with at
    least one row carrying a value; time-string fields (whose time scale has a continuous
    numeric domain but string row values) are therefore skipped;
  - `min` must be finite;
  - every accepted field is inserted into both `enter` and `exit`.
- `from_scene` is a pure constructor: it does not mutate any existing baselines and does not
  change the default-zero behaviour of `Transition::new`. Callers pass the result to
  `Transition::with_baselines(...)` or adjust the returned maps, so explicit values still win.
- No wasm surface changes; the core helper is available through existing wasm payloads by hosts
  that construct baselines themselves.

## Consequences

- On a point/line chart whose y domain is `10..=20`, inferred baselines start entering rows at
  `10`; on bar charts with an included zero the inferred baseline remains `0`.
- Linear scatter gets inferred baselines for both x and y; band categories and time strings get
  none.
- `tests/m24.rs` covers point/bar/scatter/time-string cases and an end-to-end inferred-baseline
  entering-row transition (127 native tests total); wasm parity remains 75 checks.
- Geometry path morphing landed as a primitive in M25 (ADR 0031); cross-mark scene morphing
  landed in M26 (ADR 0032); `MorphTransition` landed in M27 (ADR 0033); the fluxen wasm build
  step landed in M28 (ADR 0034).
