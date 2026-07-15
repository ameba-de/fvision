## Why

Rust applications currently parse, validate, and normalize every `.fvui` document at runtime even when the UI source is fixed at build time. FVision should let Cargo translate external portable `.fvui` files into Rust during compilation, so syntax and semantic errors fail the build and production startup does not recompile static UI source.

## What Changes

- Add an optional `fvision-build` build dependency that compiles one or more external `.fvui` entry files and their imports into generated Rust under Cargo's output directory.
- Add `fvision::include_fvui!()` to include the generated modules in an application crate.
- Generate a deterministic module per entry file with preparation and mounting APIs that feed the existing retained `.fvui` lowerer without reparsing source at runtime.
- Report `.fvui` diagnostics against original source files during `cargo build`, track every resolved import with Cargo rebuild directives, and reject output/runtime version mismatches.
- Keep `push_fvui_text`, `push_fvui_file`, and the canonical runtime compilation path available; generated and runtime-loaded documents must have equivalent normalized and retained behavior.
- Support build-time custom control schemas while retaining runtime factory injection for their native widgets.
- Explicitly defer inline procedural-macro syntax, generated property/action-specific component wrappers, `.fvui` grammar changes, application ownership redesign, compiler/runtime crate splitting, and generators for non-Rust ports.

## Capabilities

### New Capabilities
- `rust-fvui-build`: Cargo build integration, generated Rust modules, inclusion API, diagnostics/import tracking, custom-control configuration, compatibility checks, and runtime parity.

### Modified Capabilities
- `fvui-language`: Rust ahead-of-time generation becomes a supported consumer of the canonical normalized `.fvui` model while the portable grammar remains unchanged.

## Impact

- Adds a workspace build-helper crate/package and a small generated-code support surface to `fvision`.
- Extends the normalized-to-retained boundary so generated Rust can construct a validated document without invoking the lexer, parser, resolver, or semantic analyzer at application startup.
- Adds Cargo build-script diagnostics and dependency tracking for entry files and transitive imports.
- Adds generated-code fixtures and parity tests alongside the existing shared `.fvui` conformance corpus.
- Does not remove or change the existing runtime-loaded `.fvui` APIs.
