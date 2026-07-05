## ADDED Requirements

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
