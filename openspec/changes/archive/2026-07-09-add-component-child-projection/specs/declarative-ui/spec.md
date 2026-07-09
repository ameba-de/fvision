## ADDED Requirements

### Requirement: Explicit Default Component Child Slot

A declarative component SHALL be able to declare one optional default child
slot that identifies where caller-supplied semantic nodes are projected.

#### Scenario: Slot nested in component structure
- **WHEN** a component definition places its default child slot inside a
  layout, section, tab page, window, or nested component's supplied content
- **THEN** projected nodes occupy that exact semantic position during expansion

#### Scenario: Component without a slot
- **WHEN** a component definition omits the default child slot
- **THEN** the component remains a leaf component with its existing fixed
  expansion behavior

### Requirement: Component Instance Child Content

A declarative component instance SHALL accept an ordered list of zero or more
existing semantic UI nodes independently of its property assignments.

#### Scenario: Text DSL properties and children
- **WHEN** a text DSL component instance contains both `name: value;` property
  assignments and recognized semantic UI-node statements
- **THEN** assignments remain component properties
- **AND** UI-node statements become caller-supplied child content in source
  order

#### Scenario: Builder and schema visibility
- **WHEN** caller-supplied children are added through the declarative builder
  API
- **THEN** component instance schema inspection exposes them in the same order
- **AND** property assignment inspection remains separate

#### Scenario: Existing childless instance
- **WHEN** an existing component instance supplies only property assignments
- **THEN** its source and expansion behavior remain compatible

### Requirement: Ordered Child Projection

Component expansion SHALL replace the default child slot with the instance's
caller-supplied semantic nodes before retained widgets are constructed.

#### Scenario: Multiple projected children
- **WHEN** an instance supplies multiple semantic nodes to a component with a
  default child slot
- **THEN** all supplied nodes replace the slot as siblings in their original
  order
- **AND** they participate directly in the containing semantic layout

#### Scenario: Empty projected content
- **WHEN** an instance supplies no children to a component with a default child
  slot
- **THEN** the slot expands to no semantic nodes
- **AND** it creates no retained widget, empty layout item, or extra layout gap

#### Scenario: Projection completes before lowering
- **WHEN** component expansion succeeds
- **THEN** no child-slot placeholder remains in the expanded UI
- **AND** retained widget lowering, mounting, event routing, and rendering use
  the existing paths without a projection-specific runtime wrapper

### Requirement: Projected Content Binding Ownership And Scope

Projected nodes SHALL remain caller-owned for component-local property binding
while inheriting the enclosing component instance's semantic binding scope.

#### Scenario: Component property does not bind caller field
- **WHEN** a component property and a caller-supplied field use the same local
  key
- **THEN** component-local property binding applies only to the component's
  template-owned nodes
- **AND** the projected field retains its caller-provided value until normal
  application state binding is applied

#### Scenario: Projected field inherits instance scope
- **WHEN** an instance scoped as `panel` projects a caller field keyed `name`
- **THEN** tracked mounting exposes the field as `panel.name`

#### Scenario: Projected nested scope composes
- **WHEN** projected content contains a nested component scoped as `editor`
  inside an instance scoped as `panel`
- **THEN** mounted fields and actions from that nested component use the
  `panel.editor` scope prefix

### Requirement: Nested And Forwarded Child Projection

Child projection SHALL compose through nested component instances without
mistaking finite caller-authored nesting for a recursive component definition.

#### Scenario: Forward children through another component
- **WHEN** an outer component places its child slot inside the supplied content
  of an inner container component
- **THEN** the outer instance's caller-supplied nodes are projected through the
  inner component to the inner component's slot

#### Scenario: Finite same-wrapper nesting
- **WHEN** caller-supplied content contains another finite instance of the same
  wrapper component
- **THEN** both instances expand successfully

#### Scenario: Recursive component definition remains invalid
- **WHEN** component definitions contain a direct or indirect reference cycle
- **THEN** expansion fails with a recursive-component error

### Requirement: Child Projection Validation

The declarative layer SHALL reject ambiguous or misplaced child projection
before retained widgets are inserted.

#### Scenario: Slot outside a component definition
- **WHEN** a child-slot placeholder appears in a root UI or other caller-owned
  content rather than a component template
- **THEN** parsing or validation fails with a slot-context error

#### Scenario: Multiple default slots
- **WHEN** one component definition contains more than one default child slot
  across its complete semantic template
- **THEN** component validation fails with a duplicate-slot error

#### Scenario: Children supplied to leaf component
- **WHEN** an instance supplies child nodes to a component that declares no
  default child slot
- **THEN** component expansion fails instead of dropping or implicitly
  appending the nodes

#### Scenario: Slint-like text slot syntax
- **WHEN** a component definition contains `@children`
- **THEN** the text DSL parses it as the default child slot
- **AND** the same syntax is rejected where a component template slot is not
  permitted
