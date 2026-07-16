## 1. Dependency-Ordered Defaults

- [x] 1.1 Derive one deterministic non-recursive default order per normalized component.
- [x] 1.2 Treat dependencies on non-defaulted properties as already initialized portable type values.
- [x] 1.3 Defensively reject an incomplete order as a recoverable normalized-document cycle error.

## 2. Exactly-Once Instance Initialization

- [x] 2.1 Cache component default orders in the shared retained lowerer.
- [x] 2.2 Replace repeated scans and full-map clones with one ordered evaluation and direct state insertion per default.
- [x] 2.3 Propagate default evaluation failures while preserving defaults-before-instance/host-override ordering.

## 3. Regression And Performance Evidence

- [x] 3.1 Add focused tests for constants, reverse-order chains, branching dependencies, non-default dependencies, cycles, evaluation failure, and overrides.
- [x] 3.2 Verify runtime-loaded and build-generated preparation parity.
- [x] 3.3 Repeat the audit's increasing-property release measurement and record the post-change scaling.

## 4. Validation And Context

- [x] 4.1 Run workspace formatting, debug/all-target tests, optimized library tests, strict Clippy, warning-denied rustdoc, generated-example execution, wasm custom-host gates, and `git diff --check`.
- [x] 4.2 Run strict validation for the active change and all canonical OpenSpec specifications.
- [x] 4.3 Update `PORT_CONTEXT.md`, archive the change, and commit it before exploring F-107.
