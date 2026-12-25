# 0005 — Encoding and carriers: typed core, JSON text and acc binary

Status: **Accepted** (2026-12-24).

## Context

The core works on typed Rust values; serialization lives outside the core. JSON text is required
because it is the LLM-facing form, the form of examples and golden tests, and the shape of the
host's Addon boundary (JS values). The world's binary wire is acc, and acc's own JSON text
converters already convert directly between text and bytes without an intermediate value tree.

## Decision

- **JSON text** is behind FoF's own `json` feature. The core crate and the acc binary carrier stay
  `serde_json`-free; the `json` feature serializes the typed values with `serde_json` (row fields
  through acc's optional serde bridge). acc's direct JSON text converter
  (`encode_json_with_spec` / `decode_json_with_spec`, ADR-0017 and ADR-0018 in acc) consumes the
  `typed::Spec` layer; the descriptor→typed-spec bridge landed in M23 (ADR 0029:
  `acc_typed_spec` / `acc_typed_state_spec` under `acc-carrier`).
- **acc binary** is an optional feature, carrying the world's wire, snapshots and replay. acc's
  two layers match FoF's two kinds of data:
  - the closed spec uses the schema-driven typed layer (`#[derive(AccWire)]` beside the serde
    derive; shared skip rules give canonical bytes);
  - open row records use the self-describing value layer, readable by a generic decoder without
    FoF's schema.
- **The LLM-facing schema** is generated from the same type declaration (schemars, the pattern
  fluxen uses for Accrete).
- **Prerequisite, already ruled and landed in acc:** `serde_json` is removed from acc entirely;
  `acc::Value` is the single value tree, `Encode`/`Decode` cover the generic layer, and the text
  converters are the serde_json interop path (`serde_json::to_string` → `encode_value_json`;
  `decode_value_json` → `serde_json::from_str`, with the penalty on the caller's side).

## Consequences

- The core crate has no JSON parser dependency; JSON support is one feature flag plus a derive.
- JSON stays a first-class carrier: it is the text form of the same typed spec and the only form an
  LLM writes.
- Depending on acc's direct text conversion, FoF gets one-pass text↔bytes with acc's boundary
  conventions (large integers as decimal text, bytes spelling, duplicate-key refusal).
