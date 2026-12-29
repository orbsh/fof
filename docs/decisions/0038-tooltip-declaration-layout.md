# 0038 — Tooltip declaration and content layout

Status: **Accepted** (2026-12-24).

## Context

ADR 0010 left tooltip content layout open, while ADR 0002 forbids the engine from inventing a
tooltip the spec did not declare. M32 adds an explicit tooltip declaration under
`interaction.tooltip` plus a deterministic layout helper (core and wasm).

## Decision

- Spec (`spec.rs`): `Interaction.tooltip: Option<Tooltip>` with
  `Tooltip { fields: Vec<String>, title: Option<String> }` (serde skip when absent; AccWire and
  schema derives included). `Interaction::is_empty` treats a tooltip as interaction content.
  Validation (`validate.rs`):
  - an empty tooltip (no fields and no title) errors at `interaction.tooltip` with
    `empty_tooltip_fields`;
  - `title` and every `fields[i]` go through the existing `require_field` against the
    post-transform row schema, so unknown, missing or null fields report `unknown_field` /
    `field_missing_in_rows` / `field_has_null_values` at `interaction.tooltip.title` or
    `interaction.tooltip.fields[i]`.
- Layout (`tooltip.rs`): `tooltip_layout(scene, style, row_id, anchor) -> Option<TooltipLayout>`
  - returns `None` when no tooltip is declared or the row is not visible in the scene;
  - content: `title: Option<TooltipEntry>` from the declared title field, `entries` in declared
    `fields` order (`field` name + formatted `Datum::label()` value); fields absent from the
    evaluated row are skipped;
  - fixed metrics from `style.font_size` (fallback 12 if non-finite/non-positive): padding `8`,
    line height `font_size * 1.4`, char width `font_size * 0.6`; entry width measures
    `"field: value"`, title measures its value; when guide comparison entries exist they add one
    line each and widen the box for their `"series · field: value"` label plus the swatch offset;
    height is `line_count * line_height + 2*8`;
  - placement: offset `12`; prefer right of anchor, flip left when right overflows and left fits;
    prefer below, flip above when below overflows and above fits; clamp top-left to the scene
    bounds; expose `side` (`right`/`left`), `anchor`, `x`, `y`, `width`, `height`.
- Wasm (`fof-wasm`): export `tooltip(ctx, row_id, x, y) -> layout | null` returning JSON
  `{ title, entries, anchor, x, y, width, height, side }`; parity adds `tooltip` checks on
  `#host5` (106 checks total).

## Consequences

- Hosts can render hover tooltips from declared field lists without inventing content or
  duplicating layout rules; the engine still emits no auto-tooltip.
- Native tests `tests/m32.rs` cover content/placement metrics, left/above flipping and bounds
  clamping, absence/row checks, validation diagnostics and JSON round-trip (148 tests total);
  workspace clippy, wasm32 clippy, wasm build and parity (106 checks) pass.
- Remaining from ADR 0010: none (keyboard/accessibility interaction landed in M34, ADR 0040).
