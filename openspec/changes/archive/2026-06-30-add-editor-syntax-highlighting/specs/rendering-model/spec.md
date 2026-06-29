## ADDED Requirements

### Requirement: Syntax Overlay Rendering
Editor rendering SHALL apply syntax styling as a foreground/emphasis overlay
before applying selection styling and text cursor export.

#### Scenario: Syntax before selection
- **WHEN** a highlighted token intersects the active selection
- **THEN** selection styling takes final visual precedence
- **AND** the selection background remains visible

#### Scenario: Syntax outside selection
- **WHEN** a highlighted token is not selected
- **THEN** the token foreground and emphasis are resolved from syntax styling
- **AND** the editor background remains unchanged

### Requirement: Highlighting Respects Cell Width
Syntax highlighting SHALL respect the editor's existing character, grapheme,
and terminal cell-width behavior.

#### Scenario: Wide glyph token
- **WHEN** a highlighted token contains a glyph that occupies multiple terminal
  cells
- **THEN** the rendered cells follow the existing editor cell-width rules
- **AND** highlighting does not split continuation cells incorrectly

### Requirement: Highlight Rendering Is Incremental-Friendly
Syntax highlighting SHALL avoid forcing full-screen redraw behavior when only
editor token styling changes.

#### Scenario: Visible editor edit
- **WHEN** an edit changes highlighted spans inside a visible editor viewport
- **THEN** damage is limited to the affected editor region where practical
- **AND** unrelated windows, menus, and status surfaces do not require a full
  redraw
