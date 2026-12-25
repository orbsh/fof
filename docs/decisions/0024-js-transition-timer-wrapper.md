# 0024 — JS timer wrapper for wasm transitions

Status: **Accepted** (2026-12-24).

## Context

M16 exposed `transition_start` / `transition_at` / `transition_cancel` with a caller-owned clock:
the core never reads a clock and the wasm binding forwards elapsed milliseconds from the host.
Every browser host would otherwise duplicate the same `requestAnimationFrame` loop, first-frame
timestamp handling, cancellation, and error propagation. M18 adds a small JS helper that owns
that loop while keeping the wasm functions unchanged.

## Decision

`crates/fof-wasm/js/transition.js` exports `playTransition(wasm, ctx, payload, scheduler?)`:

- The default scheduler wraps `requestAnimationFrame` / `cancelAnimationFrame`; callers may
  inject `{ request(callback) -> handle, cancel(handle) }` for deterministic tests or non-RAF
  hosts. The callback receives the frame timestamp in milliseconds.
- `playTransition` cancels any previous active play on the same context (a module-level map keyed
  by context id), then calls `wasm.transition_start(ctx, payload)` synchronously; validation
  errors throw before any frame is scheduled. A previous play's promise resolves `false` through
  its `cancel` path.
- The first callback timestamp becomes the start time (elapsed 0 paints the starting frame);
  each subsequent frame passes `timestamp - start` to `wasm.transition_at`. When `transition_at`
  returns `true` the promise resolves `true` and the active entry is removed. A thrown
  `transition_at` rejects the promise.
- `cancel()` cancels the pending scheduler handle, calls `wasm.transition_cancel(ctx)`, removes
  the active entry and resolves the promise with `false` (or rejects if cancel throws). A
  finished controller's `cancel()` is a no-op.
- The helper does not own document state beyond calling the wasm binding; `apply`, `update`,
  `resize` and pointer input still cancel an active transition on the wasm side, after which the
  next wrapper tick rejects if the host did not cancel the controller.

The browser parity page imports the helper and drives it with a fake scheduler (16 new checks,
56 total): first-frame scheduling, start/mid/target pixels, `true` on completion, mid-flight
cancel (`false`, committed document restored, pending handle dropped, no late paint after a
stale flush), superseding a previous play, and zero-duration completion on the first frame.

## Consequences

- Browser hosts get a promise-based transition driver without duplicating RAF bookkeeping; tests
  can inject a scheduler and avoid wall-clock timing.
- Remote/persistent linkage slots, the acc direct text bridge and the fluxen wasm build step
  remain open.
