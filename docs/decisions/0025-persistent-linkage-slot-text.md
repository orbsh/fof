# 0025 — Persistent linkage slot text carrier

Status: **Accepted** (2026-12-24).

## Context

M17 made linkage slots multi-field tuples, but a slot only existed as an in-memory `LinkSlot` /
JS object. Hosts that pause a session, store a filter, or pass a selection across a process
boundary had to invent their own encoding and validation. M19 gives the slot a strict portable
text form in the existing JSON carrier and lets the wasm binding emit and consume it directly.

## Decision

- Core (`json` feature): `link_slot_to_json(slot)` / `link_slot_from_json(text)` in `carrier.rs`.
  The text is the compact JSON object `{ "fields": [...], "tuples": [[scalar, ...], ...] }`:
  - exactly the keys `fields` and `tuples` (unknown or missing keys are refused);
  - `fields` is an array of strings; `tuples` is an array of arrays of JSON scalars (null, bool,
    finite number, string), preserving tuple order; non-scalar values are refused;
  - encode and decode both validate the slot shape via `LinkSlot::validate` (non-empty unique
    fields, every tuple length equals the field count); encode also refuses non-finite numbers
    because JSON cannot carry them;
  - failures are `CarrierError::Encode` / `CarrierError::Decode`; an empty `tuples` array is a
    valid slot (matches nothing).
- `LinkSlot::validate` becomes public for hosts that construct slots by hand.
- wasm:
  - `link_slot_text(id, fields) -> string | null` derives the slot for a field string/array and
    returns the canonical JSON text (`null` when nothing is selected);
  - `link_parse(text) -> { fields, tuples }` revives a token into the JS slot object, throwing on
    invalid text;
  - `slot_from_js` accepts either the JS object shape, a JSON text token, or `null`, so
    `link_rows` and `apply_link` take persisted/remote tokens directly;
  - `fof-wasm` enables `fof`'s `json` feature (it already carries `serde_json`) to use the same
    carrier implementation as native callers.

The token is inert text: FoF does not define transport, storage, authentication or expiry. A host
transmits or stores it and passes it back; decode-time validation is the trust boundary.

## Consequences

- A slot survives process restarts and crosses hosts as one validated JSON string; native and
  browser callers share the same shape and validation rules.
- Parity checks now cover token derivation, parsing, target queries with tokens, multi-field
  tokens and invalid-token rejection (65 checks total); `tests/m19.rs` covers round trips, encode
  and decode refusal paths, and linking with a parsed slot (106 native tests total).
- Remote/persistent tokens landed; network transport, the acc direct text bridge and the fluxen
  wasm build step remain open.
