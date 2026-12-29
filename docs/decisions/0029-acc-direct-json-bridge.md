# 0029 — acc direct JSON text bridge (descriptor → `typed::Spec`)

Status: **Accepted** (2026-12-24).

## Context

ADR 0012 kept FoF's JSON text carrier on `serde_json` because acc's direct JSON converters
(`acc::encode_json_with_spec` / `decode_json_with_spec`) consume `acc::typed::Spec`, and no
bridge from FoF's `AccWire` descriptor (`acc::TypeDesc`) to that runtime spec existed. M23
implements the bridge on the FoF side.

## Decision

Under the `acc-carrier` feature (the descriptor requires the `AccWire` derive):

- `acc_json_spec_from_descriptor(&acc::TypeDesc) -> acc::Spec` walks any Fluxen descriptor into an
  `acc::typed::Spec`:
  - struct descriptors become closed acc structs with fields in declaration order, names and
    optional flags preserved;
  - `Option<T>` / `Box<T>` unwrap to `T`; `Vec<T>` and `[T; N]` become `List(T)`;
    `BTreeMap<String, V>` / `HashMap<String, V>` become `Map(V)`;
  - `String`/`str` → `Str`; `bool` → `Bool`; `u8/u16/u32/u64/usize` → matching unsigned kinds;
    `i8/i16/i32/i64/isize` → matching signed kinds; `f32`/`f64` → matching floats;
  - enums, tuples, references, `Value`/`Number`, unknown names and nested descriptors that are
    enums map to `acc::Spec::Variant` (self-describing variant values), because
    `acc::typed::Spec` has no enum, tuple or schema-reference kind;
  - recursion is cut at depth 64 to `Variant`; structs with zero or more than 64 fields fall
    back to `Variant`.
- `acc_json_spec()` returns the bridged spec for FoF's `Spec` descriptor;
  `acc_json_state_spec()` returns the same for `ReaderState`.
- The bridge does not change FoF's human/LLM-facing JSON carrier (`json` feature, `serde_json`
  typed serialization, ADR 0012) and does not change the acc binary frame carrier; it makes the
  acc direct JSON text converters usable with FoF's closed grammar for callers that want variant
  bytes or schema-guided parsing.

## Consequences

- Hosts can call `acc::encode_json_with_spec(&acc_json_spec(), json, None)` and
  `acc::decode_json_with_spec(...)` on FoF spec/state JSON; the bridged structs enforce required
  fields, optional field handling and scalar field types, while enum/tuple/value regions travel
  as opaque self-describing variants.
- `tests/m23.rs` covers the `examples/bar.json` round trip, a complex spec with all transform
  kinds/enums/interaction/presentation, state round trips, required-field rejection and malformed
  state rejection (122 native tests total); wasm parity is unchanged (75 checks).
- Enum/tuple/value regions are not schema-checked by acc until `acc::typed::Spec` grows enum
  support; automatic baseline inference from geometry landed in M24 (ADR 0030); geometry path
  morphing landed as a primitive in M25 (ADR 0031); cross-mark scene morphing landed in M26
  (ADR 0032); `MorphTransition` landed in M27 (ADR 0033); the fluxen wasm build step landed in
  M28 (ADR 0034).
