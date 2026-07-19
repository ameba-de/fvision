## ADDED Requirements

### Requirement: Complete Button Geometry

Standard buttons SHALL report and receive enough intrinsic layout space to render the complete structural treatment of the active theme.

#### Scenario: Raised color button in retained layout
- **WHEN** a bounds-free standard button participates in retained layout under a theme that uses a raised face and bottom shadow
- **THEN** its intrinsic height includes both the face row and shadow row
- **AND** the shadow is not clipped by its containing row

#### Scenario: Structural monochrome button in retained layout
- **WHEN** a bounds-free standard button participates in retained layout under Monochrome's one-row marker and bracket treatment
- **THEN** its intrinsic height is one row
- **AND** it does not reserve a nonexistent raised-shadow row

#### Scenario: Explicit fixed button height
- **WHEN** application code gives a button a nonzero fixed height
- **THEN** that authored height remains authoritative

#### Scenario: Theme changes button structure
- **WHEN** runtime theme switching changes a retained button between raised and one-row structural treatments
- **THEN** the containing retained layout is remeasured and rearranged before the next visible frame
