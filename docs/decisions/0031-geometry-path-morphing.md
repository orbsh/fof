# 0031 — Geometry path morphing across mark structures

Status: **Accepted** (2026-12-24).

## Context

M12–M24 animate data rows between two frames whose non-data spec structure is identical; the
open item was geometry path morphing across differing mark structures. M25 adds the geometry
primitive that morphs arbitrary `Geometry` values, including different variants and paths with
different point counts.

## Decision

`Geometry::morph(&self, other: &Geometry, t: f64) -> Geometry` interpolates at clamped progress
`t`:

- Same-variant `Rect`, `Circle`, `Wedge` (`cx`, `cy`, `r_inner`, `r_outer`, `angle_start`,
  `angle_end`) and `Text` interpolate their parameters directly; endpoints are exact.
- Same-variant `Polyline` and `Polygon` interpolate pointwise when their point counts match
  (polygon closure duplicates are stripped first). When counts differ, both are resampled by
  arc length to the larger count (open paths: `n-1` equal segments, endpoints preserved; closed
  loops: perimeter sampled at `i/n`), clamped to `3..=128` for polygons and `2..=128` for
  polylines, then interpolated pointwise.
- Cross-variant pairs are converted to closed outlines and morphed as polygons: `Rect` uses its
  four corners, `Circle` samples 32 points starting at angle 0, `Wedge` samples 24 steps along
  the outer arc plus the inner arc (or the centre for a full wedge), `Polyline` uses its points
  (closed implicitly), `Polygon` uses its points, and `Text` collapses to its anchor repeated
  four times. The result is always a `Geometry::Polygon`.
- Empty point lists fall back to the source or target list at the `0.5` midpoint; non-finite or
  out-of-range `t` is clamped to `0..=1`.

## Consequences

- Hosts and future scene-morph layers can animate bar↔point↔line↔area geometry and smooth
  path-count changes deterministically without a clock or external dependencies.
- `Transition` still requires identical non-data spec structure; wiring `Geometry::morph` into
  rendered cross-mark scene transitions remains open.
- `tests/m25.rs` covers parameter interpolation, resampling of open paths and closed polygons,
  closing-vertex normalisation, rect→circle cross-variant morphing and wedge/text cross-variant
  participation (132 native tests total); wasm parity is unchanged (75 checks).
- Cross-mark scene morphing landed in M26 (ADR 0032); `MorphTransition` landed in M27 (ADR 0033);
  the fluxen wasm build step landed in M28 (ADR 0034).
