## Why

Reusable declarative components already support typed properties and expansion, but mounted fields and actions are exposed through flat semantic keys. Reusing the same component more than once can therefore make state reads and action handling ambiguous, which blocks components from becoming a practical Slint-like building block.

## What Changes

- Add an optional semantic key/scope to component instances.
- Use the component instance key to scope mounted field and action keys produced by that instance.
- Keep unkeyed component instances compatible with the current flat-key behavior.
- Preserve existing component property defaults and assignments as local component state during expansion.
- Define diagnostics for empty/invalid/duplicate component instance scopes where they would make the mounted UI ambiguous.
- Non-goal: this change does not add full expression binding, callbacks, live reactive updates, or property interpolation into arbitrary text.

## Capabilities

### New Capabilities

- None.

### Modified Capabilities

- `declarative-ui`: Component instances gain optional semantic binding scopes for mounted fields and actions.

## Impact

- Declarative component instance builders and text DSL parsing.
- Component validation and expansion.
- Mounted UI field/action metadata, state extraction, and action result lookup.
- Tests for repeated component instances and compatibility with existing unkeyed instances.
