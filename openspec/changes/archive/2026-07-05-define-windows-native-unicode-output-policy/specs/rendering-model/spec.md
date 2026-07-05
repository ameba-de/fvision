## ADDED Requirements

### Requirement: One-Code-Unit Host Glyph Fallback

The renderer SHALL use an explicit fallback policy when a host output API can
write only one code unit for a rendered cell and the cell symbol cannot be
represented directly.

#### Scenario: Representable single-code-unit symbol
- **WHEN** a cell symbol can be represented directly by the host's one-code-unit cell API
- **THEN** the renderer emits that symbol without replacement

#### Scenario: Unrepresentable cell symbol
- **WHEN** a cell symbol cannot be represented directly by the host's one-code-unit cell API
- **THEN** the renderer emits a defined visible fallback glyph
- **AND** it does not emit a truncated surrogate half or otherwise unrelated code unit
- **AND** it preserves the cell style attributes for the fallback cell

#### Scenario: Empty cell symbol
- **WHEN** a cell symbol is empty
- **THEN** the renderer emits a space for one-code-unit host output
