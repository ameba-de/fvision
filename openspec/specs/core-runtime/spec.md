# Core Runtime Specification

## Purpose

This capability defines the retained UI runtime: geometry, cells, surfaces,
focus, events, commands, and application shell behavior independent of a
particular terminal or language implementation.

## Requirements

### Requirement: Retained Widget Tree

The runtime SHALL manage a retained tree of widgets with stable identities,
local bounds, parent-child containment, focus routing, event routing, and
z-ordered drawing.

#### Scenario: Child widget coordinates
- **WHEN** a widget is inserted into a parent
- **THEN** its bounds are interpreted relative to the parent content coordinate system
- **AND** rendering and hit testing account for parent clipping and absolute root position

#### Scenario: Stable identity
- **WHEN** a widget is addressed by command routing, focus, declarative binding, or runtime lookup
- **THEN** the address remains stable across unrelated rendering passes

### Requirement: Application Shell

The runtime SHALL model the classic text UI shell as first-class concepts:
desktop, menu bar, status line, windows, dialogs, modal execution, and modeless
top-level views.

#### Scenario: Modeless dialog closes
- **WHEN** a modeless dialog or window is closed
- **THEN** the root removes that view
- **AND** the application continues running unless the closed view explicitly emitted an application-exit command

### Requirement: Command Routing

The runtime SHALL support command events, command availability, broadcasts, and
command surfaces for menus, status lines, buttons, dialogs, editors, and command
palette generation.

#### Scenario: Disabled command
- **WHEN** a command is disabled in the current focus or root context
- **THEN** menu and status surfaces render it disabled
- **AND** activating its hotkey or clicking its surface does not dispatch the command

### Requirement: Focus And Text Caret

The runtime SHALL distinguish focus from text-entry caret ownership.

#### Scenario: Non-text widget has focus
- **WHEN** focus is on a button, menu, window frame, dialog, list, or other non-editor control
- **THEN** the backend text cursor is hidden

#### Scenario: Text editor has focus
- **WHEN** focus is on an editor-like control that accepts keyboard text input
- **THEN** the runtime exports a caret cell position to the backend
- **AND** the backend may show the host text cursor at that position

### Requirement: Modal And Modeless Execution

The runtime SHALL support modal dialogs that return an action result and
modeless windows/dialogs that remain in the root until closed.

#### Scenario: Modal dialog returns
- **WHEN** a modal dialog accepts or cancels
- **THEN** the modal loop returns the selected result
- **AND** focus and rendering state are restored consistently
