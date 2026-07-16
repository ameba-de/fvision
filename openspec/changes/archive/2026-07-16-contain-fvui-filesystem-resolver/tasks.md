## 1. Resolver Containment Regressions

- [x] 1.1 Add direct and nested filesystem import tests that preserve current relative resolution and missing-target behavior.
- [x] 1.2 Add Unix regressions for direct, intermediate-directory, and chained symlink escapes.
- [x] 1.3 Add regressions for an in-root symlink alias and a symlinked resolver root, including canonical logical identity.

## 2. Canonical Filesystem Resolution

- [x] 2.1 Retain lexical absolute/parent rejection before filesystem access.
- [x] 2.2 Canonicalize the configured root and existing import target during resolution.
- [x] 2.3 Reject canonical targets outside the canonical root with `PermissionDenied`.
- [x] 2.4 Read the canonical target and return its canonical root-relative logical source name.

## 3. Compiler And Portability Coverage

- [x] 3.1 Verify canonical aliases share source identity for duplicate and cycle handling.
- [x] 3.2 Document the portable containment and identity contract without prescribing Rust filesystem APIs.
- [x] 3.3 Keep missing, unreadable, and invalid lexical imports on their existing diagnostic paths.

## 4. Validation And Context

- [x] 4.1 Run focused resolver, compiler, retained loader, build-helper, and generated fixture tests.
- [x] 4.2 Run workspace formatting, all-target/all-feature tests, optimized library tests, strict Clippy, warning-denied rustdoc, generated-example execution, and `git diff --check`.
- [x] 4.3 Run strict validation for the active change and all canonical OpenSpec specifications.
- [x] 4.4 Update `PORT_CONTEXT.md` with the resolver policy, validation results, and next audit finding.
