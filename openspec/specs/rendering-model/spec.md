# Rendering Model Specification

## Purpose

This capability defines the text-cell rendering model, clipping, glyph width,
damage, cursor rendering, shadows, and backend output behavior.
## Requirements
### Requirement: Cell Surface Rendering

Widgets SHALL render into a two-dimensional cell surface containing a character,
style, and width/continuation semantics as needed.

#### Scenario: Overlapping views
- **WHEN** multiple windows or dialogs overlap
- **THEN** z-order and clipping determine which cells are visible in the final root surface

### Requirement: Incremental Output

Terminal output backends SHALL avoid full-screen clear-and-redraw passes during ordinary incremental rendering and SHALL provide a host-default resize-safe blanking path where supported so unstable host dimensions do not expose reflowed application content or override host background configuration.

#### Scenario: Mouse movement
- **WHEN** only the mouse pointer or a small hover state changes
- **THEN** the backend emits only the changed cells or regions where practical
- **AND** it avoids visible full-screen flicker

#### Scenario: Terminal resize
- **WHEN** the terminal or host surface size changes
- **THEN** a capable output backend immediately replaces the old application frame with its host-default blank frame
- **AND** configured terminal background colors or transparency remain visible during the blank interval where the host supports them
- **AND** the root delays retained relayout until the resize quiet period completes
- **AND** the backend then produces one complete frame for the final size
- **AND** the resulting visible frame is complete for both growing and shrinking dimensions

#### Scenario: Initial or explicitly invalidated frame
- **WHEN** no trustworthy preceding output frame exists
- **THEN** the backend may clear the output before completely repainting it

### Requirement: Text Cell Width

The runtime SHALL centralize terminal cell-width decisions for Unicode text,
emoji, box drawing, and fallback glyphs.

#### Scenario: Emoji rendered in a terminal
- **WHEN** a glyph or sequence is known to occupy more than one terminal cell in common terminals
- **THEN** rendering and cursor advancement account for the occupied cells consistently

### Requirement: Glyph Capability Fallback

The renderer SHALL select line drawing, arrows, close icons, checkerboard, and
other UI glyphs according to the active terminal family and capability profile.

#### Scenario: FreeBSD console glyph fallback
- **WHEN** the active host is the FreeBSD console
- **THEN** FreeBSD-console-specific fallback glyphs may be used
- **AND** terminal emulators on FreeBSD keep their normal glyph behavior

### Requirement: One-Code-Unit Host Glyph Fallback

The renderer SHALL use an explicit fallback policy when a host output API can
write only one code unit for a rendered cell and the cell symbol cannot be
represented directly.

#### Scenario: Representable single-code-unit symbol
- **WHEN** a cell symbol can be represented directly by the host's one-code-unit cell API
- **THEN** the renderer emits that symbol without replacement

#### Scenario: Unrepresentable cell symbol
- **WHEN** a cell symbol cannot be represented directly by the host's one-code-unit cell API
- **THEN** the renderer emits a defined visible fallback glyph
- **AND** it does not emit a truncated surrogate half or otherwise unrelated code unit
- **AND** it preserves the cell style attributes for the fallback cell

#### Scenario: Empty cell symbol
- **WHEN** a cell symbol is empty
- **THEN** the renderer emits a space for one-code-unit host output

### Requirement: Software Mouse Pointer

Console-style hosts SHALL be able to render a software mouse pointer as an
inverted or otherwise highlighted cell when the host does not provide a visible
pointer.

#### Scenario: Linux console mouse
- **WHEN** mouse input is available on a Linux console without a visible host pointer
- **THEN** FVision renders a usable software pointer over most UI cells
- **AND** restores the underlying cell when the pointer moves

### Requirement: Shadow And Drag Rendering

Windows, dialogs, buttons, and popups SHALL render shadows and drag frames
according to the active theme and widget state.

#### Scenario: Dragging a dialog in dark mode
- **WHEN** a dialog is dragged
- **THEN** the drag frame keeps the dialog's palette family
- **AND** it does not temporarily switch to an unrelated blue window frame

### Requirement: Syntax Overlay Rendering
Editor rendering SHALL apply syntax styling as a foreground/emphasis overlay
before applying selection styling and text cursor export.

#### Scenario: Syntax before selection
- **WHEN** a highlighted token intersects the active selection
- **THEN** selection styling takes final visual precedence
- **AND** the selection background remains visible

#### Scenario: Syntax outside selection
- **WHEN** a highlighted token is not selected
- **THEN** the token foreground and emphasis are resolved from syntax styling
- **AND** the editor background remains unchanged

### Requirement: Highlighting Respects Cell Width
Syntax highlighting SHALL respect the editor's existing character, grapheme,
and terminal cell-width behavior.

#### Scenario: Wide glyph token
- **WHEN** a highlighted token contains a glyph that occupies multiple terminal
  cells
- **THEN** the rendered cells follow the existing editor cell-width rules
- **AND** highlighting does not split continuation cells incorrectly

### Requirement: Highlight Rendering Is Incremental-Friendly
Syntax highlighting SHALL avoid forcing full-screen redraw behavior when only
editor token styling changes.

#### Scenario: Visible editor edit
- **WHEN** an edit changes highlighted spans inside a visible editor viewport
- **THEN** damage is limited to the affected editor region where practical
- **AND** unrelated windows, menus, and status surfaces do not require a full
  redraw

### Requirement: Empty-Axis Surface Iteration

Cell surfaces SHALL remain safe and dimensionally deterministic when either
axis is zero.

#### Scenario: Zero-width surface
- **WHEN** a surface has width zero and height `N`
- **THEN** its exact-size row iterator yields `N` empty rows
- **AND** cell reads and writes return no cell without panicking

#### Scenario: Zero-height surface
- **WHEN** a surface has height zero
- **THEN** its row iterator yields zero rows regardless of width
- **AND** clearing, cloning, equality, and row-oriented custom output inspection remain safe

#### Scenario: Non-empty surface
- **WHEN** both surface dimensions are non-zero
- **THEN** row count equals height and every row contains exactly width cells
- **AND** existing cell order is unchanged

### Requirement: Active ANSI16 Palette Coherence

A constrained-color renderer SHALL quantize RGB colors against the logical table associated with the active output policy and SHALL emit or store indexes interpreted coherently by the active physical palette. A fixed-palette host policy MAY remap logical table slots to curated existing host slots instead of installing that logical table.

#### Scenario: Custom table activated successfully
- **WHEN** a programmable console successfully activates a requested logical table
- **THEN** RGB foregrounds and backgrounds are quantized against that table
- **AND** emitted or native indexes identify the intended logical entries

#### Scenario: Custom table activation fails
- **WHEN** a requested table cannot be activated and no fixed-host adaptation applies
- **THEN** the renderer quantizes against the retained or restored host/default table
- **AND** it does not render indexes calculated for the inactive requested table

#### Scenario: Fixed host adapts logical slots
- **WHEN** a supported fixed-palette host activates a theme-specific constrained-color adapter
- **THEN** RGB foregrounds and backgrounds are first resolved against that theme's logical table
- **AND** the resulting logical slots are mapped to curated indexes interpreted by the unchanged physical host palette
- **AND** explicit native ANSI indexes remain explicit

#### Scenario: Output color policy changes
- **WHEN** the active physical table or fixed-host adaptation changes during runtime theme switching
- **THEN** retained output state is invalidated
- **AND** the next visible frame is repainted completely using indexes valid for the new output policy

#### Scenario: Fixed host leaves adapted theme
- **WHEN** a fixed-palette host switches away from a theme-specific adapter
- **THEN** the renderer resumes its ordinary host/default quantization policy
- **AND** no palette restoration sequence is required when the physical palette was never changed

### Requirement: Host-Independent Palette Metadata

Optional palette metadata carried with a retained frame SHALL remain a host-independent logical hint and SHALL NOT require every output driver to support palette programming.

#### Scenario: Custom output ignores palette hint
- **WHEN** a custom LCD, GUI, memory, embedded, or other output driver receives a frame carrying a logical table hint
- **THEN** it may ignore that hint without changing the frame's cells or failing rendering
- **AND** no built-in terminal API is required by that driver
