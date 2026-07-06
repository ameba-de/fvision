## Context

Tracked declarative mounting currently returns a `MountedUi` snapshot containing
semantic field and action bindings. A caller can resolve a command with
`action_for_command(...)` and separately read current field state with
`read_state(...)` or `read_state_checked(...)`.

That is functionally complete but slightly too low-level for ordinary modeless
application code: every command-loop handler has to remember the same
command-resolution plus state-readback pattern. Modal declarative forms already
return a semantic result object, so modeless tracked UI should gain a similar
small result boundary without changing the retained runtime.

## Goals / Non-Goals

**Goals:**

- Add a compact result object for modeless tracked declarative actions.
- Combine semantic action resolution and current mounted state capture in one
  explicit operation.
- Keep best-effort and checked readback behavior aligned with existing
  `MountedUi` state-readback methods.
- Make the modeless command-loop integration easy to explain in examples and
  future manual text.
- Keep the design portable for future Python, MISRA-C++, and Ada ports.

**Non-Goals:**

- No automatic live reconciliation or automatic two-way data binding.
- No callback registry or embedded scripting/action language.
- No changes to command dispatch, retained widget ownership, or modal dialog
  execution.
- No replacement or removal of the lower-level `MountedUi` lookup/readback
  methods.

## Decisions

- Introduce a public mounted action-result type, tentatively
  `MountedUiActionResult`.

  The result contains owned semantic action metadata and a `FormState` snapshot
  captured from the currently mounted fields. It should expose convenience
  accessors for the action key, label, role, command, context, and state.

  Alternative considered: return `(&MountedUiAction, FormState)`. That is
  smaller but less discoverable and gives future ports/manual examples a weaker
  concept to name.

- Put creation helpers on `MountedUi` rather than on `Application`.

  Proposed shape:

  - best-effort: command plus root returns `Option<MountedUiActionResult>`
  - checked: command plus root returns `Result<Option<MountedUiActionResult>,
    MountedUiError>`

  Unknown commands return `None`; they are not readback errors. Known mounted
  action commands capture state using the same best-effort or checked semantics
  as existing state readback.

  Alternative considered: add an `Application` command-dispatch wrapper. That
  would hide too much policy and risks entangling a data-level declarative
  helper with the retained event loop.

- Use `FormState` as the captured state type.

  `FormState` is already the explicit modeless declarative state boundary and
  the target for `FormData`. `FormValues` remains the modal-final-result shape.

  Alternative considered: reuse `FormDialogResult`. That would blur modal and
  modeless behavior, especially because tracked modeless default/cancel actions
  intentionally use semantic commands rather than classic `CM_OK`/`CM_CANCEL`.

- Keep result application explicit.

  A result may provide convenience helpers for inspecting or applying state, but
  no action role automatically commits or discards data. The application decides
  what `save`, `cancel`, `apply`, or any custom action means.

## Risks / Trade-offs

- [Risk] Users may expect default or cancel roles to automatically commit or
  close. -> Mitigation: expose role metadata, but keep action policy in
  application code and examples.
- [Risk] A mounted handle may outlive widgets it describes. -> Mitigation:
  reuse existing snapshot/readback semantics; checked results report missing
  fields and best-effort results include readable fields only.
- [Risk] Another convenience layer could hide retained-runtime concepts too
  much. -> Mitigation: keep this as a small `MountedUi` helper, not an
  application-session abstraction.

## Migration Plan

- Add the new result type and `MountedUi` helpers without changing existing
  signatures.
- Update minimal/modeless declarative examples to show the new command-loop
  pattern.
- Existing code using `action_for_command(...)` and `read_state(...)` continues
  to compile and behave as before.

Rollback is straightforward because the API is additive.

## Open Questions

- Final method names should be settled during implementation. Preferred names
  are close to `action_result_for_command(...)` and
  `action_result_for_command_checked(...)` because they describe the operation
  without implying automatic dispatch.
