# 0097 — Fluxen integration

Status: **Accepted** (2026-12-25, implemented in the fluxen Addon module and example).

## Context

ADR 0011 added the basic fluxen Addon module (page-token theme translation plus the
mount/apply/update/resize/unmount contract) while FoF was at M5. FoF then grew its reader
state, interaction events, data deltas, exports and style tokens through M90, and PLAN §7 still
listed the full fluxen integration as later work. M91 closes that integration gap without moving
fluxen vocabulary into the core.

## Decision

- **Theme path (fluxen side).** `assets/modules/fof/index.js` resolves the page tokens `--fg`,
  `--bg`, `--muted-fg`, `--primary`, `--error`, `--warn` and `--border-color` through the browser
  and maps them to the complete FoF `Style` shape, including `sequential_colors`, `grid_color`,
  `grid_width`, `donut_hole` and `focus_color`; mount-time `options.style`/`options.margin`
  override tokens or margins, and colours may be CSS colour strings or `{r,g,b,a}` objects.
- **Data and update path.** The fluxen Addon `data` slot carries the initial `{ spec, data?,
  state? }` payload (inline `data.default` still works); `updates` is an ordinary list slot whose
  rows are FoF deltas (`{ spec?, data?, row_delta?, state? }`), each forwarded once by the host
  to FoF `apply` (never a full resend). `row_delta` uses FoF's id-keyed append/update/remove
  semantics.
- **Event path.** FoF `host.send(event, payload)` reaches the fluxen Addon `sink` (for example
  `sink: {dest: fof/select}`) for hover/leave/select/brush events; the module never names a fluxen
  slot or destination.
- **Shipped example.** `examples/yaml/34.fof.addon.yaml` mounts from the `fof_chart` data slot,
  appends a two-row `row_delta` through the `fof_updates` list slot, declares hover/multi-select/
  y-brush interaction and a presentation mark/stack menu, and routes events to `fof/select`.
- **Deployment pin.** Fluxen's `Dockerfile` pins `FOF_COMMIT` to `516a1e80aa2e8515918b2748231ca1f5c8436532`
  (FoF M90) with tarball sha256 `8a486641984b22dcbdf208cfc260e805fb48d4f599a6ccedf024c146bb94759c`;
  the deployed `crates/ui_leptos/assets/fof/` copy carries the current wasm/glue/adaptor.
- **Boundaries.** The existing fluxen `assets/modules/g2chart` stays untouched and usable; FoF
  still knows no fluxen token, slot or uplink vocabulary. A renderer remains a URL on an Addon
  node, not a new Accrete variant.

## Verification (2026-12-25)

- Fluxen `cargo test -p stage --test examples --offline`: 2/2 pass (`34.fof.addon.yaml` parses;
  no inline `attrs.style`).
- Headless Chromium e2e against `stage serve --port 3102` with the fresh deployed FoF wasm and
  `00.main.yaml` + `34.fof.addon.yaml`: the Addon mounted one `[data-fof-canvas]` at 574×360
  (`data-module-mounted="true"`, no `data-fof-error`, `window.__errs` empty, no console output);
  sending the `fof_updates` row delta changed the canvas pixel hash
  `1128827253 -> 3649759967` while the canvas stayed mounted, proving `apply` received only the
  delta and repainted.
- FoF core unchanged by M91: workspace tests and parity remain at 331 / 242 from M90.

## Consequences

- Fluxen can host FoF charts through one URL-addressed Addon module: page-token theming, data
  slots, incremental row deltas and uplink events all cross existing fluxen mechanisms.
- The FoF core remains host-agnostic; fluxen's g2chart module is untouched and continues to work.
- The Dockerfile pin is a published FoF commit, so container builds reproduce the same wasm
  carrier without local source.
