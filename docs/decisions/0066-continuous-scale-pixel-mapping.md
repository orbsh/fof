# 0066 — Continuous-scale pixel/value mapping and wasm export

Status: **Accepted** (2026-12-24).

## Context

`Scene::pixel_at_value` / `value_at_pixel` only accepted linear cartesian scales, and wasm had
no exports for them. Hosts positioning overlays, brush handles or axis annotations on log/time
charts had to reimplement scale inversion. M60 extends the core methods to all continuous
position scales (linear, log, time) and exposes them in the wasm carrier.

## Decision

- Core (`crates/fof/src/interact.rs`):
  - `continuous_scale(channel)` resolves cartesian `ScaleInfo` entries whose scale is
    `Linear`, `Log` or `Time`, with a `Continuous` domain and a non-degenerate range; log scales
    require positive domain bounds;
  - `pixel_at_value`: log maps geometrically (`ln(value)` normalized between `ln(min)` and
    `ln(max)`); linear/time map linearly; non-finite values and non-positive log values return
    `None`;
  - `value_at_pixel`: clamps normalized position to `[0, 1]`; log returns
    `min * (max / min)^t`, linear/time return `min + t * (max - min)`; non-finite pixels return
    `None`;
  - band/point scales and non-position channels (color/size/shape) still return `None`.
- Wasm (`crates/fof-wasm/src/lib.rs`):
  - `pixel_at_value(id, channel, value) -> number | null`;
  - `value_at_pixel(id, channel, pixel) -> number | null`;
  - unknown context errors with `fof: unknown context {id}`.
- Native tests `tests/m60.rs` cover log geometric midpoint round-trips and non-positive/NaN
  rejections, time-scale linear mapping with pixel clamping, and band/non-position/unknown
  channel `None` behavior (242 tests total).
- Wasm parity mounts a time-x/log-y line spec on `#host6` and checks pixel mapping, inverse
  round-trips, clamping, nulls and unknown-context rejection (179 checks total).

## Consequences

- Host overlays and brush handles can map values to view pixels and back on linear, log and
  time axes through the same wasm API.
- Workspace clippy, wasm32 clippy, wasm build and parity (179 checks) pass.
