# 0052 — Wasm validation export

Status: **Accepted** (2026-12-24).

## Context

Core `validate(&Spec)` returns deterministic diagnostics with paths and stable codes, and wasm
`mount` surfaces spec errors through the host element, but browser hosts and in-page agents had
no way to validate a candidate spec without mounting it. M46 exposes the validation pass directly
through the wasm carrier.

## Decision

- Wasm (`fof-wasm`): `validate(spec) -> { ok, diagnostics }`:
  - parses the passed JS value as a `Spec` (malformed shapes reject with `spec: ...`);
  - on success returns `{ "ok": true, "diagnostics": [] }`;
  - on validation failure returns `{ "ok": false, "diagnostics": [{ "path", "code", "message" }] }`
    in core order, with `code` as the stable snake_case string (`Code::as_str`).
- No state is stored and no context is required; the function is side-effect free.
- Parity validates a valid bar spec (`ok true`, empty diagnostics), an invalid spec (empty row id
  and non-numeric cumsum produce `empty_row_id` at `data.rows[0].id` and
  `cumsum_requires_numeric` at `transforms[0].field`), and a malformed spec value rejection
  (146 checks total).
- Native tests `tests/m46.rs` check machine-readable diagnostic paths/codes/messages and the
  clean-spec `Ok(())` path (197 tests total).

## Consequences

- Hosts and agents can pre-validate generated specs in the browser with the same diagnostics as
  core, without creating a canvas or mutating document state.
- Workspace clippy, wasm32 clippy, wasm build and parity (146 checks) pass.
