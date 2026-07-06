## ADDED Requirements

### Requirement: Mounted Action Data Adapters

Mounted declarative action results SHALL provide explicit adapter operations for
applying their captured state to application-owned state or data objects.

#### Scenario: Apply captured state to form state
- **WHEN** application code asks a mounted action result to apply its captured
  state to another semantic state object
- **THEN** the target state receives the captured key-value pairs
- **AND** the operation reports whether any captured values were applied

#### Scenario: Update form data from captured state
- **WHEN** application code asks a mounted action result to update an
  application data object that implements the declarative data adapter contract
- **THEN** the data object is updated from the action result's captured state
- **AND** any data adapter error is returned to the caller

#### Scenario: No widget reread during adapter operation
- **WHEN** an application applies mounted action-result state to another state
  object or data object
- **THEN** the adapter operation uses the state already captured in the action
  result
- **AND** it does not reread retained widgets, rebuild declarative UI, or perform
  live reconciliation

#### Scenario: Explicit action policy remains required
- **WHEN** a mounted action result exposes a default, cancel, or custom action
  role
- **THEN** adapter operations do not automatically commit, discard, close, or
  otherwise interpret that role
- **AND** application code remains responsible for choosing when to call the
  adapter operations
