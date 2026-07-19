# Theme And Palette Specification

## Purpose

This capability defines FVision theme and palette behavior, including Classic,
Monochrome, Dark, runtime switching, and explicit application overrides.
## Requirements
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
- **WHEN** a fixed-palette console switches from adapted dark mode to monochrome
- **THEN** monochrome structural rules and host-default color behavior are restored for the next visible frame
- **AND** no dark-role remapping remains active

#### Scenario: Built-in mode enumeration
- **WHEN** an application or standalone language implementation enumerates the built-in visual modes
- **THEN** it finds Classic, Monochrome, and Dark
- **AND** it does not find a generic Color alias or separate legacy black/white mode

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

### Requirement: Parent-Independent Button Treatment

Each built-in theme SHALL give a standard button the same recognizable state treatment in an ordinary window as in a dialog, while blending shadow cells against the actual containing surface.

#### Scenario: Classic button in blue window
- **WHEN** a standard button is rendered in a primary Classic window
- **THEN** its normal, default, focused, pressed, disabled, and hotkey treatment matches the established Classic dialog button treatment
- **AND** its raised shadow blends into the blue window background rather than introducing dialog-background cells

#### Scenario: Dark button in ordinary window
- **WHEN** a standard button is rendered in an ordinary Dark window
- **THEN** its face remains distinguishable from the window body
- **AND** its complete shadow is visible when retained layout determines its size

#### Scenario: Monochrome button across shell types
- **WHEN** a standard button is rendered in a Monochrome window or dialog
- **THEN** both shell types retain the same one-row structural button language

### Requirement: Visible Monochrome Button Mnemonics

The built-in Monochrome theme SHALL keep enabled button mnemonic characters visible in desktop, window, and dialog control contexts.

#### Scenario: Normal button in a Monochrome window
- **WHEN** a mnemonic-bearing standard button is rendered normally in an ordinary Monochrome window
- **THEN** the mnemonic character has a bright foreground on the black button background
- **AND** the character remains readable

#### Scenario: Focused button in a Monochrome window
- **WHEN** a mnemonic-bearing standard button has focus in an ordinary Monochrome window
- **THEN** the focused body and mnemonic cell remain mutually distinguishable
- **AND** the mnemonic character is not lost against its background

#### Scenario: Focus leaves a Monochrome button
- **WHEN** focus moves from one Monochrome button to another control during cached partial rendering
- **THEN** the previously focused button restores its normal in-band brackets
- **AND** no stale focus or default markers remain visible

#### Scenario: Monochrome state markers fit authored bounds
- **WHEN** a Monochrome button is focused or acts as the effective default
- **THEN** its focus or default markers replace the normal left and right brackets
- **AND** no persistent marker cell is drawn outside the button's authored width

#### Scenario: Runtime theme switch preserves button layout
- **WHEN** a retained responsive interface switches among Classic, Monochrome, and Dark themes
- **THEN** bounds-free standard buttons retain the same allocated height
- **AND** stretched siblings do not gain or lose rows solely because button chrome changed
- **AND** explicitly authored button heights remain authoritative
