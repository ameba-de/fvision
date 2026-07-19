## 1. Monochrome Role Correction

- [x] 1.1 Correct desktop and window button mnemonic roles without changing dialog roles or structural chrome.
- [x] 1.2 Add normal and focused cell-level regression coverage.
- [x] 1.3 Replace outboard Monochrome markers with in-band state chrome.
- [x] 1.4 Keep exact visual damage sufficient for the temporary pressed offset.
- [x] 1.5 Add cached-render coverage proving old focus markers are cleared.
- [x] 1.6 Make bounds-free button height theme-independent while preserving explicit heights.
- [x] 1.7 Add retained-layout coverage for geometry stability across theme switches.

## 2. Verification And Context

- [x] 2.1 Run focused tests, formatting, Clippy, the full workspace suite, strict OpenSpec validation, and `git diff --check`.
- [x] 2.2 Record the follow-up and manual verification target in `PORT_CONTEXT.md`.
