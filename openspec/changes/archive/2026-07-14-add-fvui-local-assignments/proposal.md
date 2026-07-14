## Why

Portable `.fvui` components currently require a host action for every state
change, even for purely local behavior such as advancing a wizard page,
toggling details, incrementing a counter, or clearing an input. A narrowly
typed local assignment handler closes that usability gap without turning the
portable UI language into a general scripting language.

## What Changes

- Allow one control or component event handler to contain either one existing
  typed action call or one assignment of a pure expression to `self.property`.
- Permit local writes to `private`, `out`, and `in-out` properties while
  continuing to reject writes to host-owned `in` properties.
- Type-check assignment expressions with the existing portable expression and
  property type system.
- Execute a local assignment through the retained dependency transaction so
  bindings, two-way controls, conditionals, and layout targets update without
  remounting the component.
- Distinguish unhandled commands, handled local mutations, and emitted typed
  host actions in mounted event dispatch.
- Add portable syntax, diagnostic, normalized-output, and runtime conformance
  fixtures for assignment behavior and failures.
- Explicitly defer statement blocks, multiple statements per handler,
  compound assignment, local variables, control/model-field assignment,
  arbitrary functions or scripting, and Rust compile-time `.fvui` generation.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `fvui-language`: Add the portable single-assignment event-handler syntax,
  target/type rules, diagnostics, normalization, and runtime semantics.
- `declarative-ui`: Allow dependency-directed retained local property mutation
  while keeping statement blocks and general imperative reconciliation outside
  the declarative runtime.

## Impact

The canonical parser, syntax tree, semantic analyzer, normalized model,
retained mounted dispatch, conformance corpus, language reference, examples,
and tests are affected. Mounted command/control-event dispatch APIs may change
to accept retained-root mutation context and return an explicit dispatch
outcome. No backend, platform driver, palette, widget rendering contract, or
external dependency changes are expected.
