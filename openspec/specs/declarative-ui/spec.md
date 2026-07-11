# Declarative UI Specification

## Purpose

This capability defines the high-level declarative authoring layer. The
declarative layer describes UI built from the existing widget library, rather
than becoming a low-level rectangle/static-text drawing language.
## Requirements
### Requirement: Existing Controls As Primary Target

The declarative layer SHALL primarily construct semantic FVision controls such
as forms, dialogs, buttons, inputs, choices, lists, tabs, and document
components.

#### Scenario: Declarative form
- **WHEN** a declarative form declares a text field, checkbox, choice, select field, and action row
- **THEN** the runtime builds the matching existing widgets
- **AND** the form result can be read through typed semantic keys

### Requirement: Multiple Authoring Forms

The declarative layer SHALL support ergonomic builder APIs, macro-assisted Rust
construction where appropriate, and a Slint-like text DSL.

#### Scenario: Text DSL parsing
- **WHEN** a valid declarative text document is parsed
- **THEN** it produces a semantic UI specification
- **AND** duplicate properties, invalid components, and invalid values are reported as input errors

### Requirement: Stable Semantic Keys

Declarative widgets and form fields SHALL use stable semantic keys so reordering
the source document does not change how application code reads results.

#### Scenario: Reordered form fields
- **WHEN** a form changes the order of fields without changing their keys
- **THEN** result lookup by key continues to return the same semantic values

### Requirement: Component Expansion

The declarative document model SHALL support named components that expand into
ordinary widget trees before runtime insertion.

#### Scenario: Component reference
- **WHEN** a declarative document references a valid component
- **THEN** the component is expanded before retained widgets are appended to the root

### Requirement: Component Instance Binding Scopes

Declarative component instances SHALL support an optional semantic binding scope
that namespaces mounted fields and actions produced by that instance.

#### Scenario: Scoped component field keys
- **WHEN** a component instance with scope `profile` contains a local form field keyed `name`
- **THEN** tracked mounted state exposes that field as `profile.name`
- **AND** the local component property and form-field binding still use `name` while the component is expanded

#### Scenario: Scoped component action keys
- **WHEN** a component instance with scope `profile` contains a local action keyed `save`
- **THEN** tracked mounted action metadata exposes that action as `profile.save`
- **AND** modeless tracked command generation uses the scoped action key for distinct command identity

#### Scenario: Unscoped component compatibility
- **WHEN** an existing component instance has no binding scope and no scoped ancestor
- **THEN** mounted fields and actions keep their existing flat semantic keys
- **AND** existing unscoped component documents remain source-compatible

### Requirement: Nested Component Binding Scopes

Declarative component binding scopes SHALL compose through nested component
instances using dot-separated semantic key segments.

#### Scenario: Nested scoped component
- **WHEN** a component instance with scope `settings` contains another component instance with scope `credentials`
- **AND** the nested component contains a local field keyed `user`
- **THEN** tracked mounted state exposes that field as `settings.credentials.user`

#### Scenario: Unscoped nested component inherits ancestor scope
- **WHEN** a component instance with scope `profile` contains an unscoped component instance
- **AND** the nested component contains a local action keyed `reset`
- **THEN** tracked mounted action metadata exposes that action as `profile.reset`

### Requirement: Component Scope Authoring

The declarative builder API and text DSL SHALL allow component instance scopes
to be declared without treating the scope as a component property.

#### Scenario: Builder scoped instance
- **WHEN** builder-style declarative code creates a component instance with component name `ProfileEditor` and scope `profile`
- **THEN** the resulting component instance records `ProfileEditor` as the referenced component
- **AND** it records `profile` as the instance binding scope
- **AND** component property assignments remain separate from the scope

#### Scenario: Text DSL scoped instance
- **WHEN** a declarative text document contains a scoped component instance such as `component profile: "ProfileEditor" { ... }`
- **THEN** parsing produces a component instance referencing `ProfileEditor`
- **AND** the instance binding scope is `profile`
- **AND** assignments inside the block remain component property assignments

#### Scenario: Existing text DSL instance
- **WHEN** a declarative text document contains the existing unscoped form `component "ProfileEditor" { ... }`
- **THEN** parsing continues to produce an unscoped component instance

### Requirement: Scoped Mounted Binding Validation

Tracked declarative mounting SHALL reject scoped component bindings that would
create ambiguous full mounted keys.

#### Scenario: Duplicate scoped field key
- **WHEN** tracked mounting would expose two scoped fields with the same full semantic key
- **THEN** mounting fails with a validation error identifying the conflicting key

#### Scenario: Duplicate scoped action key
- **WHEN** tracked mounting would expose two scoped actions with the same full semantic action key but different retained commands or widget identities
- **THEN** mounting fails with a validation error identifying the conflicting key

#### Scenario: Invalid scope segment
- **WHEN** a component instance declares an empty scope or a scope segment that cannot be used as one semantic key path segment
- **THEN** component validation or DSL parsing fails before runtime insertion

### Requirement: Runtime Integration

Applications SHALL be able to execute declarative specs through normal
application modal/modeless flows and route resulting commands through the
existing runtime.

#### Scenario: Declarative modal form
- **WHEN** application code runs a declarative form as a modal dialog
- **THEN** the result reports which semantic action was selected
- **AND** field values can be read with validation feedback

### Requirement: Reconciliation Is Future Work

The current declarative layer SHALL NOT be assumed to provide full Slint-style
live reconciliation unless a future change explicitly specifies it.

#### Scenario: Program state changes
- **WHEN** application state changes after a declarative UI has been built
- **THEN** current behavior may require explicit update logic
- **AND** automatic tree reconciliation remains a future capability

### Requirement: Semantic Layout Containers

The declarative layer SHALL provide retained semantic layout containers for
arranging existing declarative controls in vertical columns, horizontal rows,
and grids.

#### Scenario: Column layout
- **WHEN** a declarative column contains text, form, section, tabs, window, or component nodes
- **THEN** the runtime retains the column and lays those nodes out from top to bottom inside its available area
- **AND** later size changes rearrange the same retained child widgets

#### Scenario: Row layout
- **WHEN** a declarative row contains multiple semantic child nodes
- **THEN** the runtime retains the row and lays those nodes out from left to right inside its available area
- **AND** the children do not overlap while their minimum requirements fit

#### Scenario: Grid layout
- **WHEN** declarative nodes are assigned to a semantic grid
- **THEN** the runtime retains the grid and arranges nodes in the declared cells and spans

#### Scenario: Nested layouts
- **WHEN** columns, rows, or grids are nested inside windows, sections, tab pages, or other layout containers
- **THEN** nested layout coordinates are arranged relative to the containing semantic layout area

### Requirement: Layout Spacing And Alignment

Semantic layout containers SHALL support portable spacing, padding,
main-/cross-axis alignment, child size constraints, and weighted stretch.

#### Scenario: Spacing and padding
- **WHEN** a layout container declares padding and spacing
- **THEN** child placement starts inside the padded content area
- **AND** participating adjacent children are separated by the declared spacing on the layout's main axis

#### Scenario: Cross-axis alignment
- **WHEN** a layout container declares `start`, `center`, `end`, or `stretch` alignment
- **THEN** each child is positioned or sized on the cross axis according to that alignment within its assigned layout slot

#### Scenario: Weighted stretch
- **WHEN** layout children declare different positive main-axis stretch weights
- **THEN** available surplus is distributed proportionally and deterministically among eligible children

### Requirement: Layout Authoring Parity

The declarative layer SHALL make retained semantic layout containers, size
constraints, responsive dialog targets, and spacers available through the
builder API, macro-assisted Rust DSL, and Slint-like text DSL.

#### Scenario: Builder layout
- **WHEN** Rust application code builds a UI with semantic layout and constraint APIs
- **THEN** the resulting `UiSpec` retains the same layout information as the text DSL equivalent

#### Scenario: Text DSL layout
- **WHEN** a valid declarative document contains row, column, grid, spacer, size-target, or constraint declarations
- **THEN** parsing produces retained semantic layout specifications with those values

#### Scenario: Macro DSL layout
- **WHEN** macro-authored UI declares the same retained layout properties
- **THEN** it produces the same semantic layout structure as the builder and text forms

### Requirement: Layout Remains Semantic

The declarative layout feature SHALL remain an existing-controls-first retained
layout system rather than a rectangle-first mini toolkit.

#### Scenario: Existing controls as children
- **WHEN** a layout contains form, text, section, tabs, window, or component nodes
- **THEN** those nodes retain their semantic behavior, stable keys, command bindings, component expansion behavior, and layout constraints

#### Scenario: No absolute placement
- **WHEN** application code or declarative text authors child layout
- **THEN** it uses semantic containers, constraints, and sizing policies
- **AND** no public exact child-coordinate or dialog-rectangle escape hatch is available

#### Scenario: No live reconciliation
- **WHEN** application state changes after a declarative layout has been built
- **THEN** layout-affecting retained properties can invalidate arrangement
- **AND** general automatic tree reconciliation remains outside this feature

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

### Requirement: Mounted Action Results

Tracked declarative UI SHALL provide an additive modeless action-result
operation that resolves a mounted action command and captures current mounted
field state in one explicit step.

#### Scenario: Create action result for mounted command
- **WHEN** application code receives a command emitted by a tracked mounted
  declarative action
- **THEN** the mounted UI can return an action result for that command
- **AND** the result includes the action key, command, label, role, and context
  metadata available on the mounted action
- **AND** the result includes a semantic state snapshot of the currently
  readable mounted fields

#### Scenario: Unknown command
- **WHEN** application code requests an action result for a command not owned by
  the mounted declarative UI
- **THEN** no action result is returned
- **AND** state readback is not attempted for that unknown command

#### Scenario: Checked action result
- **WHEN** application code requests a checked action result for a mounted
  declarative action command
- **THEN** missing widgets, unreadable widgets, or schema-invalid field values
  are reported as mounted UI errors
- **AND** a successful checked result contains the full validated state snapshot

#### Scenario: Best-effort action result
- **WHEN** application code requests a best-effort action result for a mounted
  declarative action command
- **THEN** readable mounted fields are included in the result state
- **AND** missing or no-longer-mounted fields do not prevent returning the
  action result

#### Scenario: Explicit application policy
- **WHEN** application code receives a mounted action result
- **THEN** committing field state to application data remains an explicit
  application decision
- **AND** default, cancel, or custom action roles do not automatically commit or
  discard state

#### Scenario: Existing mounted operations remain available
- **WHEN** application code uses existing mounted action lookup or state
  readback operations directly
- **THEN** those operations remain source-compatible and behavior-compatible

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

### Requirement: Declarative Responsive Dialogs
Declarative dialogs SHALL use retained content layout and SHALL support content,
fixed-cell, desktop-percentage, and fill targets with min/max constraints and
viewport margins.

#### Scenario: Responsive dialog document
- **WHEN** a declarative dialog specifies percentage width and height, min/max constraints, and viewport margins
- **THEN** the same policies are preserved through parsing, schema inspection, building, mounting, and component expansion
- **AND** terminal resizing rearranges its retained content without rebuilding semantic bindings

### Requirement: Declarative Spacers
Declarative layouts SHALL support fixed, weighted, and minimum-sized weighted
spacers with validation that rejects contradictory declarations.

#### Scenario: Fixed spacer authoring
- **WHEN** a declarative spacer declares `size: 2`
- **THEN** it creates an exact two-cell main-axis spacer

#### Scenario: Weighted spacer authoring
- **WHEN** a declarative spacer declares `weight: 2`
- **THEN** it participates in surplus distribution with weight two

#### Scenario: Contradictory spacer
- **WHEN** a spacer declares both an exact size and a growth weight
- **THEN** declarative validation rejects it and directs the author to use a minimum plus weight for flexible growth
