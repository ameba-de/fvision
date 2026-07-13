# fvui-language Specification

## Purpose
TBD - created by archiving change complete-portable-fvui-language. Update Purpose after archive.
## Requirements
### Requirement: Canonical Portable Source Language

The project SHALL define `.fvui` 1.0 as a language-neutral UI source language whose syntax and semantics do not depend on Rust, Python, C++, Ada, a particular backend, or runtime parsing.

#### Scenario: Same document in different ports
- **WHEN** two conforming language ports consume the same valid `.fvui` 1.0 document
- **THEN** they produce equivalent normalized UI meaning, component interfaces, bindings, actions, and layout behavior
- **AND** either port MAY consume the document through runtime parsing or ahead-of-time generation

#### Scenario: Language-specific authoring helper
- **WHEN** a port offers builders, macros, generated APIs, or other native helpers
- **THEN** those helpers MAY be idiomatic to that implementation language
- **AND** they do not redefine the canonical `.fvui` source language

### Requirement: Explicit Language Version

Every canonical `.fvui` document SHALL identify the language version it requires, and implementations SHALL reject unsupported major versions before semantic lowering.

#### Scenario: Supported version
- **WHEN** a document declares `.fvui` major version 1
- **THEN** a 1.x-capable implementation parses it according to the version 1 grammar and semantics

#### Scenario: Unsupported major version
- **WHEN** a document declares a major version the implementation does not support
- **THEN** loading or compilation fails with a diagnostic identifying the requested and supported versions

### Requirement: Unicode Source And Deterministic Lexical Grammar

Canonical `.fvui` source SHALL be Unicode text with a documented lexical grammar for identifiers, literals, comments, escapes, delimiters, and source positions.

#### Scenario: Portable Unicode string
- **WHEN** a document contains a valid Unicode string literal
- **THEN** every conforming implementation decodes the same scalar-value sequence

#### Scenario: Invalid token
- **WHEN** source contains an invalid token or unterminated literal
- **THEN** parsing fails with a diagnostic containing the source file, line, column, and expected token category

### Requirement: Portable Typed Values

The language SHALL define implementation-independent value semantics for booleans, signed 64-bit integers, Unicode strings, enumerations, optionals, records, and typed list models. Canonical source SHALL NOT expose target-sized integer types such as Rust `usize`.

#### Scenario: Integer value
- **WHEN** an integer literal or expression is accepted
- **THEN** its range and overflow behavior follow the documented signed 64-bit language semantics on every port

#### Scenario: Model value
- **WHEN** a component property is declared as a list model of a record type
- **THEN** list and tree controls can consume its rows through the same named and typed fields in every port

#### Scenario: Type mismatch
- **WHEN** a value, property default, assignment, binding, action argument, or expression has an incompatible type
- **THEN** semantic validation fails before the UI is mounted

### Requirement: Typed Directional Component Properties

Components SHALL declare typed `in`, `out`, `in-out`, and private properties with documented visibility and write-direction rules.

#### Scenario: Input property
- **WHEN** a host sets an `in` property
- **THEN** dependent expressions update
- **AND** UI bindings cannot write the property

#### Scenario: Two-way property
- **WHEN** a control edits a value two-way bound to an `in-out` property
- **THEN** the property receives the converted typed value
- **AND** other bindings depending on it observe the update

#### Scenario: Private property
- **WHEN** a component declares private state
- **THEN** that state can participate in expressions and bindings inside the component
- **AND** it is absent from the generated or runtime host interface

### Requirement: Pure Portable Expressions

Property bindings SHALL use a deterministic, side-effect-free expression language supporting literals, property and item references, typed arithmetic, comparisons, boolean operations, string composition, conditionals, and explicit conversions or formatting.

#### Scenario: Derived property expression
- **WHEN** a control property depends on an expression such as a nonempty-name check or progress calculation
- **THEN** the expression is type-checked and reevaluated whenever one of its dependencies changes

#### Scenario: Prohibited side effect
- **WHEN** source attempts filesystem access, arbitrary host-function execution, mutation, or an unbounded loop inside an expression
- **THEN** parsing or semantic validation rejects it

#### Scenario: Deterministic arithmetic
- **WHEN** an expression performs integer arithmetic or conversion
- **THEN** all conforming implementations produce the same result or the same defined evaluation error

### Requirement: One-Way And Two-Way Bindings

The language SHALL distinguish read-only expression bindings from two-way bindings and SHALL validate that a two-way target is writable and type-compatible.

#### Scenario: One-way binding
- **WHEN** a control property is bound to a pure expression
- **THEN** source-property changes update the control
- **AND** control changes do not attempt to write the expression

#### Scenario: Valid two-way binding
- **WHEN** an editable control property is two-way bound to a writable `in-out`, `out`, or private property of the same compatible type
- **THEN** updates flow in both directions without creating an update cycle

#### Scenario: Non-writable two-way expression
- **WHEN** a two-way binding targets a computed expression or read-only `in` property
- **THEN** semantic validation rejects the binding

### Requirement: Typed Host Actions

Components SHALL declare typed semantic actions that controls can emit and host-language code can handle without exposing backend command identifiers in canonical source.

#### Scenario: Action emission
- **WHEN** a control activates an action with type-correct arguments
- **THEN** the mounted component emits the declared semantic action and typed argument values to its host

#### Scenario: Invalid action call
- **WHEN** an action reference is missing or receives the wrong number or type of arguments
- **THEN** semantic validation fails before mounting

#### Scenario: Host owns mutation
- **WHEN** a typed action is emitted
- **THEN** `.fvui` 1.0 does not implicitly perform business logic, commit data, close a window, or mutate unrelated host state

### Requirement: Components, Imports, And Default Child Projection

The language SHALL support reusable named components, portable relative imports, typed public interfaces, nested instances, scoped semantic identities, and one explicit default `@children` projection slot.

#### Scenario: Imported component
- **WHEN** a document imports and instantiates a valid component from another `.fvui` file
- **THEN** the component is resolved using documented path and name rules
- **AND** its typed interface is validated before lowering

#### Scenario: Projected caller content
- **WHEN** an instance supplies child content to a component containing `@children`
- **THEN** the content is projected at that exact semantic position with caller bindings preserved

#### Scenario: Import cycle
- **WHEN** imports or component dependencies form a cycle that cannot be resolved safely
- **THEN** semantic validation reports the dependency chain and rejects the document

### Requirement: Conditional UI Without General Scripting

The language SHALL support typed conditional UI whose active branch follows a boolean expression while excluding arbitrary local assignment handlers and general-purpose scripting from `.fvui` 1.0.

#### Scenario: Condition changes
- **WHEN** a condition dependency changes value
- **THEN** only the affected conditional subtree changes active content, focus eligibility, layout participation, and rendering

#### Scenario: Local assignment handler
- **WHEN** source contains an imperative local assignment handler such as incrementing a property in a click handler
- **THEN** `.fvui` 1.0 rejects it or reports it as an unsupported later-language feature

### Requirement: Normalized Semantic Model

Parsing and semantic analysis SHALL produce a documented normalized model that removes syntax sugar and records resolved types, component references, property dependencies, action signatures, control kinds, constraints, and source locations without containing language-specific runtime objects.

#### Scenario: Equivalent source forms
- **WHEN** two valid source forms differ only by documented syntax sugar
- **THEN** they normalize to equivalent semantic models

#### Scenario: Ahead-of-time consumer
- **WHEN** a target generator consumes the normalized model
- **THEN** it has enough information to generate native retained UI without reparsing source-language details

### Requirement: Shared Conformance Corpus

The project SHALL maintain machine-readable conformance fixtures covering accepted source, rejected source, normalized semantics, diagnostics, expression results, bindings, actions, imports, and control declarations.

#### Scenario: Port conformance
- **WHEN** a language port claims `.fvui` 1.0 support
- **THEN** it can run the shared fixture corpus and demonstrate equivalent normalized results for all mandatory cases

#### Scenario: Language evolution
- **WHEN** grammar or semantic behavior changes before or after 1.0
- **THEN** fixtures change with the specification and identify whether the change is compatible or requires a new language version

### Requirement: Deferred Target Code Generation

The `.fvui` 1.0 language contract SHALL remain independent of Rust compile macros, generated component APIs, and code generators for other ports.

#### Scenario: Runtime-loaded Rust document
- **WHEN** the Rust reference implementation loads valid `.fvui` source at runtime
- **THEN** it follows the same language and normalized semantics intended for later compile-time translation

#### Scenario: Future generated document
- **WHEN** a later build-time compiler generates Rust, Python, MISRA-C++, or Ada artifacts
- **THEN** generation consumes the canonical language or normalized model without requiring a source-language fork

