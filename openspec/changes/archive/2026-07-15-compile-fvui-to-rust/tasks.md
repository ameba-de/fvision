## 1. Workspace And Runtime Boundary

- [x] 1.1 Convert the repository manifest into a workspace that retains the root `fvision` package and adds a non-cyclic `fvision-build` member with matching package metadata and strict lint configuration.
- [x] 1.2 Add a doc-hidden versioned generated-code support namespace and compile-time compatibility marker to `fvision` without exposing normalized implementation details as a stable public API.
- [x] 1.3 Add a compiled-document request/preparation boundary that accepts an already validated `NormalizedDocument`, initial properties, models, and factories and converges on the existing atomic retained lowerer.
- [x] 1.4 Add `fvision::include_fvui!()` with clear failure behavior when no build-generated aggregate path was supplied.

## 2. Deterministic Rust Generation

- [x] 2.1 Implement a deterministic, safely escaped Rust emitter for every `NormalizedDocument` type, identity, span, value, expression operation, binding, handler, component, control, conditional, layout, and model-related variant.
- [x] 2.2 Generate one entry module with `prepare`, `prepare_with`, `mount`, and `mount_with` operations around the versioned support boundary and existing `PreparedFvui`/`MountedFvui` types.
- [x] 2.3 Implement deterministic file-stem-to-module-name conversion, Rust keyword/leading-digit handling, explicit valid module overrides, and collision diagnostics that identify both entries.
- [x] 2.4 Add focused emitter tests for strings and Unicode, all normalized variants, deterministic output, invalid identifiers, and generated support-version references.

## 3. Cargo Build Helper

- [x] 3.1 Implement `fvision-build` convenience and configuration-driven multi-entry APIs using paths rooted at `CARGO_MANIFEST_DIR`, the canonical filesystem resolver, standard schemas, and optional custom schemas.
- [x] 3.2 Format canonical diagnostics with original file/line/column/category and related spans, return build failure for any entry error, and never emit a partial aggregate.
- [x] 3.3 Emit Cargo rebuild directives for entry files, successfully resolved transitive imports, safely resolvable missing import paths, and relevant configuration environment variables.
- [x] 3.4 Write generated output atomically beneath `OUT_DIR`, publish its path for `include_fvui!()`, and ensure repeated identical compilation produces identical Rust.
- [x] 3.5 Preserve custom-control validation at build time and runtime native-factory injection through generated configured preparation/mounting.

## 4. End-To-End Parity

- [x] 4.1 Add an integration fixture crate with `build.rs`, external `.fvui` entries, transitive imports, multiple generated modules, and actual `include_fvui!()` compilation and mounting.
- [x] 4.2 Compare generated reconstruction with runtime compilation for representative shared conformance entries, including exact normalized identities, spans, bindings, handlers, dependencies, and layout metadata.
- [x] 4.3 Replay equivalent property, model, action, local-assignment, conditional, layout, richer-event, unhandled-command, and custom-control transitions through generated and runtime-loaded mounts and compare retained state and memory rendering.
- [x] 4.4 Test build failures for invalid source, missing imports, module collisions, absent custom schemas, absent runtime factories, incompatible generated support versions, and stale-output prevention.
- [x] 4.5 Verify Cargo tracking covers entry changes, transitive import changes, and a previously missing import being created.

## 5. Examples, Documentation, And Quality

- [x] 5.1 Add a concise build-generated `.fvui` example while retaining runtime text/file examples, and document Cargo setup, multi-entry/module naming, configuration, diagnostics, and the deliberate absence of generated typed component wrappers.
- [x] 5.2 Update the language contract's deferred list, relevant public API documentation, shared fixture notes where needed, and `PORT_CONTEXT.md` with the final AOT/runtime boundary and remaining follow-ups.
- [x] 5.3 Run formatting, debug all-target/all-feature tests, optimized library tests, strict Clippy, rustdoc warnings, diff checks, generated fixture builds, coverage review of changed modules, and strict OpenSpec validation.
