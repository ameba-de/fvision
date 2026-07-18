## MODIFIED Requirements

### Requirement: Runtime Theme Switching

Applications SHALL be able to switch between built-in themes at runtime and have existing top-level widgets and future widgets use the new theme. On an output host with a programmable constrained palette, the visible repaint SHALL use the physical palette associated with the new theme rather than indexes derived for the preceding theme.

#### Scenario: Switch from color to dark
- **WHEN** the application changes the theme to dark mode
- **THEN** existing menus, status lines, windows, dialogs, controls, and future widgets receive the dark theme roles
- **AND** a programmable 16-color output activates the dark logical color table before repainting with dark-table indexes

#### Scenario: Switch away from dark
- **WHEN** a programmable 16-color output changes from dark mode to classic color or monochrome
- **THEN** it restores the host's configured or captured non-dark table before repainting
- **AND** no cell remains encoded for the preceding dark table

### Requirement: Built-In Theme Families

The library SHALL provide at least classic color, TP6-like monochrome, and dark mode theme families. Each family SHALL remain readable on supported constrained-color hosts even when exact truecolor reproduction is unavailable.

#### Scenario: Classic color mode
- **WHEN** the classic color theme is active
- **THEN** UI colors follow the Free Vision/Turbo Vision color family where practical
- **AND** a preceding dark-console palette does not recolor classic surfaces or controls

#### Scenario: Dark mode
- **WHEN** the dark theme is active
- **THEN** the UI uses modern dark interface colors with sufficient contrast for dialogs, windows, scrollbars, menus, status lines, hotkeys, and disabled controls
- **AND** a supported programmable 16-color console uses a curated dark approximation rather than the canonical bright VGA table

## ADDED Requirements

### Requirement: Logical Sixteen-Color Table

A theme-provided sixteen-color table SHALL use logical ANSI order independently of a host's native attribute-bit or hardware storage order.

#### Scenario: Logical table indexing
- **WHEN** a theme supplies entries `0` through `15`
- **THEN** entries `0` through `7` identify normal ANSI black, red, green, yellow, blue, magenta, cyan, and white
- **AND** entries `8` through `15` identify their bright counterparts

#### Scenario: Host-native ordering differs
- **WHEN** a programmable console stores colors in a different native order
- **THEN** its backend adapts the logical table at the host boundary
- **AND** theme and widget code remain host-independent

### Requirement: Dark ANSI16 Semantic Distinction

The dark theme's sixteen-color approximation SHALL preserve readability and meaningful distinctions among critical UI and editor roles.

#### Scenario: Dark syntax roles on constrained console
- **WHEN** keyword, type, string, number, comment, and ordinary text roles are rendered on a programmable 16-color console in dark mode
- **THEN** every role is readable against the editor background
- **AND** comments or muted text do not resolve to the string role's warm foreground
- **AND** the principal keyword, type, string, number, and comment families remain meaningfully distinguishable

#### Scenario: Dark surface hierarchy on constrained console
- **WHEN** desktop, dialog, field, selection, border, disabled, and ordinary foreground roles are rendered in dark mode
- **THEN** they preserve sufficient contrast to identify structure and state
- **AND** the dialog does not degrade into an unrelated bright-gray slab on a black desktop
- **AND** ordinary button faces remain distinguishable from their containing dialog surface
- **AND** the secondary blue window and alarm-red dialog remain distinct from the ordinary window and primary dialog in active and dragging states

#### Scenario: Linux console cannot preserve colored underline
- **WHEN** a colored mnemonic requests underline on a Linux virtual console whose underline attribute replaces the foreground color
- **THEN** the backend preserves the mnemonic foreground color
- **AND** it omits the unsupported underline decoration for that output profile
- **AND** terminal emulators that support independent underline decoration retain it
