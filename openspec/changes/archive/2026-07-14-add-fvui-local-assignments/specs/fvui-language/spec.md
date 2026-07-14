## MODIFIED Requirements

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

### Requirement: Conditional UI Without General Scripting

The language SHALL support typed conditional UI whose active branch follows a boolean expression and MAY change through one typed local property assignment while excluding statement blocks and general-purpose scripting from `.fvui` 1.0.

#### Scenario: Condition changes
- **WHEN** a condition dependency changes value
- **THEN** only the affected conditional subtree changes active content, focus eligibility, layout participation, and rendering

#### Scenario: Local assignment handler
- **WHEN** an event assigns a type-correct expression to a writable local property used by a condition
- **THEN** the property transaction updates the affected conditional subtree without remounting the component
- **AND** no host action is emitted unless a separate event handler emits one

## ADDED Requirements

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
