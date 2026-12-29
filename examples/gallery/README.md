# FoF example gallery

Fixed-layout HTML pages for the FoF examples that used to live in fluxen's `walkthrough_fof.py`. Each case is stored as YAML; the server turns its spec/data/state into acc payloads (`spec.acc`, `data.acc`, `state.acc`) and the fixed HTML page decodes them with the wasm carrier.

## Run

```sh
cd ~/world/fof
cargo build -p fof-wasm --release --target wasm32-unknown-unknown --offline
wasm-bindgen --target web --out-dir crates/fof-wasm/pkg target/wasm32-unknown-unknown/release/fof_wasm.wasm
cargo run --offline -p fof --features json,acc-carrier --example gallery -- 3010
```

Open <http://127.0.0.1:3010/>: the index lists every case; each `/example/<name>.html` page renders one fixed-layout figure (chart or table) and exposes its raw YAML plus acc downloads.

## Case files

`cases/<name>.yaml` carries:

- `title`, `description`, `mode` (`chart` default, or `table`)
- `options` — passed to the browser viewer (`style`, `events`, `table`, `view`, `hover_debounce_ms`; hover/table_hover events default to a 100ms trailing debounce and row dedupe, click/keyboard events are immediate, `events: "all"` raw telemetry bypasses it); every chart reserves a top strip for the top-left series legend and the top-right gear button (which slides the settings panel in from the right), holding the universal coordinate/mark/stack, fill/stroke surface, colour and legend controls; fill/stroke defaults follow the mark (bar/point/text fill, optional bar/line stroke; line stroke, optional fill) and share one `surface` pill group; clicking outside the panel, losing focus, or pressing Escape closes it; control/legend changes cross-fade the canvas (~220ms, skipped under reduced motion); `style.color_scheme` is always sent as the OKLCH scheme (legacy `series_colors`/`sequential_colors` are gone); category colour fields use the OKLCH picker ported from fluxen — a swatch + `oklch(L C H)` literal that expands to L/C/H sliders (with numeric boxes and colour bars), converted to the FoF sRGB `Color` token on apply/emit
- `spec` — FoF spec; when absent the case is table-only
- `data` — columnar JSON `{ ids, columns }` in the case YAML (optional `missing` lists absent cell indices); the server injects it into `spec.data` before encoding `spec.acc` and also serves it separately as `data.acc`. Legacy `{ rows: [...] }` input is still accepted by the decoder; `decode_data_acc` returns the columnar shape
- `state` — optional `ReaderState` (selection/hover/focus/presentation overrides), served as `state.acc`

The server validates every spec before serving a page. Table cases that also carry a `spec` render a companion chart above the table, linked through `workspace_reduce` / `workspace_chart_view`: table filter, paging, page scope, selection, hover, focus and cell edits propagate to the chart, and chart hover/selection propagates back to the table. `examples/gallery/example.html` is the fixed page template, `index.html` is the index template, and `module.js` is the current FoF browser module snapshot (the fluxen Addon copy, pending a shared browser-module move).

## Browser acc decode

`crates/fof-wasm` exports `decode_spec_acc`, `decode_data_acc`, `decode_state_acc` and `decode_delta_acc` (framed acc bytes → JSON-shaped values) so a fixed HTML host can consume acc case payloads directly.

## Host event levels

The browser module keeps the full raw wasm event stream internally (tooltip guides still follow every pointer move), but the `host.send(event, payload)` callback is filtered by `options.events` (alias `options.event_level`):

- `off` / `none` / `0` — publish no host events.
- `deterministic` / `default` / `1` (default) — publish only discrete events: clicks (`select`, `activate`), `focus`, committed `brush`, `legend_toggle`, controls and table events, plus `hover` only when a point/row is entered or changed. Per-pointer-move `hover` samples on the same row or blank canvas are dropped; moving off a point publishes one `leave` with `row_id`; `brush_preview` is dropped.
- `all` / `verbose` / `pointer` / `2` — publish every raw wasm event, including per-move hover coordinates and drag `brush_preview` samples.

`options.events` accepts both the string names and the numeric levels.
