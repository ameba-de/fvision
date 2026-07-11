## 1. Host-Default Blanking

- [x] 1.1 Change ANSI resize blanking to reset rendition and clear without emitting explicit foreground or background colors.
- [x] 1.2 Change native Windows resize blanking to fill the visible console using its current/default attributes.
- [x] 1.3 Clarify the output-driver hook documentation so custom hosts provide their natural empty surface without stale application geometry.

## 2. Regression Coverage

- [x] 2.1 Replace black-specific ANSI tests with assertions for reset/home/clear, no explicit color SGR, cache invalidation, and complete stable repaint.
- [x] 2.2 Add or update native-console helper tests for current/default blank attributes where platform-independent testing is practical.
- [x] 2.3 Preserve resize timing, event ordering, blank counts, and unsupported-output fallback tests unchanged.

## 3. Validation And Project Memory

- [x] 3.1 Run formatting, full debug and release tests, strict Clippy, rustdoc warnings, and strict OpenSpec validation.
- [x] 3.2 Manually confirm a terminal with a non-black or translucent default background exposes that host background during resize suspension and repaints correctly afterward.
- [x] 3.3 Record the host-default resize-blank semantics and validation in `PORT_CONTEXT.md`.
