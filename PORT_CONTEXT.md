# FVision Rust Port Context

This file is the compact project memory for the Rust port. It is meant to be
kept current so work can resume quickly after context compaction.

## Project Goal

Port Free Vision from the Free Pascal tree into Rust, with a clean and portable
text UI runtime and a higher-level declarative UI layer on top.

Current crate name:

- `fvision`

Source of truth for the original code:

- `/Users/flo/fvision/fpc-3.2.2/packages/fv/src`
- `/Users/flo/fvision/fpc-3.2.2/packages/rtl-console/src`
- `/Users/flo/fvision/fpc-3.2.2/packages/rtl-extra/src/inc/objects.pp`

Primary interest is `packages/fv`, but some console/runtime support comes from
`rtl-console` and a smaller amount of utility/runtime support comes from
`rtl-extra`.

## Important Decision

Pascal object streaming and stream-based UI serialization are out of scope for
Rust v1.

That means we do not try to port:

- `TStream` / object registration / `Load` / `Store` compatibility
- resource-file driven UI construction
- binary persistence of widget trees

Reason:

- It is not core to a TUI library.
- It complicates ownership and type design in Rust.
- A declarative Rust API is a better fit for view construction.

If persistence is ever needed later, it should be designed natively for Rust,
not copied from Pascal object streaming.

## What Free Vision Actually Contains

Free Vision is not just a widget set. It includes:

1. A retained UI tree and focus system
2. An event/message/command system
3. A text rendering model with clipping and z-order
4. An application shell with desktop, menu bar, status line, windows
5. A console backend abstraction implemented through FPC runtime units
6. A large set of standard controls and utility dialogs

The framework spine in Pascal is:

- `drivers.pas`: event types, keyboard/mouse/system event glue, draw buffer helpers
- `views.pas`: `TView`, `TGroup`, `TWindow`, scrolling, list viewing, core drawing
- `dialogs.pas`: input lines, buttons, clusters, list boxes, labels, dialog controls
- `menus.pas`: menus and status line
- `app.pas`: program/application lifecycle and event loop

Second wave units:

- `msgbox.pas`
- `validate.pas`
- `histlist.pas`
- `tabs.pas`
- `outline.pas`
- `statuses.pas`
- `gadgets.pas`

Later or optional:

- `stddlg.pas`
- `editors.pas`
- `resource.pas`
- `memory.pas`

## Rust Architecture Direction

Do not translate Pascal objects literally.

Instead, build three layers:

1. Core runtime
2. Backend interface
3. Declarative API on top

### 1. Core Runtime

The runtime should preserve the behavior that matters:

- retained tree of views/widgets
- focus management
- event dispatch
- commands and broadcasts
- geometry and clipping
- drawing into a cell buffer
- top-level concepts like desktop, dialog, window, menu, status line

Suggested Rust concepts:

- `Rect`, `Point`, `Size`
- `Cell`, `Style`, `Surface`, `Frame`
- `Event`, `CommandId`, `WidgetId`
- `Widget`, `Container`, `Window`, `Dialog`
- `App`, `Runtime`, `CommandSet`
- `FocusPolicy`, `LayoutNode`, `DrawCtx`, `EventCtx`

### 2. Backend Interface

The runtime still needs a clear backend boundary, but that boundary is
internal-only for now rather than a public trait promised to library users.

Suggested backend responsibilities:

- enter/leave raw mode
- query terminal size
- receive keyboard events
- receive mouse events
- receive resize/focus/close events
- set cursor shape/visibility/position
- flush cell buffer diffs to terminal
- optionally support alternate screen

Suggested internal abstraction:

- terminal backend boundary inside `backend`
- normalized backend event types
- backend capability descriptions as needed

Current first backend implementation:

- ANSI/VT terminal backend for Unix-like systems and modern Windows terminals

The original Pascal code has per-platform backends in FPC's `rtl-console`. The
Rust port should eventually do the same at the implementation level while
keeping a smaller unified internal model above it.

Current practical status:

- the backend remains internal-only
- the backend now has an internal `TerminalEvent` layer distinct from the
  widget/runtime `Event` type, so terminal-originated resize/focus/close
  signals have a clean place to live before the app decides how to route them
- the current Unix/VT prototype now decodes keyboard input plus common SGR
  mouse reporting sequences
- it now also decodes common VT function-key escape sequences and treats
  `Esc` + printable byte as an `Alt`-modified key event, which is necessary
  for menu mnemonics on terminals where `Alt+f` arrives as `Esc` then `f`
- terminal size is now queried through the backend itself rather than being
  left implicit in the app bounds
- Unix resize handling now uses `SIGWINCH` plus terminal-size re-querying,
  and the blocking stdin read path is resize-aware so a terminal resize can
  wake the loop immediately instead of waiting for another keypress
- the Unix resize wakeup path now uses a self-pipe behind the signal handler
  rather than relying only on interrupted reads; this is important for macOS
  and other Unix systems where blocking terminal reads may be transparently
  restarted across signals
- raw mode now enables VT any-event mouse tracking (`1003` + `1006`) while the
  interactive loop is active and disables it again on teardown; this was
  needed so menu hover can work without a mouse button being held down
- the widget runtime and backend now meet at the same internal `MouseEvent`
  model, so terminal click input reaches the retained tree without another
  runtime redesign
- this is still intentionally a Unix/VT prototype path, not a final
  cross-platform input solution

### 3. Declarative Layer

The Pascal API is imperative. The Rust API should not be.

Target direction:

- declarative widget tree
- typed properties
- message/callback/command wiring
- diff/reconcile against runtime tree
- separate app state from rendering description

This should feel closer to Slint or other retained declarative UI systems than
to manually allocating Turbo Vision objects.

Possible forms later:

- Rust macro DSL
- builder API
- simple markup or embedded DSL

For v1, a typed builder API is likely the simplest path.

## Repository Layout

Current preferred direction: one public library crate, plus examples.

Reason:

- the intended user experience is "depend on one crate"
- the architectural parts are tightly coupled
- splitting too early would create artificial API boundaries
- `fvr-widgets` without runtime/backend would not be a meaningful standalone dependency

So the default plan is:

```text
git.fvision_rust/
  PORT_CONTEXT.md
  Cargo.toml
  src/
    lib.rs
    app/
    backend/
    core/
    declarative/
    widgets/
  examples/
```

Module boundaries still matter, but they should be internal modules first,
not separate crates by default.

### Internal Module Responsibilities

`core`

- geometry
- styles
- cell buffer / surface model
- runtime event types
- widget tree core
- focus and command machinery

`backend`

- backend traits
- normalized backend event types
- backend capability model
- ANSI/VT backend implementation, at least initially

`widgets`

- windows
- frames
- labels
- buttons
- input lines
- menu bar
- status line
- list widgets
- scrollbars
- dialogs
- menus
- status line

Current implemented subset:

- `Root` with retained children, focus tracking, and pointer capture
- `Window` with Unicode frame drawing, title, basic shadow, and child routing
- `Dialog` as a distinct widget type rather than "just a window style"
- `Label`
- `Button` with keyboard activation, pointer press/release state, and
  dialog-oriented roles (`Normal`, `Default`, `Cancel`)
- `InputLine` with:
  - basic text entry
  - backspace/delete editing
  - cursor movement on `Left`/`Right`/`Home`/`End`
  - keyboard selection on `Shift+Left`/`Shift+Right`/`Shift+Home`/`Shift+End`
  - mouse click-to-place cursor positioning
  - mouse drag selection
  - selection-aware replacement and deletion
  - first validation hook via function pointer plus stored validation message
  - invalid-state rendering
- `StatusLine` as a real widget concept rather than a temporary root paint
  strip:
  - developer-defined status items
  - context-switched item sets by help-context range
  - hint provider callback keyed by current help context
  - click and keyboard activation for status items
  - generic feedback currently occupies the hint area rather than replacing
    the command items
- `MenuBar` as a real widget concept:
  - reserved top row in the root layout
  - popup-menu support for top-level submenu items
  - popup menus are now stored as a stack, not a single optional popup, so
    cascading submenu chains can be rendered and closed one level at a time
  - menu items now model separator rows, disabled state, explicit hotkeys, and
    help contexts
  - click activation plus popup dismissal on outside click
  - clicking a top-level submenu item is expected to open its popup on mouse
    down, matching the Pascal/FV interaction model
  - mouse events in the menu-bar row are now routed to the menu bar before an
    already-open popup sees them; this prevents the popup from closing itself
    on mouse-up before the top-level menu click is completed
  - keyboard navigation once active (`Left`/`Right`/`Home`/`End`, `Up`/`Down`,
    `Enter`, `Escape`)
  - `Right`/`Enter` on a submenu item now open a child popup to the side,
    creating a real cascading submenu chain
  - moving the mouse over a submenu item now also opens its child popup, and
    moving back onto a plain item collapses the deeper branch again
  - cascading popups are now positioned adjacent to their parent item without
    overlap, because free-hover menu tracking becomes unstable if a child
    popup can steal mouse-move events that still belong to the parent row
  - free-hover selection is now sticky: the active menu item only changes when
    the pointer lands on another real enabled item, not when it drifts into
    popup borders, disabled rows, separators, or other dead space
  - `F10` now activates the menu bar, while `Alt+<mnemonic>` opens the
    matching top-level menu directly
  - while menu mode is active, `Escape` and `F10` are reserved menu-control
    keys: `Escape` closes the active menu level and `F10` toggles menu mode
    off instead of being allowed to fall through to status-line or program
    handlers
  - visible `~` mnemonics are now rendered underlined so top-level hotkeys are
    discoverable in the UI
  - once the menu bar or popup menu is active, ordinary keyboard input is
    consumed by menu handling rather than being forwarded to the focused
    program widget; status-line shortcuts still get first crack because that
    matches FV's preprocess-style behavior
  - popup routing now allows outside clicks to continue to the underlying
    widget after dismissing the menu, which matches an important FV behavior
  - status-line shortcuts remain active while a popup is open
- windows and dialogs now paint their client area explicitly instead of
  leaving the interior as whatever background happened to already be present
- mouse/hit-testing work must continue to respect future terminal-resize
  handling, because Free Vision had to solve dynamic console sizes that DOS
  Turbo Vision did not face in the same way

`declarative`

- builder or DSL layer
- tree reconciliation
- state-to-widget description mapping

`app`

- top-level app runner
- desktop shell
- modal execution support
- command loop orchestration

Current implemented app-loop detail:

- `Application::run()` keeps the previous "run until explicit exit key" model
- `Application::run_until_command()` is now the first modal-style helper and
  returns when a widget emits a `CommandId`
- the app loop now asks the backend for the current terminal size when an
  interactive session starts and resizes the root accordingly
- backend resize events are now handled before widget dispatch, so terminal
  size changes update application/root bounds immediately rather than being
  forced through widget-level event routing
- the app loop now routes events before checking global exit keys, so dialogs
  can treat `Esc` as cancel instead of losing it to the application shell
- the app loop now also tracks whether the root consumed an event even when no
  command was emitted, so UI chrome like menus can use `Esc` for local close
  behavior without accidentally triggering the global application-exit rule
- the hello-window example now uses `Dialog` plus `run_until_command()` so
  keyboard activation and mouse activation have the same visible outcome

`examples`

- demos that mirror Pascal examples where useful

If later we discover a genuinely reusable subcomponent with a stable interface,
we can still split it out. But that should be driven by real usage, not done up
front.

## Current Runtime Milestones

What currently works in the Rust prototype:

- retained widget tree rendering into `Surface`
- clipping and parent-relative child coordinates
- explicit client-area fill for window/dialog interiors
- interactive Unix raw-mode loop
- modal-style `run_until_command()` loop for dialog-like examples
- keyboard decoding for common navigation keys
- SGR mouse decoding in the Unix/VT backend
- terminal resize is now a backend-driven runtime concern rather than only a
  future requirement:
  - `Application` and `Root` bounds update from backend-reported terminal size
  - transient coordinate-sensitive state such as open popups is cleared on
    resize because it is no longer trustworthy after the terminal geometry
    changes
  - top-level views now apply different resize policies by kind:
    - `Dialog` recentres itself within the usable desktop area between the
      menu bar and status line
    - ordinary `Window` instances keep their old size/position unless they
      would drift too far off-screen, in which case they are clamped just
      enough to keep some frame reachable
- focus traversal with `Tab`, `Shift-Tab`, arrows, `Home`, `End`
- hit-tested mouse-style routing inside the widget tree
- click-to-focus and click-to-activate button behavior
- pointer-capture-based cancellation when press and release happen on different
  widgets
- mouse events now have a geometry-aware dispatch path, because controls like
  `InputLine` must translate absolute terminal coordinates into local widget
  positions instead of guessing from focus alone
- pointer-captured mouse moves are now routed to the captured widget, which is
  what makes drag selection in `InputLine` work even though the runtime still
  stores mouse positions in root terminal coordinates
- dialog-specific default/cancel semantics:
  - `Enter` activates the focused button when focus is already on a button
  - otherwise `Enter` falls back to the dialog's default button
  - `Esc` returns the cancel command
  - dialogs omit zoom/grow affordances that ordinary windows still expose
- dialog acceptance now follows Pascal/FV shape more closely:
  - non-cancel completion is gated by child validation
  - cancel bypasses validation
  - failed validation returns focus to the first invalid child instead of
    emitting the completion command
  - failed validation also emits generic application feedback rather than
    relying only on widget-local styling
- root layout now reserves the last row for an optional status line; child
  widgets render and hit-test only in the remaining content area
- root layout now also reserves the first row for an optional menu bar; child
  widgets render and hit-test only between the menu bar and status line
- event routing now distinguishes between:
  - ignored events, which may continue to root/container navigation
  - handled events with no command
  - handled events that emit a command
- this was needed to make focused controls like `InputLine` own arrow/home/end
  keys without fighting the root-level focus traversal fallback
- the Unix/VT backend now decodes common shifted cursor-key CSI sequences so
  keyboard selection works interactively, not only in unit tests
- the first validation API uses function pointers rather than closures with
  captured state so the widget layer can stay cloneable and simple while the
  runtime architecture is still settling
- feedback messages carry an optional source widget id, which lets the root
  clear stale feedback only when the same control becomes valid again
- help context is now an explicit concept in the widget layer, because Free
  Vision uses it to switch status-line definitions and derive hints from the
  current focused/top view
- current help-context precedence is now:
  - open popup-menu item, if a popup menu is active
  - active menu-bar item, if the menu bar is active
  - otherwise the focused widget's help context, with container fallback
- feedback is still broader than the status line: the current renderer shows
  it in the status line's hint area, but the same root-level feedback state
  should later be able to drive other app chrome such as menu/status styling
  in a more Free Vision-like way
- the menu model now follows Pascal/FV more closely:
  - popup separators are real rows and are skipped by keyboard traversal
  - disabled items can still be shown but do not execute
  - popup up/down navigation now also skips disabled items; this is based on
    observed behavior in a real FV application on FreeBSD and intentionally
    overrides an earlier source-reading assumption
  - nested submenu popups now close one level at a time on `Escape` and on
    `Left`, leaving ancestor menu levels active
  - free-hover submenu tracking is intentionally kept as a modern deviation
    from FV's more drag-oriented menu tracking, but it has to remain
    geometry-stable: parent-row hover must keep working even while a child
    popup is open, and dead-space motion must not reset selection to some
    default item
  - top-level menus can also be disabled; current menu-bar activation avoids
    landing on a disabled top-level item when using `F10` or left/right
    keyboard traversal
  - explicit menu hotkeys are matched recursively across menu items
  - `~` markers in menu text are now treated as mnemonics for display and
    matching

Important limitation:

- only the common VT SGR mouse path is implemented so far
- the Unix/VT input path now reads stdin bytes directly and keeps its own
  pending-byte buffer, avoiding Rust stdio buffering conflicts while parsing
  escape sequences
- escape-prefixed keys are now matched by known-sequence prefixes in the same
  general spirit as the Pascal Unix keyboard layer, instead of relying only on
  ad-hoc timing heuristics
- release events are currently normalized conservatively for the existing
  button model rather than preserving every backend-specific detail
- Windows-specific console input remains future work
- dialogs are still an early approximation of Free Vision behavior: they have
  the key semantic split from windows now, but not yet the fuller validation,
  broadcast, and control interaction model from Pascal

## Pascal to Rust Mapping

This is the current mapping plan:

### Core Pascal Units

`fvcommon.pas`

- small utility types and error constants
- most of this should be folded into `core`

`fvconsts.pas`

- commands, help contexts, constants
- likely split between `core` and `widgets`

`drivers.pas`

- split across `core` and `backend`
- keep event model and draw-buffer helpers
- do not keep Pascal platform conditionals

`views.pas`

- main source for runtime design
- maps mostly to `core`, plus some widget impls in `widgets`

`menus.pas`

- maps to `widgets`

`dialogs.pas`

- maps to `widgets`

`app.pas`

- maps to `app`

### Backend/Support Sources

`rtl-console/video.*`

- informs backend rendering and terminal capability handling

`rtl-console/keyboard.*`

- informs backend keyboard normalization only

`rtl-console/mouse.*`

- informs backend mouse normalization only

`rtl-extra/objects.pp`

- do not port wholesale
- only extract useful concepts:
  - `Rect`
  - `Point`
  - maybe simple collections as idiomatic Rust replacements

## First Version Scope

Rust v1 should target a useful but small subset:

1. App shell
2. Window/dialog support
3. Label/static text
4. Button
5. Input line
6. List box
7. Scroll bars
8. Menu bar + popup menus
9. Status line
10. Message boxes

This is enough to prove:

- event loop
- focus traversal
- command dispatch
- clipping and redraw
- modal dialogs
- a usable declarative layer

## Explicit Non-Goals for V1

- Pascal stream persistence
- exact object model compatibility
- exact binary compatibility with Free Vision
- full editor port
- file dialogs and directory browser
- all platform-specific legacy console behavior
- old DOS/OS2/Amiga-specific backend tricks

## Rendering Model Notes

Free Vision draws into a text-mode cell model, not directly to the terminal.
Rust should preserve that design.

Preferred internal model:

- `Cell { grapheme, style }`
- `Surface` or `CellBuffer`
- dirty-region or diff-based flushing

Important behavior to preserve:

- clipping by parent/overlap
- z-order among siblings/windows
- draw order independent from event propagation where needed
- cursor visibility and position as part of frame state

The original code uses palette offsets and color lookup. Rust should convert
that into a clearer style system:

- logical roles
- theme palette
- resolved cell styles at draw time

## Event Model Notes

Free Vision combines:

- key events
- mouse events
- command events
- broadcast/system events

Rust should normalize this into enums rather than packed records.

Suggested shape:

```rust
enum Event {
    Key(KeyEvent),
    Mouse(MouseEvent),
    Command(CommandId),
    Broadcast(Broadcast),
    System(SystemEvent),
}
```

Commands remain important because they are central to FV's architecture and map
well to menus, buttons, shortcuts, and dialog actions.

## Declarative Design Notes

The declarative layer should describe UI, not own low-level terminal logic.

Desired model:

- app state is plain Rust data
- UI description is generated from state
- runtime reconciles tree updates
- events produce commands/actions back into app state

We should preserve FV strengths while modernizing ergonomics:

- modal dialogs are fine
- command IDs are fine
- widgets should have stable identities
- raw pointer linking is not fine
- constructing linked lists of menu items manually is not fine

## Recommended Implementation Order

1. Create workspace and core crates
2. Implement geometry, style, cell buffer, event enums
3. Define backend traits
4. Implement ANSI backend
5. Implement widget runtime and focus traversal
6. Implement shell widgets: frame, window, dialog, desktop
7. Implement controls: label, button, input line, list box, scrollbars
8. Implement menus and status line
9. Add simple declarative builder layer
10. Recreate a minimal test/demo app

## Current Working Assumptions

- We are designing a new Rust library inspired by FV, not making a strict
  source-compatible clone.
- Portability matters, but we can begin with a modern ANSI terminal backend
  instead of reproducing every legacy console backend immediately.
- The declarative API is a primary goal, not an afterthought.
- Backward-compatible Pascal stream/resource support is intentionally deferred.

Additional defaults agreed after the initial analysis:

- one single public crate
- internal modules instead of early crate splitting
- backend abstraction remains internal for now
- built-in ANSI/VT backend is the first backend target
- UTF-8 text is supported from the start
- synchronous runtime first

## Code Commenting Style

Maintainability for human developers is a first-class requirement. This codebase
is not meant to become "AI-write-only".

Working rule for comments:

- add comments and doc comments where they explain purpose, constraints,
  architectural role, or non-obvious intent
- do not add comments that merely restate the code

Good comment examples:

- why a type exists in the architecture
- why a boundary is internal rather than public
- why a value uses one coordinate model or storage strategy
- what future responsibility a placeholder module is intended to grow into

Bad comment examples:

- paraphrasing syntax line by line
- comments like "increment x" above `x += 1`

Short version:

- comment what this is used for
- comment why it is designed this way
- avoid commenting obvious mechanics

## Current Scaffold Status

The repository now contains an initial single-crate scaffold:

```text
git.fvision_rust/
  Cargo.toml
  PORT_CONTEXT.md
  src/
    lib.rs
    app/
      mod.rs
    backend/
      mod.rs
    core/
      cell.rs
      event.rs
      geometry.rs
      mod.rs
      style.rs
    declarative/
      mod.rs
    widgets/
      mod.rs
  examples/
    .gitkeep
```

What exists already:

- `Cargo.toml` with crate name `fvision`
- internal `backend` module with a placeholder ANSI backend seam
- public `core`, `app`, `widgets`, and `declarative` modules
- foundational core types:
  - `Point`, `Size`, `Rect`
  - `Color`, `Style`
  - `CommandId`
  - `Event`, `KeyEvent`, `MouseEvent`
  - `Cell`, `Surface`
- minimal placeholder high-level types:
  - `Application`
  - `Label`
  - `Button`
  - `Window`
  - declarative `Node`

The scaffold has now moved one step beyond placeholders:

- `widgets` contains a first retained tree:
  - `WidgetId`
  - `WidgetNode`
  - `Root`
  - recursive `Window` / `Label` drawing
- `widgets` now also contains a first focus and event-routing layer:
  - `Button` is the first focusable widget
  - `Root` tracks the focused widget id
  - `Tab` / `BackTab` move focus in tree order
  - arrow keys now also move focus for interactive testing
  - `Home` / `End` jump to first/last focusable widget
  - `Enter` on a focused button emits a `CommandId`
- `app` and `backend` now contain the first real terminal presentation path:
  - `Application` owns a `Root`
  - `Application::render_once()` renders the retained tree once
  - internal `AnsiBackend` flushes a `Surface` to stdout with ANSI/VT escapes
  - `Application::run()` provides a tiny blocking interactive loop
  - current exit keys are `Esc`, `q`, and `Q`
- `core::Surface` now supports:
  - clipped cell writes
  - simple text writes
  - row iteration for backend flushing
- coordinate translation is exercised explicitly:
  - widget bounds are local to parents
  - window children are positioned relative to the inner content area
- there are unit tests for:
  - drawing a window with a child label
  - clipping child text to window/root bounds
  - focus traversal
  - button command emission
  - focused rendering state
  - ANSI backend output basics
  - basic single-byte input decoding
  - application exit conditions
  - shadow drawing outside window bounds
  - common escape-sequence decoding

This scaffold is intentionally small. It establishes naming, module boundaries,
and core data types without prematurely freezing the runtime design.

Important temporary compromise:

- frame rendering has now moved past ASCII placeholders and uses Unicode
  box-drawing characters
- the frame model is now closer to Turbo Vision semantics:
  - title centered in the top border
  - controls embedded in the border
  - active/inactive frame styling
  - resize marker in the lower border
- this is still not a final reproduction of Pascal Free Vision rendering
- further refinement should continue by comparing against `views.pas`,
  especially `TFrame.Draw` and related frame character logic

Important backend caveat:

- the current ANSI backend is a first Unix/VT-style proving backend
- it is not assumed to be the final renderer for every platform
- Pascal Free Vision clearly separates platform-specific video backends, and the
  Rust port should preserve that flexibility
- Windows may eventually need a different backend strategy than Unix terminals,
  even if modern VT-capable consoles allow some overlap
- the current interactive raw-mode path uses `stty` as a pragmatic
  dependency-free prototype on unix-like systems
- that is good enough for trying out the runtime, but should likely be
  replaced later with a more direct platform-native terminal control path
- current escape-sequence decoding now handles several common ANSI keys:
  - arrows
  - `Home` / `End`
  - `PageUp` / `PageDown`
  - `Insert` / `Delete`
  - `Shift-Tab`
- this is still only a first slice of terminal input handling, not a complete
  keyboard compatibility layer

Important shadow note:

- Free Vision shadows are not part of the window interior; they alter cells
  outside the active window bounds
- the Rust port now preserves that architectural idea
- current shadow rendering is still simple, but the rendering model is prepared
  for later refinement instead of assuming shadows can be bolted on as an
  afterthought

## Next Suggested Step

Build on the current single-crate scaffold by defining the first real runtime
layer:

- `Rect`
- `Point`
- `Cell`
- `Style`
- `Event`
- `CommandId`
- internal backend integration
- first widget/runtime boundary

Concretely, the next implementation step should be:

1. improve input decoding beyond single-byte keys
2. add richer event routing beyond focused key delivery
3. keep refining frame/border rendering against the Pascal source
4. decide when to split Unix and Windows backend implementations internally

That will turn the current analysis into a concrete, reviewable code structure.
