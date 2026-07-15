## Context

The canonical `.fvui` frontend currently lives in `fvision::declarative::fvui`: source resolution, parsing, semantic analysis, normalization, retained lowering, and mounted state are already separate stages. Runtime helpers compile source into a `NormalizedDocument`, lower that document into `PreparedFvui`, and mount it atomically into `Application::root`.

Static application UI therefore already has a suitable compiler boundary; it merely runs too late. This change moves source-facing work into Cargo's host-side build process and emits Rust that reconstructs the validated normalized document. The generated document then enters the existing retained lowerer, preserving one binding/action/layout implementation rather than creating an AOT-only widget runtime.

The repository is currently one `fvision` package rather than a workspace. The smallest useful packaging change is a sibling `fvision-build` workspace package that depends on the existing public portable frontend. Splitting lexer, semantic analysis, normalized types, and retained runtime into several crates is deliberately postponed.

## Goals / Non-Goals

**Goals:**

- Compile external `.fvui` entry files and imports during `build.rs`.
- Emit deterministic Rust that constructs `NormalizedDocument` directly and never embeds source for runtime reparsing.
- Include all generated entries through one stable macro and expose simple per-entry `prepare`, `prepare_with`, `mount`, and `mount_with` operations around existing retained types.
- Preserve runtime loading and prove generated/runtime semantic and behavioral parity.
- Produce useful Cargo diagnostics, correct transitive rebuild tracking, atomic generated output, and explicit generated/runtime compatibility checks.
- Support the existing portable custom-control schema and native-factory boundary.

**Non-Goals:**

- No `.fvui` grammar, component visibility, export, property, action, or layout changes.
- No inline `fvui! { ... }` procedural macro.
- No generated property-specific setters, getters, action callback methods, or Slint-style component object model.
- No redesign of `Application`, `MountedFvui`, event routing, or mount ownership.
- No removal of runtime text/file compilation and no requirement to Cargo-feature-gate it.
- No parser/runtime crate extraction or code generation for Python, MISRA-C++, or Ada.
- No optimization-specific static borrowed IR; this change first establishes correct AOT behavior and measures generated size/startup separately.

## Decisions

### 1. Use a build helper plus an inclusion macro

`fvision-build` will expose a simple `compile(path)` convenience and a configuration-driven multi-entry operation. Paths are resolved from `CARGO_MANIFEST_DIR`; generated output is written beneath `OUT_DIR`. The helper sets one Cargo environment variable naming the aggregate generated Rust file. `fvision::include_fvui!()` expands to an `include!` of that path.

This keeps build-system I/O in `build.rs`, avoids procedural-macro file-tracking pitfalls, and permits several entry files to share one generated include. Calling separate independent compile operations in one build script is not the primary API because each could overwrite or supersede the aggregate output; multi-entry compilation is explicit.

Alternatives considered:

- An inline procedural macro would be convenient for small snippets but does not satisfy the external portable-file goal and adds a proc-macro package.
- `include_str!` followed by runtime compilation would detect file changes but would not move parsing or validation to build time.
- Asking users to include an `OUT_DIR` path manually would expose unstable generated filenames and duplicate boilerplate.

### 2. Generate normalized-document constructors, not source strings or direct widget code

The generator will emit Rust expressions for every normalized type, component, property, action, control, binding, handler, conditional, layout constraint, model reference, operation, identity, and span. Generated entry modules call a versioned support function that accepts the resulting `NormalizedDocument` plus mount configuration and invokes the existing retained lowerer.

This is genuine source-to-Rust translation: the target application performs ordinary Rust construction and retained lowering, with no lexer, parser, resolver, or semantic analyzer on that path. It also avoids duplicating widget lowering, dependency transactions, event dispatch, and model behavior in the code generator.

Alternatives considered:

- Serializing the normalized model into bytes would require a stable decoder/format and still perform runtime decoding.
- Generating direct widget constructors would duplicate retained lowering and make bindings, conditionals, component instances, custom controls, and future language evolution substantially riskier.
- A new borrowed static IR could reduce allocations but would duplicate the normalized type system before measurements justify it.

### 3. Generate one module per entry file without changing `.fvui`

The default module name is a deterministic valid snake-case Rust identifier derived from the entry file stem. Rust keywords and leading digits are escaped predictably. Configuration can provide an explicit module name. Duplicate final names are a build error naming both entries.

Each module represents the entry document's existing `ui` root and exposes:

- `prepare()` for default initial state and built-in factories;
- `prepare_with(request)` for initial properties, models, and custom factories;
- `mount(&mut Application)` as the default convenience;
- `mount_with(&mut Application, request)` for configured mounting.

Both mounting operations return the existing `MountedFvui`. Host-facing property and action access therefore remains exactly the current semantic-path/name API for this change.

Alternatives considered:

- Adding `export component` would change the portable language for a Rust packaging concern.
- Generating a new component ownership model would broaden this work into application lifecycle and dispatch redesign.

### 4. Keep the build package thin and reuse the current frontend

The repository becomes a workspace containing the root `fvision` package and `fvision-build`. The build package depends on the matching `fvision` package and calls a documented code-generation entry point over the existing frontend/normalized types. The root package does not depend on `fvision-build`, so runtime-only users add no build dependency.

The generated Rust references a doc-hidden, versioned support namespace such as `fvision::__private::fvui_codegen_v1`. A future incompatible generated representation introduces a new namespace rather than silently changing the old one. The build helper and runtime package versions are expected to match; a missing versioned namespace yields a compile-time compatibility error.

Alternatives considered:

- Extracting a dedicated compiler/core crate would reduce host build weight but is a broad file/module ownership refactor unrelated to proving this feature.
- Publishing normalized internals as a permanent stable Rust API would constrain implementation evolution unnecessarily; generated code uses the explicitly unstable versioned boundary.

### 5. Track imports and diagnostics from the actual compilation

The build helper reads the entry, uses the filesystem resolver rooted at the manifest directory, and records every source loaded into the frontend `SourceTable`. It emits Cargo `rerun-if-changed` directives for entries, successfully loaded imports, and unresolved requested import paths when those paths are safely resolvable. It emits any relevant `rerun-if-env-changed` directives used by configuration.

Diagnostics are formatted from the canonical category/span data and source line tables as `path:line:column`, including related spans. Generation writes to a temporary file and replaces the final aggregate only after every entry validates and code generation succeeds. On failure, `build.rs` returns an error so stale output cannot produce a successful build.

### 6. Separate portable custom schemas from runtime native factories

Build configuration starts with `ControlRegistry::standard()` and may add `ControlSchema` values before analysis. Generated Rust records the resolved custom control names and normalized properties but does not embed native closures or factories. `prepare_with`/`mount_with` accepts the existing `ControlFactoryRegistry`; absence or incompatibility remains an atomic retained-lowering error.

This preserves the language-neutral schema contract and avoids attempting to execute target runtime factory code in the host build process.

### 7. Treat parity as the acceptance criterion

Tests will compile representative conformance entries both at runtime and through generated Rust, then compare normalized documents exactly. End-to-end generated fixtures will replay properties, models, actions, local assignments, conditional/layout updates, and custom controls against the memory backend and compare observable state/rendering with runtime-loaded equivalents.

An integration fixture crate with its own `build.rs` will verify Cargo-facing usage, `include_fvui!()`, multiple entry modules, diagnostics, transitive rebuild declarations, and actual compilation of emitted Rust. Generator output must be deterministic and pass formatting/diff checks, but byte-for-byte generated source is not itself a public compatibility promise.

## Risks / Trade-offs

- **[Host build compiles much of `fvision`]** → Keep `fvision-build` thin, measure build cost, and leave compiler/core extraction as an evidence-driven follow-up.
- **[Generated constructor code is large]** → Generate compact deterministic expressions, inspect representative output size, and avoid a second static IR until measurements show a problem.
- **[Private generated ABI drifts]** → Use a versioned support namespace and compile fixture tests that pair build/runtime packages exactly.
- **[Cargo misses a newly created import]** → Emit tracking for safely resolved requested paths even when reading them fails, and test the missing-then-created case.
- **[Stale generated output hides an error]** → Fail the build on diagnostics and replace output atomically only after all entries succeed.
- **[Generated and runtime behavior diverge]** → Both paths converge before retained lowering, and exact normalized plus behavioral parity tests are mandatory.
- **[Module-name derivation surprises users]** → Document deterministic normalization, permit explicit valid overrides, and reject collisions rather than silently renaming.

## Migration Plan

1. Add workspace metadata and `fvision-build` without changing existing runtime APIs.
2. Add generated-code support and parity tests to `fvision`.
3. Add one build-generated example/fixture while retaining existing runtime examples.
4. Document opt-in Cargo setup and generated module naming.
5. If the build path regresses, applications can remove the build dependency/include macro and continue using `push_fvui_text` or `push_fvui_file` unchanged.

## Open Questions

No blocking design questions remain. Typed component wrappers, an inline procedural macro, target-binary compiler feature gating, and compiler crate extraction are intentional candidates for later changes after this build path has measured usage and performance data.
