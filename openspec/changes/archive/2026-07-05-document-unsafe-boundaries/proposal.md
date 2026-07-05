## Why

The deep quality audit found that unsafe and foreign-interface code is
concentrated in expected backend/host-boundary modules, but most local safety
invariants are implicit. Before Rust becomes the reference for additional
language ports, those invariants should live next to the code they justify.

## What Changes

- Add concise `SAFETY:` comments to production unsafe blocks and wrappers in
  backend/host-boundary code.
- Document the local invariant for each unsafe operation: pointer validity,
  initialization, OS API contract, union-field access, signal-safety,
  descriptor ownership, restoration behavior, or failure handling.
- Keep the pass behavior-preserving unless a comment pass uncovers a tiny
  obviously-safe cleanup that does not change runtime semantics.
- Verify the documentation pass with formatting, tests, clippy, docs, and
  OpenSpec validation.
- Non-goals:
  - no backend redesign
  - no platform behavior changes
  - no Windows non-BMP glyph fallback implementation
  - no WidgetNode architecture work
  - no declarative layout/alignment work

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `quality-portability`: make dangerous-construct review actionable by
  requiring local unsafe-boundary documentation in production code.

## Impact

- Affected code:
  - `src/backend/unix.rs`
  - `src/backend/windows.rs`
  - `src/backend/freebsd_console.rs`
  - `src/backend/linux_console.rs`
  - `src/backend/gpm.rs`
  - `src/backend/sysmouse.rs`
  - `src/backend/capabilities.rs`
  - `src/widgets/file_dialog_support.rs`
  - `src/widgets/status_views.rs`
- Expected runtime impact: none.
- Expected public API impact: none.
- Expected portability impact: positive; future ports can read the required
  host-boundary invariants without reconstructing them from audit notes.
