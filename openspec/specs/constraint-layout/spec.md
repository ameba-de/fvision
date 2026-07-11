# constraint-layout Specification

## Purpose
TBD - created by archiving change add-retained-constraint-layout. Update Purpose after archive.
## Requirements
### Requirement: Retained Constraint Layout
The UI runtime SHALL retain layout containers and their children and SHALL
derive final widget rectangles through measurement and arrangement whenever the
available area or layout-affecting state changes.

#### Scenario: Parent is resized
- **WHEN** a retained layout container receives a different available rectangle
- **THEN** it remeasures and rearranges its affected subtree
- **AND** rendering and hit testing use the newly arranged child rectangles

#### Scenario: Layout survives construction
- **WHEN** a row, column, or grid is authored through any supported API
- **THEN** the container remains represented in the retained widget tree
- **AND** its children are not permanently flattened into construction-time coordinates

### Requirement: Widget Size Constraints
Every layout participant SHALL expose minimum, preferred, and maximum sizes and
horizontal and vertical stretch weights, and measurement SHALL account for
available space when content dimensions depend on it.

#### Scenario: Fixed-size participant
- **WHEN** a participant has equal minimum, preferred, and maximum size on an axis
- **THEN** arrangement assigns that size on the axis whenever the physical viewport permits it

#### Scenario: Width-dependent measurement
- **WHEN** measurable content such as wrapped text receives a narrower available width
- **THEN** its measured height reflects the narrower width before arrangement

### Requirement: Retained Row And Column Layout
Rows and columns SHALL place children sequentially on their main axis and SHALL
apply content padding, inter-child spacing, cross-axis alignment, size
constraints, and stretch weights.

#### Scenario: Column arrangement
- **WHEN** a column is arranged with children, padding, and spacing
- **THEN** its children are placed from top to bottom inside the padded area
- **AND** the declared spacing occurs between participating children

#### Scenario: Row arrangement
- **WHEN** a row is arranged with children, padding, and spacing
- **THEN** its children are placed from left to right inside the padded area
- **AND** no children overlap while their minimum requirements fit

### Requirement: Retained Grid Layout
Grid layout SHALL arrange children in declared rows and columns and SHALL honor
cell spanning, spacing, padding, and the measured constraints of cell content.

#### Scenario: Spanning child
- **WHEN** a child spans multiple grid rows or columns
- **THEN** its arranged rectangle covers the corresponding cells and intervening grid spacing

#### Scenario: Grid resize
- **WHEN** a grid's available size changes
- **THEN** its tracks and children are rearranged without rebuilding the widget subtree

### Requirement: Fixed And Weighted Spacers
Layouts SHALL provide invisible fixed and weighted spacers on the containing
layout's main axis.

#### Scenario: Fixed column spacer
- **WHEN** a column contains a fixed spacer of size `2`
- **THEN** exactly two empty rows are reserved between its neighboring content
- **AND** the spacer does not stretch or silently collapse

#### Scenario: Weighted row spacers
- **WHEN** a row has six surplus columns and contains eligible spacers with weights `1` and `2`
- **THEN** the first spacer receives two surplus columns
- **AND** the second spacer receives four surplus columns

#### Scenario: Minimum-sized weighted spacer
- **WHEN** a weighted spacer declares a nonzero minimum
- **THEN** it reserves that minimum before participating in surplus distribution

### Requirement: Deterministic Weighted Distribution
Weighted surplus SHALL be allocated proportionally in integer cells without
losing or inventing space, respecting maxima and resolving equal fractional
remainders in source order.

#### Scenario: Indivisible surplus
- **WHEN** weighted shares do not divide the available surplus into whole cells
- **THEN** integer shares are assigned by largest fractional remainder
- **AND** equal remainders receive extra cells in source order
- **AND** the allocated total equals the available surplus

### Requirement: Responsive Size Targets
A top-level window or dialog axis SHALL support content, fixed-cell,
desktop-percentage, and fill size targets with independent minimum and maximum
constraints.

#### Scenario: Percentage target
- **WHEN** a dialog requests `50%` width in an 80-column usable desktop
- **THEN** its target width is 40 columns before min, max, and viewport-envelope clamping

#### Scenario: Constrained percentage target
- **WHEN** an axis requests a percentage with minimum 60 and maximum 120
- **THEN** its calculated target is clamped to that declared range when the physical viewport permits it

#### Scenario: Omitted target
- **WHEN** no target is declared for an axis
- **THEN** the axis uses the measured preferred content size

### Requirement: Viewport Margins
Top-level viewport margins SHALL reserve rows and columns between a dialog or
window and the usable desktop edge independently from container content
padding.

#### Scenario: Fill with margins
- **WHEN** a dialog fills a 100-column desktop with horizontal viewport margins of four columns per side
- **THEN** its actual width does not exceed 92 columns
- **AND** its internal content padding is calculated separately

### Requirement: User Resize Overrides
User-resizable dialogs and windows SHALL remember requested dimensions
separately from authored responsive targets and actual environmentally clamped
dimensions.

#### Scenario: Terminal temporarily shrinks
- **WHEN** the user requests a size and the terminal later becomes too small for it
- **THEN** the actual size is temporarily clamped to the viewport envelope
- **AND** the requested size is restored when it fits again

#### Scenario: Reset requested size
- **WHEN** the application or user resets a manual size override
- **THEN** subsequent sizing follows the authored content, cell, percentage, or fill target

### Requirement: Layout Visibility
The layout model SHALL distinguish hidden widgets that retain layout space from
collapsed widgets that do not participate in layout.

#### Scenario: Hidden child
- **WHEN** a child becomes hidden
- **THEN** it is not rendered or targeted for input
- **AND** its existing layout space remains reserved

#### Scenario: Collapsed child
- **WHEN** a child becomes collapsed
- **THEN** it contributes no measured size or inter-child spacing
- **AND** its containing layout is invalidated

### Requirement: Deterministic Overflow
Containers SHALL preserve deterministic child geometry and clip drawing and hit
testing at their client boundaries rather than overlapping children or
implicitly introducing scrolling when aggregate minimum requirements exceed the
physical viewport.

#### Scenario: Terminal below dialog minimum
- **WHEN** the usable desktop becomes smaller than a dialog's aggregate minimum requirements
- **THEN** the actual dialog remains within its physical viewport envelope
- **AND** overflowing content is clipped at retained container boundaries

### Requirement: Layout Invalidation
The runtime SHALL distinguish layout-affecting changes from render-only changes
and SHALL damage the union of old and new geometry after rearrangement.

#### Scenario: Measurable content changes
- **WHEN** content changes its measured constraints
- **THEN** the nearest retained layout root is marked for layout
- **AND** changed old and new rectangles are damaged

#### Scenario: Visual-only state changes
- **WHEN** focus, selection, palette, or caret state changes without changing constraints
- **THEN** the runtime does not remeasure the layout solely for that change

