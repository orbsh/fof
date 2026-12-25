# 0035 — Wasm and JS binding for `MorphTransition`

Status: **Accepted** (2026-12-24).

## Context

M27 added `MorphTransition` in the core, but the wasm carrier only exposed row-driven
transitions (`transition_start`/`transition_delta`) and JS `playTransition` only knew those two
forms. M29 exposes cross-spec scene morphs through the browser binding and the timer wrapper.

## Decision

- `fof-wasm`:
  - `Context.transition` becomes `Option<ActiveTransition>` with variants `Rows(Transition)` and
    `Morph(MorphTransition)`; `apply`, `update`, `resize` and pointer input still cancel any
    active transition.
  - New export `morph_transition_start(ctx, { spec, data?, state?, duration_ms, easing? })`
    builds a `MorphTransition` from the context's committed document (spec + data) to the target
    spec/data (payload `data` overrides the target's inline rows), validates endpoint
    morphability atomically, paints progress 0 and stores the active transition. Unknown fields
    are rejected; invalid timing/shape errors leave the document and active transition
    unchanged.
  - `transition_at(ctx, elapsed_ms)` now drives either active kind (calls the matching `.at`
    and uses its timing/target/state); it returns `true` on completion, commits the target
    spec/data/state and clears the active transition. Calling it with no active transition still
    throws `fof: no active transition`.
  - `transition_cancel(ctx)` cancels either active kind and repaints the committed document.
- `js/transition.js`:
  - `playTransition(wasm, ctx, payload, scheduler?)` selects a binding by payload shape:
    `delta` key → `transition_delta`; `morph === true` → `morph_transition_start` (the helper
    copies the payload and strips the `morph` marker before calling wasm); otherwise
    `transition_start`. The `promise`/`cancel` contract is unchanged and works for morph
    transitions (cancellation resolves `false`).
- The core API and parity page shape remain unchanged; parity gains `#host5` with 15 checks for
  bar→point morph start/mid/finish pixels, target commit, no-active-after-finished, incompatible
  scene refusal, cancel restoring the committed point scene, timer-driven morph and no events
  (90 checks total).

## Consequences

- Fluxen/browser hosts can animate cross-mark changes with `morph_transition_start` directly or
  `playTransition(..., { morph: true, spec, duration_ms })`, and can reuse the same
  `transition_at`/`transition_cancel` calls as row transitions.
- `tests` remain native 140; workspace clippy, wasm32 clippy, wasm release build and parity run
  all pass (90 checks, `errors: []`).
- A timeout/force-finish convenience in `playTransition` remains a possible future addition.
