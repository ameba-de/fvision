# Public API Specification

## Purpose

This capability defines public API shape expectations for application authors
and future ports.
## Requirements
### Requirement: Ergonomic Widget Construction

The public API SHALL let application code compose widgets and dialogs without
unnecessary conversion boilerplate.

#### Scenario: Push child
- **WHEN** an API accepts a child widget
- **THEN** it accepts values that can be converted into the retained widget node
- **AND** examples avoid forcing callers to spell low-level wrapper types unnecessarily

### Requirement: Public Facades

The library SHALL provide stable public facade modules and preludes for common
application code while keeping internal dispatch helpers private.

#### Scenario: Widget import
- **WHEN** application code imports standard widgets from the public widget facade
- **THEN** common controls remain available from stable paths
- **AND** internal helper modules may be reorganized without breaking those imports

### Requirement: Primary Public API Path

The public API SHALL define semantic builders, request objects, stable
facade/prelude imports, descriptive control names, and namespaced constants as
the canonical first-read path for application authors, documentation, examples,
and future language ports.

#### Scenario: First-read examples
- **WHEN** project examples or introductory manual material show common
  application construction
- **THEN** they use semantic builders and request objects for option-heavy
  operations
- **AND** they use canonical control names and associated constants
- **AND** they avoid presenting obsolete compatibility helpers as an alternative API

#### Scenario: Future port API shape
- **WHEN** a new language port defines its initial public API
- **THEN** it implements the specified behavior with idiomatic semantic builders, request objects, descriptive names, and namespaced constants for that language
- **AND** it does not expose bindings to the Rust implementation merely to reproduce Rust syntax

#### Scenario: Rust compatibility helpers
- **WHEN** existing Rust convenience helpers remain useful for compatibility or
  concise application code
- **THEN** they may remain public
- **AND** they are treated as secondary conveniences rather than the required
  API shape for future ports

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

### Requirement: Request-Object Alternatives

The public API SHALL provide request-object based alternatives for large or
option-heavy application helpers while preserving existing convenience methods
where practical.

#### Scenario: Command palette helper
- **WHEN** command palette behavior requires multiple options, sources, or action registries
- **THEN** a request/options object can express that configuration without adding another long overload-style method

### Requirement: Key Construction Helpers

The public API SHALL provide small helpers for common key-event construction in
tests, examples, and custom drivers.

#### Scenario: Alt key helper
- **WHEN** a test or custom driver needs to emit `Alt+x`
- **THEN** it can use a concise helper instead of manually constructing modifier sets

### Requirement: Custom Driver Integration

The public API SHALL expose enough stable host/driver concepts for custom
terminal, memory, GUI, or embedded integrations without promising every built-in
backend implementation detail as public API.

#### Scenario: Memory host
- **WHEN** a test or non-terminal application uses an in-memory host
- **THEN** it can drive the runtime and inspect rendered surfaces without opening a real terminal

### Requirement: Custom Syntax Highlighters
The public API SHALL let applications attach custom syntax highlighters to
editors without requiring built-in language support.

#### Scenario: Attach highlighter
- **WHEN** application code creates an editor
- **THEN** it can attach a highlighter that tokenizes editor lines
- **AND** the editor uses that highlighter during rendering

#### Scenario: Replace highlighter
- **WHEN** application code changes or clears an editor highlighter at runtime
- **THEN** the editor invalidates cached syntax state
- **AND** subsequent rendering reflects the new highlighting configuration

### Requirement: Custom Syntax Styles
The public API SHALL let applications register custom syntax scope styles using
theme-aware color intentions and optional theme-specific overrides.

#### Scenario: Portable accent mapping
- **WHEN** application code maps a custom scope to a portable accent hint
- **THEN** each active theme resolves that hint according to its own palette

#### Scenario: Theme-specific override
- **WHEN** application code supplies a theme-specific color override for a
  custom scope
- **THEN** that override applies only in the matching theme context
- **AND** other themes continue to use portable fallback resolution

### Requirement: Explicit Modal Shortcut Policy

The public action and shortcut API SHALL let application authors explicitly mark a registered shortcut as modal-interrupting without relying on a reserved command identifier.

#### Scenario: Custom interrupting command
- **WHEN** application code registers a custom command shortcut with modal interruption enabled
- **THEN** the runtime can recognize that shortcut during a modal flow
- **AND** future language ports can express the same policy without Rust-specific behavior

#### Scenario: Safe default
- **WHEN** application code registers an action shortcut without specifying a modal policy
- **THEN** the shortcut is blocked by active modal execution as before

#### Scenario: Policy does not force enablement
- **WHEN** a modal-interrupting shortcut is disabled through static action metadata or dynamic command state
- **THEN** the public policy does not override that disabled state

#### Scenario: Surface-independent registration
- **WHEN** an application installs modal-interrupting shortcut metadata
- **THEN** the shortcut behavior does not depend on a menu item or status item being visible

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
