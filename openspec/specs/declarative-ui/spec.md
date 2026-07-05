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

The declarative layer SHALL provide semantic layout containers for arranging
existing declarative controls in vertical columns and horizontal rows.

#### Scenario: Column layout
- **WHEN** a declarative column contains text, form, section, tabs, window, or
  component nodes
- **THEN** the runtime lays those nodes out from top to bottom inside the
  column's available area
- **AND** each child lowers into the existing retained widget tree

#### Scenario: Row layout
- **WHEN** a declarative row contains multiple semantic child nodes
- **THEN** the runtime lays those nodes out from left to right inside the row's
  available area
- **AND** the children do not overlap when the row has enough space for its gap
  and padding

#### Scenario: Nested layouts
- **WHEN** columns and rows are nested inside windows, sections, tab pages, or
  other layout containers
- **THEN** nested layout coordinates are resolved relative to the containing
  semantic layout area

### Requirement: Layout Spacing And Alignment

Semantic layout containers SHALL support portable gap, padding, and cross-axis
alignment properties.

#### Scenario: Gap and padding
- **WHEN** a layout container declares padding and a gap
- **THEN** child placement starts inside the padded content area
- **AND** adjacent children are separated by the declared gap on the layout's
  main axis

#### Scenario: Cross-axis alignment
- **WHEN** a layout container declares `start`, `center`, `end`, or `stretch`
  alignment
- **THEN** each child is positioned or sized on the cross axis according to that
  alignment within its assigned layout slot

#### Scenario: Stretch default
- **WHEN** a layout container omits alignment
- **THEN** the runtime uses stretch alignment so existing semantic controls keep
  using the available width or height by default

### Requirement: Layout Authoring Parity

Semantic layout containers SHALL be available through the declarative builder
API, macro-assisted Rust DSL, and Slint-like text DSL.

#### Scenario: Builder layout
- **WHEN** Rust application code builds a UI with semantic row or column builder
  APIs
- **THEN** the resulting `UiSpec` contains the same semantic layout information
  as the text DSL equivalent

#### Scenario: Text DSL layout
- **WHEN** a valid declarative document contains `row` or `column` layout blocks
- **THEN** parsing produces semantic layout nodes with the declared gap,
  padding, alignment, and child nodes

#### Scenario: Macro DSL layout
- **WHEN** macro-authored UI declares row or column layout blocks
- **THEN** it produces the same semantic layout structure as the builder API

### Requirement: Layout Remains Semantic

The declarative layout feature SHALL remain an existing-controls-first layout
system rather than a rectangle-first mini toolkit.

#### Scenario: Existing controls as children
- **WHEN** a layout contains form, text, section, tabs, window, or component
  nodes
- **THEN** those nodes retain their semantic behavior, stable keys, command
  bindings, and component expansion behavior

#### Scenario: Exact bounds escape hatch
- **WHEN** an exact bounds API is used for legacy or exact placement needs
- **THEN** it remains available as an escape hatch
- **AND** ordinary layout examples and DSL guidance prefer semantic layout
  properties over raw rectangles

#### Scenario: No live reconciliation
- **WHEN** application state changes after a declarative layout has been built
- **THEN** automatic live reconciliation remains outside the scope of this
  feature
