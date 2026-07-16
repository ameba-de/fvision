## Why

The retained `.fvui` runtime currently writes component state and applies
dependent control updates while a reactive transaction is still being
evaluated. If a later expression or target rejects its value, the API returns an
error after part of the transaction has already committed, violating the
documented atomic property-update contract and leaving callers with ambiguous
state.

## What Changes

- Make every retained property transaction fully atomic across component
  properties, binding caches, retained controls, conditionals, layout metadata,
  model references, focus, damage, and target registration.
- Evaluate dependency closure against staged property state before changing the
  mounted runtime or retained widget tree.
- Validate and coalesce all dependent mutations into a commit plan, then apply
  that plan only after every fallible operation succeeds.
- Preserve unchanged-write reporting and dependency-directed narrow updates
  without cloning or remounting the complete UI.
- Apply the same transaction semantics to runtime host setters, generated Rust
  setters, local assignments, component forwarding assignments, and editable
  two-way controls.
- **BREAKING** Replace the custom-control update callback that may mutate and
  then fail with an explicit read-only validation phase followed by an
  infallible application phase.
- Add regressions proving that evaluation errors, conversion errors, rejected
  built-in targets, custom-control validation errors, and evaluation-limit
  errors leave all observable state unchanged.
- Keep property-default dependency evaluation and its separate quadratic
  preparation finding out of this change.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `declarative-ui`: strengthen retained property transactions from atomic
  initiating writes to atomic dependency-closure evaluation and commit,
  including custom controls and every supported transaction entry point.

## Impact

- Primarily affects `src/declarative/fvui/retained.rs`, retained mutation
  helpers in `Root`, custom-control factory APIs, `.fvui` conformance fixtures,
  generated-binding tests, and the `hello_window` custom-control example if it
  implements reactive updates.
- Generated Rust setter signatures remain unchanged; their failure semantics
  become genuinely atomic because they continue to call the shared retained
  runtime.
- No grammar, portable type, action, model, layout, terminal backend, palette,
  or rendering contract is redesigned.
- No new dependency or second runtime is introduced.
