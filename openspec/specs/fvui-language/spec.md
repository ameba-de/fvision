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

Components SHALL declare typed semantic actions that controls can emit and host-language code can handle without exposing backend command identifiers in canonical source. An event SHALL contain either one typed action call or one local property assignment, never both.

#### Scenario: Action emission
- **WHEN** a control activates an action with type-correct arguments
- **THEN** the mounted component emits the declared semantic action and typed argument values to its host

#### Scenario: Invalid action call
- **WHEN** an action reference is missing or receives the wrong number or type of arguments
- **THEN** semantic validation fails before mounting

#### Scenario: Host owns mutation
- **WHEN** a typed action is emitted
- **THEN** `.fvui` 1.0 does not implicitly perform business logic, commit data, close a window, or mutate unrelated host state
- **AND** the component-local assignment alternative does not grant access to host state or arbitrary host functions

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

The language SHALL support typed conditional UI whose active branch follows a boolean expression and MAY change through one typed local property assignment while excluding statement blocks and general-purpose scripting from `.fvui` 1.0.

#### Scenario: Condition changes
- **WHEN** a condition dependency changes value
- **THEN** only the affected conditional subtree changes active content, focus eligibility, layout participation, and rendering

#### Scenario: Local assignment handler
- **WHEN** an event assigns a type-correct expression to a writable local property used by a condition
- **THEN** the property transaction updates the affected conditional subtree without remounting the component
- **AND** no host action is emitted unless a separate event handler emits one

### Requirement: Single Local Assignment Event Handler

A control or component event SHALL accept exactly one assignment of a pure expression to a writable property of its lexical component as an alternative to one typed action call.

#### Scenario: Private counter assignment
- **WHEN** `on activated: self.page = self.page + 1;` targets a private integer property
- **THEN** semantic analysis resolves and type-checks the target and expression
- **AND** event dispatch updates that component instance through the retained property transaction

#### Scenario: Writable property directions
- **WHEN** an assignment targets a `private`, `out`, or `in-out` property
- **THEN** semantic validation accepts the target when the expression type is compatible

#### Scenario: Read-only input property
- **WHEN** an assignment targets an `in` property
- **THEN** semantic validation rejects it as a read-only property write

#### Scenario: Invalid assignment target
- **WHEN** an assignment target is not exactly one `self.property` reference in the lexical component
- **THEN** semantic validation rejects the target with a stable assignment-target diagnostic

#### Scenario: Assignment type mismatch
- **WHEN** the right-hand expression is incompatible with the target property type
- **THEN** semantic validation fails before mounting

#### Scenario: Statement block remains unsupported
- **WHEN** an event contains braces, multiple statements, compound assignment, a local variable, control/model-field mutation, or another imperative construct
- **THEN** parsing or semantic validation rejects it as outside the supported assignment grammar

### Requirement: Portable Assignment Normalization And Evaluation

The normalized model SHALL represent local assignment handlers as a resolved property identity plus a pure normalized expression, and every conforming runtime SHALL evaluate and apply that handler deterministically.

#### Scenario: Normalized assignment
- **WHEN** a valid local assignment handler is normalized
- **THEN** the output identifies the assignment variant, target property ID, expression operations, dependencies, and source span without target-language runtime objects

#### Scenario: Current-state evaluation
- **WHEN** the same assignment event is dispatched repeatedly
- **THEN** each right-hand expression is evaluated from the component instance's current retained property state

#### Scenario: Evaluation failure
- **WHEN** checked arithmetic, conversion, or another defined expression operation fails while evaluating the right-hand side
- **THEN** the event reports the defined evaluation error before writing the target property

#### Scenario: Component instance isolation
- **WHEN** one instance handles a local assignment
- **THEN** only that instance's property state and dependency targets change

#### Scenario: Conformance fixture
- **WHEN** a port runs the shared local-assignment runtime fixture
- **THEN** it produces the same mutation, unchanged-write, reactive-update, and dispatch-outcome results as the canonical expectations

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

The `.fvui` 1.0 language contract SHALL remain independent of Rust build macros, generated module APIs, and code generators for other ports. The Rust reference implementation SHALL support build-time translation of canonical source through the same normalized model used by runtime loading, while generators for Python, MISRA-C++, and Ada remain deferred.

#### Scenario: Runtime-loaded Rust document
- **WHEN** the Rust reference implementation loads valid `.fvui` source at runtime
- **THEN** it follows the canonical language and normalized semantics shared with build-time translation

#### Scenario: Generated Rust document
- **WHEN** the Rust build helper compiles valid `.fvui` source ahead of time
- **THEN** generation consumes the canonical language and normalized model without introducing a Rust-specific source-language fork
- **AND** the generated application does not reparse that source at startup

#### Scenario: Future generated document
- **WHEN** a later Python, MISRA-C++, or Ada generator consumes `.fvui`
- **THEN** generation consumes the canonical language or normalized model without requiring a source-language fork

### Requirement: Contained Filesystem Import Resolution

A filesystem-backed `.fvui` source resolver SHALL keep every imported source
inside its configured filesystem root after resolving filesystem aliases, and
SHALL use stable canonical root-relative source identity.

#### Scenario: Nested in-root import
- **WHEN** a relative import resolves to an existing file whose canonical target is inside the canonical configured root
- **THEN** the resolver loads that source
- **AND** returns its canonical root-relative path as the logical source name

#### Scenario: In-root filesystem alias
- **WHEN** one or more filesystem aliases resolve to a target that remains inside the canonical configured root
- **THEN** the import is accepted
- **AND** every alias of that target receives the same canonical logical source identity

#### Scenario: Filesystem alias escapes the root
- **WHEN** a direct, intermediate, or chained filesystem alias resolves an import target outside the canonical configured root
- **THEN** the resolver rejects the import before reading source text
- **AND** reports a permission-denied resolution failure

#### Scenario: Resolver root is itself an alias
- **WHEN** the configured resolver root contains filesystem aliases
- **THEN** containment is evaluated against the root's canonical filesystem identity
- **AND** valid descendants retain canonical root-relative logical names

#### Scenario: Missing or unreadable target
- **WHEN** an otherwise valid relative import target is missing or unreadable
- **THEN** the resolver preserves the relevant filesystem error
- **AND** compilation reports the normal missing-import diagnostic

#### Scenario: Lexically invalid import
- **WHEN** an import request is absolute or contains an explicit parent component
- **THEN** the resolver rejects it before filesystem access
- **AND** canonical containment does not broaden the portable relative-import syntax

### Requirement: Bounded Portable Source Complexity

Canonical `.fvui` 1.0 implementations SHALL accept source through the defined
inclusive complexity maxima and SHALL reject the first construct beyond a
maximum with a recoverable stable diagnostic rather than panicking, aborting,
overflowing a host stack, or publishing partial output.

The maxima SHALL be 128 active syntax-nesting constructs, 32 expanded retained
structural steps on one root-to-leaf path, 16 active component instances on one
expansion path, 256 active imported sources including the root source, and
4,096 distinct logical sources including the root source.

#### Scenario: Syntax nesting boundary
- **WHEN** a source uses at most 128 active nested syntax constructs
- **THEN** syntax depth alone does not reject it
- **AND** the first construct that would create depth 129 produces `syntax-nesting-limit` at that construct

#### Scenario: Expanded control boundary
- **WHEN** normalized root content expands to at most 32 retained structural steps on every root-to-leaf path
- **THEN** control depth alone does not reject it
- **AND** the first node that would create depth 33 produces `control-depth-limit` at that node

#### Scenario: Component expansion boundary
- **WHEN** a root-to-leaf expansion path contains at most 16 active component instances
- **THEN** component depth alone does not reject it
- **AND** the instance that would create depth 17 produces `component-expansion-limit`

#### Scenario: Projected content participates in depth
- **WHEN** caller content is inserted through `@children`
- **THEN** retained and component depth are measured at the projection position
- **AND** projection cannot bypass either structural limit

#### Scenario: Import depth boundary
- **WHEN** an active import chain contains at most 256 sources including its root
- **THEN** import depth alone does not reject it
- **AND** the edge that would add source 257 produces `import-depth-limit`

#### Scenario: Source count boundary
- **WHEN** one compilation contains at most 4,096 distinct logical sources including its root
- **THEN** source count alone does not reject it
- **AND** the import that would add source 4,097 produces `source-count-limit`

#### Scenario: Alias does not consume a second source slot
- **WHEN** several imports resolve to one existing logical source identity
- **THEN** that source is counted once
- **AND** normal duplicate and cycle rules still apply

#### Scenario: Limit failure is non-destructive
- **WHEN** any portable complexity limit is exceeded
- **THEN** runtime preparation constructs and mounts no partial retained UI
- **AND** build translation publishes no partial or stale generated output

#### Scenario: Wide shallow source remains valid
- **WHEN** a source has many sibling controls or declarations but remains within every defined depth and source-count maximum
- **THEN** these depth limits do not impose an unrelated sibling-count rejection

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

### Requirement: Static Finite-Choice Options

Standard finite-choice controls SHALL accept portable string arrays as their
construction-time option labels.

#### Scenario: Direct checkbox options
- **WHEN** a `CheckGroup` is declared with a static string array and a two-way selected bit mask
- **THEN** semantic validation accepts the array
- **AND** the mounted control displays those labels and initializes the selected mask

#### Scenario: Direct checkbox interaction
- **WHEN** keyboard or mouse input changes a two-way-bound `CheckGroup` mask
- **THEN** the mounted runtime synchronizes the new mask through its retained property transaction
- **AND** dependent bindings update without a host action or a public control event

#### Scenario: Other finite-choice controls
- **WHEN** a `DropDown`, `RadioGroup`, or `MultiCheckGroup` is declared with a static string array
- **THEN** the same portable array typing rules apply
- **AND** accepting the array does not imply runtime observable-model mutation support
