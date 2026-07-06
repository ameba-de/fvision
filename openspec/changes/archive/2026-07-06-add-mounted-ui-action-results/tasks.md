## 1. Public Result Model

- [x] 1.1 Add an owned mounted action-result type containing mounted action metadata and a captured `FormState`.
- [x] 1.2 Add accessors for action key, label, command, role, context, and captured state.
- [x] 1.3 Export the new type through the existing declarative/prelude public API path.

## 2. MountedUi Helpers

- [x] 2.1 Add a best-effort helper that maps an owned command to an optional mounted action result.
- [x] 2.2 Add a checked helper that reports existing mounted readback errors for known mounted action commands.
- [x] 2.3 Ensure unknown commands return no result without attempting state readback.
- [x] 2.4 Keep existing `MountedUi` action lookup and state readback APIs unchanged.

## 3. Tests And Examples

- [x] 3.1 Add unit tests for successful action-result creation and included metadata.
- [x] 3.2 Add unit tests for unknown-command, best-effort missing-field, and checked missing-field behavior.
- [x] 3.3 Add a `FormData`-style test or example showing explicit application data update from a mounted action result.
- [x] 3.4 Update the minimal/modeless declarative example to show the new command-loop integration pattern.

## 4. Validation

- [x] 4.1 Run formatting and the relevant declarative/app tests.
- [x] 4.2 Run the full test suite, clippy, rustdoc warnings, and OpenSpec validation.
- [x] 4.3 Update `PORT_CONTEXT.md` with the mounted action-result decision.
