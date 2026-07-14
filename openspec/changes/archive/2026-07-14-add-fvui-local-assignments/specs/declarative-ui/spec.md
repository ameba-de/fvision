## MODIFIED Requirements

### Requirement: Reconciliation Is Future Work

The declarative runtime SHALL reactively update declared properties, bindings, model-backed controls, conditional subtrees, and one typed component-local assignment per event, but `.fvui` 1.0 SHALL NOT require statement blocks, arbitrary visual repeaters, general local scripting, or whole-tree diff reconciliation.

#### Scenario: Program state changes
- **WHEN** application state changes after a declarative UI has been mounted
- **THEN** host code explicitly writes typed public properties or mutates observable models
- **AND** the runtime updates dependency-targeted bindings and declared structures without requiring general tree reconciliation

#### Scenario: Reactive property change
- **WHEN** mounted typed state changes through a host write, two-way control, or valid local assignment
- **THEN** affected bindings and retained widget properties update without rebuilding unrelated UI

#### Scenario: Supported structural change
- **WHEN** a declared conditional branch or model-backed control changes
- **THEN** the runtime updates that declared subtree or model view while preserving stable identities where specified

#### Scenario: Deferred general reconciliation
- **WHEN** an application requires multiple imperative statements, arbitrary generated visual children, or imperative local tree mutation
- **THEN** host code or a future language feature remains responsible
- **AND** `.fvui` 1.0 does not promise a general virtual-tree reconciler or scripting runtime

## ADDED Requirements

### Requirement: Mounted Event Handler Dispatch Outcomes

The retained declarative runtime SHALL distinguish an unknown event implementation command, a handled local assignment, and an emitted typed host action while keeping implementation command identifiers outside canonical `.fvui` source.

#### Scenario: Unhandled command
- **WHEN** mounted dispatch receives a command that belongs to no mounted event handler
- **THEN** it reports an unhandled outcome and performs no property mutation or host action

#### Scenario: Handled local mutation
- **WHEN** mounted dispatch receives a command for a valid local assignment handler
- **THEN** it evaluates and applies the property transaction before the next frame
- **AND** it reports a local-mutation outcome including whether retained state changed
- **AND** it emits no typed host action

#### Scenario: Handled typed action
- **WHEN** mounted dispatch receives a command for a typed action-call handler
- **THEN** it reports the typed action event with its component identity and validated arguments
- **AND** existing action forwarding and host callback behavior remain available

#### Scenario: Rich control event
- **WHEN** a retained control exposes an event richer than an ordinary command
- **THEN** dispatch applies the same unhandled, local-mutation, or typed-action outcome model

### Requirement: Dependency-Directed Local Assignment

A valid local assignment SHALL use the same retained dependency transaction as host property writes and editable two-way controls.

#### Scenario: Assignment updates binding
- **WHEN** an event assigns a new value to a property used by one or more bindings
- **THEN** only dependency-targeted controls, layouts, models, or conditional regions are updated as required
- **AND** unrelated component instances and windows are not remounted

#### Scenario: Unchanged assignment
- **WHEN** an event assigns a value equal to the current retained property value
- **THEN** dispatch reports a handled local mutation with no state change
- **AND** no dependent target is needlessly updated

#### Scenario: Parent consumes child action
- **WHEN** a component-instance action binding assigns to a writable property of the lexical parent component
- **THEN** the child action is consumed by that parent-local transaction
- **AND** `self` does not resolve to the child component or unrelated host state
