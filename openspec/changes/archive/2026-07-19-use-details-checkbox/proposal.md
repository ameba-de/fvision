## Why

The inspector's `Details` control toggles persistent visible state, but it is
currently rendered as a command button. A checkbox communicates both the
toggle action and the current state directly, making the showcase easier to
understand without explanation.

## What Changes

- Replace the inspector's `Details` button with a single-item checkbox labeled
  `Details`.
- Bind the checked state declaratively to the conditional details summary so
  the indicator and visible content cannot drift apart.
- Route real keyboard and mouse toggles through an internal retained-state
  synchronization command rather than requiring host code to pull the mask.
- Preserve keyboard and mouse operation, the existing mnemonic, responsive
  layout, and all three runtime themes.
- Update focused showcase tests and the engineering journal.
- Correct the standard finite-choice control schema so its existing static
  string-array lowering contract is accepted by semantic validation.
- Do not add a new widget type, public API, host action, or general checkbox
  redesign.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `evaluation-package`: The focused showcase uses a stateful checkbox for its
  optional details summary rather than presenting the toggle as a command.
- `fvui-language`: Standard finite-choice controls accept portable static
  string arrays for their option labels, matching their existing lowerer and
  form-shorthand behavior.

## Impact

The change affects the build-compiled showcase `.fvui` document, focused tests,
the standard FVUI control schema for finite option controls, retained CheckGroup
event synchronization, the relevant specifications, and `PORT_CONTEXT.md`. It
does not change runtime compatibility, dependencies, or Rust public APIs.
