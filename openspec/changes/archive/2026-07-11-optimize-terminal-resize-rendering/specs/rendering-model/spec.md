## MODIFIED Requirements

### Requirement: Incremental Output

Terminal output backends SHALL avoid full-screen clear-and-redraw passes during ordinary incremental rendering and SHALL provide a resize-safe blanking path where supported so unstable host dimensions do not expose reflowed application content.

#### Scenario: Mouse movement
- **WHEN** only the mouse pointer or a small hover state changes
- **THEN** the backend emits only the changed cells or regions where practical
- **AND** it avoids visible full-screen flicker

#### Scenario: Terminal resize
- **WHEN** the terminal or host surface size changes
- **THEN** a capable output backend immediately replaces the old application frame with a blank frame
- **AND** the root delays retained relayout until the resize quiet period completes
- **AND** the backend then produces one complete frame for the final size
- **AND** the resulting visible frame is complete for both growing and shrinking dimensions

#### Scenario: Initial or explicitly invalidated frame
- **WHEN** no trustworthy preceding output frame exists
- **THEN** the backend may clear the output before completely repainting it
