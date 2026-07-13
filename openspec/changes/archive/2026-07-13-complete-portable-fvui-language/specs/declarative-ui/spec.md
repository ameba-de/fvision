## MODIFIED Requirements

### Requirement: Existing Controls As Primary Target

The declarative layer SHALL construct the stable general-purpose FVision control library through portable semantic declarations rather than requiring application authors to compose ordinary interfaces imperatively or through low-level drawing primitives.

#### Scenario: Standard control families
- **WHEN** a declarative document uses windows or dialogs, rows, columns or grids, labels and display text, buttons, text or numeric input, check/radio/multi-check clusters, dropdowns, editors, lists, trees, progress bars or gauges, tabs or headless notebooks, scrolling, menus, or status surfaces
- **THEN** the runtime builds the matching existing retained controls with their normal focus, command, validation, scrolling, and palette behavior

#### Scenario: Declarative form
- **WHEN** a declarative form declares typed fields and an action row
- **THEN** the runtime builds matching existing controls
- **AND** typed semantic keys and bindings expose their values without string-only conversion at the language boundary

#### Scenario: Specialized utility dialog
- **WHEN** an application needs a file, color, directory, command-palette, message, or other service-style utility dialog
- **THEN** host actions MAY invoke the existing semantic application API
- **AND** those service flows are not required to behave as ordinary static child controls

### Requirement: Multiple Authoring Forms

The declarative layer SHALL treat `.fvui` as its canonical complete source language while permitting implementation-language builders, macros, runtime loaders, and future generators to target the same normalized semantic model without requiring identical native syntax or simultaneous feature parity.

#### Scenario: Text DSL parsing
- **WHEN** a valid canonical declarative text document is parsed
- **THEN** it produces the normalized semantic UI model
- **AND** syntax, type, component, binding, action, and control errors are reported before runtime insertion

#### Scenario: Native authoring helper
- **WHEN** Rust or a future port offers a builder or macro for a supported declaration
- **THEN** its result follows the same semantic and runtime behavior as equivalent `.fvui`
- **AND** the canonical language remains usable even when that native helper does not cover every `.fvui` feature

### Requirement: Reconciliation Is Future Work

The declarative runtime SHALL reactively update declared properties, bindings, model-backed controls, and conditional subtrees, but `.fvui` 1.0 SHALL NOT require arbitrary visual repeaters, local imperative assignment handlers, or general whole-tree diff reconciliation.

#### Scenario: Program state changes
- **WHEN** application state changes after a declarative UI has been mounted
- **THEN** host code explicitly writes typed public properties or mutates observable models
- **AND** the runtime updates dependency-targeted bindings and declared structures without requiring general tree reconciliation

#### Scenario: Reactive property change
- **WHEN** mounted typed state changes
- **THEN** affected bindings and retained widget properties update without rebuilding unrelated UI

#### Scenario: Supported structural change
- **WHEN** a declared conditional branch or model-backed control changes
- **THEN** the runtime updates that declared subtree or model view while preserving stable identities where specified

#### Scenario: Deferred general reconciliation
- **WHEN** an application requires arbitrary generated visual children or imperative local tree mutation
- **THEN** host code or a future language feature remains responsible
- **AND** `.fvui` 1.0 does not promise a general virtual-tree reconciler

### Requirement: Layout Authoring Parity

Canonical `.fvui` SHALL express all retained semantic layout containers, constraints, responsive shell targets, visibility states, and spacers. Native builders or macros that expose the same declarations SHALL preserve their normalized layout meaning but are not required to duplicate the complete canonical grammar in this change.

#### Scenario: Text DSL layout
- **WHEN** a valid `.fvui` document contains row, column, grid, spacer, size-target, constraint, alignment, padding, gap, visibility, or span declarations
- **THEN** semantic analysis produces the corresponding retained portable layout model
- **AND** Rust lowering applies that model to retained child metadata and responsive shell policies rather than accepting and ignoring the declaration

#### Scenario: Builder layout
- **WHEN** a native builder constructs an equivalent supported layout model
- **THEN** measure, arrange, clipping, focus, and resize behavior match canonical `.fvui`

#### Scenario: Macro DSL layout
- **WHEN** a native macro constructs an equivalent supported layout model
- **THEN** measure, arrange, clipping, focus, and resize behavior match canonical `.fvui`

#### Scenario: Canonical feature without helper syntax
- **WHEN** `.fvui` supports a layout declaration not yet exposed by a language-specific helper
- **THEN** runtime or generated `.fvui` consumption remains available
- **AND** the canonical feature is not removed merely to preserve helper parity

## ADDED Requirements

### Requirement: Retained Typed Property Runtime

The declarative runtime SHALL retain component property instances and their types after mounting instead of substituting all values away during component expansion.

#### Scenario: Host property update
- **WHEN** host code changes a mounted public property through the port's component interface
- **THEN** the retained property value changes atomically
- **AND** dependent bindings are scheduled for update

#### Scenario: Component instance isolation
- **WHEN** multiple instances of the same component are mounted
- **THEN** each instance owns independent private and public property state
- **AND** scoped field and action identities remain unambiguous

### Requirement: Dependency-Directed Reactive Updates

The runtime SHALL track expression dependencies and apply property changes to the narrowest retained control, layout, model, or conditional region that preserves correctness.

#### Scenario: Paint-only change
- **WHEN** a bound property changes only text color or another paint-only value
- **THEN** the affected control is invalidated for repaint without forcing unrelated layout

#### Scenario: Measurement change
- **WHEN** bound text, visibility, constraints, or another intrinsic measurement input changes
- **THEN** the affected retained layout ancestry is measured and arranged as needed
- **AND** unrelated windows are not remounted

#### Scenario: Binding cycle
- **WHEN** declared bindings create an unresolvable reactive cycle
- **THEN** semantic validation rejects the cycle or the runtime reports the defined cycle error without looping indefinitely

### Requirement: Control Property And Event Schemas

Every standard declarative control SHALL expose a typed portable schema for its constructible properties, bindable runtime properties, events or actions, child-content rules, and layout behavior.

#### Scenario: Valid control declaration
- **WHEN** a control receives known properties, children, and events with compatible types
- **THEN** semantic validation accepts it and lowering configures the retained control

#### Scenario: Unknown control property
- **WHEN** source assigns an unknown property or places an invalid child in a standard control
- **THEN** semantic validation reports the control type, property or child, and source location

#### Scenario: Common properties
- **WHEN** a standard control supports semantic identity, help context, enabled state, visibility, or layout constraints
- **THEN** those common properties use consistent names and binding behavior across control families

### Requirement: Typed Host Action Routing

The runtime SHALL route typed declarative actions to host handlers while preserving existing command dispatch as an implementation mechanism rather than a canonical language dependency.

#### Scenario: Control action reaches host
- **WHEN** a mounted control emits a declared typed action
- **THEN** the host handler receives the component instance, semantic action identity, and validated argument values

#### Scenario: Existing command integration
- **WHEN** a retained widget naturally emits an FVision command
- **THEN** the runtime may map it to the declared action
- **AND** command identifiers remain hidden from portable `.fvui` unless explicitly exposed by a host-only adapter

### Requirement: Model-Backed Collection Controls

List and tree controls SHALL bind to typed models without requiring arbitrary visual repeaters in `.fvui` 1.0.

#### Scenario: List model update
- **WHEN** rows are inserted, removed, replaced, or reordered in a bound list model
- **THEN** the retained list updates its visible rows, selection, scrolling, and damage while preserving stable row identity where supplied

#### Scenario: Tree model update
- **WHEN** tree nodes or expansion state change in a bound hierarchical model
- **THEN** the retained tree updates the affected branch and preserves valid selection and focus state

### Requirement: Declarative Conditional Subtrees

The runtime SHALL mount and switch declared conditional branches based on typed boolean expressions without introducing general imperative scripting.

#### Scenario: Branch activation
- **WHEN** a conditional expression changes truth value
- **THEN** the inactive branch leaves layout, focus, input, and rendering participation
- **AND** the active branch occupies the declared semantic position

#### Scenario: Unchanged condition
- **WHEN** unrelated properties change without changing the condition result
- **THEN** the conditional subtree is not rebuilt

### Requirement: Portable Custom Control Registry

The runtime SHALL provide a registry that resolves portable custom-control names to typed schemas and native retained-control factories or generators.

#### Scenario: Registered extension
- **WHEN** `.fvui` uses a custom control whose name and schema are registered by the host
- **THEN** its properties, bindings, events, children, and layout contract are validated before native construction

#### Scenario: Missing extension
- **WHEN** a custom control is not registered in the current port
- **THEN** loading or compilation fails with a diagnostic naming the missing portable control type
- **AND** no partially mounted UI remains

#### Scenario: Cross-port extension name
- **WHEN** an application uses the same custom-control name in multiple ports
- **THEN** each port may provide an idiomatic native implementation
- **AND** each implementation must satisfy the same declared portable schema

### Requirement: Atomic Declarative Loading

Parsing, import resolution, semantic validation, component resolution, binding analysis, and custom-control resolution SHALL complete before a document mutates the mounted application tree.

#### Scenario: Invalid document
- **WHEN** any source, type, import, component, binding, action, model, or custom-control error is found
- **THEN** loading returns the diagnostic set
- **AND** the existing retained application tree remains unchanged

#### Scenario: Valid document
- **WHEN** all phases succeed
- **THEN** the normalized document is lowered and mounted through the ordinary retained widget runtime
