## ADDED Requirements

### Requirement: Empty-Axis Surface Iteration

Cell surfaces SHALL remain safe and dimensionally deterministic when either
axis is zero.

#### Scenario: Zero-width surface
- **WHEN** a surface has width zero and height `N`
- **THEN** its exact-size row iterator yields `N` empty rows
- **AND** cell reads and writes return no cell without panicking

#### Scenario: Zero-height surface
- **WHEN** a surface has height zero
- **THEN** its row iterator yields zero rows regardless of width
- **AND** clearing, cloning, equality, and row-oriented custom output inspection remain safe

#### Scenario: Non-empty surface
- **WHEN** both surface dimensions are non-zero
- **THEN** row count equals height and every row contains exactly width cells
- **AND** existing cell order is unchanged
