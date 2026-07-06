## Context

`MountedUiActionResult` is the modeless counterpart to a modal declarative form
result: it carries the semantic action that happened and a captured
`FormState`. The current call site still has to write the last adapter step by
hand:

```rust
if result.is("save") {
    profile.update_from_form_state(result.state())?;
}
```

That is already explicit and correct, but it is verbose enough that examples and
future manual text will repeat it frequently. A tiny helper on the result object
can make the common path easier without changing ownership or behavior.

## Goals / Non-Goals

**Goals:**

- Add explicit adapter helpers from a mounted action result to `FormState` and
  `FormData`.
- Reuse the already captured result state.
- Preserve the application-owned action policy: callers still choose which
  action keys commit or ignore data.
- Keep the API small and portable to future language ports.

**Non-Goals:**

- No automatic role-based commit behavior.
- No widget reread, validation pass, or reconciliation during adapter calls.
- No callbacks, signal handlers, event binding, or action language.
- No changes to mounted action command resolution or state capture.

## Decisions

- Add helpers to `MountedUiActionResult`, tentatively:

  - `apply_to_state(&self, state: &mut FormState) -> bool`
  - `update_data<D: FormData>(&self, data: &mut D) -> Result<(), D::Error>`

  These mirror existing `FormValues::apply_to_state` and the `FormData`
  contract, but use the captured `FormState` as their source.

  Alternative considered: put the helper on `MountedUi`. That would require
  passing command/root/data together and would blur the separation between state
  capture and application policy. The result object is the right boundary: it
  represents a specific action plus a specific state snapshot.

- Do not add `apply_if_default`, `apply_if_accepted`, or cancel-specific helper
  names.

  Modal dialogs can treat `CM_OK` as accepted because the modal command policy
  is classic and closed. Modeless tracked actions intentionally use semantic
  commands, so the application should match action keys and decide what they
  mean.

- Keep adapter calls side-effect limited to the target data object.

  The helpers must not touch retained widgets, run state readback again, close
  views, dispatch commands, or rebuild declarative UI. If a caller wants checked
  field validation, it should create the action result through the existing
  checked action-result path before calling the adapter helper.

## Risks / Trade-offs

- [Risk] A helper named too generically could imply automatic save policy. ->
  Mitigation: use explicit adapter names and document that callers still branch
  on action keys.
- [Risk] Users may expect `update_data` to reread current widgets. ->
  Mitigation: specify that it only uses the captured state snapshot.
- [Risk] Another convenience method adds surface area. -> Mitigation: keep the
  API to the two low-level adapter operations users already write manually.

## Migration Plan

- Add methods without changing any existing public signatures.
- Update the mounted-action example/test to show explicit action-key matching
  followed by a data adapter call.
- Existing manual calls to `update_from_form_state(result.state())` continue to
  work.

Rollback is straightforward because the change is additive.

## Open Questions

- Final method names should be settled during implementation. `update_data` is
  concise, while `update_form_data` is more explicit; whichever is chosen should
  read naturally in examples.
