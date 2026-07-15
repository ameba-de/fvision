# rust-fvui-build Specification

## Purpose
TBD - created by archiving change compile-fvui-to-rust. Update Purpose after archive.
## Requirements
### Requirement: Cargo Build-Time Translation

The Rust implementation SHALL provide an optional build-helper API that reads one or more external `.fvui` entry files, resolves their imports, runs the canonical frontend, and emits Rust source representing the validated normalized documents into Cargo's output directory.

#### Scenario: Valid entry file
- **WHEN** a Cargo build script compiles a valid `.fvui` entry file
- **THEN** the build helper emits valid Rust for that document and returns success
- **AND** the generated application does not lex, parse, resolve, or semantically analyze that source at startup

#### Scenario: Multiple entry files
- **WHEN** a build script compiles multiple entry files with distinct generated module names
- **THEN** one aggregate generated Rust file exposes one deterministic module per entry

#### Scenario: Generated module collision
- **WHEN** two entry paths resolve to the same generated Rust module name
- **THEN** build-time translation fails with a diagnostic that identifies both entries unless the caller supplied distinct valid overrides

### Requirement: Generated Inclusion And Mounting

The `fvision` crate SHALL provide an inclusion macro for build-generated `.fvui` Rust, and every generated entry module SHALL expose preparation and mounting operations that use the existing retained `.fvui` runtime boundary.

#### Scenario: Include generated UI
- **WHEN** application source invokes `fvision::include_fvui!()` after its build script successfully compiles `.fvui` entries
- **THEN** the generated modules are available at that macro invocation without a handwritten path into `OUT_DIR`

#### Scenario: Default mount
- **WHEN** host code calls the generated entry module's default mounting operation
- **THEN** it installs the same menu, status line, widgets, command states, component state, bindings, models, and event mappings as runtime compilation of the same source
- **AND** it returns the existing mounted `.fvui` handle

#### Scenario: Configured mount
- **WHEN** host code supplies initial properties, observable models, or custom native factories through the generated entry's configured preparation or mounting operation
- **THEN** those values enter the same validation and atomic retained mounting path used by runtime-loaded documents

### Requirement: Build Diagnostics And Dependency Tracking

Build-time translation SHALL report canonical `.fvui` diagnostics against original source locations and SHALL tell Cargo to rebuild when an entry or any successfully resolved transitive import changes.

#### Scenario: Invalid source
- **WHEN** an entry or imported `.fvui` source has lexical, parse, resolution, schema, type, binding, or semantic errors
- **THEN** the build helper returns failure without replacing generated output with a partial document
- **AND** diagnostics identify the original file, line, column, stable category, and related locations where available

#### Scenario: Imported file changes
- **WHEN** a successfully resolved transitive import changes after a prior build
- **THEN** Cargo reruns the `.fvui` build translation even when the entry file itself is unchanged

#### Scenario: Missing import appears
- **WHEN** compilation fails because a referenced import is missing and that file is subsequently created
- **THEN** Cargo has enough dependency information to rerun the build translation

### Requirement: Generated Runtime Compatibility

Generated Rust SHALL reference an explicitly versioned private code-generation support boundary so incompatible `fvision-build` and `fvision` versions fail during compilation instead of producing undefined retained behavior.

#### Scenario: Compatible versions
- **WHEN** generated Rust and the linked `fvision` runtime implement the same code-generation support version
- **THEN** the generated module compiles and mounts normally

#### Scenario: Incompatible versions
- **WHEN** generated Rust references a code-generation support version absent from the linked runtime
- **THEN** Rust compilation fails with a compatibility-oriented error before the application can run

### Requirement: Runtime And Generated Parity

For the same entry source, resolver contents, portable control schemas, initial values, models, and native factories, build-generated and runtime-compiled paths SHALL produce equivalent normalized semantics and observable retained behavior.

#### Scenario: Normalized parity
- **WHEN** the shared conformance sources are compiled through both paths
- **THEN** generated document construction equals the canonical normalized document including declaration identities, bindings, handlers, layout metadata, dependencies, and source spans

#### Scenario: Retained transition parity
- **WHEN** equivalent generated and runtime-loaded mounts receive the same property writes, model changes, commands, richer control events, and local assignments
- **THEN** they produce the same rendered state, action values, mutation outcomes, focus eligibility, and dependency-directed updates

### Requirement: Build-Time Custom Control Schemas

Build configuration SHALL accept the same portable custom-control schemas used by runtime semantic validation, while generated mounting SHALL continue to receive native custom-control factories from the host.

#### Scenario: Registered custom control
- **WHEN** build configuration supplies a valid custom schema used by an entry and mounting supplies its native factory
- **THEN** build-time validation and generated retained construction succeed with the same schema contract

#### Scenario: Missing build schema
- **WHEN** an entry references a custom control whose schema is absent from build configuration
- **THEN** translation fails before Rust source is generated

#### Scenario: Missing runtime factory
- **WHEN** generated source was validated with a custom schema but mounting lacks the corresponding native factory
- **THEN** preparation fails atomically without partially changing the application tree

### Requirement: Runtime Loading Remains Available

Adding build-generated `.fvui` support SHALL NOT remove or reinterpret the existing runtime text, file, resolver, normalization, and mounting APIs.

#### Scenario: Runtime-only application
- **WHEN** an application chooses to load `.fvui` from a string or file at runtime and uses no build helper
- **THEN** its existing API and behavior remain available without generated modules

#### Scenario: Mixed application
- **WHEN** an application uses generated entries and also loads another `.fvui` document at runtime
- **THEN** both paths can coexist in the same process and use the same retained runtime contracts

