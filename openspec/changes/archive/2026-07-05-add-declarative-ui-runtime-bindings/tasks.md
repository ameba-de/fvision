## 1. Runtime Binding Model

- [x] 1.1 Add owned mounted metadata types for tracked declarative UIs, actions, and fields.
- [x] 1.2 Add lookup helpers for resolving a command to mounted semantic action metadata.
- [x] 1.3 Add public exports for the new additive runtime binding types through the existing declarative/application API path.

## 2. Tracked Lowering

- [x] 2.1 Add a tracked build result that contains built retained widgets plus collected runtime bindings.
- [x] 2.2 Collect field bindings while lowering keyed declarative form fields and semantic controls.
- [x] 2.3 Collect action bindings while lowering keyed declarative actions, including labels, roles, commands, and context.
- [x] 2.4 Keep existing untracked lowering behavior compatible by sharing the implementation path where practical and discarding bindings.

## 3. Action Command Policy

- [x] 3.1 Add an explicit lowering policy for classic modal commands versus tracked modeless semantic commands.
- [x] 3.2 Preserve existing modal declarative form default/cancel behavior and result reporting.
- [x] 3.3 Generate distinct semantic commands for keyed tracked modeless default/cancel actions without explicit commands.
- [x] 3.4 Validate conflicting tracked action command mappings and report build errors.

## 4. Application Integration

- [x] 4.1 Add an additive tracked application push API that accepts the same declarative source forms as `push_ui`.
- [x] 4.2 Reuse existing declarative source resolution and initial state binding in the tracked push path.
- [x] 4.3 Return a mounted UI handle after retained widgets are appended to the application root.

## 5. State Readback

- [x] 5.1 Extract or reuse existing field value extraction helpers for mounted declarative fields.
- [x] 5.2 Add best-effort readback from mounted fields into semantic declarative state.
- [x] 5.3 Add checked readback or validation that reports missing widgets, unreadable widgets, and invalid field values.
- [x] 5.4 Define predictable behavior when a mounted handle outlives closed or removed widgets.

## 6. Tests And Examples

- [x] 6.1 Add tests proving existing `push_ui` and modal declarative form flows remain compatible.
- [x] 6.2 Add tests for tracked push source parity and returned action/field bindings.
- [x] 6.3 Add tests for semantic command resolution, explicit command preservation, generated default/cancel commands, and duplicate command validation.
- [x] 6.4 Add tests for best-effort and checked state readback after field edits.
- [x] 6.5 Add or update an example to demonstrate modeless declarative UI with semantic action handling and state readback.

## 7. Validation

- [x] 7.1 Update `PORT_CONTEXT.md` with the tracked declarative runtime binding decision.
- [x] 7.2 Run formatting, tests, clippy, rustdoc, and OpenSpec validation.
