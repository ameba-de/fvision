# Core Runtime Specification

## Purpose

This capability defines the retained UI runtime: geometry, cells, surfaces,
focus, events, commands, and application shell behavior independent of a
particular terminal or language implementation.
## Requirements
### Requirement: Retained Widget Tree
The runtime SHALL manage a retained tree of widgets and layout containers with
stable identities, arranged local bounds, parent-child containment, focus
routing, event routing, and z-ordered drawing.

#### Scenario: Child widget coordinates
- **WHEN** a layout container arranges a child widget
- **THEN** the assigned bounds are interpreted relative to the parent content coordinate system
- **AND** rendering and hit testing account for parent clipping and absolute root position

#### Scenario: Stable identity
- **WHEN** a widget is addressed by command routing, focus, declarative binding, or runtime lookup
- **THEN** the address remains stable across unrelated rendering and layout passes

#### Scenario: Root resize
- **WHEN** the terminal changes the root's usable bounds
- **THEN** affected top-level layout subtrees are remeasured and arranged
- **AND** transient coordinate-dependent state is repaired consistently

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

### Requirement: Layout-Aware Runtime Mutation
Runtime mutations SHALL report or otherwise propagate whether they changed
layout constraints so that the retained root can schedule layout independently
from ordinary rendering damage.

#### Scenario: Child subtree changes
- **WHEN** a retained child is inserted, removed, replaced, or changes collapsed state
- **THEN** its containing layout is invalidated before the next render

#### Scenario: Render-only event
- **WHEN** an event changes only visual state
- **THEN** ordinary damage is sufficient and no layout pass is required

### Requirement: Resize Burst Scheduling
The runtime SHALL blank capable output targets while rapid host resize events are active, SHALL avoid retained relayout and content presentation during unstable dimensions, and SHALL present the final observed size after the burst becomes quiet.

#### Scenario: Short resize burst
- **WHEN** one or more resize events arrive on a host with timed polling and resize blanking support
- **THEN** the runtime blanks the visible output and keeps only the latest observed size
- **AND** it presents the final retained frame after 100 milliseconds without another resize event

#### Scenario: Continuous resize burst
- **WHEN** resize events continue before the 100 millisecond quiet period expires
- **THEN** the runtime keeps the output blank and resets the quiet deadline
- **AND** it does not relayout or present intermediate retained frames

#### Scenario: Non-resize event during a burst
- **WHEN** a keyboard, mouse, focus, close, or other non-resize event arrives while a resize is pending
- **THEN** the runtime applies the latest pending size before dispatching that event
- **AND** the non-resize event is neither discarded nor reordered past another non-resize event

#### Scenario: Host without complete resize suspension
- **WHEN** the input driver lacks reliable timed polling or the output driver cannot blank for resize
- **THEN** each resize event is applied immediately without waiting for a coalescing deadline

#### Scenario: Modal execution
- **WHEN** resize events occur while a modal application loop is active
- **THEN** the same resize scheduling and final-size guarantees apply as in the ordinary application loop

### Requirement: Empty Host Size Normalization

The application runtime SHALL retain its last usable non-empty viewport when a
host reports a size whose width or height is zero.

#### Scenario: Empty initial host probe
- **WHEN** output startup reports an empty-axis size
- **THEN** the application keeps its configured current bounds
- **AND** it does not relayout to invented or zero geometry

#### Scenario: Standalone empty resize
- **WHEN** an empty-axis resize event arrives outside a valid resize burst
- **THEN** root bounds and mouse state remain unchanged
- **AND** no empty frame is requested from the output host

#### Scenario: Empty observation during resize burst
- **WHEN** an empty-axis resize event follows a valid resize while the quiet period is active
- **THEN** it extends the quiet period as host activity
- **AND** it does not replace or blank the latest valid size
- **AND** the eventual retained frame uses the latest non-empty size

### Requirement: Modal Command Interruption

The runtime SHALL allow an explicitly modal-interrupting application shortcut to terminate the active modal flow and return its command without enabling ordinary application surfaces behind the modal.

#### Scenario: Interrupt active modal
- **WHEN** an enabled modal-interrupting shortcut is activated during modal execution
- **THEN** the modal loop terminates with the shortcut's command
- **AND** the modal child is removed before application command handling resumes
- **AND** pre-modal focus and rendering state are restored consistently

#### Scenario: Typed modal helper preserves command
- **WHEN** a modal-interrupting shortcut terminates a standard typed dialog helper
- **THEN** the helper result preserves the exact application command as a command or bubbled-command outcome
- **AND** it does not reinterpret the command as accept, cancel, or dismissal

#### Scenario: Layered convenience helper preserves command
- **WHEN** a convenience helper wraps another modal helper that returns an interrupting command
- **THEN** each helper layer forwards the same command unchanged

#### Scenario: Transactional modal interruption
- **WHEN** an interrupting command terminates a modal helper that has staged or previewed state
- **THEN** the helper restores the state required by its cancellation contract
- **AND** it returns the interrupting command for application handling

#### Scenario: Ordinary modal confinement remains
- **WHEN** a modal dialog is active and no enabled modal-interrupting shortcut matches
- **THEN** focus, pointer input, ordinary shortcuts, menus, ordinary status interaction, and window commands remain confined or blocked according to existing modal behavior
