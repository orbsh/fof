# 0001 — FoF is a standalone data-visualization library

Status: **Accepted** (2026-12-24).

## Context

Fluxen's chart experience (ADR 0051, ADR 0053) exposed the costs of borrowing a preset-chart
library: an options-patch API with no state replacement, series inferred from colour-channel
values, HTML legends rebuilt outside the library, grouping transforms scoped to layers, and a
module keeping a second state model. Traditional chart libraries also have a narrow external
interface — roughly spec in, pixels out, plus a callback — so scales, ticks, mark geometry, hit
testing, hover and selection state stay private and cannot be read or driven from outside.

With AI, the cost of glue collapses and what stays scarce is a model whose every axis can be read
and written from outside: one model, many carriers, everything observable and injectable.

## Decision

FoF (**Form of Figures**) is a standalone Rust data-visualization library: data plus a declarative
spec in, a figure out. It is LLM-first and exposes a wide, orthogonal, complete external interface.

- **Own library and repository.** FoF is not a crate inside fluxen's workspace: the surface is
  large and its release cadence differs from the host's. Fluxen integration comes later through a
  thin wasm Addon module; the library itself is host-agnostic and knows nothing about fluxen's
  style tokens, slots or uplink vocabulary.
- **Closed grammar, not preset chart types.** Marks + channels + scales + coordinates + transforms
  compose a figure; there is no "chart type" switch. The grammar ships with JSON Schema,
  diagnostics and a draw readout.
- **One core, several carriers.** The Rust core runs natively (headless tests, server-side
  SVG/PNG) and as wasm in the browser.
- **Not a 3D, force-graph or GIS renderer.** Those domains are outside the library.
- **The existing fluxen chart module is untouched.** `assets/modules/g2chart` stays usable; FoF is
  its successor, not an immediate edit target.

The name is an X-o-X homage to Grammar of Graphics (GoG): Grammar → Form; GoG is the grammar that
assembles graphics, FoF is the form a figure takes.

## Consequences

- The core carries no host vocabulary; all translation lives in the host-side Addon module.
- The project owns its spec grammar, schema and renderer kernels (see 0006 for the borrowed
  pixel/text kernels).
- Fluxen's examples and parity checks come after the core and its native backends exist.
