## ADDED Requirements

### Requirement: Canonical Pre-Release Control Names

The unreleased Rust public API SHALL expose descriptive canonical control names
without compatibility aliases for obsolete abbreviated names.

#### Scenario: Import canonical controls
- **WHEN** application code imports the list dialog, integer input, editable list box, change-directory dialog family, or directory list box
- **THEN** the public facades expose `ListDialog`, `IntegerInput`, `EditableListBox`, `ChangeDirectoryDialog`, `ChangeDirectoryDialogCaptions`, `EditableChangeDirectoryDialog`, `ChangeDirectoryDialogResult`, and `DirectoryListBox` as applicable
- **AND** the removed abbreviated names are not exported as aliases

#### Scenario: Retained dispatch uses canonical variants
- **WHEN** a canonical control is converted into or dispatched through a retained widget node
- **THEN** its widget variant and conversion path use the same canonical terminology
- **AND** routing and rendering behavior remain unchanged

### Requirement: Namespaced Built-In Constants

The Rust public API SHALL expose built-in commands and option flags through the
type that owns their semantics while preserving their established numeric and
bit values.

#### Scenario: Use a built-in command
- **WHEN** application code refers to a built-in command such as quit, OK, or cancel
- **THEN** it uses an associated constant on `CommandId`
- **AND** the command's numeric identifier is unchanged

#### Scenario: Configure option flags
- **WHEN** application code configures message-box, file-dialog, list-dialog, or status-line options
- **THEN** it uses associated constants on the corresponding option type
- **AND** each retained flag's bit value is unchanged

#### Scenario: Use no help context
- **WHEN** application code needs the sentinel for no help context
- **THEN** it uses `NO_HELP_CONTEXT`

#### Scenario: Removed shell command
- **WHEN** built-in commands are enumerated or exported
- **THEN** no unused DOS-shell command is present

## MODIFIED Requirements

### Requirement: Primary Public API Path

The public API SHALL define semantic builders, request objects, stable
facade/prelude imports, descriptive control names, and namespaced constants as
the canonical first-read path for application authors, documentation, examples,
and future language ports.

#### Scenario: First-read examples
- **WHEN** project examples or introductory manual material show common application construction
- **THEN** they use semantic builders and request objects for option-heavy operations
- **AND** they use canonical control names and associated constants
- **AND** they avoid presenting obsolete compatibility helpers as an alternative API

#### Scenario: Future port API shape
- **WHEN** a new standalone language implementation defines its initial public API
- **THEN** it implements the specified behavior with idiomatic semantic builders, request objects, descriptive names, and namespaced constants for that language
- **AND** it does not expose bindings to the Rust implementation merely to reproduce Rust syntax

### Requirement: Supported Built-In Theme API

The public API SHALL expose constructors and mode identifiers named Classic,
Monochrome, and Dark as the complete built-in theme set. It SHALL NOT expose a
legacy black/white theme constructor, syntax-theme constructor, generic Color
mode identifier, or historical compatibility alias.

#### Scenario: Construct a built-in theme
- **WHEN** application code requests a built-in classic, monochrome, or dark theme
- **THEN** the public API provides `Theme::classic()`, `Theme::monochrome()`, or `Theme::dark()` and the corresponding `ThemeMode` identifier

#### Scenario: Enumerate built-in themes
- **WHEN** application code enumerates `ThemeMode`
- **THEN** it finds `Classic`, `Monochrome`, and `Dark`
- **AND** it does not find `Color` or a separate black/white mode
