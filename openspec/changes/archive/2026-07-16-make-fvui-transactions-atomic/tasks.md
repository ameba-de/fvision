## 1. Atomicity Regressions

- [x] 1.1 Add a host-setter regression proving that dependent evaluation failure preserves the initiating property, bound controls, focus, damage, and rendered output.
- [x] 1.2 Add a late-failure regression where an earlier valid dependent target would previously mutate before a later dependency fails.
- [x] 1.3 Add net-unchanged and evaluation-limit regressions that verify no retained update or invalidation is committed.

## 2. Sparse Transaction Preparation

- [x] 2.1 Add sparse staged property and binding-value overlays used by runtime expression evaluation.
- [x] 2.2 Build the complete dependency closure without mutating mounted instances, binding caches, models, or `Root`.
- [x] 2.3 Coalesce repeated property, binding, and target updates to their final values while preserving deterministic order.
- [x] 2.4 Compute final changed/unchanged reporting from committed state rather than transient staged values.

## 3. Prepared Retained Mutations

- [x] 3.1 Introduce typed prepared mutations for built-in control properties with read-only target/value validation.
- [x] 3.2 Prepare conditional, layout-child, and model-reference updates without changing focus, damage, layout, or target registration.
- [x] 3.3 Add infallible internal commit paths for validated mutations and apply mounted property/binding/model-target state only after all preparation succeeds.
- [x] 3.4 Verify successful transactions retain dependency-directed damage and do not clone or remount the complete retained tree.

## 4. Custom Control Contract

- [x] 4.1 Replace the fallible mutating custom-control update callback with read-only validation and infallible application phases.
- [x] 4.2 Migrate all in-tree custom factories, tests, examples, and public documentation to the new contract.
- [x] 4.3 Add custom-control rejection and successful-commit regressions proving the factory participates in the shared atomic transaction.

## 5. Entry-Point And Conformance Coverage

- [x] 5.1 Verify runtime host setters and generated typed setters share identical success and failure semantics.
- [x] 5.2 Add local-assignment and forwarded-assignment atomicity coverage.
- [x] 5.3 Add editable two-way control atomicity coverage, including invalid conversion and downstream failure.
- [x] 5.4 Extend portable conformance fixtures or focused runtime tests so future standalone ports can reproduce the all-or-nothing contract.

## 6. Validation And Context

- [x] 6.1 Run focused retained `.fvui`, generated fixture, custom-control, root/render, and `hello_window` tests.
- [x] 6.2 Run workspace formatting, debug/all-target tests, optimized library tests, strict Clippy, warning-denied rustdoc, generated-example execution, and `git diff --check`.
- [x] 6.3 Run strict validation for the active change and all canonical OpenSpec specifications.
- [x] 6.4 Update `PORT_CONTEXT.md` with the transaction architecture, breaking custom-factory migration, validation results, and next audit remediation finding.
