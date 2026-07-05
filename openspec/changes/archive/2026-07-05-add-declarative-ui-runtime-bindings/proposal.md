## Why

Declarative UI can already construct retained widgets and seed initial form
state, but modeless declarative UIs still leave application code with raw
commands and hand-written widget lookup. This blocks the next Slint-like step:
mounting a declarative UI and handling its semantic actions and field values
without falling back to manual IDs.

## What Changes

- Add an additive tracked mounting path for declarative UI that returns a
  runtime handle for the mounted widget tree.
- Record semantic action bindings so a command emitted by a mounted declarative
  UI can be resolved back to an action key, label, role, and context.
- Record semantic field bindings so current values can be read back from the
  mounted UI into a declarative state object.
- Keep existing untracked `push_ui` and modal form APIs source-compatible and
  behavior-compatible.
- Preserve classic modal `OK`/`Cancel` command behavior for modal declarative
  forms while allowing tracked modeless declarative actions to use distinct
  semantic commands.

Non-goals:

- No live tree reconciliation or automatic two-way binding.
- No procedural macro redesign.
- No platform, palette, terminal-driver, or widget visual redesign.
- No removal or breaking replacement of existing declarative application APIs.

## Capabilities

### New Capabilities

- None.

### Modified Capabilities

- `declarative-ui`: Adds tracked runtime bindings for mounted declarative UI
  actions and fields.

## Impact

- Affects declarative lowering/build code, declarative state/action metadata,
  and application-level declarative push helpers.
- Adds public runtime binding types and additive application APIs.
- Requires tests for command-to-action resolution, field state readback, modal
  compatibility, and duplicate/ambiguous action binding validation.
