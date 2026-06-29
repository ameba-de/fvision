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
