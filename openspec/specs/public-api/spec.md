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

The public API SHALL define semantic builders, request objects, and stable
facade/prelude imports as the canonical first-read path for application authors,
documentation, examples, and future language ports.

#### Scenario: First-read examples
- **WHEN** project examples or introductory manual material show common
  application construction
- **THEN** they use semantic builders and request objects for option-heavy
  operations
- **AND** they avoid presenting compatibility helper matrices as the primary
  pattern

#### Scenario: Future port API shape
- **WHEN** a new language port defines its initial public API
- **THEN** it implements the canonical semantic-builder and request-object path
  before adding broad compatibility helper matrices

#### Scenario: Rust compatibility helpers
- **WHEN** existing Rust convenience helpers remain useful for compatibility or
  concise application code
- **THEN** they may remain public
- **AND** they are treated as secondary conveniences rather than the required
  API shape for future ports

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

The public API SHALL expose constructors and mode identifiers for classic color, TP6-style monochrome, and dark mode as the complete built-in theme set. It SHALL NOT expose a legacy black/white theme constructor, syntax-theme constructor, or mode identifier.

#### Scenario: Construct a built-in theme
- **WHEN** application code requests a built-in classic color, monochrome, or dark theme
- **THEN** the public API provides the corresponding theme constructor and mode identifier

#### Scenario: Migrate legacy black-white usage
- **WHEN** application code needs a one-bit-oriented visual policy
- **THEN** it starts from the structural monochrome theme
- **AND** it may apply explicit role overrides without requiring a separate black/white built-in mode
