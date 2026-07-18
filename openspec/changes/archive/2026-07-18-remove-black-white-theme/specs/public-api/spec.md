## ADDED Requirements

### Requirement: Supported Built-In Theme API

The public API SHALL expose constructors and mode identifiers for classic color, TP6-style monochrome, and dark mode as the complete built-in theme set. It SHALL NOT expose a legacy black/white theme constructor, syntax-theme constructor, or mode identifier.

#### Scenario: Construct a built-in theme
- **WHEN** application code requests a built-in classic color, monochrome, or dark theme
- **THEN** the public API provides the corresponding theme constructor and mode identifier

#### Scenario: Migrate legacy black-white usage
- **WHEN** application code needs a one-bit-oriented visual policy
- **THEN** it starts from the structural monochrome theme
- **AND** it may apply explicit role overrides without requiring a separate black/white built-in mode
