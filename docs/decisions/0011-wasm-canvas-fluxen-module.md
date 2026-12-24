# 0011 — wasm carrier, canvas 2D backend and fluxen Addon module (M5)

Status: **Accepted** (2026-12-24, implemented in `crates/fof-wasm` and the fluxen Addon module).
Verified: workspace tests and clippy clean; headless Chromium parity checks (21/21 static pixel
and delta checks, CDP pointer checks, fluxen wrapper token/delta checks) pass.

## Context

ADR 0004 exposes the paint list as the backend contract; ADR 0006 names the browser canvas 2D
backend, and ADR 0001 keeps the core host-free: fluxen integration is a thin wasm Addon module
translating fluxen tokens → theme and slots/updates → spec/data/state, with events uplinked.
M1–M4 built the native scene, SVG, PNG, data deltas, presentation state and interaction. M5 adds
the browser carrier and the fluxen adaptor.

## Decision

**Wasm carrier (`crates/fof-wasm`).** A workspace member (cdylib + rlib) compiled for
`wasm32-unknown-unknown`, depending on `fof` by path, `serde_json` for the JS-value boundary
(ADR 0081: the Addon boundary passes JSON-compatible JS values), `wasm-bindgen = 0.2.130`,
`js-sys`/`web-sys = 0.3.107`. The core gains only `Serialize`/`Deserialize` on `Style` and
`Margin` (canonical JSON tokens for the theme options); nothing browser-specific enters `fof`.

**Canvas 2D backend.** The paint list is drawn with `CanvasRenderingContext2d`:
`Element::Rect` fill and stroke, `Line` round-cap stroke, `Polyline` round cap/join stroke,
`Polygon` fill, `Circle` arc fill, `Text` with `fillText`, `textAlign` from the anchor and
`textBaseline = "middle"` (the scene's vertical centre convention). Colours become `#rrggbb` /
`rgba(...)` CSS strings from the style's `Color` tokens. The canvas is CSS-sized 100% × 100% and
displayed as a block; the backing store uses `devicePixelRatio` and the context is scaled by it
so paint coordinates stay in CSS pixels. Text uses the browser font named by `Style.font_family`;
therefore glyph pixels differ from the PNG backend's caller-supplied font bytes, while geometry,
domains and palette colours are shared contracts.

**Addon contract.** `mount(el, data, host, options) -> ctx`, `apply(ctx, delta)`,
`update(ctx, data)`, `resize(ctx, w, h)`, `unmount(ctx)`:

- `data`: `{ spec, data?, state? }`; absent `data` falls back to the spec's inline rows.
- `options`: `{ style, margin }`, both required canonical JSON objects (the fluxen adaptor
  supplies them).
- `delta`: any subset of `{ spec?, data?, row_delta?, state? }`. A `spec` delta without `data`
  or `row_delta` resets the table to the new spec's inline rows. `row_delta` goes through
  `Data::apply_delta` (atomic). The whole delta is applied to a clone and the scene built before
  committing; on validation/delta error the previous document and canvas stay, the error is
  returned/thrown, and mount/apply failures are also visible on the host element
  (`data-fof-error`).
- `update` is a full replacement of `{ spec, data?, state? }` (style/margin are mount-time);
  `resize` takes CSS pixels, resizes the backing store, rebuilds the scene and repaints.
- Mount creates the canvas inside `el` (the host's placeholder), stores per-context state in a
  thread-local map and wires pointer listeners. `pointermove` → `PointerEvent::Move`;
  `pointerleave` → `Leave`; `pointerdown` records the drag origin; `pointerup` produces `Brush`
  when the drag is ≥ 4 px and the scene declares a brush, otherwise `Click` with
  `extend = shift || ctrl || meta`. Each pointer event runs `fof::events`; when the state changes
  the scene is rebuilt and repainted and every returned `Event` is sent via
  `host.send(event, payload)` (`hover`, `leave`, `select`, `brush` payloads carry row id, series,
  fields, selection and pointer context).

**Fluxen Addon module.** `assets/modules/fof/index.js` is the thin fluxen-side adaptor over the
deployed `fof_wasm.js`/`fof_wasm_bg.wasm`; it forwards the Addon contract and translates page
tokens into FoF `Style`: `--fg` → text, `--bg` → background, `--muted-fg` → axis,
`--primary`/`--error`/`--warn` → default series palette, page `fontFamily` → font family; colours
are resolved through the browser and converted to `{r,g,b,a}` with a 1×1 canvas probe. `options`
may override `style` and `margin`; any CSS colour string or `{r,g,b,a}` is accepted. Example
`examples/yaml/34.fof.addon.yaml` mounts a bar/line/area-capable spec with presentation switches
and hover/select/brush interaction; `.addon-fof` sizes the container in `assets/trait.css`. The
wasm files are build artifacts deployed next to `index.js` in
`crates/ui_leptos/assets/fof/` (gitignored; recipe in the module README).

## Verification (2026-12-24)

- `cargo test --features schema,png` (core 55 tests), `cargo clippy --all-targets --features
  schema,png`, and `cargo check --workspace --all-targets` clean; `cargo clippy -p fof-wasm
  --target wasm32-unknown-unknown` clean; release wasm built with `wasm-bindgen 0.2.130`.
- Headless Chromium (system chromium, CDP) against `crates/fof-wasm/test/parity.html` served from
  the repo root: 21/21 checks passed — bar example background/bar pixels/tick-label pixels;
  row-delta update grows the bar and domain; invalid delta rejected and canvas unchanged;
  full updates to `line-series` (east/west line pixels) and `aggregate` (sorted bar heights);
  CDP pointer checks on the interactive scene: hover → row `r1` payload, click select → `["r1"]`,
  second click `["r2"]`, shift-click toggles `["r2","r1"]`, drag on the linear axis produces a
  `brush` event (range 9..18, rows `r1`,`r2`), resize to 200×150 repaints with no error.
- Fluxen adaptor (`assets/modules/fof/index.js`) loaded with page CSS tokens: mount renders the
  bar example with `--primary`/`--bg` pixels, `apply` row delta redraws, no error attribute; CDP
  hover/click delivered through `host.send`; `cargo test -p stage --test examples` passes with
  `34.fof.addon.yaml` (parse + no-inline-style rules).

## Consequences

- One core, several carriers: scene, interaction and paint list contracts are identical across
  SVG, PNG and canvas; only the text rasterizer differs (browser font vs `ab_glyph`).
- The fluxen module stays thin and host-independent from the core's view; FoF knows no fluxen
  token, slot or uplink vocabulary.
- Building the wasm artifacts needs FoF's source (`crates/fof-wasm`); the fluxen Dockerfile build
  step is deferred until FoF is published as a repository, and the deployed wasm files remain
  gitignored.
- `serde_json` (plus `acc`) is pulled into the wasm bundle by the typed carriers; the release
  `.wasm` is about 0.8 MB before compression/trimming; optimising the bundle can be revisited
  when the acc carrier lands in M6.
