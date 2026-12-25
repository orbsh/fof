# 0033 — `MorphTransition`: cross-spec scene transition wrapper

Status: **Accepted** (2026-12-24).

## Context

`Scene::morph` (M26, ADR 0032) produces renderable cross-mark frames; M27 wraps the
caller-supplied elapsed clock, easing and endpoint construction around it so hosts do not have
to build scenes or compute progress themselves.

## Decision

- Add `MorphTransition { from, to, view, style, state, timing }` in `anim.rs`, exported from the
  crate root.
- `MorphTransition::new(from, to, view, style, state, timing) -> Result<Self, SceneError>`:
  - validates timing (finite, non-negative `duration_ms`, path `transition.duration_ms`);
  - builds both endpoint scenes and checks `from_scene.morph(&to_scene, 0.5)` at construction so
    incompatible mark/element counts fail early with the M26 paths (`morph`,
    `morph.marks`, `morph.elements`).
- `MorphTransition::at(elapsed_ms) -> Result<Scene, SceneError>`:
  - validates finite elapsed time (path `transition.elapsed_ms`) and computes progress with the
    same easing/zero-duration/clamping helper shared with `Transition::at`;
  - progress `<= 0` returns the exact `from` scene; progress `>= 1` returns the exact `to` scene
    (so `duration_ms: 0` always returns the target);
  - intermediate progress returns `from_scene.morph(&to_scene, progress)`.
- The shared `eased_progress` and `validate_timing` helpers also back `Transition::at` and
  `Transition::new`, keeping timing behaviour identical across both transition kinds.
- Like `Transition`, the library never reads a clock; the wasm/JS binding for `MorphTransition`
  landed in M29 (ADR 0035).

## Consequences

- Hosts can animate bar→point (or any cross-spec pair accepted by `Scene::morph`) with the same
  timing/easing vocabulary as row transitions; endpoints are bit-identical to directly built
  scenes.
- `tests/m27.rs` covers endpoint clamping, exact mid-frame equivalence to `Scene::morph`, easing
  and zero duration, timing/elapsed error paths and incompatible endpoint refusal (140 native
  tests total); wasm parity remains 75 checks.
- The fluxen wasm build step landed in M28 (ADR 0034).
