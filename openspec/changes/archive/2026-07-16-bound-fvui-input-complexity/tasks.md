## 1. Portable Limit Contract

- [x] 1.1 Add public Rust constants for syntax nesting 128, expanded control depth 32, component expansion depth 16, import depth 256, and total source count 4,096.
- [x] 1.2 Document inclusive counting, root/source inclusion, offending spans, and stable diagnostic categories.
- [x] 1.3 Add conformance or focused boundary cases for just-below, at, and above every portable maximum.

## 2. Parser Bounded Failure

- [x] 2.1 Preflight brace, bracket, and parenthesis nesting before recursive parsing.
- [x] 2.2 Guard recursive expression and type forms so unary/type-wrapper chains cannot bypass the syntax limit.
- [x] 2.3 Return one `syntax-nesting-limit` diagnostic without constructing an over-deep document.

## 3. Import Graph Bounded Failure

- [x] 3.1 Reject an import edge that would exceed 256 active sources with `import-depth-limit`.
- [x] 3.2 Reject a new logical source beyond 4,096 total sources with `source-count-limit`.
- [x] 3.3 Preserve cycle, duplicate, missing-import, and deterministic source-order behavior below the limits.
- [x] 3.4 Suppress repeated limit diagnostics while continuing independent import analysis safely.

## 4. Expanded UI Bounded Failure

- [x] 4.1 Validate expanded retained structural depth before lowering and report `control-depth-limit`.
- [x] 4.2 Validate active component instance depth and report `component-expansion-limit`.
- [x] 4.3 Account for projected `@children`, conditionals, and nested control templates with deterministic primary spans.
- [x] 4.4 Ensure retained preparation constructs no widget tree after any structural-limit diagnostic.

## 5. Recursive Graph Hardening

- [x] 5.1 Make component-cycle validation safe for declaration graphs beyond the component expansion limit.
- [x] 5.2 Make property-dependency cycle validation iterative or otherwise independent of host stack depth.
- [x] 5.3 Keep normalized output and ordinary accepted documents behaviorally unchanged.

## 6. Runtime And Build Regression Coverage

- [x] 6.1 Add retained preparation tests for accepted depth 32 and rejected depth 33 without panic/abort.
- [x] 6.2 Add component-chain tests for accepted depth 16 and rejected depth 17.
- [x] 6.3 Add compiler tests for import depth 256/257 and source count 4,096/4,097.
- [x] 6.4 Add build-helper coverage proving excessive input reports diagnostics and publishes no partial generated output.
- [x] 6.5 Re-run disposable release probes above the former abort depths and record bounded outcomes.

## 7. Validation And Context

- [x] 7.1 Run focused parser, compiler, semantic, retained, build-helper, generated-fixture, and conformance tests.
- [x] 7.2 Run workspace formatting, all-target/all-feature tests, optimized library tests, strict Clippy, warning-denied rustdoc, generated-example execution, and `git diff --check`.
- [x] 7.3 Run strict validation for the active change and all canonical OpenSpec specifications.
- [x] 7.4 Update `PORT_CONTEXT.md` with the portable limits, diagnostics, validation results, and next audit findings.
