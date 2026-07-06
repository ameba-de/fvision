## Why

Mounted declarative action results now provide semantic action metadata and a
captured `FormState`, but application code still has to call the lower-level
state adapter manually. Small explicit adapter helpers make modeless
declarative command loops easier to read without introducing callbacks or live
binding.

## What Changes

- Add explicit helpers on mounted action results for applying the captured state
  to another `FormState`.
- Add explicit helpers on mounted action results for updating application data
  through the existing `FormData` contract.
- Ensure adapter helpers use the already captured result state and do not
  reread widgets or trigger reconciliation.
- Preserve application-owned command policy: action roles such as default,
  cancel, or custom do not automatically commit or discard data.

Non-goals:

- No automatic action callbacks, signal system, or event binding language.
- No live reconciliation, observer model, or two-way binding.
- No change to command generation, mounted action resolution, or state readback
  semantics.
- No parser, macro, widget, palette, platform, or terminal-driver redesign.

## Capabilities

### New Capabilities

- None.

### Modified Capabilities

- `declarative-ui`: Adds explicit mounted action-result data adapter helpers
  for `FormState` and `FormData`.

## Impact

- Affects the declarative mounted action-result public API.
- Adds additive convenience methods and tests for explicit app-data updates.
- Does not affect retained widgets, command dispatch, rendering, input,
  terminal drivers, or existing declarative mounting behavior.
