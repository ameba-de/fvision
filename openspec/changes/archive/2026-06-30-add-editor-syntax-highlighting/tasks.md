## 1. Syntax Model And Public API

- [x] 1.1 Add syntax highlighting model types for roles, accents, scopes, token spans, line states, and tokenizer results.
- [x] 1.2 Add a public highlighter/tokenizer abstraction that tokenizes one line from a start state into spans plus an end state.
- [x] 1.3 Add editor builder and runtime methods to attach, replace, and clear a highlighter.
- [x] 1.4 Export the public syntax highlighting types through stable widget/prelude paths.

## 2. Theme And Style Resolution

- [x] 2.1 Add syntax role and accent foreground mappings to classic color, dark mode, black-white, and monochrome themes.
- [x] 2.2 Add custom syntax scope style resolution with exact scope, parent scope, fallback role, accent, and editor-normal fallback order.
- [x] 2.3 Enforce foreground/emphasis-only syntax styling in the standard editor rendering path.
- [x] 2.4 Add tests for dark-mode accent mapping, monochrome degradation, scope fallback, and selected-token readability.

## 3. Editor Cache And Rendering Integration

- [x] 3.1 Add per-line highlight cache state to `Editor` without changing text content, cursor, selection, undo/redo, clipboard, or save semantics.
- [x] 3.2 Invalidate and retokenize from edited lines until downstream line state stabilizes.
- [x] 3.3 Apply syntax styling to visible grapheme cells before selection styling in the editor draw path.
- [x] 3.4 Clamp or normalize invalid, out-of-bounds, out-of-order, and overlapping spans deterministically.
- [x] 3.5 Ensure `FileEditor` and `EditWindow` receive highlighting through their existing shared `Editor` delegation.

## 4. Built-In Demo Highlighter

- [x] 4.1 Implement a small built-in stateful demo highlighter with comments, strings, keywords, numbers, and delimiters.
- [x] 4.2 Update the stand-alone editor sample in `hello_window` to show highlighted source-like text.
- [x] 4.3 Keep the demo highlighter dependency-free and suitable as a reference for future ports.

## 5. Regression Coverage And Validation

- [x] 5.1 Add tests that keywords inside line comments, block comments, and strings are not highlighted as keywords.
- [x] 5.2 Add tests that edits changing a block comment/string state retokenize following lines until stable.
- [x] 5.3 Add tests that syntax highlighting respects grapheme/cell-width rendering and selection precedence.
- [x] 5.4 Add tests that replacing or clearing a highlighter invalidates cached syntax state.
- [x] 5.5 Run `openspec validate add-editor-syntax-highlighting --strict`.
- [x] 5.6 Run the Rust test suite.
