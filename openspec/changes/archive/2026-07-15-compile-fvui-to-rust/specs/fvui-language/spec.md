## MODIFIED Requirements

### Requirement: Deferred Target Code Generation

The `.fvui` 1.0 language contract SHALL remain independent of Rust build macros, generated module APIs, and code generators for other ports. The Rust reference implementation SHALL support build-time translation of canonical source through the same normalized model used by runtime loading, while generators for Python, MISRA-C++, and Ada remain deferred.

#### Scenario: Runtime-loaded Rust document
- **WHEN** the Rust reference implementation loads valid `.fvui` source at runtime
- **THEN** it follows the canonical language and normalized semantics shared with build-time translation

#### Scenario: Generated Rust document
- **WHEN** the Rust build helper compiles valid `.fvui` source ahead of time
- **THEN** generation consumes the canonical language and normalized model without introducing a Rust-specific source-language fork
- **AND** the generated application does not reparse that source at startup

#### Scenario: Future generated document
- **WHEN** a later Python, MISRA-C++, or Ada generator consumes `.fvui`
- **THEN** generation consumes the canonical language or normalized model without requiring a source-language fork
