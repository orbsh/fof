# 0113 — Split FoF into core and browser binding layers

- Status: **Proposed** (2026-12-29); not implemented
- Related: fluxen ADR 0112 (native Chart component)

## Context

FoF already separates the platform-independent `fof` crate from the browser carrier `fof-wasm`, but `fof-wasm` still owns two different jobs. It exposes the JS/Addon boundary (wasm-bindgen types, 71 exports, payload parsing, event callbacks) and it implements the browser rendering/interaction layer itself: Canvas2D path painting, CSS colour resolution, text measurement via the canvas, pointer/wheel/keyboard handling, canvas lifecycle and transition timers.

Fluxen is moving FoF from an Addon module to a native `chart` component (fluxen ADR 0112) and deleting the FoF Addon: the FoF Addon is no longer needed because the chart is built in, and the generic fluxen Addon host stays untouched for other modules. The native component needs the same core engine and Canvas2D painter/input mapping, but it is built with `ui_core`'s Leptos/web-sys code, not through `fof-wasm`'s JS contract. If fluxen copies the painter or if the painter stays buried in `fof-wasm`, the two paths drift and every visual/interaction fix has to be made twice.

The current `fof_wasm_bg.wasm` also carries a 1,133,585-byte `name` custom section (1.08 MiB of 3.23 MiB) because the release build runs `cargo build + wasm-bindgen` without stripping; this is separate from the split but records the measured baseline for the carrier.

## Decision

1. **Keep `fof` as the host-agnostic core.** `crates/fof` remains platform-independent: typed spec/data/state, transforms, scene, scales, marks, coordinates, hit testing, tooltips, controls, workspace/table/link, validation, optional SVG/PNG/schema/JSON/acc carriers. It must not depend on `web-sys`, `js-sys`, `wasm-bindgen`, DOM APIs, or any host's style tokens/slots.
2. **Extract a browser layer crate (`fof-web`).** Move the reusable browser code out of `fof-wasm` into a new platform crate that depends on `fof` + `web-sys`/`js-sys` (no JS module contract): scene-to-Canvas2D painting and path tracing, CSS colour parsing/resolution, text measurement/font selection, DPR/resize helpers, pointer/wheel/keyboard event interpretation, hit-test/event mapping, and transition timer hooks. Its API accepts ordinary Rust values (`CanvasRenderingContext2d`, `fof::Scene`, `fof::Style`, pointer positions/time) so both a wasm-bindgen host and a Leptos/ui_core component can call it.
3. **Retire `fof-wasm` after parity.** Once `fof-web` carries the reusable browser layer and fluxen's native Chart passes parity, remove `crates/fof-wasm` (its wasm-bindgen exports, JS/Addon context table, payload/event callbacks and release package). The old `fof-wasm` output is a migration parity reference and test oracle only; no standalone FoF Addon or JS binding is shipped afterward. Fluxen deletes its FoF Addon module/assets/Docker build at the same boundary.
4. **Fluxen uses core + web layer, not the JS binding.** Fluxen's native Chart (fluxen ADR 0112) depends on `fof` with minimal runtime features (`default-features = false`, `acc-carrier`; `json`/`schema`/`png` off unless specifically needed) and on `fof-web` for Canvas2D paint/measure/input helpers. It owns the Leptos component, `ReaderState`/`WorkspaceState` signals, fluxen style-token mapping and `ctx.emit` event path; it does not import `fof-wasm`.
5. **No FoF wire/grammar change.** The split is a crate/layer refactor. `Spec`, `Data`, `Scene`, `ReaderState`, `WorkspaceState`, events, transforms and carrier formats do not change. The existing `fof-wasm` exports and gallery behavior are the parity reference.
6. **Build hygiene before retirement.** If the existing `fof-wasm` artifact is rebuilt for the parity comparison, strip its 1.08 MiB `name` section; the final tree no longer builds or ships that Addon artifact. The core crate stays free of browser dependencies; the web crate stays free of JS module/Addon vocabulary.

## Rejected options

- **Move the browser painter into `fof` behind a `web` feature.** That keeps one crate but makes the core's default dependency graph carry web types and encourages host-specific code to leak into the core; a separate `fof-web` crate keeps the platform boundary compile-enforced.
- **Let fluxen copy the Canvas2D code from `fof-wasm`.** Duplicates path/color/text/hit-test semantics and guarantees divergence between the standalone Addon and the native component.
- **Make fluxen depend on `fof-wasm`.** The wasm-bindgen export table, JS object layout and Addon context table are a foreign binding layer; fluxen cannot use them natively without another bridge.
- **Keep `fof-wasm` as a shipped Addon binding.** The FoF Addon is no longer needed after the native fluxen Chart lands; keeping it duplicates the browser layer and the 71-export JS surface without a consumer. It is retired after parity instead.

## Consequences

- FoF has `fof` (core), `fof-web` (browser Canvas2D/input layer) and optionally `fof-leptos` (reactive adapter where useful); `fof-wasm` is removed after parity. Version and release the remaining crates together; fluxen pins the core revision.
- The migration parity tests compare the old `fof-wasm`/Addon behavior with the new `fof-web`/native Chart events and rendered pixels before the Addon and `fof-wasm` are deleted.
- Fluxen gains the FoF core dependency without `fof-wasm`'s JS wrapper and can strip unused carriers (`json`/`schema`/`png`) from the browser build; at the same time, fluxen's core wasm grows (fluxen ADR 0112 records the measured deltas).
- Updating the browser layer requires touching `fof-web` and fluxen's native Chart; a future standalone host can depend on `fof-web` without any JS Addon contract.
