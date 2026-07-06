## ADDED Requirements

### Requirement: Mounted Action Results

Tracked declarative UI SHALL provide an additive modeless action-result
operation that resolves a mounted action command and captures current mounted
field state in one explicit step.

#### Scenario: Create action result for mounted command
- **WHEN** application code receives a command emitted by a tracked mounted
  declarative action
- **THEN** the mounted UI can return an action result for that command
- **AND** the result includes the action key, command, label, role, and context
  metadata available on the mounted action
- **AND** the result includes a semantic state snapshot of the currently
  readable mounted fields

#### Scenario: Unknown command
- **WHEN** application code requests an action result for a command not owned by
  the mounted declarative UI
- **THEN** no action result is returned
- **AND** state readback is not attempted for that unknown command

#### Scenario: Checked action result
- **WHEN** application code requests a checked action result for a mounted
  declarative action command
- **THEN** missing widgets, unreadable widgets, or schema-invalid field values
  are reported as mounted UI errors
- **AND** a successful checked result contains the full validated state snapshot

#### Scenario: Best-effort action result
- **WHEN** application code requests a best-effort action result for a mounted
  declarative action command
- **THEN** readable mounted fields are included in the result state
- **AND** missing or no-longer-mounted fields do not prevent returning the
  action result

#### Scenario: Explicit application policy
- **WHEN** application code receives a mounted action result
- **THEN** committing field state to application data remains an explicit
  application decision
- **AND** default, cancel, or custom action roles do not automatically commit or
  discard state

#### Scenario: Existing mounted operations remain available
- **WHEN** application code uses existing mounted action lookup or state
  readback operations directly
- **THEN** those operations remain source-compatible and behavior-compatible
