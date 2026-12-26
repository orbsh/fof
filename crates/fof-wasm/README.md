# fof-wasm — browser carrier

FoF's browser carrier: a `wasm-bindgen` Addon module and a canvas 2D backend. The core crate
stays host-free; this crate parses the plain JS values that cross the Addon boundary, builds the
scene with `fof`, paints the scene's paint list on a 2D canvas and routes pointer events through
`fof::events` (ADR 0011).

## API (Addon contract)

```text
mount(el, data, host, options) -> ctx
update(ctx, data)
apply(ctx, delta)
resize(ctx, w, h)
unmount(ctx)
link_slot(ctx, fields) -> { fields, tuples } | null
link_slot_text(ctx, fields) -> string | null
link_parse(text) -> { fields, tuples }
link_rows(ctx, slot) -> [rowId]
apply_link(ctx, slot | null)
transition_start(ctx, { spec, data?, state?, duration_ms, easing?, baselines? })
transition_delta(ctx, { delta, duration_ms, easing?, baselines? })
morph_transition_start(ctx, { spec, data?, state?, duration_ms, easing? })
transition_at(ctx, elapsed_ms) -> bool
transition_cancel(ctx)
tooltip(ctx, row_id, x, y) -> { title, entries, anchor, x, y, width, height, side } | null
mark_hit(ctx, x, y, tolerance) -> { mark, row_id, series } | null
mark_hits(ctx, x, y, tolerance) -> [{ mark, row_id, series }]
pixel_at_value(ctx, channel, value) -> number | null
value_at_pixel(ctx, channel, pixel) -> number | null
pixel_at_label(ctx, channel, label) -> number | null
label_at_pixel(ctx, channel, pixel) -> string | null
axis_hit(ctx, x, y, tolerance) -> { channel, part, label, value, position } | null
color_legend(ctx) -> { field, min, max, log, stops, ticks } | null
legend_layout(ctx, x, y, horizontal) -> [{ series, color, hidden, x, y, width, height, swatch_x, swatch_y, swatch_size }]
legend_layout_wrapped(ctx, x, y, max_width) -> [{ series, color, hidden, x, y, width, height, swatch_x, swatch_y, swatch_size }]
legend_hit(ctx, x, y, origin_x, origin_y, horizontal, tolerance) -> { index, series, hidden } | null
legend_hit_wrapped(ctx, x, y, origin_x, origin_y, max_width, tolerance) -> { index, series, hidden } | null
legend_click(ctx, x, y, origin_x, origin_y, horizontal, tolerance) -> legend_toggle | null
legend_click_wrapped(ctx, x, y, origin_x, origin_y, max_width, tolerance) -> legend_toggle | null
key(ctx, key, extend) -> ()
svg(ctx) -> string
svg_legend(ctx, origin_x, origin_y, horizontal) -> string
svg_legend_wrapped(ctx, origin_x, origin_y, max_width) -> string
png(ctx, fontData) -> Uint8Array
png_scaled(ctx, fontData, scale) -> Uint8Array
png_legend(ctx, fontData, origin_x, origin_y, horizontal) -> Uint8Array
png_legend_scaled(ctx, fontData, origin_x, origin_y, horizontal, scale) -> Uint8Array
png_legend_wrapped(ctx, fontData, origin_x, origin_y, max_width) -> Uint8Array
png_legend_wrapped_scaled(ctx, fontData, origin_x, origin_y, max_width, scale) -> Uint8Array
validate(spec) -> { ok, diagnostics }
spec_schema() -> string
state_schema() -> string
state_json(ctx) -> ReaderState JSON
csv(ctx) -> string
markdown(ctx) -> string
html(ctx) -> string
scene_json(ctx) -> { width, height, scales, shapes, axes, polar_axes, marks, elements, controls, readout, rows, encoding, series_field, coordinate }
accessible_table(ctx) -> { columns, rows, row_ids, selected_row_ids, hovered_row_id, focused_row_id, hidden_series, summary }
```

JS helper (`js/transition.js`):

```js
import { playTransition } from "./js/transition.js";
const { promise, cancel, finish } = playTransition(wasm, ctx, payload, scheduler?, options?);
await promise; // true when finished, false when cancelled
```

- `options.timeout_ms` (optional finite non-negative number) forces the transition to its
  target frame after that wall-clock time even when frames stall; `finish()` force-finishes it
  immediately. Both clear pending frames/timers and resolve `true`; the default scheduler uses
  `setTimeout`/`clearTimeout` (or an injected scheduler can provide `timeout`/`clearTimeout`).

- `data`: `{ spec, data?, state? }` — FoF spec JSON, optional data table (defaults to the spec's
  inline rows), optional reader state.
- `options`: `{ style, margin }` — canonical FoF `Style`/`Margin` JSON. The fluxen-side JS adaptor
  translates page tokens into this shape.
- `delta`: any subset of `{ spec?, data?, row_delta?, state? }`. `row_delta` is FoF's id-keyed
  `append`/`update`/`remove` delta and is applied atomically. A delta is applied to a clone and
  built before commit: an invalid delta leaves the previous document and canvas intact and throws
  a JS error.
- `update`: full replacement of `{ spec, data?, state? }`; style and margin stay mount-time.
- `resize`: CSS pixels; the canvas backing store uses `devicePixelRatio`, the scene is rebuilt at
  the new view size.
- Linkage: `link_slot(ctx, fields)` takes a field name or an array of field names and derives
  `{ fields, tuples }` from the context's current selection (`null` when nothing is selected);
  a row links when all fields equal one tuple (no per-field cross products);
  `link_rows(ctx, slot)` returns matching row ids; `apply_link(ctx, slot)` projects the slot onto
  the state and repaints atomically (`null` clears the linked selection); slot values must be
  JSON scalars; linkage emits no events. `link_slot_text(ctx, fields)` returns the canonical
  persistent JSON text `{ "fields": [...], "tuples": [[...]] }` (`null` when nothing is
  selected); `link_parse(text)` revives it into the JS slot object; `link_rows` and `apply_link`
  also accept that text token directly. The token is validated on decode; transport and storage
  stay with the host.
- Transition: `transition_start(ctx, { spec, data?, state?, duration_ms, easing?, baselines? })` animates from
  the committed document to the target (`easing`: `linear` (default), `ease_out_cubic` or
  `ease_in_out_cubic`; `baselines`: optional `{ enter?: { field: number }, exit?: { field:
  number } }` per-field numeric start/end values for entering/exiting rows, default zero);
  `transition_at(ctx, elapsed_ms)` paints a frame and returns `true` when
  finished (committing the target document); `transition_cancel(ctx)` restores the committed
  document. `transition_delta(ctx, { delta, duration_ms, easing?, baselines? })` starts the same
  transition from the committed document with the target produced by applying the `DataDelta`
  atomically (`Data::apply_delta` semantics; invalid deltas throw with `delta.*` diagnostics).
  `morph_transition_start(ctx, { spec, data?, state?, duration_ms, easing? })` starts a
  cross-spec scene morph from the committed document (non-data structure may differ, for
  example bar→point, when the endpoint scenes are morphable; incompatible shapes throw with
  `morph.*` diagnostics). `transition_at` and `transition_cancel` drive and cancel either
  transition kind.
  The host owns the clock; transitions emit no events; `apply`/`update`/`resize` and
  pointer input cancel an active transition. `js/transition.js` exports `playTransition(wasm, ctx,
  payload, scheduler?)`, which owns the `requestAnimationFrame` loop (or an injected
  `{ request, cancel }` scheduler) and returns `{ promise, cancel }`; the promise resolves `true`
  on completion and `false` on cancellation. Payloads containing a `delta` key start through
  `transition_delta`; payloads with `morph: true` start through `morph_transition_start` (the
  helper strips the marker); otherwise `transition_start`. The optional fifth argument accepts
  `{ timeout_ms }` and the returned controller adds `finish()`; both force the target frame via
  `transition_at(ctx, duration_ms)` and resolve `true` (M30, ADR 0036).
- Tooltip: `tooltip(ctx, row_id, x, y)` lays out the declared `interaction.tooltip` for a
  visible row around the pointer anchor (fixed metrics/placement/clamping from M32, ADR 0038)
  and returns `{ title, entries, anchor, x, y, width, height, side }`, or `null` when no
  tooltip is declared or the row is not visible. The engine never creates a tooltip the spec did
  not declare.
- Scale mapping: `pixel_at_value(ctx, channel, value)` maps a value on a continuous position
  channel (`linear`, `log` or `time`, cartesian) to a view pixel, and `value_at_pixel(...)`
  inverts it with clamping to the scale range; both return `null` for band/point scales,
  non-position channels, non-point log values invalid for the scale (e.g. `<= 0`) or non-finite
  arguments (M60, ADR 0066). `pixel_at_label(ctx, channel, label)` returns the centre pixel
  of a band/point category and `label_at_pixel(...)` returns the category containing a pixel,
  clamped to the first/last category outside the range; both are `null` for continuous scales
  or unknown labels (M61, ADR 0067).
- Mark hits: `mark_hit(ctx, x, y, tolerance)` returns the topmost mark hit
  (`{ mark, row_id, series }`) or `null`; `mark_hits(...)` returns every hit in draw order
  (later marks on top); tolerance is in view pixels and clamped at zero (M59, ADR 0065).
- Continuous colour legend: `color_legend(ctx)` returns `{ field, min, max, log, stops, ticks }`
  for a linear/log `color` channel (`stops` carry `position` 0..1 and `color`; `ticks` carry
  `position`, `value` and `label`), or `null` for a discrete/absent colour channel (M102,
  ADR 0108); the same data rides `scene_json().controls.color_legend` when present.
- Axis/legend chrome: `axis_hit(ctx, x, y, tolerance)` tests baseline/tick/label boxes for the
  nearest-first axis hit (`part` `line`/`tick`/`label`); `legend_layout(ctx, x, y, horizontal)`
  lays out `Controls.legend` with fixed metrics and `legend_hit(...)` returns the entry hit
  (`{ index, series, hidden }`) or `null`; `legend_click(...)` toggles that series in
  `hidden_series`, repaints, emits `legend_toggle` and returns the same payload or `null`
  (M40, ADR 0046). `legend_layout_wrapped(ctx, x, y, max_width)`, `legend_hit_wrapped(...)`
  and `legend_click_wrapped(...)` wrap the horizontal legend at `max_width` pixels with the same
  boxes/hit/toggle rules (M68, ADR 0074).
- Keyboard: `key(ctx, key, extend)` accepts DOM `KeyboardEvent.key` names (`ArrowRight`,
  `ArrowLeft`, `ArrowDown`, `ArrowUp`, `Home`, `End`, `Enter`, `Space`/`" "`, `Escape`), moves
  keyboard focus through visible rows, activates selection on Enter/Space, clears focus on
  Escape, and emits `focus` / `activate` events (M34, ADR 0040). When the style provides
  `focus_color`, the focused mark is repainted with it (selection > hover > focus) and
  `scene_json` marks carry `focused: true` (M42, ADR 0048).
- Snapshot: `scene_json(ctx)` returns the full computed scene as data — scales, axes, marks
  (with tagged geometry), paint elements, controls, readout, visible rows and encoding — matching
  core `scene_to_json` (M35, ADR 0041).
- SVG export: `svg(ctx)` returns the current scene and style as a self-contained SVG document
  (same paint list as the canvas, including selection/hover/hidden-series state; escaping follows
  the core writer) (M41, ADR 0047).
- PNG export: `png(ctx, fontData)` rasterizes the current scene to PNG bytes (`Uint8Array`)
  using caller-supplied font bytes; invalid font or unknown context rejects (M45, ADR 0051).
- Static legend export: `svg_legend(ctx, origin_x, origin_y, horizontal)` and
  `png_legend(ctx, fontData, origin_x, origin_y, horizontal)` append the series legend paint
  elements at the given origin using the stored style (visible entries filled in series/token
  colours; hidden entries hollow with `axis_color` outline and label) (M50, ADR 0056).
- Scaled PNG export: `png_scaled(ctx, fontData, scale)` and
  `png_legend_scaled(ctx, fontData, origin_x, origin_y, horizontal, scale)` multiply every
  paint coordinate/length/stroke/text size and output dimensions by `scale`; scale must be
  finite and positive (M53, ADR 0059).
- Static export: `svg(ctx)` / `png(ctx, font_data)` export the scene; `svg_legend`,
  `png_legend`/`png_legend_scaled` append the unwrapped legend and `svg_legend_wrapped`/
  `png_legend_wrapped`/`png_legend_wrapped_scaled` append the wrapped horizontal legend at
  `max_width` pixels (M71, ADR 0077).
- State export: `state_json(ctx)` returns the current effective `ReaderState` JSON with default
  fields omitted (`{}` when default); unknown contexts throw like other queries (M66, ADR 0072).
- CSV export: `csv(ctx)` returns the accessible table as CSV text with header row, `\n` line
  endings and RFC 4180 quoting (M74, ADR 0080).
- Markdown export: `markdown(ctx)` returns the accessible table as a Markdown table with pipe/
  newline escaping and heading separator row (M85, ADR 0091).
- HTML export: `html(ctx)` returns the accessible table as an HTML `<table>` with escaped cells
  and `<br>` for newlines (M97, ADR 0103).
- Schema export: `spec_schema()` and `state_schema()` return the core `Spec` and `ReaderState`
  JSON Schema documents as strings, matching `fof::spec_schema()` / `fof::state_schema()` (M44,
  ADR 0050).
- Validation export: `validate(spec)` runs core `validate` without mounting and returns
  `{ ok, diagnostics: [{ path, code, message }] }`; malformed spec values reject with
  `spec: ...` (M46, ADR 0052).
- Accessible table: `accessible_table(ctx)` returns `{ columns, rows, row_ids, selected_row_ids,
  hovered_row_id, focused_row_id, hidden_series, summary }` for the visible rows (id, series
  field, sorted remaining fields; plain labels; effective interaction state; hidden series
  counted in the deterministic structural summary) (M36, ADR 0042; state fields M49, ADR 0055).
- Pointer wiring: `pointermove` → hover, `pointerleave` → leave, `pointerdown` + `pointerup`
  → click or (drag ≥ 4 px with a declared brush) brush; while dragging with a declared brush,
  `pointermove` emits `brush_preview` events and updates the live brush/selection, and release
  commits `brush`; modifier keys (shift/ctrl/meta) set the multi-select `extend` flag. Events go
  up as `host.send(event, payload)` with `event` one of `hover`, `leave`, `select`, `brush`,
  `brush_preview` (live during a brush drag), `focus`, `activate`, `legend_toggle`, and the payload carrying row
  identity, series, field values, selection and pointer context. Events are delivered from the
  enclosing callback only after the wasm context borrow is released (M101, ADR 0107), so a
  `host.send` callback may call `tooltip`, `legend_layout`, `mark_hit` or other queries
  synchronously without trapping on a re-entrant borrow.

## Build

```sh
cd ~/world/fof
cargo build -p fof-wasm --release --target wasm32-unknown-unknown --offline
wasm-bindgen --target web --out-dir crates/fof-wasm/pkg \
  target/wasm32-unknown-unknown/release/fof_wasm.wasm
```

`wasm-bindgen` CLI and the crate must agree on the version (`0.2.130` here).

## Browser parity check

`test/parity.html` is served from the repository root (e.g. `python3 -m http.server 8123` from
`~/world/fof`) and loaded in a headless Chromium with remote debugging. It mounts the bar example,
checks pixels and text, applies a row delta and an invalid delta, updates to the line-series and
aggregate examples with pixel probes, unmounts, then mounts an interactive bar scene on `#host2`
for CDP pointer checks (hover, single/multi select, range brush) and a resize check. The expected
pixel values are the scene geometry contract shared with SVG/PNG; text pixels are only checked
for presence because canvas uses the browser font while the PNG backend takes caller font bytes.
