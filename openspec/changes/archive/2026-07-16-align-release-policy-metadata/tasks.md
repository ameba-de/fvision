## 1. License Materials

- [x] 1.1 Add the canonical GNU GPL version 3 text as the repository license.
- [x] 1.2 Add the AMEBA Technologies GmbH & Co. KG copyright and separately negotiated commercial-license notice.

## 2. Cargo Metadata

- [x] 2.1 Set `GPL-3.0-only`, Rust 1.96, and the copyright author consistently for the `fvision` and `fvision-build` packages.
- [x] 2.2 Preserve `publish = false` and leave unavailable repository, homepage, documentation, and readme metadata unset.
- [x] 2.3 Add focused checks that inspect package metadata and license/notice files without requiring publication.

## 3. Policy And Validation

- [x] 3.1 Update `PORT_CONTEXT.md` with the final Rust/Python and MISRA-C++/Ada licensing split and deferred release metadata.
- [x] 3.2 Run package metadata checks, formatting, full debug and optimized tests, strict Clippy, warning-denied rustdoc, generated-example execution, warning-denied wasm custom-host gates, and `git diff --check`.
- [x] 3.3 Run strict active/all OpenSpec validation, archive the change, normalize canonical specs, and commit the complete remediation.
