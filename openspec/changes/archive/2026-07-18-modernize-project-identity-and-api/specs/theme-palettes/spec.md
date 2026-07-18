## MODIFIED Requirements

### Requirement: Runtime Theme Switching

Applications SHALL be able to switch between built-in themes at runtime and have existing top-level widgets and future widgets use the new theme. On an output host with a programmable constrained palette, the visible repaint SHALL use the physical palette associated with the new theme rather than indexes derived for the preceding theme.

#### Scenario: Switch from classic to dark
- **WHEN** the application changes the theme from Classic to Dark
- **THEN** existing menus, status lines, windows, dialogs, controls, and future widgets receive the dark theme roles
- **AND** a programmable 16-color output activates the dark logical color table before repainting with dark-table indexes

#### Scenario: Switch away from dark
- **WHEN** a programmable 16-color output changes from Dark to Classic or Monochrome
- **THEN** it restores the host's configured or captured non-dark table before repainting
- **AND** no cell remains encoded for the preceding dark table

### Requirement: Built-In Theme Families

The library SHALL provide exactly three built-in visual modes named Classic,
Monochrome, and Dark. It SHALL NOT expose a separate legacy black/white built-in
mode or a generic Color mode alias. Each built-in family SHALL remain readable
on supported constrained-color hosts even when exact truecolor reproduction is
unavailable. Applications MAY derive custom themes from a supported built-in
family and override individual roles.

#### Scenario: Classic mode
- **WHEN** the Classic theme is active
- **THEN** the UI uses FVision's high-contrast classic palette and structural control rules
- **AND** a preceding dark-console palette or fixed-host adapter does not recolor classic surfaces or controls

#### Scenario: Dark mode
- **WHEN** the Dark theme is active
- **THEN** the UI uses modern dark interface colors with sufficient contrast for dialogs, windows, scrollbars, menus, status lines, hotkeys, and disabled controls
- **AND** a supported constrained 16-color console uses a curated dark approximation through either a programmable physical table or a fixed-host semantic adapter

#### Scenario: Dark move and resize feedback
- **WHEN** a window or dialog enters pointer-driven or keyboard-driven move/resize mode while the Dark theme is active
- **THEN** every border glyph uses the Dark theme's green foreground and single-line dragging glyph set
- **AND** the behavior applies to primary and secondary window and dialog palette families on every output driver
- **AND** title, content, icon, shadow, and family-specific background roles otherwise retain their existing dark-theme behavior
- **AND** leaving move/resize mode restores the appropriate active or inactive frame style and glyph set

#### Scenario: Monochrome mode after adapted dark mode
- **WHEN** a fixed-palette console switches from adapted Dark mode to Monochrome
- **THEN** monochrome structural rules and host-default color behavior are restored for the next visible frame
- **AND** no dark-role remapping remains active

#### Scenario: Built-in mode enumeration
- **WHEN** an application or standalone language implementation enumerates the built-in visual modes
- **THEN** it finds Classic, Monochrome, and Dark
- **AND** it does not find a generic Color alias or separate legacy black/white mode
