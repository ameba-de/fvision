## ADDED Requirements

### Requirement: Custom Host Compilation Independence

A host implementation that supplies explicit input and output drivers SHALL be
able to compile the portable runtime without providing APIs from unrelated
built-in terminal or console platforms.

#### Scenario: Target has no built-in terminal backend
- **WHEN** a maintained target provides neither Unix nor Windows terminal APIs
- **THEN** the portable runtime and explicit custom-host integration compile
- **AND** platform-specific console declarations do not impose unavailable foreign-interface types

#### Scenario: Automatic host requested on unsupported target
- **WHEN** an application requests automatic built-in host selection on that target
- **THEN** the host remains explicitly unsupported
- **AND** the runtime does not silently substitute a partial terminal implementation

#### Scenario: Explicit custom drivers are supplied
- **WHEN** an application supplies normalized input and retained-surface output drivers
- **THEN** it can use the ordinary application driver entry points
- **AND** no built-in terminal detection or session setup is required
