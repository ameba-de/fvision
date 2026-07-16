## 1. Empty Surface Contract

- [x] 1.1 Replace zero-width `slice::chunks` use with a dedicated exact-size row iterator.
- [x] 1.2 Make `0xN` yield `N` empty rows and make `Nx0`/`0x0` yield zero rows.
- [x] 1.3 Add boundary coverage for row count, row width, `get`, `set`, `clear`, clone, and equality.

## 2. Host Size Normalization

- [x] 2.1 Keep the current application bounds when the initial output size has an empty axis.
- [x] 2.2 Ignore standalone empty resize events before output blanking, retained relayout, and mouse-position reset.
- [x] 2.3 During a timed resize burst, let empty observations extend the quiet period without replacing or blanking the latest valid size.

## 3. Host And Renderer Regression Coverage

- [x] 3.1 Add a row-oriented custom output regression for all empty-axis surface combinations.
- [x] 3.2 Add immediate and timed application resize regressions proving empty sizes never reach output presentation.
- [x] 3.3 Preserve non-empty surface iteration, resize coalescing, cursor, and renderer behavior.

## 4. Validation And Context

- [x] 4.1 Run focused core, application, backend, and custom-output tests.
- [x] 4.2 Run workspace formatting, debug/all-target tests, optimized library tests, strict Clippy, warning-denied rustdoc, generated-example execution, and `git diff --check`.
- [x] 4.3 Run strict validation for the active change and all canonical OpenSpec specifications.
- [x] 4.4 Update `PORT_CONTEXT.md`, archive the change, and commit it before starting F-105.
