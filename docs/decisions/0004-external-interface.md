# 0004 — The external interface: eight seams and three pure functions

Status: **Accepted** (2026-12-24).

## Context

A traditional library's external interface is "spec in, pixels out" plus a callback. The computed
model — scales, ticks, mark geometry, hit testing, reader state, render target and time — is
private, so the spec ends up tuned for a friendly API instead of addressability. With AI the cost
of glue collapses; what stays scarce is a model whose every axis can be read and written from
outside.

## Decision

FoF exposes eight seams, each a pure data contract:

1. **Spec in** — closed typed grammar plus JSON Schema; validation errors carry paths.
2. **Data in** — rows by id; deltas (append / update / remove), never a full resend.
3. **State in/out** — reader state is first-class: selection set, hover, hidden series, per-series
   mark and colour overrides, coordinate choice, stack mode, brush range. Snapshot-able, settable,
   replayable.
4. **Events out** — carry data identity (row id, series, value, range) and pointer context, not a
   library-shaped callback blob.
5. **Scene / introspection out** — everything computed is queryable: scales and domains, ticks,
   every mark's position and geometry, data↔pixel mapping, hit-test queries, and a draw readout
   (rows dropped, labels clipped, why a canvas is empty).
6. **Paint out (backend-swappable)** — scene → paint list → canvas 2D, SVG or PNG; fonts and text
   measurement come in from the host so headless and server rendering work.
7. **Style/theme in** — tokens and fonts; no colour literals in core output.
8. **Time in** — transitions driven by data and an injectable clock; tests can switch animation
   off (M12, ADR 0018: `Transition::at(elapsed_ms)`; duration 0 returns the target frame).

**Orthogonality:** data, encoding (field → channel), scale, mark, coordinate, transform, layout
(stack/dodge), presentation axes and interaction each change independently; every combination
either works or is rejected with a reason, never silently ignored.

**Completeness:** every input that can change the picture is inside these eight seams; no state
hides in closures.

The whole model is three pure functions, all callable from outside:

    scene  = f(spec, data, reader_state)
    pixels = g(scene, backend)
    events = h(scene, pointer, reader_state)

## Consequences

- A new capability belongs to a seam; it never becomes a special case outside the contracts.
- Tests, LLMs and editors inspect the figure through the scene/readout instead of pixels.
- No state is held by closures, so a snapshot plus a replay reconstructs the same picture.
