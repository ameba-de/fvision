# Theme And Palette Specification

## Purpose

This capability defines FVision theme and palette behavior, including classic
Turbo Vision color, TP6-like monochrome, dark mode, runtime switching, and
explicit application overrides.

## Requirements

### Requirement: Runtime Theme Switching

Applications SHALL be able to switch between built-in themes at runtime and
have existing top-level widgets and future widgets use the new theme.

#### Scenario: Switch from color to dark
- **WHEN** the application changes the theme to dark mode
- **THEN** existing menus, status lines, windows, dialogs, controls, and future widgets receive the dark theme roles

### Requirement: Built-In Theme Families

The library SHALL provide at least classic color, TP6-like monochrome, and dark
mode theme families.

#### Scenario: Classic color mode
- **WHEN** the classic color theme is active
- **THEN** UI colors follow the Free Vision/Turbo Vision color family where practical

#### Scenario: Dark mode
- **WHEN** the dark theme is active
- **THEN** the UI uses modern dark interface colors with sufficient contrast for dialogs, windows, scrollbars, menus, status lines, hotkeys, and disabled controls

### Requirement: Monochrome Is Structural

Monochrome mode SHALL be modeled as a distinct visual policy, not merely a
different RGB mapping.

#### Scenario: Monochrome button
- **WHEN** a button is rendered in monochrome mode
- **THEN** it uses monochrome structural markers and button body rules
- **AND** it does not rely on color differences that would disappear on a one-bit display

#### Scenario: Monochrome hotkey
- **WHEN** a label, tab, menu, status item, or button hotkey is drawn in monochrome mode
- **THEN** the hotkey is distinguishable on a one-bit display

### Requirement: Palette Family Propagation

Windows, dialogs, message boxes, and controls SHALL resolve styling from their
own palette family and containing owner context.

#### Scenario: Message box variant
- **WHEN** a warning or error-style message box is created in dark mode
- **THEN** its background may carry an appropriate reddish family
- **AND** child controls still remain readable and consistent with the active theme

### Requirement: Explicit Overrides Survive Themes

Application-provided explicit color or style overrides SHALL survive theme
changes unless the application intentionally clears them.

#### Scenario: Custom RGB sample
- **WHEN** a widget is intentionally given a custom RGB style
- **THEN** built-in theme switching does not erase that explicit override

### Requirement: No Bold Dependency In Monochrome

Monochrome rendering SHALL NOT depend on bold text to communicate required UI
state.

#### Scenario: One-bit display
- **WHEN** the UI is shown on a display that has no bold support
- **THEN** monochrome controls remain understandable from foreground/background and glyph structure alone

### Requirement: Syntax Theme Resolution
Themes SHALL resolve syntax token scopes, standard roles, and accent hints into
readable editor foreground styles for the active theme.

#### Scenario: Standard role
- **WHEN** a token has a standard role such as keyword, string, comment, number,
  or delimiter
- **THEN** the active theme resolves that role to a readable editor foreground
  style

#### Scenario: Accent hint
- **WHEN** a token has an accent hint such as red, yellow, cyan, purple, or gray
- **THEN** the active theme resolves that hint to a readable color appropriate
  for the current palette

#### Scenario: Dark mode red accent
- **WHEN** a token requests a red accent in dark mode
- **THEN** the dark theme can choose a softer readable red-family color rather
  than classic bright terminal red

### Requirement: Syntax Scope Overrides
Themes and applications SHALL be able to provide custom syntax scope style
overrides while preserving standard fallback behavior.

#### Scenario: Exact custom scope
- **WHEN** a token scope has an exact custom style mapping
- **THEN** that mapping is used before fallback role or accent resolution

#### Scenario: Parent custom scope
- **WHEN** a token scope has no exact mapping but a parent scope has a mapping
- **THEN** the parent mapping can be used before fallback role or accent
  resolution

### Requirement: Syntax Background Policy
Syntax highlighting SHALL NOT replace the normal editor background or selection
background in the standard rendering path.

#### Scenario: Normal highlighted token
- **WHEN** a token is highlighted outside a selection
- **THEN** its background remains the editor background

#### Scenario: Selected highlighted token
- **WHEN** a highlighted token is selected
- **THEN** its background remains the selection background
- **AND** the selected text remains readable

### Requirement: Monochrome Syntax Degradation
Monochrome themes SHALL degrade syntax colors to gray or white according to
readability and one-bit display policy.

#### Scenario: Monochrome token
- **WHEN** a highlighted token is rendered in monochrome mode
- **THEN** syntax color differences do not rely on hue
- **AND** the token remains readable against the editor or selection background

#### Scenario: Monochrome syntax foreground
- **WHEN** a highlighted token requests any syntax role, accent, or custom color
  in monochrome mode
- **THEN** the resolved syntax foreground is gray or white
- **AND** the resolved syntax foreground is never black
