## MODIFIED Requirements

### Requirement: Retained Typed Property Runtime

The declarative runtime SHALL retain component property instances and their types after mounting instead of substituting all values away during component expansion.

#### Scenario: Host property update
- **WHEN** host code changes a mounted public property through the port's component interface
- **THEN** the retained property and every dependency-directed target change atomically
- **AND** the transaction commits only after the complete affected dependency closure is evaluated and validated

#### Scenario: Failed property transaction
- **WHEN** any expression, conversion, retained target, model reference, custom control, or transaction limit fails while processing a property change
- **THEN** the runtime reports the defined error
- **AND** component properties, binding caches, controls, layout, conditionals, model-target registrations, focus, damage, and rendered output remain as they were before the transaction

#### Scenario: Shared transaction entry points
- **WHEN** a property transaction begins through a runtime host setter, generated host setter, local assignment, forwarded assignment, or editable two-way control
- **THEN** every entry point receives the same all-or-nothing failure behavior
- **AND** no entry point implements a weaker partial-commit path

#### Scenario: Net unchanged transaction
- **WHEN** dependency propagation settles on values equal to the mounted state before the transaction
- **THEN** the transaction reports no state change
- **AND** it performs no retained target update or invalidation

#### Scenario: Component instance isolation
- **WHEN** multiple instances of the same component are mounted
- **THEN** each instance owns independent private and public property state
- **AND** scoped field and action identities remain unambiguous

## ADDED Requirements

### Requirement: Atomic Custom Control Updates

Reactive custom-control properties SHALL separate recoverable validation from
infallible retained application so they can participate in atomic property
transactions.

#### Scenario: Custom update validates
- **WHEN** a transaction reaches a reactive custom-control property
- **THEN** the factory validates the widget, property, typed value, and update impact without mutating retained or external observable state
- **AND** a validation error aborts the complete transaction

#### Scenario: Validated custom update commits
- **WHEN** every operation in the transaction has validated successfully
- **THEN** the factory applies the prepared custom-control update during commit
- **AND** that application exposes no recoverable failure path

#### Scenario: Construction-only custom property
- **WHEN** a mounted transaction targets a custom property whose factory does not support reactive updates
- **THEN** validation rejects the update before any transaction state changes
