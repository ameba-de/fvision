## ADDED Requirements

### Requirement: Representative Evaluation Builds

Public evaluation artifacts SHALL be built and validated as explicit operating
system and architecture combinations rather than used to imply unverified
support for every Linux distribution, CPU architecture, or terminal host.

#### Scenario: Artifact matrix is prepared
- **WHEN** the Build Week evaluation set is assembled
- **THEN** it contains macOS ARM64, Linux x86-64, and Windows x86-64 showcase packages
- **AND** each package records its Rust compiler version, source commit, target triple, and checksum

#### Scenario: Dedicated host is available
- **WHEN** an artifact can be built on its corresponding macOS, Linux, or Windows host
- **THEN** the host-native build and smoke test are preferred as evidence for that platform
- **AND** cross-compilation may supplement but does not replace host-specific runtime validation

#### Scenario: Broader portability is described
- **WHEN** documentation discusses glibc, musl, ARM64, x86-64, RISC-V, or another supported Rust target
- **THEN** it distinguishes architecture-neutral design intent from combinations that have actually been compiled or manually tested
- **AND** a static musl demonstration artifact is described as a distribution convenience rather than the library's Linux support boundary

### Requirement: Reproducible Artifact Assembly

The repository SHALL provide a documented repeatable process for turning a
verified source revision into evaluation packages without committing transient
compiler output as source.

#### Scenario: Package is rebuilt
- **WHEN** an authorized builder follows the artifact instructions on the documented host
- **THEN** the same showcase target and package structure are produced from the recorded source revision
- **AND** checksums are generated after final packaging

#### Scenario: Release output is staged
- **WHEN** binaries and archives are generated locally
- **THEN** transient build directories and unpublished release output remain outside tracked source by default
- **AND** any later decision to attach or track an artifact is explicit and records the corresponding source revision
