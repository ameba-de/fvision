## MODIFIED Requirements

### Requirement: Generated Inclusion And Mounting

The `fvision` crate SHALL provide an inclusion macro for build-generated `.fvui` Rust, and every generated entry module SHALL expose typed preparation and mounting operations plus explicitly named raw operations that use the existing retained `.fvui` runtime boundary.

#### Scenario: Include generated UI
- **WHEN** application source invokes `fvision::include_fvui!()` after its build script successfully compiles `.fvui` entries
- **THEN** the generated modules and their typed entry/type definitions are available at that macro invocation without a handwritten path into `OUT_DIR`

#### Scenario: Default typed mount
- **WHEN** host code calls the generated entry module's default mounting operation
- **THEN** it installs the same menu, status line, widgets, command states, component state, bindings, models, and event mappings as runtime compilation of the same source
- **AND** it returns the generated typed entry handle owning the existing mounted `.fvui` state

#### Scenario: Configured typed mount
- **WHEN** host code supplies typed root property values or observable models through the generated entry builder and supplies optional custom native factories
- **THEN** those values enter the same validation and atomic retained mounting path used by runtime-loaded documents

#### Scenario: Raw preparation and mounting
- **WHEN** host code selects an explicitly named raw generated preparation or mounting operation
- **THEN** it receives the existing `PreparedFvui` or `MountedFvui` handle and may configure it through `CompiledFvuiRequest`

## ADDED Requirements

### Requirement: Root-Scoped Generated Initialization
Build-generated typed initialization SHALL address host-writable properties by stable direct-root instance path and property identity rather than applying one unqualified name to every matching root component.

#### Scenario: Same property name on two roots
- **WHEN** two root components both declare a writable property named `title` and the generated builder initializes `main.title`
- **THEN** only the root instance addressed as `main` receives that override

#### Scenario: Unqualified single-root convenience
- **WHEN** a raw compiled request supplies an unqualified initial property name and exactly one root component can receive it
- **THEN** the property initializes that component for compatibility and reflective convenience

#### Scenario: Ambiguous unqualified initialization
- **WHEN** a raw compiled request supplies an unqualified name that matches more than one root component
- **THEN** preparation fails atomically with an ambiguity error naming the affected root paths

### Requirement: Typed Generated Runtime Compatibility
Typed generated Rust SHALL use a versioned private support boundary that includes ID-based property, action, model, preparation, mounting, and conversion operations.

#### Scenario: Matching typed support version
- **WHEN** `fvision-build` output and the linked `fvision` runtime provide the same typed generated-support version
- **THEN** generated bindings compile and use precomputed semantic identities at runtime

#### Scenario: Mismatched typed support version
- **WHEN** generated bindings require typed support absent from the linked runtime
- **THEN** Rust compilation fails before mounting with a compatibility-oriented error

