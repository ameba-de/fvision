# Widget Library Specification

## Purpose

This capability defines the standard widget set and user-visible behavior that
must remain consistent across implementations and ports.
## Requirements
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

### Requirement: Button Semantics

Buttons SHALL support normal, focused, default, pressed, disabled, and command
dispatch behavior.

#### Scenario: Focused button overrides default marker
- **WHEN** a button has explicit focus
- **THEN** it renders as focused
- **AND** any separate default-button marking is suppressed unless pressing Enter would actually trigger that default action

#### Scenario: Pressed geometry
- **WHEN** a raised button is pressed
- **THEN** the whole button appears shifted according to the active theme's button policy
- **AND** the visual body remains coherent rather than shrinking only part of the label

### Requirement: Tab Controls

Tab controls SHALL support both visible tabs and headless notebook mode with
programmatic page switching.

#### Scenario: Visible tab page switch
- **WHEN** the user activates a visible tab or supported tab-cycle key
- **THEN** the active page changes
- **AND** only the affected tab control area needs to be damaged

#### Scenario: Headless page switch
- **WHEN** a headless notebook is active
- **THEN** application code can switch pages programmatically
- **AND** user tab-cycle shortcuts do not change pages directly

### Requirement: Border Box

The library SHALL provide a border box control that can render single or double
borders, expose a client area, and collapse into horizontal or vertical lines.

#### Scenario: One-cell height
- **WHEN** a border box has height `1` and width greater than `1`
- **THEN** it renders as a horizontal line using the selected border style

#### Scenario: One-cell width
- **WHEN** a border box has width `1` and height greater than `1`
- **THEN** it renders as a vertical line using the selected border style

#### Scenario: One by one
- **WHEN** a border box is one cell wide and one cell high
- **THEN** it renders the horizontal border glyph for the selected style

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

### Requirement: Editors Support Syntax Highlighting
The standard editor controls SHALL support optional syntax highlighting through
the shared editor behavior used by stand-alone editors, file editors, and editor
windows.

#### Scenario: Stand-alone editor highlighting
- **WHEN** a stand-alone editor has a highlighter configured
- **THEN** the editor renders highlighted text inside its existing scrolling,
  selection, and cursor behavior

#### Scenario: File editor highlighting
- **WHEN** a file editor has a highlighter configured
- **THEN** the file editor renders highlighted text using the same editor
  highlighting model
- **AND** file loading and saving remain text-content operations

#### Scenario: Edit window highlighting
- **WHEN** an editor is hosted inside an edit window
- **THEN** highlighting is provided by the hosted editor body
- **AND** window frame commands remain unchanged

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

### Requirement: Complete Button Geometry

Bounds-free standard buttons SHALL report a theme-independent intrinsic height
that can render the complete raised treatment used by built-in color themes.

#### Scenario: Raised color button in retained layout
- **WHEN** a bounds-free standard button participates in retained layout under a theme that uses a raised face and bottom shadow
- **THEN** its intrinsic height includes both the face row and shadow row
- **AND** the shadow is not clipped by its containing row

#### Scenario: Structural monochrome button in retained layout
- **WHEN** a bounds-free standard button participates in retained layout under Monochrome's one-row marker and bracket treatment
- **THEN** it retains the same two-row allocation used by the color themes
- **AND** it draws its one-row structural treatment in the first row
- **AND** the second row remains the containing surface background

#### Scenario: Explicit fixed button height
- **WHEN** application code gives a button a nonzero fixed height
- **THEN** that authored height remains authoritative

#### Scenario: Theme changes button structure
- **WHEN** runtime theme switching changes a retained button between raised and one-row structural treatments
- **THEN** the button retains the same allocated height
- **AND** stretched siblings do not gain or lose rows solely because the theme changed
