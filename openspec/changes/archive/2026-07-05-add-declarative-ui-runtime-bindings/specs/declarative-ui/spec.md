## ADDED Requirements

### Requirement: Tracked Declarative Mounting

Applications SHALL be able to mount declarative UI through an additive tracked
runtime path that returns semantic bindings for the mounted retained widgets.

#### Scenario: Additive tracked push
- **WHEN** application code pushes a declarative UI through the tracked runtime
  path
- **THEN** the declared retained widgets are appended through the normal
  application runtime
- **AND** the call returns a mounted UI handle containing semantic runtime
  bindings

#### Scenario: Existing untracked push remains compatible
- **WHEN** application code uses the existing untracked declarative push API
- **THEN** its public signature and retained-widget behavior remain compatible
- **AND** callers are not required to handle runtime binding metadata

#### Scenario: Source parity
- **WHEN** a declarative UI can be supplied to the untracked push API from a
  spec, document, component, text source, or file source
- **THEN** the tracked runtime path accepts the same source form
- **AND** initial declarative state binding follows the same rules

### Requirement: Mounted Action Resolution

Tracked declarative UI SHALL allow commands emitted by mounted declarative
actions to be resolved back to stable semantic action metadata.

#### Scenario: Resolve emitted action command
- **WHEN** a keyed action in a tracked mounted UI emits a command
- **THEN** the mounted UI handle resolves that command to the action key
- **AND** the resolved action metadata includes the command and available label,
  role, and context

#### Scenario: Explicit action command
- **WHEN** a tracked declarative action declares an explicit command
- **THEN** the mounted UI records that explicit command as the action command
- **AND** command resolution returns the declared semantic action metadata

#### Scenario: Modeless default and cancel actions
- **WHEN** a tracked modeless declarative UI contains keyed default or cancel
  actions without explicit commands
- **THEN** those actions receive distinct semantic commands
- **AND** command resolution can distinguish them from default or cancel actions
  in other mounted declarative UIs

#### Scenario: Modal form compatibility
- **WHEN** application code runs an existing modal declarative form flow
- **THEN** classic modal default and cancel command behavior remains compatible
- **AND** the modal result continues to report the selected semantic action and
  form state

#### Scenario: Conflicting action command
- **WHEN** two tracked semantic actions would expose the same command for
  different action identities
- **THEN** building or mounting the tracked UI fails with a validation error

### Requirement: Mounted State Readback

Tracked declarative UI SHALL allow application code to explicitly read current
field values from mounted retained widgets into declarative state.

#### Scenario: Read current field state
- **WHEN** a tracked mounted UI contains keyed form fields
- **AND** the user changes field values after mounting
- **THEN** application code can read the current values into a semantic state
  object keyed by the declarative field keys

#### Scenario: Checked readback
- **WHEN** application code requests checked state readback
- **THEN** missing widgets, unreadable widgets, or schema-invalid field values
  are reported as readback or validation errors

#### Scenario: Best-effort readback
- **WHEN** application code requests best-effort state readback
- **THEN** readable mounted fields are included in the returned semantic state
- **AND** missing or no-longer-mounted fields do not crash the application

### Requirement: Runtime Bindings Are Snapshots

Mounted declarative runtime bindings SHALL describe the retained widgets and
commands created at mount time and SHALL NOT imply automatic reconciliation.

#### Scenario: Program state changes after mount
- **WHEN** program state changes after a declarative UI has been mounted
- **THEN** the mounted UI is not automatically rebuilt or reconciled
- **AND** application code must explicitly read state, update retained widgets,
  or mount a new UI as appropriate

#### Scenario: Mounted widgets are closed
- **WHEN** retained widgets described by a mounted UI handle are closed or
  removed
- **THEN** the handle remains a snapshot of the original semantic bindings
- **AND** later readback or lookup operations handle missing widgets according
  to their checked or best-effort mode
