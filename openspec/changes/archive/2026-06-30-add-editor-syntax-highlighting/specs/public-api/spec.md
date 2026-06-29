## ADDED Requirements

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
