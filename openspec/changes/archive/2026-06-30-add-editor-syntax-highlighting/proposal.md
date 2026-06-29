## Why

The editor widgets currently render all non-selected text with a single editor
style, which makes the stand-alone editor and file editor harder to use for
source-like text. Syntax highlighting should be added before the library is
ported so the editor/highlighter contract is stable across Rust, Python,
MISRA-C++, and Ada.

## What Changes

- Add optional syntax highlighting support to the shared `Editor` model so
  stand-alone `Editor`, `FileEditor`, and `EditWindow` can all use it.
- Introduce a real-language-ready lexical highlighting model based on stateful
  line tokenization, rather than simple keyword replacement.
- Let highlighters emit open scope names with fallback standard roles and
  portable accent hints.
- Resolve highlighting through the active theme so classic color, dark mode,
  monochrome, and future themes remain readable.
- Keep editor selection, cursor movement, copy/paste, undo/redo, saving, and
  text content independent from syntax highlighting.
- Add a visible `hello_window` stand-alone editor demo using a small built-in
  highlighter.

Non-goals for this change:

- No full parser or semantic language server integration.
- No new dependency on tree-sitter, TextMate grammar engines, or external
  language runtimes.
- No background color highlighting in the normal syntax path; editor and
  selection backgrounds remain authoritative.
- No declarative DSL syntax for registering highlighters yet.

## Capabilities

### New Capabilities

- `editor-syntax-highlighting`: Editor lexical highlighting, token spans,
  state caching, scope/role/accent styling, and theme interaction.

### Modified Capabilities

- `widget-library`: Editors gain optional syntax highlighting as standard
  editor behavior.
- `theme-palettes`: Themes resolve syntax scopes, roles, accents, and
  monochrome degradation.
- `rendering-model`: Editor rendering applies syntax style overlays before
  selection and cursor rendering.
- `public-api`: Applications can provide custom highlighters and optional
  custom scope styling without depending on built-in language logic.

## Impact

- `src/widgets/editor.rs`: editor highlighting hooks, cache, invalidation, and
  rendering overlay.
- `src/core/theme.rs`: syntax theme roles, accent mapping, and monochrome
  fallback policy.
- Public exports: syntax token, role, scope style, tokenizer/highlighter types.
- `examples/hello_window.rs`: stand-alone editor sample text and highlighter
  demo.
- Tests: tokenizer precedence, incremental retokenization, theme resolution,
  selection precedence, file editor delegation, and demo coverage.
