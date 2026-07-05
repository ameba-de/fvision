## Why

The Rust crate is becoming the reference implementation for future Python,
MISRA-C++, and Ada ports, so hidden correctness, safety, portability, or
performance problems will become expensive if they are discovered later. A
deliberate expert-quality audit gives us a structured way to find dangerous
constructs, weak abstractions, and hot-path risks before more language ports and
larger demo applications depend on them.

## What Changes

- Run a deep quality audit across the current Rust implementation, focusing on
  correctness, unsafe/FFI boundaries, portability, rendering/event performance,
  API usability, complexity, and test quality.
- Produce a written audit report with ranked findings, file references, risk
  explanations, and recommended follow-up actions.
- Apply small, low-risk fixes discovered during the audit when they do not
  change public behavior or require broad redesign.
- Record larger or design-sensitive findings as explicit follow-up candidates
  rather than folding them into an unbounded cleanup.
- Tighten the `quality-portability` specification so future audit passes have a
  stable behavior/process contract.

Non-goals:

- This change is not a broad refactor bucket.
- This change does not redesign the widget runtime, backend model, declarative
  DSL, palette system, or platform drivers.
- This change does not require reaching perfect coverage or eliminating every
  clone/allocation; findings should be judged by user-visible risk,
  portability, maintainability, and hot-path cost.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `quality-portability`: add explicit requirements for deep quality audits,
  unsafe/FFI review, performance-risk review, portability review, and finding
  triage.

## Impact

- Affected code areas: potentially all of `src/`, especially `backend/`,
  `widgets/root.rs`, `widgets/widget_node.rs`, `widgets/editor.rs`,
  `app/mod.rs`, `core/theme.rs`, and declarative parser/runtime modules.
- Affected OpenSpec areas: `quality-portability`.
- Affected artifacts: a review report/checklist under the change directory,
  plus any small code/test fixes accepted during the audit.
- Dependencies: no new runtime dependencies are expected.
