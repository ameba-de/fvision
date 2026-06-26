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
