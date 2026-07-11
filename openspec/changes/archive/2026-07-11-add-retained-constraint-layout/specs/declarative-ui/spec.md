## MODIFIED Requirements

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

## ADDED Requirements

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
