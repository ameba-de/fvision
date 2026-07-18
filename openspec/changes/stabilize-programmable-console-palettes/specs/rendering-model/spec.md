## ADDED Requirements

### Requirement: Active ANSI16 Palette Coherence

A constrained-color renderer SHALL quantize RGB colors against the logical table that is actually active on the output host and SHALL emit or store indexes interpreted by that same table.

#### Scenario: Custom table activated successfully
- **WHEN** a programmable console successfully activates a requested logical table
- **THEN** RGB foregrounds and backgrounds are quantized against that table
- **AND** emitted or native indexes identify the intended logical entries

#### Scenario: Custom table activation fails
- **WHEN** a requested table cannot be activated
- **THEN** the renderer quantizes against the retained or restored host/default table
- **AND** it does not render indexes calculated for the inactive requested table

#### Scenario: Physical table changes
- **WHEN** the active physical table changes during runtime theme switching
- **THEN** retained output state is invalidated
- **AND** the next visible frame is repainted completely using indexes valid for the new table

### Requirement: Host-Independent Palette Metadata

Optional palette metadata carried with a retained frame SHALL remain a host-independent logical hint and SHALL NOT require every output driver to support palette programming.

#### Scenario: Custom output ignores palette hint
- **WHEN** a custom LCD, GUI, memory, embedded, or other output driver receives a frame carrying a logical table hint
- **THEN** it may ignore that hint without changing the frame's cells or failing rendering
- **AND** no built-in terminal API is required by that driver
