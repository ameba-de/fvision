## Context

`Editor` currently owns text storage, cursor/selection state, scrolling,
editing commands, and drawing. `FileEditor` delegates to `Editor`, and
`EditWindow` delegates to either `Editor` or `FileEditor`, so syntax
highlighting belongs in the shared `Editor` path rather than in a separate
widget.

The feature needs to support real programming-language lexical behavior:
keywords are not highlighted inside comments or strings, multi-line comments
carry state between lines, and selection must remain visually authoritative.
It also needs to preserve the project portability goal: future Python,
MISRA-C++, and Ada ports should be able to implement the same model without
Rust-specific parser libraries.

## Goals / Non-Goals

**Goals:**

- Add optional editor syntax highlighting without changing editor text
  semantics.
- Support real-language lexical state across lines.
- Use open scope names for flexibility and standard fallback roles for theme
  portability.
- Resolve foreground styling through active themes, including dark mode and
  monochrome.
- Keep highlighting efficient enough for ordinary editor redraws through
  incremental line-state caching.
- Demonstrate the feature in `hello_window` with a small built-in highlighter.

**Non-Goals:**

- No full parser, AST, language server, tree-sitter, or TextMate grammar engine.
- No semantic symbol analysis in the first version.
- No syntax-driven background colors in the normal editor path.
- No requirement that highlighters be shared as binaries across future ports.
- No declarative DSL syntax for highlighter registration yet.

## Decisions

### Decision: Use a stateful line tokenizer

The editor will model lexical highlighting as line tokenization:

```text
start state + line text -> tokens + end state
```

The editor owns the per-line cache of start states, end states, and token spans.
After an edit, it invalidates the edited line and retokenizes forward until the
new end state matches the previous cached end state. This mirrors the practical
shape used by line-tokenizing editors: it is fast for local edits, but still
handles multi-line comments and strings.

Alternatives considered:

- Keyword replacement in the renderer: rejected because it colors `class`
  inside comments and strings.
- Highlighter-owned opaque cache only: rejected as the only model because the
  editor already knows which lines changed and needs deterministic invalidation.
- Full parser integration: postponed because it would add dependencies and
  non-portable implementation detail before the lexical contract is stable.

### Decision: Tokens carry scope, fallback role, and accent hint

Token spans should identify what they mean, not only what color they want:

```text
range: character start/end within one line
scope: optional open name such as "rust.keyword.class" or "csv.delimiter"
role: optional standard fallback such as Keyword, String, Comment, Delimiter
accent: optional portable color hint such as Red, Yellow, Cyan, Gray
```

Open scopes let application highlighters represent formats that do not map
cleanly to programming-language roles, such as CSV delimiters, log levels, or
domain-specific markers. Standard roles and accent hints let built-in themes
produce useful colors without knowing every custom scope.

Alternatives considered:

- Closed enum of token kinds: rejected as too narrow for CSV/log/custom DSL
  highlighting.
- Raw color per span: rejected as the primary API because it fights runtime
  theme switching, dark mode, monochrome, and terminal degradation.

### Decision: Theme resolves syntax foregrounds

Syntax highlighting changes the foreground and emphasis only. The editor
background remains the editor background; selected text uses the selection
background. Themes resolve token style in this order:

```text
exact custom scope match
parent custom scope match
standard role fallback
accent fallback
editor normal style
```

For dark mode, themes can choose less aggressive colors than classic
TurboVision-style colors. For monochrome, colors degrade to black, gray, or
white according to readability and the theme's one-bit display policy.

### Decision: Selection wins over syntax

The renderer applies syntax styling before selection styling. Selection always
keeps the selection background and remains readable. A theme may provide
selected syntax foreground variants, but they must not make selection
ambiguous.

### Decision: Built-in highlighters remain modest

The first implementation may include a small built-in demo highlighter, such as
a Rust-like or Pascal-like tokenizer, to prove comments, strings, keywords,
numbers, and delimiters. Rich language coverage is left to application-provided
highlighters or future changes.

## Risks / Trade-offs

- [Risk] Incremental cache bugs could leave stale colors after edits.
  [Mitigation] Add tests where edits change multi-line comment/string state and
  require following lines to retokenize.
- [Risk] A highlighter could emit invalid or overlapping spans.
  [Mitigation] Normalize spans to line bounds and define deterministic
  precedence; tests cover clamping and overlap behavior.
- [Risk] Dark or monochrome colors may be unreadable.
  [Mitigation] Resolve through theme roles and add selection/monochrome tests.
- [Risk] The API could become too Rust-specific.
  [Mitigation] Specify behavior in terms of line state, spans, scopes, roles,
  and accents; keep trait/type names secondary to the behavior.
- [Risk] Heavy highlighters could slow draw.
  [Mitigation] Cache tokenized lines and retokenize on text changes rather than
  on every cell draw.
