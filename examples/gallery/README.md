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
- `options` — passed to the browser viewer (`controls`, `style`, `table`, `view`, ...)
- `spec` — FoF spec; when absent the case is table-only
- `data` — `{ rows: [...] }` (the server injects it into `spec.data` before encoding `spec.acc` and also serves it separately as `data.acc`)
- `state` — optional `ReaderState` (selection/hover/focus/presentation overrides), served as `state.acc`

The server validates every spec before serving a page. Table cases that also carry a `spec` render a companion chart above the table, linked through `workspace_reduce` / `workspace_chart_view`: table filter, paging, page scope, selection, hover, focus and cell edits propagate to the chart, and chart hover/selection propagates back to the table. `examples/gallery/example.html` is the fixed page template, `index.html` is the index template, and `module.js` is the current FoF browser module snapshot (the fluxen Addon copy, pending a shared browser-module move).

## Browser acc decode

`crates/fof-wasm` exports `decode_spec_acc`, `decode_data_acc`, `decode_state_acc` and `decode_delta_acc` (framed acc bytes → JSON-shaped values) so a fixed HTML host can consume acc case payloads directly.
