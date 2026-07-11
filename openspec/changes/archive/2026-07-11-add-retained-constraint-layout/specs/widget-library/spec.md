## MODIFIED Requirements

### Requirement: Standard Shell Widgets

The library SHALL provide layout-aware standard shell widgets for windows,
dialogs, desktop, menu bar, popup menus, status line, scrollbars, frames, and
command surfaces.

#### Scenario: Window frame command
- **WHEN** a window frame command such as close, zoom, next, previous, move, or size is available
- **THEN** menu, status, keyboard, and mouse activation route through the same command model

#### Scenario: Responsive dialog frame
- **WHEN** a dialog's effective constraints permit more than one size
- **THEN** its frame exposes user resizing through the normal size command and grow interaction
- **AND** its retained content is rearranged within the new client area

#### Scenario: Fixed dialog frame
- **WHEN** a dialog's minimum and maximum are equal on both axes
- **THEN** its frame does not expose a meaningless resize affordance

### Requirement: Standard Dialog Controls

The library SHALL provide layout-aware standard dialog controls including
labels, static text, input lines, buttons, browse buttons, check boxes, radio
buttons, multi-state check boxes, list boxes, tree views, drop-downs, progress
bars, gauges, editors, tabs, headless tabs, and border boxes.

#### Scenario: Label hotkey
- **WHEN** a label has a marked hotkey and target control
- **THEN** activating the hotkey moves focus or action to the linked target

#### Scenario: Intrinsic constraints
- **WHEN** a standard control participates in retained layout
- **THEN** it reports semantic minimum, preferred, maximum, and stretch behavior appropriate to its content and control family

### Requirement: Standard Utility Dialogs

The library SHALL provide responsive standard utility dialogs including file
open/save, change directory, color/palette selection, special character
insertion, command palette, list dialog, status message, and message boxes.

#### Scenario: Color dialog in dark mode
- **WHEN** the application uses dark mode
- **THEN** the color dialog remains available because dark mode is still a color-capable theme

#### Scenario: Utility dialog resize
- **WHEN** a sizeable utility dialog receives a different client area
- **THEN** expandable controls consume eligible space according to their constraints
- **AND** buttons and content-sized controls retain coherent geometry

## ADDED Requirements

### Requirement: Standard Widget Stretch Defaults
Standard widgets SHALL define overridable stretch defaults that match their
semantic role.

#### Scenario: Content-sized controls
- **WHEN** labels, buttons, check boxes, or radio buttons are placed in a layout without explicit stretch
- **THEN** they retain content-oriented preferred sizing rather than consuming arbitrary surplus

#### Scenario: Horizontally expandable controls
- **WHEN** an input line or drop-down is placed in a layout without explicit stretch
- **THEN** it is eligible for horizontal growth

#### Scenario: Two-axis expandable controls
- **WHEN** an editor, list, tree, tab control, or notebook is placed in a layout without explicit stretch
- **THEN** it is eligible for growth on both axes

### Requirement: Layout-Aware Composite Clients
Composite controls with client areas SHALL measure and arrange their retained
children within those client areas.

#### Scenario: Border box client
- **WHEN** a border box is arranged at a new size
- **THEN** its retained client layout is arranged inside the selected border

#### Scenario: Tab page client
- **WHEN** a tab control or headless notebook is arranged or changes active page
- **THEN** the active page's retained content is arranged inside the page client area
- **AND** inactive page content does not receive input

