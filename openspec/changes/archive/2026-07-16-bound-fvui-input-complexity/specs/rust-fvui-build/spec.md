## ADDED Requirements

### Requirement: Build Translation Uses Portable Complexity Limits

Rust build-time `.fvui` translation SHALL enforce the canonical portable
complexity maxima through the shared frontend and SHALL fail recoverably
without publishing partial generated Rust.

#### Scenario: Build input exceeds a portable limit
- **WHEN** an entry or one of its imports exceeds syntax, retained depth, component expansion, import depth, or total source count
- **THEN** the build helper reports the canonical stable diagnostic category and source span
- **AND** does not publish generated output for that failed compilation

#### Scenario: Runtime and build boundary parity
- **WHEN** the same canonical source graph is processed through runtime loading and build translation
- **THEN** both paths accept at-limit input and reject above-limit input under the same counting rules
