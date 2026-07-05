## Context

The archived `deep-quality-audit` found that production unsafe code is
concentrated in the expected host-boundary areas: Unix terminal/session code,
Windows console code, Linux and FreeBSD console ioctls, GPM/sysmouse native
mouse integration, tty probing, and two local-time formatting helpers.

The audit did not find an urgent unsafe bug, but it did find that most
invariants are implicit. That is fragile for a reference implementation that is
intended to guide Python, MISRA-C++, and Ada ports.

## Goals / Non-Goals

**Goals:**

- Add local `SAFETY:` comments to production unsafe blocks and unsafe-adjacent
  wrappers in the reviewed host-boundary code.
- Make every comment explain the specific invariant that makes the unsafe
  operation sound or bounded.
- Preserve runtime behavior and public APIs.
- Keep the documentation useful to future non-Rust ports by naming the OS/API
  contract, restoration behavior, or buffer/initialization rule instead of only
  restating Rust mechanics.

**Non-Goals:**

- No backend redesign or driver contract changes.
- No Windows non-BMP glyph fallback implementation.
- No attempt to make platform-only behavior automatically testable.
- No broad refactor of unsafe wrappers beyond tiny readability cleanup if a
  comment exposes duplication.
- No WidgetNode, API facade, declarative layout, palette, or terminal detection
  work.

## Decisions

### Document At The Unsafe Boundary

Each `SAFETY:` comment belongs immediately before the unsafe block or unsafe
expression it justifies. Module-level summaries are allowed as orientation, but
they do not replace local invariants.

Alternative considered: one large backend safety document. Rejected because it
would drift away from the code and would not help future edits during review.

### Explain Contract, Ownership, And Failure Behavior

Comments should identify the relevant invariant category:

- pointer or buffer validity
- initialized vs uninitialized memory
- OS API writes exactly the initialized data later read
- union field access guarded by an event/type tag
- async-signal-safe operation
- file descriptor ownership and close/restoration path
- ioctl request/value type match
- C string null termination and lifetime
- best-effort restoration in `Drop`
- recoverable failure mapped to `io::Error` or fallback display text

Alternative considered: generic comments such as "FFI call". Rejected because
those do not reduce review cost.

### Keep Behavior-Preserving Scope

The apply pass should not change runtime behavior. If a comment reveals a tiny
obvious cleanup, such as replacing an invariant-only panic with fallible flow,
that cleanup may be made only if it remains local, tested by existing coverage,
and does not alter public behavior.

Alternative considered: combine this with backend cleanup. Rejected because the
audit deliberately split small safe fixes from design-sensitive follow-ups.

### Validate With Normal Gates, Not New Runtime Tests

Most changes are comments, so new tests are not expected unless a tiny code
cleanup is made. The main validation is formatting, test suite, clippy, docs,
and OpenSpec validation.

Alternative considered: require platform manual testing. Rejected for this
change because behavior is not intended to change.

## Risks / Trade-offs

- Comments can become stale -> Keep them short, local, and tied to concrete API
  contracts rather than broad prose.
- Comment pass may tempt backend refactoring -> The tasks explicitly separate
  documentation from future behavior fixes.
- Some unsafe blocks are platform-gated and not compiled on macOS -> Use source
  review plus existing tests where available; avoid behavior edits that require
  target validation.
