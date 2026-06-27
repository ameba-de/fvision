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

Terminal output backends SHALL avoid full-screen clear-and-redraw passes after
the first frame or a size-changing event when incremental output is practical.

#### Scenario: Mouse movement
- **WHEN** only the mouse pointer or a small hover state changes
- **THEN** the backend emits only the changed cells or regions where practical
- **AND** it avoids visible full-screen flicker

#### Scenario: Terminal resize
- **WHEN** the terminal or host surface size changes
- **THEN** cached surfaces may be discarded
- **AND** the root and backend recompute bounds from the new size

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
