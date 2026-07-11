## ADDED Requirements

### Requirement: Reliable Timed Event Polling
Input hosts SHALL explicitly report whether they can wait for an event for a bounded duration without blocking beyond that duration, and hosts that do not report this capability SHALL remain usable without resize coalescing.

#### Scenario: Built-in timed host
- **WHEN** a built-in Unix or Windows input host implements bounded event waits
- **THEN** it advertises reliable timed polling
- **AND** the shared runtime may use those waits to schedule resize presentation

#### Scenario: Existing custom host
- **WHEN** a custom or embedded input host does not implement or advertise reliable timed polling
- **THEN** it remains source-compatible
- **AND** the runtime does not invoke its blocking event read as a resize timer

#### Scenario: Timed wait expires
- **WHEN** a reliable timed input wait reaches its deadline without an event
- **THEN** it returns control to the runtime so pending resize or periodic presentation can proceed

### Requirement: Resize-Safe Output Blanking
Output hosts SHALL explicitly report whether they can replace their visible content with a blank resize-safe frame, and custom hosts without this capability SHALL remain usable with immediate resize rendering.

#### Scenario: ANSI terminal blanking
- **WHEN** an ANSI terminal host begins or continues a resize burst
- **THEN** it emits a black style, homes the cursor, clears the visible screen, and flushes the operation promptly
- **AND** it invalidates retained output state so the stable frame is repainted completely

#### Scenario: Native console blanking
- **WHEN** a native console host supports direct screen clearing
- **THEN** it clears through its native output API and invalidates retained output state

#### Scenario: Custom output without blanking
- **WHEN** a custom LCD, GUI, memory, or other output does not implement resize-safe blanking
- **THEN** it remains source-compatible
- **AND** the runtime keeps immediate resize rendering for that host
