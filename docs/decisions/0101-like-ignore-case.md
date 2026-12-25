# 0101 — Like predicate ignore_case option

Status: **Accepted** (2026-12-25).

## Context

The `like` wildcard predicate (ADR 0094) matches strings case-sensitively. Text filters over
user-facing labels often need case-insensitive matching without enumerating variants. M95 adds
an optional `ignore_case` flag to `like`.

## Decision

- Spec (`spec.rs`): `Predicate::Like { field, pattern, ignore_case }` with
  `#[serde(default, skip_serializing_if = "is_false")] ignore_case: bool`; old JSON without the
  flag is unchanged and defaults to case-sensitive matching.
- Evaluation (`data.rs`): when `ignore_case` is true both pattern and string value are
  lowercased with Rust `str::to_lowercase` before the existing anchored `*`/`?` wildcard matcher
  runs; false keeps exact case. Non-string/missing fields still do not match.
- Validation (`validate.rs`): unchanged — `field` is checked with `require_field` at `.field`
  and the pattern accepts any string.
- Wasm parity mounts four-row line data on `#host6` with `pattern "a*"` checking `ignore_case:
  true` selects `a,b` and default case-sensitive selects `b` (250 checks total).
- Native tests `tests/m95.rs` cover mixed-case matching, default-sensitive result, uppercase
  pattern, wildcard/non-string behavior, JSON omission when false, round-trip with true, and
  unknown-field diagnostics (343 tests total).

## Consequences

- Specs can express case-insensitive prefix/contains-style text filters with one boolean.
- Case folding is Unicode lowercase; true changes neither wildcard semantics nor non-string
  exclusion.
- Workspace clippy, wasm32 clippy, wasm build and parity (250 checks) pass.
