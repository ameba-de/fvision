# rust-fvui-bindings Specification

## Purpose
Define the deterministic, typed Rust host API generated for build-compiled portable `.fvui` entries while preserving the retained runtime as the sole state machine.

## Requirements

### Requirement: Typed Generated Entry Handle
Every build-compiled `.fvui` entry SHALL expose one owning generated Rust entry handle and typed immutable and mutable views for each direct root component instance.

#### Scenario: Keyed root component
- **WHEN** an entry root contains `MainWindow main {}`
- **THEN** the generated entry handle exposes typed `main` accessors whose component interface is derived from `MainWindow`

#### Scenario: Multiple root components
- **WHEN** an entry contains multiple direct root component instances
- **THEN** one generated entry handle owns the shared mounted state and exposes a distinct typed view for every root instance

#### Scenario: Unkeyed root component
- **WHEN** a direct root component has no authored key
- **THEN** the generator assigns a deterministic source-order fallback accessor name
- **AND** a collision with another generated accessor fails the build with a source-oriented diagnostic

### Requirement: Direction-Aware Typed Properties
Generated component views SHALL expose host-visible properties using native Rust types and SHALL enforce `.fvui` property direction in the generated API.

#### Scenario: Input property
- **WHEN** a component declares an `in` property
- **THEN** its generated view provides a typed getter and setter
- **AND** its generated mount builder accepts a typed initial value

#### Scenario: Output property
- **WHEN** a component declares an `out` property
- **THEN** its generated view provides a typed getter but no setter or host initializer

#### Scenario: Bidirectional property
- **WHEN** a component declares an `in-out` property
- **THEN** its generated view provides a typed getter, setter, and mount-time initializer

#### Scenario: Private property
- **WHEN** a component declares a `private` property
- **THEN** no generated public property API reveals or mutates it

#### Scenario: Retained property mutation
- **WHEN** host code changes a property through a generated setter
- **THEN** the value enters the existing type-checked dependency-directed retained transaction
- **AND** the operation reports any real retained update failure without reparsing source or performing a property-name lookup

### Requirement: Portable Value Type Mapping
The generator SHALL map every portable value type that crosses a public component boundary to a deterministic native Rust representation and SHALL generate checked conversions at the versioned runtime boundary.

#### Scenario: Primitive and optional values
- **WHEN** a property, action parameter, record field, or model item uses `bool`, `int`, `string`, or `optional<T>`
- **THEN** generated Rust uses `bool`, `i64`, `String`, or `Option<T>` respectively

#### Scenario: Named enum
- **WHEN** a public boundary reaches a portable enum
- **THEN** the generated module exposes a corresponding public Rust enum with deterministic variants and value conversion

#### Scenario: Named record
- **WHEN** a public boundary reaches a portable record
- **THEN** the generated module exposes a corresponding public Rust struct with typed public fields and value conversion

#### Scenario: Generated value invariant failure
- **WHEN** generated metadata and mounted runtime state disagree about a supposedly typed value
- **THEN** the versioned support boundary reports a clear generated-binding invariant failure rather than silently coercing the value

### Requirement: Typed Observable Models
Generated bindings SHALL provide typed list and tree model construction and mutation for `model<T>` properties while retaining the existing observable-model transaction and notification behavior.

#### Scenario: Typed list initialization
- **WHEN** a host initializes `model<Row>` from generated `Row` values
- **THEN** the generated builder registers a correctly typed observable list model and initializes only the selected root property with its model identity

#### Scenario: Typed tree initialization
- **WHEN** a host initializes `model<Row>` from generated typed tree rows
- **THEN** hierarchy, expansion state, stable keys, and typed row values reach the existing tree model

#### Scenario: Typed model mutation
- **WHEN** host code inserts, removes, moves, replaces, or changes a field through a generated model view
- **THEN** row conversion is type checked and affected retained list or tree controls refresh through the existing targeted model transaction

#### Scenario: Shared model identity
- **WHEN** host code deliberately supplies the same typed model identity to more than one compatible property
- **THEN** the mounted entry preserves that shared identity and all registered targets observe its changes

### Requirement: Typed Actions And Dispatch
Generated bindings SHALL expose root component actions as typed callbacks and as typed dispatch outcomes suitable for FVision command loops.

#### Scenario: Register typed callback
- **WHEN** host code registers a callback for an action with parameters
- **THEN** the callback receives those parameters as generated Rust types in declaration order without inspecting `FvuiActionEvent` or `UiValue`

#### Scenario: Typed command dispatch
- **WHEN** a mounted implementation command reaches a root action
- **THEN** generated dispatch returns a distinct typed action variant containing its converted arguments
- **AND** registered typed callbacks run with the same values

#### Scenario: Local assignment dispatch
- **WHEN** a command or richer control event performs a local `.fvui` assignment
- **THEN** generated dispatch preserves the local-mutation outcome and changed flag rather than fabricating a host action

#### Scenario: Unhandled dispatch
- **WHEN** an implementation command or richer control event belongs to no generated entry handler
- **THEN** generated dispatch reports `Unhandled` so the host can continue normal routing

### Requirement: Deterministic Rust API Names
Generated type, field, accessor, action, and root names SHALL be derived deterministically from ASCII `.fvui` identifiers, SHALL handle Rust keywords, and SHALL reject ambiguous final names during build translation.

#### Scenario: Rust keyword
- **WHEN** an authored identifier is a Rust keyword
- **THEN** generated source uses a valid documented Rust spelling without changing its `.fvui` semantic identity

#### Scenario: Case conversion collision
- **WHEN** distinct authored names map to the same generated Rust identifier
- **THEN** build translation fails with a diagnostic identifying the colliding declarations

#### Scenario: Repeatable generation
- **WHEN** the same normalized entry is generated repeatedly
- **THEN** its public binding names, declaration order, and generated source are byte-for-byte deterministic

### Requirement: Typed And Raw Interoperation
The generated entry handle SHALL retain explicit access to the underlying generic retained runtime without making raw access necessary for normal property, action, model, or dispatch use.

#### Scenario: Borrow raw mounted state
- **WHEN** host code needs a reflective or advanced runtime operation not represented by generated bindings
- **THEN** it can borrow the underlying `MountedFvui` from the generated entry handle

#### Scenario: Consume typed handle
- **WHEN** host code chooses to leave the generated API
- **THEN** it can consume the typed entry handle and recover the owned `MountedFvui` without remounting the UI
