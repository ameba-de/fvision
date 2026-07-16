## ADDED Requirements

### Requirement: Empty Host Size Normalization

The application runtime SHALL retain its last usable non-empty viewport when a
host reports a size whose width or height is zero.

#### Scenario: Empty initial host probe
- **WHEN** output startup reports an empty-axis size
- **THEN** the application keeps its configured current bounds
- **AND** it does not relayout to invented or zero geometry

#### Scenario: Standalone empty resize
- **WHEN** an empty-axis resize event arrives outside a valid resize burst
- **THEN** root bounds and mouse state remain unchanged
- **AND** no empty frame is requested from the output host

#### Scenario: Empty observation during resize burst
- **WHEN** an empty-axis resize event follows a valid resize while the quiet period is active
- **THEN** it extends the quiet period as host activity
- **AND** it does not replace or blank the latest valid size
- **AND** the eventual retained frame uses the latest non-empty size
