## ADDED Requirements

### Requirement: Usable Host Size Boundary

Host sizes SHALL be normalized at the shared application boundary so built-in
and custom output presentation receives retained frames only for usable
non-empty viewports.

#### Scenario: Custom host reports zero axis
- **WHEN** a custom input or output host reports a size with zero width or height
- **THEN** the host remains source-compatible and no error type is required
- **AND** the application ignores that measurement until a non-empty size is available

#### Scenario: Host later reports usable size
- **WHEN** a non-empty size follows one or more empty measurements
- **THEN** normal retained relayout, resize blanking, and presentation resume for that size
