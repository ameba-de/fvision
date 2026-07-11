## MODIFIED Requirements

### Requirement: Resize-Safe Output Blanking
Output hosts SHALL explicitly report whether they can replace their visible content with a host-default blank resize-safe frame, and custom hosts without this capability SHALL remain usable with immediate resize rendering.

#### Scenario: ANSI terminal blanking
- **WHEN** an ANSI terminal host begins or continues a resize burst
- **THEN** it resets rendition to the terminal default, homes the cursor, clears the visible screen, and flushes the operation promptly
- **AND** it emits no explicit foreground or background color for the blank frame
- **AND** it invalidates retained output state so the stable frame is repainted completely

#### Scenario: Native console blanking
- **WHEN** a native console host supports direct screen clearing
- **THEN** it clears through its native output API using the console's current/default attributes
- **AND** it invalidates retained output state

#### Scenario: Custom output with blanking
- **WHEN** a custom LCD, GUI, translucent, or other output implements resize-safe blanking
- **THEN** it exposes that host's natural empty surface without stale application geometry

#### Scenario: Custom output without blanking
- **WHEN** a custom LCD, GUI, memory, or other output does not implement resize-safe blanking
- **THEN** it remains source-compatible
- **AND** the runtime keeps immediate resize rendering for that host
