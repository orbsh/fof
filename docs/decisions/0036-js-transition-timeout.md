# 0036 — Timeout and force-finish in the JS timer wrapper

Status: **Accepted** (2026-12-24).

## Context

ADR 0035 left a timeout/force-finish convenience in `playTransition` as a possible future
addition: when a host's frame scheduler stalls (hidden tab, interrupted RAF), the promise could
otherwise stay pending until frames resume. M30 adds both a wall-clock timeout option and a
manual `finish()` on the returned controller.

## Decision

- `playTransition(wasm, ctx, payload, scheduler = defaultScheduler, options = {})` accepts
  `options.timeout_ms` (optional finite non-negative number; invalid values throw `RangeError`
  before touching the active transition):
  - when set, schedules a timer via `scheduler.timeout(callback, ms)` /
    `scheduler.clearTimeout(handle)` when the scheduler provides both (the default scheduler
    uses `setTimeout`/`clearTimeout`), otherwise falls back to the global `setTimeout` pair;
  - on timeout the helper calls `wasm.transition_at(ctx, payload.duration_ms)` to jump to the
    target frame, commits the target document, clears any pending frame and resolves the promise
    `true`;
  - normal completion and `cancel()` clear the timeout; `cancel()` still resolves `false` and
    restores the committed document.
- The returned controller gains `finish()`: it force-finishes the current transition the same
  way the timeout does (`transition_at` at the payload's `duration_ms`, resolve `true`, clear
  timer and pending frames); calling it after completion or cancellation is a no-op.
- `timeout_ms` and `finish()` work for all three payload forms (row-driven `transition_start`,
  `transition_delta`, and `{ morph: true, ... }` cross-spec morph).
- No Rust/wasm surface change: the helper reuses `transition_at` with the payload duration.

## Consequences

- Hosts can bound animation wall time without listening for frames, and can force completion
  from UI state (for example a page-hide handler) with `controller.finish()`.
- Schedulers without `timeout`/`clearTimeout` keep working through the global timer fallback;
  test schedulers can inject both for deterministic checks.
- Parity adds `#host5` timeout/manual-finish/cancel checks and invalid `timeout_ms` rejection
  (102 checks total, `errors: []`); native tests remain 140; no wasm rebuild is required.
- The JS timer wrapper now covers the timeout/force-finish item that remained open after M29.
