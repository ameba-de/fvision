## Why

Modal dialogs currently consume every unhandled key before application menu and status-line shortcuts can run. Blocking menus and background-window commands is correct modal behavior, but it also prevents applications from defining an explicit emergency or lifecycle shortcut such as `Alt+Q` that must interrupt the modal and reach the application command handler.

## What Changes

- Add explicit shortcut metadata that distinguishes ordinary shortcuts from application shortcuts allowed to interrupt an active modal flow.
- Resolve enabled modal-interrupt shortcuts before transient popup and modal-subtree routing, while leaving top-level menu mnemonics and ordinary shortcuts blocked.
- Define deterministic precedence for modal-interrupt shortcuts, modal-local hotkeys, and normal menu/status/window routing.
- Preserve and bubble an interrupting command through generic and typed modal helpers after restoring modal focus and retained-tree state.
- Update the example application so its quit action uses the standard shortcut mechanism and correctly handles a command returned through the character-selection flow.
- Add coverage for disabled shortcuts, conflicts, menu blocking, result propagation, and the standard modal helper families.
- Keep in-place execution of arbitrary application callbacks during a modal, opening global menus behind a modal, and redesigning the portable `.fvui` action language out of scope.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `input-model`: Define modal shortcut classification and precedence independently of terminal/backend key decoding.
- `core-runtime`: Define modal interruption, command propagation, state restoration, and continued blocking of ordinary application surfaces.
- `public-api`: Expose an additive, portable way to register a shortcut as modal-interrupting without hardcoding command identifiers.

## Impact

The change affects command/action metadata, application shortcut registration, root event routing, modal execution helpers and typed result handling, tests, and the `hello_window` example. It adds no platform-specific backend behavior or external dependency and is intended to map directly to equivalent APIs in future Python, MISRA-C++, and Ada implementations.
