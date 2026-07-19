## 1. Button Theme Consistency

- [x] 1.1 Give Classic primary-window buttons the established dialog-button state roles with a window-background-aware shadow.
- [x] 1.2 Add cell-level regression coverage for normal-window button faces, hotkeys, and shadows.

## 2. Retained Button Geometry

- [x] 2.1 Report theme-aware intrinsic height for bounds-free standard buttons while preserving explicit fixed heights.
- [x] 2.2 Apply themes before initial responsive arrangement and refresh retained measurement after runtime theme changes.
- [x] 2.3 Add retained-layout tests for raised color, structural Monochrome, and runtime theme-switch geometry.

## 3. Verification And Context

- [x] 3.0 Raise the showcase's advertised minimum height to account for its three intrinsic two-row button bands.
- [x] 3.1 Run focused widget/theme tests, formatting, Clippy, the full workspace test suite, and strict OpenSpec validation.
- [x] 3.2 Record the focused fix and manual showcase verification target in `PORT_CONTEXT.md`.
