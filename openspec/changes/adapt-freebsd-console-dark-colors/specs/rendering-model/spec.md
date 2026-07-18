## MODIFIED Requirements

### Requirement: Active ANSI16 Palette Coherence

A constrained-color renderer SHALL quantize RGB colors against the logical table associated with the active output policy and SHALL emit or store indexes interpreted coherently by the active physical palette. A fixed-palette host policy MAY remap logical table slots to curated existing host slots instead of installing that logical table.

#### Scenario: Custom table activated successfully
- **WHEN** a programmable console successfully activates a requested logical table
- **THEN** RGB foregrounds and backgrounds are quantized against that table
- **AND** emitted or native indexes identify the intended logical entries

#### Scenario: Custom table activation fails
- **WHEN** a requested table cannot be activated and no fixed-host adaptation applies
- **THEN** the renderer quantizes against the retained or restored host/default table
- **AND** it does not render indexes calculated for the inactive requested table

#### Scenario: Fixed host adapts logical slots
- **WHEN** a supported fixed-palette host activates a theme-specific constrained-color adapter
- **THEN** RGB foregrounds and backgrounds are first resolved against that theme's logical table
- **AND** the resulting logical slots are mapped to curated indexes interpreted by the unchanged physical host palette
- **AND** explicit native ANSI indexes remain explicit

#### Scenario: Output color policy changes
- **WHEN** the active physical table or fixed-host adaptation changes during runtime theme switching
- **THEN** retained output state is invalidated
- **AND** the next visible frame is repainted completely using indexes valid for the new output policy

#### Scenario: Fixed host leaves adapted theme
- **WHEN** a fixed-palette host switches away from a theme-specific adapter
- **THEN** the renderer resumes its ordinary host/default quantization policy
- **AND** no palette restoration sequence is required when the physical palette was never changed
