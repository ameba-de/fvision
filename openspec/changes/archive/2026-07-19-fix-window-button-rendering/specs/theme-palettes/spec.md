## ADDED Requirements

### Requirement: Parent-Independent Button Treatment

Each built-in theme SHALL give a standard button the same recognizable state treatment in an ordinary window as in a dialog, while blending shadow cells against the actual containing surface.

#### Scenario: Classic button in blue window
- **WHEN** a standard button is rendered in a primary Classic window
- **THEN** its normal, default, focused, pressed, disabled, and hotkey treatment matches the established Classic dialog button treatment
- **AND** its raised shadow blends into the blue window background rather than introducing dialog-background cells

#### Scenario: Dark button in ordinary window
- **WHEN** a standard button is rendered in an ordinary Dark window
- **THEN** its face remains distinguishable from the window body
- **AND** its complete shadow is visible when retained layout determines its size

#### Scenario: Monochrome button across shell types
- **WHEN** a standard button is rendered in a Monochrome window or dialog
- **THEN** both shell types retain the same one-row structural button language
