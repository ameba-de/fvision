## 1. Declarative Showcase Update

- [x] 1.1 Align the finite-choice control schema with its existing static string-array lowering contract and add a direct-control regression
- [x] 1.2 Replace the `Details` button and separate boolean toggle with a one-item `CheckGroup` whose retained selected mask controls the conditional summary
- [x] 1.3 Preserve the initially visible details state, `Alt+D` mnemonic, and responsive action-row behavior at the documented minimum size
- [x] 1.4 Route real CheckGroup toggles through private retained-state synchronization without adding a host action

## 2. Regression Coverage

- [x] 2.1 Update focused showcase tests to verify the initial checked state, checkbox-driven visibility changes, and absence of host-action dispatch
- [x] 2.2 Verify mnemonic uniqueness and minimum-size reachability in Classic, Monochrome, and Dark themes
- [x] 2.3 Route a keyboard toggle through the application and generated runtime, while retaining existing mouse-release command coverage

## 3. Verification And Record

- [x] 3.1 Run focused showcase tests, workspace formatting and tests, warning-denied clippy, `git diff --check`, and strict OpenSpec validation
- [x] 3.2 Record the completed checkbox behavior and verification result in `PORT_CONTEXT.md`
