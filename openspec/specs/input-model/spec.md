# Input Model Specification

## Purpose

This capability defines normalized keyboard, mouse, hotkey, command, and
platform input behavior before events reach widgets.

## Requirements

### Requirement: Normalized Key Events

Backends SHALL normalize platform or terminal input into key events with a key
identity and modifier set.

#### Scenario: ASCII control byte
- **WHEN** a terminal sends a raw ASCII control byte such as `0x18`
- **THEN** it is normalized as the matching Ctrl-modified key event rather than a literal text character

#### Scenario: Esc-prefixed Alt mnemonic
- **WHEN** a terminal sends `Esc` immediately followed by a printable key
- **THEN** the input layer treats it as an Alt-modified key event for portable menu mnemonic handling

### Requirement: Hotkey Case Semantics

Marked hotkeys SHALL be matched case-insensitively and SHALL NOT require Shift
when the marked character is displayed as uppercase.

#### Scenario: Capitalized menu label
- **WHEN** a label is written as `~Q~uit`
- **THEN** `Alt+q` activates the hotkey
- **AND** `Alt+Shift+q` is not required

### Requirement: Menu Hotkey Precedence

Top-level menu Alt mnemonics SHALL take precedence over conflicting widget or
dialog hotkeys while the menu bar is active in the root application shell.

#### Scenario: File menu and file-open command conflict
- **WHEN** `Alt+f` is pressed and the File menu has `F` as its mnemonic
- **THEN** the File menu opens
- **AND** a separate file-open command is not triggered by the same key

### Requirement: Mouse Event Model

Backends SHALL normalize terminal, console, and host mouse input into one
runtime mouse model with absolute root coordinates, button state, wheel
movement, drag, and pointer capture.

#### Scenario: Captured drag
- **WHEN** a widget captures the pointer after a mouse-down event
- **THEN** subsequent drag and release events are routed to that widget until capture ends

### Requirement: User Pointer Versus Text Caret

The visual mouse pointer and the text caret SHALL be independent.

#### Scenario: Mouse moves over UI
- **WHEN** the mouse moves over a non-editor widget
- **THEN** the text caret does not follow the mouse
- **AND** the text caret remains hidden unless an editor-like control has focus

### Requirement: Platform Limitations Are Explicit

Known terminal or OS limitations SHALL be recorded as platform limitations and
not silently redefined as portable application behavior.

#### Scenario: macOS terminal swallows key
- **WHEN** macOS or a terminal emulator does not emit bytes for a modifier/function-key combination
- **THEN** FVision cannot synthesize that key event
- **AND** diagnostics or documentation should identify the host limitation when possible
