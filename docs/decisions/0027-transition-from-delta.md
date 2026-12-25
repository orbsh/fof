# 0027 — DataDelta convenience wrapper for transitions

Status: **Accepted** (2026-12-24).

## Context

`Data::apply_delta` (ADR 0009) already applies append/update/remove atomically, and transitions
animate between two specs that differ only in data rows. Hosts that receive a `DataDelta` had to
apply it to their spec, then call `Transition::new` with the updated spec (or build a full target
payload for the wasm transition binding). M21 adds a convenience wrapper that turns a delta into
a transition directly, in the core and in the browser carrier.

## Decision

- Core: `Transition::from_delta(from, delta, view, style, state, timing)`:
  - clones `from` and applies `delta` to the clone's `data` via `Data::apply_delta`; invalid
    deltas return `SceneError::Invalid` with the existing `delta.*` diagnostics and leave `from`
    untouched;
  - builds the transition with `Transition::new(from.clone(), target, ...)`; the target spec
    therefore matches `from` except `data.rows`;
  - entering/exiting rows, baseline defaults and target-frame rules are unchanged;
    `TransitionBaselines` compose through `.with_baselines(...)`.
- wasm: `transition_delta(id, { delta, duration_ms, easing?, baselines? })` with strict
  unknown-key refusal. The source is the context's committed document (`spec` + `data`); the
  target is produced by `Transition::from_delta`, validated, painted at progress 0 and stored as
  the active transition exactly like `transition_start`. Completion commits the updated spec
  data; `apply`/`update`/`resize`/pointer input cancel it; invalid deltas throw and leave the
  context and active transition untouched; no events are emitted.
- JS helper: `playTransition` selects `wasm.transition_delta` when the payload has a `delta`
  key, otherwise `wasm.transition_start`; the promise/cancel contract and scheduler injection are
  unchanged.

## Consequences

- A host can animate a delta in one call without materialising the full target spec; native
  callers get the same convenience through `Transition::from_delta`.
- `tests/m21.rs` covers updates/appends/removals, baseline composition, invalid-delta
  diagnostics with an untouched source, and zero duration; parity adds delta start/mid/done pixel
  checks, invalid-delta rejection, no-active check and timer-driven delta playback (75 checks
  total; 114 native tests total).
- Time-string interpolation landed in M22 (ADR 0028); geometry path morphing across different
  mark structures, the acc direct text bridge and the fluxen wasm build step remain open.
