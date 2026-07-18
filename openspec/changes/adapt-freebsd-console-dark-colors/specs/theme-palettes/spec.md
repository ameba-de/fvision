## MODIFIED Requirements

### Requirement: Built-In Theme Families

The library SHALL provide at least classic color, TP6-like monochrome, and dark mode theme families. Each family SHALL remain readable on supported constrained-color hosts even when exact truecolor reproduction is unavailable.

#### Scenario: Classic color mode
- **WHEN** the classic color theme is active
- **THEN** UI colors follow the Free Vision/Turbo Vision color family where practical
- **AND** a preceding dark-console palette or fixed-host adapter does not recolor classic surfaces or controls

#### Scenario: Dark mode
- **WHEN** the dark theme is active
- **THEN** the UI uses modern dark interface colors with sufficient contrast for dialogs, windows, scrollbars, menus, status lines, hotkeys, and disabled controls
- **AND** a supported constrained 16-color console uses a curated dark approximation through either a programmable physical table or a fixed-host semantic adapter

#### Scenario: Monochrome mode after adapted dark mode
- **WHEN** a fixed-palette console switches from adapted dark mode to monochrome
- **THEN** monochrome structural rules and host-default color behavior are restored for the next visible frame
- **AND** no dark-role remapping remains active

### Requirement: Dark ANSI16 Semantic Distinction

The dark theme's sixteen-color approximation SHALL preserve readability and meaningful distinctions among critical UI and editor roles on supported programmable and fixed-palette constrained consoles.

#### Scenario: Dark syntax roles on constrained console
- **WHEN** keyword, type, string, number, comment, and ordinary text roles are rendered on a supported 16-color console in dark mode
- **THEN** every role is readable against the editor background
- **AND** comments or muted text do not resolve to the string role's warm foreground
- **AND** the principal keyword, type, string, number, and comment families remain meaningfully distinguishable within the limits of the host palette

#### Scenario: Dark surface hierarchy on constrained console
- **WHEN** desktop, dialog, field, selection, border, disabled, and ordinary foreground roles are rendered in dark mode
- **THEN** they preserve sufficient contrast to identify structure and state
- **AND** the dialog does not degrade into an unrelated bright-gray slab on a black desktop
- **AND** ordinary button faces remain distinguishable from their containing dialog surface, using a documented dark-blue fallback when the fixed host palette has no second usable dark neutral
- **AND** disabled button labels remain neutral and readable rather than inheriting a semantic blue foreground
- **AND** the secondary blue window and alarm-red dialog remain distinct from the ordinary window and primary dialog in active and dragging states

#### Scenario: Linux console cannot preserve colored underline
- **WHEN** a colored mnemonic requests underline on a Linux virtual console whose underline attribute replaces the foreground color
- **THEN** the backend preserves the mnemonic foreground color
- **AND** it omits the unsupported underline decoration for that output profile
- **AND** terminal emulators that support independent underline decoration retain it

#### Scenario: FreeBSD console bold changes color slot
- **WHEN** a dark role requests bold on a FreeBSD `vt(4)` console whose bold attribute selects a bright foreground slot
- **THEN** the backend preserves the curated dark-role foreground slot
- **AND** it omits bold for that adapted output
- **AND** terminal emulators on FreeBSD retain normal bold behavior
