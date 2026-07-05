## Context

The declarative layer already exposes schema-time state and action metadata,
and it can build retained widgets from builders, macros, and text DSL input.
Application integration is still split: modal declarative forms return a
semantic result, while modeless declarative UI inserted through `push_ui` is
handled through ordinary retained-widget commands and ad hoc widget lookup.

The next DSL step needs a middle layer: a mounted UI handle that records which
retained widgets and commands came from which semantic declarative fields and
actions, without changing the existing retained runtime model.

## Goals / Non-Goals

**Goals:**

- Add an additive tracked mounting API for declarative UI.
- Resolve commands emitted by tracked declarative actions back to stable action
  keys and metadata.
- Read current values from tracked declarative fields into a `FormState`-style
  state object on demand.
- Keep existing `push_ui` and modal form behavior compatible.
- Keep the design portable for future Python, MISRA-C++, and Ada ports.

**Non-Goals:**

- No automatic live reconciliation, virtual DOM, or two-way binding.
- No removal or renaming of existing application helpers.
- No macro-system redesign.
- No palette, platform, terminal, or widget visual changes.

## Decisions

- Introduce an owned mounted handle, tentatively `MountedUi`, returned by a new
  tracked push path such as `Application::push_tracked_ui(...)`.

  Alternative considered: make `push_ui` return a handle. This would be
  cleaner long-term but breaking for current callers, so the first API is
  additive.

- Represent runtime bindings with owned metadata separate from schema-time
  borrowed descriptors. Suggested public types:
  - `MountedUiAction`: action key, emitted `CommandId`, label, role, and
    optional context/path.
  - `MountedUiField`: field key, widget id, field kind, label, and optional
    context/path.
  - `MountedUi`: collections of actions and fields plus convenience lookup
    helpers.

  Alternative considered: expose internal builder/lowering structs directly.
  That would leak implementation details and make future ports harder to keep
  aligned.

- Add a tracked lowering result, tentatively `UiBuildResult`, containing the
  built `Vec<WidgetNode>` plus collected runtime bindings. Existing untracked
  lowering remains available and can delegate internally to the shared path
  while discarding bindings.

- Use an explicit action command policy during lowering.
  - Existing modal declarative forms keep classic `CM_OK` / `CM_CANCEL`
    behavior for default and cancel roles.
  - Tracked modeless builds assign distinct semantic commands to keyed actions
    unless an explicit command was supplied.
  - Explicit commands are preserved and recorded.
  - Conflicting mappings where two semantic actions would share one command
    with different identities are validation/build errors.

  Alternative considered: always preserve default/cancel as `CM_OK` and
  `CM_CANCEL`. That makes modeless tracked UIs ambiguous because many mounted
  forms could emit the same command for different semantic actions.

- Provide command lookup and state readback as explicit operations on the
  mounted handle:
  - `action_for_command(CommandId) -> Option<&MountedUiAction>`
  - `read_state(...) -> FormState` for best-effort extraction from currently
    mounted widgets
  - a checked variant or validation step for callers that want missing/invalid
    fields reported as errors

  Alternative considered: automatic callbacks or observer-style data binding.
  That belongs to a future reconciliation/binding proposal, not this step.

- Reuse the same source forms as `push_ui`: direct `UiSpec`, document/component
  sources, parsed text, and file-backed UI. Tracked mounting should not create a
  second source-resolution model.

## Risks / Trade-offs

- [Risk] Command generation can collide with application-defined commands. ->
  Mitigate by deriving generated semantic commands from the existing stable
  widget-id/command allocation strategy and validating conflicts.
- [Risk] A mounted handle can outlive the widgets it describes. -> Mitigate by
  defining the handle as a snapshot; readback from missing widgets either omits
  fields or reports them in checked mode.
- [Risk] Modal and modeless action policies can surprise users. -> Mitigate by
  documenting that modal form result helpers preserve classic `OK`/`Cancel`,
  while tracked modeless UI prefers semantic action commands.
- [Risk] State extraction could duplicate form-result logic. -> Mitigate by
  reusing or extracting existing field value extraction helpers.

## Migration Plan

- Add new public types and tracked application methods without changing
  existing method signatures.
- Internally share source resolution and lowering where possible.
- Update examples to show tracked mounting as the preferred modeless
  declarative integration path.
- Rollback is straightforward: existing untracked and modal APIs remain
  independent compatibility paths.

## Open Questions

- Final public type names should be settled during implementation. `MountedUi`
  is preferred over `UiHandle` because it describes the snapshot nature of the
  returned value.
- The checked state-readback error type should align with existing
  declarative/form validation errors if that can be done without coupling too
  much internal detail into the public API.
