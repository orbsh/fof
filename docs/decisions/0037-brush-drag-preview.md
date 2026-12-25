# 0037 — In-progress brush drag preview

Status: **Accepted** (2026-12-24).

## Context

ADR 0010 left in-progress drag state open: the core only handled a completed drag
(`PointerEvent::Brush`), and the wasm carrier stored the drag start privately until pointerup,
so hosts received no live range or selection during a drag. M31 adds a preview pointer event
that updates reader state live and emits a `brush_preview` event.

## Decision

- Core (`interact.rs`):
  - new `PointerEvent::BrushPreview { start, end }` and `Event::BrushPreview { axis, min, max,
    rows, start, end }`;
  - preview and completed `Brush` share the same range computation: declared brush axis must be
    linear, pixel endpoints convert through `value_at_pixel`, reversed drags normalise to
    `min <= max`, rows are selected by the numeric field in `[min, max]`;
  - a preview updates `next.brush = Some(Brush)` and `next.selection` (so live state projection,
    `build_scene_with`, `link_slot_from_selection` and host linkage see the in-progress range
    immediately) and emits `Event::BrushPreview`; release still emits `Event::Brush` and yields
    the same state;
  - without a declared brush, preview is ignored (state untouched, no event).
- Wasm carrier (`fof-wasm`):
  - `pointermove` while a drag is active and a brush is declared, once the pointer moved at
    least 4 px from `pointerdown`, routes through `PointerEvent::BrushPreview` instead of hover;
  - `event_payload` maps preview events to host event name and payload type `brush_preview`
    (same fields as `brush`: `axis`, `min`, `max`, `rows`, `start`, `end`);
  - `pointerup` with a dragged brush still commits through `PointerEvent::Brush` and emits
    `brush`; a drag without a declared brush falls through to click as before.
- What is not stored in `ReaderState`: the raw drag start/end pixels stay host-side (in the
  wasm context's `drag_start`); the state carries the derived `Brush` range and selection.

## Consequences

- Hosts can show live brush range, selection highlighting and linked projections during a drag;
  release commits the same range with the existing `brush` event.
- Native tests `tests/m31.rs` cover live state/event emission, parity with the committed event,
  no-brush ignoring and narrowing previews (143 native tests total); wasm parity page remains
  102 checks, and CDP pointer dispatch verified `brush_preview` during move and `brush` on
  release.
- Remaining from ADR 0010: tooltip content layout and axis/legend hit testing.
