## ADDED Requirements

### Requirement: Component Property Default Initialization

Component property defaults SHALL initialize one component instance
deterministically from the declared acyclic dependency graph before authored
instance assignments or host initial values override public properties.

#### Scenario: Forward default dependency
- **WHEN** a property default depends directly or transitively on a default declared later in source order
- **THEN** every prerequisite default is evaluated first
- **AND** the dependent receives the same value as if declarations had been written in dependency order

#### Scenario: Independent defaults
- **WHEN** several defaults have no dependency relationship
- **THEN** their evaluation order is deterministic
- **AND** each declared default is evaluated exactly once

#### Scenario: Property without authored default
- **WHEN** a default expression reads a property that has no authored default
- **THEN** it observes that property's portable type default during component initialization

#### Scenario: Instance assignment follows defaults
- **WHEN** a component instance or host initial request supplies a public property value
- **THEN** component defaults finish first
- **AND** the supplied value then overrides the initialized public property without turning dependent defaults into live bindings

#### Scenario: Default dependency cycle
- **WHEN** component property defaults form a dependency cycle
- **THEN** semantic analysis rejects the document with the stable property-cycle diagnostic before mounting

#### Scenario: Default evaluation failure
- **WHEN** checked arithmetic, conversion, model access, or another defined operation fails while evaluating a default
- **THEN** preparation reports the evaluation error
- **AND** no partially initialized component or widget tree is mounted

#### Scenario: Runtime and generated parity
- **WHEN** equivalent runtime-loaded and build-generated documents prepare the same component inputs
- **THEN** they produce the same initialized component state or the same preparation failure
