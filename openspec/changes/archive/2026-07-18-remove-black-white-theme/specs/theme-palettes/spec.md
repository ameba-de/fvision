## MODIFIED Requirements

### Requirement: Built-In Theme Families

The library SHALL provide exactly three built-in visual modes: classic color, TP6-like monochrome, and dark mode. It SHALL NOT expose a separate legacy black/white built-in mode. Each built-in family SHALL remain readable on supported constrained-color hosts even when exact truecolor reproduction is unavailable. Applications MAY derive custom themes from a supported built-in family and override individual roles.

#### Scenario: Classic color mode
- **WHEN** the classic color theme is active
- **THEN** UI colors follow the Free Vision/Turbo Vision color family where practical
- **AND** a preceding dark-console palette or fixed-host adapter does not recolor classic surfaces or controls

#### Scenario: Dark mode
- **WHEN** the dark theme is active
- **THEN** the UI uses modern dark interface colors with sufficient contrast for dialogs, windows, scrollbars, menus, status lines, hotkeys, and disabled controls
- **AND** a supported constrained 16-color console uses a curated dark approximation through either a programmable physical table or a fixed-host semantic adapter

#### Scenario: Dark move and resize feedback
- **WHEN** a window or dialog enters pointer-driven or keyboard-driven move/resize mode while the dark theme is active
- **THEN** every border glyph uses the dark theme's green foreground and single-line dragging glyph set
- **AND** the behavior applies to primary and secondary window and dialog palette families on every output driver
- **AND** title, content, icon, shadow, and family-specific background roles otherwise retain their existing dark-theme behavior
- **AND** leaving move/resize mode restores the appropriate active or inactive frame style and glyph set

#### Scenario: Monochrome mode after adapted dark mode
- **WHEN** a fixed-palette console switches from adapted dark mode to monochrome
- **THEN** monochrome structural rules and host-default color behavior are restored for the next visible frame
- **AND** no dark-role remapping remains active

#### Scenario: Built-in mode enumeration
- **WHEN** an application or standalone language port enumerates the built-in visual modes
- **THEN** it finds classic color, TP6-like monochrome, and dark mode
- **AND** it does not find a separate legacy black/white mode
