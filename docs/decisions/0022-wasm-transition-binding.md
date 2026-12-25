# 0022 — wasm transition binding

Status: **Accepted** (2026-12-24).

## Context

M12/M14 exported row-driven `Transition` in the core, but the browser carrier (`fof-wasm`) had no
JS surface to drive frames: a host could not animate from its committed document to a target
without reimplementing transition construction, frame building and painting. M16 adds a
context-scoped transition binding that keeps the caller-owned clock contract.

## Decision

`fof-wasm` exports three functions on an existing `mount` context:

- `transition_start(id, payload)`: `payload` is
  `{ spec, data?, state?, duration_ms, easing? }` with strict unknown-key refusal;
  `easing` is `"linear"` (default), `"ease_out_cubic"` or `"ease_in_out_cubic"`. The source frame
  is the context's committed document (`spec` + `data`); the target spec's data is overridden by
  `data` when given, otherwise its inline rows; target state defaults to the current document
  state. The core `Transition::new` rules apply (specs match except data; row schema checks).
  On success the transition is stored, progress 0 is built and painted, and the committed
  document is left untouched (`transition.spec`/`transition.rows`/`transition.fields`/
  `transition.duration_ms` errors throw without mutating state). A new start replaces an active
  transition using the committed document as source.
- `transition_at(id, elapsed_ms) -> bool`: builds the frame via `Transition::at` (the library
  never reads a clock), paints it, and returns `false` while running. When `duration_ms == 0` or
  `elapsed_ms >= duration_ms`, the target spec/data/state is committed to the document, the
  active transition is cleared, and `true` is returned; further calls throw
  `fof: no active transition`. Non-finite elapsed values throw the core `transition.elapsed_ms`
  error. A zero-duration transition still requires a `transition_at(ctx, 0)` call to commit.
- `transition_cancel(id)`: clears the active transition and repaints the committed document.

Other transitions clear any active transition: `apply`, `update` and pointer-driven state changes
commit their new document first; `resize` cancels, updates the view and rebuilds the committed
document; `unmount` drops the context. Transition operations emit no events. Validating `spec`,
`data`, `state`, `duration_ms` and easing uses the existing serde/JS boundary.

The browser parity page gains a fourth host: it checks the start frame, a mid-transition bar
growth pixel, completion (`true`) plus target pixels, the no-active-error after completion, spec
mismatch rejection, cancel restoring the committed document, and no emitted events.

## Consequences

- A host drives animation with its own clock (`requestAnimationFrame` elapsed milliseconds) and
  stops when `transition_at` returns `true`; tests can disable motion with `duration_ms: 0`.
- Multi-field linkage landed in M17 (ADR 0023); persistent/remote linkage and the acc direct text
  bridge remain open. The JS transition timer wrapper landed in M18 (ADR 0024); the `DataDelta`
  transition wrapper landed in M21 (ADR 0027); the fluxen container build step for wasm artifacts
  still waits for FoF publication.
