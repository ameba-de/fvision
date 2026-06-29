## ADDED Requirements

### Requirement: Editors Support Syntax Highlighting
The standard editor controls SHALL support optional syntax highlighting through
the shared editor behavior used by stand-alone editors, file editors, and editor
windows.

#### Scenario: Stand-alone editor highlighting
- **WHEN** a stand-alone editor has a highlighter configured
- **THEN** the editor renders highlighted text inside its existing scrolling,
  selection, and cursor behavior

#### Scenario: File editor highlighting
- **WHEN** a file editor has a highlighter configured
- **THEN** the file editor renders highlighted text using the same editor
  highlighting model
- **AND** file loading and saving remain text-content operations

#### Scenario: Edit window highlighting
- **WHEN** an editor is hosted inside an edit window
- **THEN** highlighting is provided by the hosted editor body
- **AND** window frame commands remain unchanged
