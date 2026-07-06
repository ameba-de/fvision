## Why

Tracked declarative mounting can already resolve modeless declarative commands
and read field state, but application code still has to manually combine those
two operations. A first-class modeless action result gives users the same kind
of ergonomic semantic boundary that modal declarative forms already have.

## What Changes

- Add an additive mounted action-result API that resolves a command emitted by a
  tracked mounted UI and captures the current mounted form state in one step.
- Expose semantic action metadata and the current `FormState` through a stable
  result object suitable for normal application command loops.
- Provide best-effort and checked variants mirroring the existing mounted state
  readback behavior.
- Keep existing tracked mounting, untracked `push_ui`, and modal declarative
  form APIs source-compatible and behavior-compatible.

Non-goals:

- No live reconciliation, virtual DOM, automatic callbacks, or two-way binding.
- No command-loop redesign.
- No parser, macro, widget visual, palette, platform, or terminal-driver
  redesign.

## Capabilities

### New Capabilities

- None.

### Modified Capabilities

- `declarative-ui`: Adds modeless mounted action results that combine semantic
  command resolution with explicit mounted state readback.

## Impact

- Affects declarative mounted runtime metadata and public exports.
- Adds additive convenience APIs on the mounted UI handle.
- Requires tests for action-result creation, unknown-command behavior,
  best-effort versus checked state capture, and `FormData` usage examples.
