# 0067 — Discrete-scale category pixel mapping and wasm export

Status: **Accepted** (2026-12-24).

## Context

M60 added continuous-scale pixel/value mapping. Band and point position channels carry
discrete categories, not numeric values, so placing overlays or resolving brush boundaries on
them still required host-side mirroring of band/point spacing. M61 adds category mapping to the
core and the wasm carrier.

## Decision

- Core (`crates/fof/src/interact.rs`):
  - `discrete_scale(channel)` resolves cartesian `ScaleInfo` entries whose scale is `Band` or
    `Point` with `Domain::Discrete(labels)`, a non-empty domain and a non-degenerate range;
  - `pixel_at_label(channel, label)`: exact label match returns the centre of its band/point
    step `start + (index + 0.5) * step` (for bands this equals the centred band's midpoint);
    unknown labels return `None`;
  - `label_at_pixel(channel, pixel)`: normalised position clamps to `[0, 1]`, flooring into the
    category step; pixels outside the range clamp to the first/last category; non-finite pixels
    return `None`;
  - continuous scales and non-position channels return `None` for both methods.
- Wasm (`crates/fof-wasm/src/lib.rs`):
  - `pixel_at_label(id, channel, label) -> number | null`;
  - `label_at_pixel(id, channel, pixel) -> string | null`;
  - unknown contexts error with `fof: unknown context {id}`.
- Native tests `tests/m61.rs` cover band centres and inverse boundaries/clamping, point-scale
  centres matching bands, and rejection of linear/non-position/missing channels (245 tests
  total).
- Wasm parity mounts a three-category band bar spec on `#host6` and checks centres, inverse
  boundaries, clamping, continuous-channel nulls and unknown-context rejection (182 checks
  total).

## Consequences

- Hosts can place overlays and map pointer positions to categories on band/point axes through
  the wasm API, complementing M59 mark hits and M60 continuous mapping.
- Workspace clippy, wasm32 clippy, wasm build and parity (182 checks) pass.
