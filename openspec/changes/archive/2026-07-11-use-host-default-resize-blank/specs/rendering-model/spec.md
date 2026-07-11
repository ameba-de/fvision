## MODIFIED Requirements

### Requirement: Incremental Output

Terminal output backends SHALL avoid full-screen clear-and-redraw passes during ordinary incremental rendering and SHALL provide a host-default resize-safe blanking path where supported so unstable host dimensions do not expose reflowed application content or override host background configuration.

#### Scenario: Mouse movement
- **WHEN** only the mouse pointer or a small hover state changes
- **THEN** the backend emits only the changed cells or regions where practical
- **AND** it avoids visible full-screen flicker

#### Scenario: Terminal resize
- **WHEN** the terminal or host surface size changes
- **THEN** a capable output backend immediately replaces the old application frame with its host-default blank frame
- **AND** configured terminal background colors or transparency remain visible during the blank interval where the host supports them
- **AND** the root delays retained relayout until the resize quiet period completes
- **AND** the backend then produces one complete frame for the final size
- **AND** the resulting visible frame is complete for both growing and shrinking dimensions

#### Scenario: Initial or explicitly invalidated frame
- **WHEN** no trustworthy preceding output frame exists
- **THEN** the backend may clear the output before completely repainting it
