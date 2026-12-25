# 0034 — Fluxen container wasm build step

Status: **Accepted** (2026-12-24).

## Context

FoF's wasm carrier was only deployed locally by hand (`crates/fof-wasm/pkg` copied into fluxen's
gitignored `crates/ui_leptos/assets/fof/`); the fluxen container image did not build it. Now that
`https://github.com/orbsh/fof` is published, the image can build the module from a pinned commit.

## Decision

- Fluxen's `Dockerfile` pins `FOF_COMMIT=e945c69a64ff5a43e25d0f80a8130f1456b1de5d` (FoF M27) and
  checks that commit's GitHub tarball against
  `sha256 014e6e309f5a227f5635d7ab6d319c7c170c8b63f2cee1b56d92ad7d696d38d9`.
- The step builds `cargo build --release --target wasm32-unknown-unknown --locked -p fof-wasm`
  and runs `wasm-bindgen --target web --out-dir pkg` with a dedicated CLI pinned to `0.2.130`
  (`/opt/fof-wasm-bindgen/wasm-bindgen`), because `fof-wasm` pins `wasm-bindgen = "=0.2.130"`
  while the image's shared CLI remains `0.2.131` for the other modules.
- It copies `assets/modules/fof/index.js` plus the generated `fof_wasm.js` and
  `fof_wasm_bg.wasm` into `crates/ui_leptos/assets/fof/` before `trunk build --release`, so
  `/assets/fof/index.js` is served by the image like the other modules.
- `.dockerignore` excludes `crates/ui_leptos/assets/fof/` so a local deployed copy is never
  build context.
- `assets/modules/fof/README.md` documents the container step and keeps the local manual recipe
  for development. To move FoF forward, update `FOF_COMMIT`, `FOF_TARBALL_SHA256` and (if the
  crate pin changes) `FOF_WASM_BINDGEN_VERSION`.

## Consequences

- The image builds the FoF wasm module reproducibly from the published repository with no
  checked-in blob; the published M27 module was verified in a scratch `rust:1.98-slim` Docker
  build (`fof_wasm.js` 24 999 bytes, `fof_wasm_bg.wasm` 1 096 509 bytes).
- Fluxen's tracked changes are only the Dockerfile step, `.dockerignore` entry and the fof
  module README; the deployed `crates/ui_leptos/assets/fof/` files stay gitignored.
- All planned FoF milestones M1–M28 landed; the wasm/JS binding for `MorphTransition` landed in
  M29 (ADR 0035); a timeout/force-finish convenience in the JS timer wrapper remains a possible
  future addition.
