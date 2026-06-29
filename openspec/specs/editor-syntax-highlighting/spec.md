# Editor Syntax Highlighting Specification

## Purpose

This capability defines optional editor syntax highlighting, tokenizer state,
token span semantics, cache invalidation, and built-in demonstration language
support.

## Requirements

### Requirement: Optional Editor Highlighting
Editors SHALL support optional lexical syntax highlighting that affects only
rendered cell styling.

#### Scenario: Highlighting disabled
- **WHEN** an editor has no highlighter configured
- **THEN** it renders text using the normal editor styles
- **AND** editing behavior is unchanged

#### Scenario: Highlighting enabled
- **WHEN** an editor has a highlighter configured
- **THEN** visible text cells receive syntax foreground styling according to
  highlighter token spans
- **AND** the editor text content, cursor position, selection, undo/redo,
  clipboard, and save behavior are unchanged

### Requirement: Stateful Line Tokenization
The syntax highlighter SHALL support line-by-line tokenization with lexical
state carried from one line to the next.

#### Scenario: Multi-line comment
- **WHEN** a highlighter tokenizes a line that enters a block comment state
- **THEN** the following line is tokenized with that comment state until the
  highlighter emits a normal-state transition

#### Scenario: Keyword inside comment
- **WHEN** text that matches a keyword appears inside a comment token
- **THEN** the highlighter returns a comment token for that text
- **AND** the editor does not recolor the keyword independently

#### Scenario: Keyword inside string
- **WHEN** text that matches a keyword appears inside a string token
- **THEN** the highlighter returns a string token for that text
- **AND** the editor does not recolor the keyword independently

### Requirement: Incremental Highlight Cache
The editor SHALL cache line highlight state and retokenize from changed lines
until cached downstream lexical state is stable.

#### Scenario: Local edit without state change
- **WHEN** a user edits a line and the line's end state remains unchanged
- **THEN** the editor may reuse cached highlight state for later unchanged lines

#### Scenario: Edit changes block state
- **WHEN** a user edits a line so a block comment or string begins or ends
  differently
- **THEN** the editor retokenizes following lines until the cached lexical state
  matches again

### Requirement: Highlight Tokens
Highlighters SHALL return ordered character-range token spans with open scope
names, fallback standard roles, and optional accent hints.

#### Scenario: Custom CSV delimiter
- **WHEN** a CSV highlighter sees a comma delimiter
- **THEN** it can emit a token with a custom scope such as `csv.delimiter`
- **AND** it can provide a standard fallback role such as delimiter

#### Scenario: Custom scope unknown to theme
- **WHEN** the active theme has no exact custom style for a token scope
- **THEN** the token is styled through the nearest matching parent scope,
  fallback role, accent hint, or normal editor style

### Requirement: Token Span Normalization
The editor SHALL handle invalid, out-of-order, or overlapping highlighter spans
deterministically.

#### Scenario: Span exceeds line bounds
- **WHEN** a highlighter returns a span beyond the line's character bounds
- **THEN** the editor clamps or ignores the invalid part
- **AND** rendering remains stable

#### Scenario: Spans overlap
- **WHEN** a highlighter returns overlapping spans
- **THEN** the editor resolves styling with deterministic precedence
- **AND** selection styling still takes final precedence

### Requirement: Public Highlighter Extensibility
Applications SHALL be able to provide custom highlighters without depending on
built-in language support.

#### Scenario: Application highlighter
- **WHEN** an application supplies a highlighter for a custom language or data
  format
- **THEN** the editor uses the supplied tokenizer and theme mappings
- **AND** built-in tokenizer availability does not constrain the application

### Requirement: Built-In Demonstration Highlighter
The Rust implementation SHALL include a small built-in highlighter sufficient
to demonstrate stateful comments, strings, keywords, numbers, and delimiters.

#### Scenario: Demo editor text
- **WHEN** the `hello_window` stand-alone editor is opened
- **THEN** it demonstrates visible syntax highlighting with comments, strings,
  keywords, numbers, and delimiters
