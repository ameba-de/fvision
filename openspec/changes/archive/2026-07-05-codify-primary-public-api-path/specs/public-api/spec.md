## ADDED Requirements

### Requirement: Primary Public API Path

The public API SHALL define semantic builders, request objects, and stable
facade/prelude imports as the canonical first-read path for application authors,
documentation, examples, and future language ports.

#### Scenario: First-read examples
- **WHEN** project examples or introductory manual material show common
  application construction
- **THEN** they use semantic builders and request objects for option-heavy
  operations
- **AND** they avoid presenting compatibility helper matrices as the primary
  pattern

#### Scenario: Future port API shape
- **WHEN** a new language port defines its initial public API
- **THEN** it implements the canonical semantic-builder and request-object path
  before adding broad compatibility helper matrices

#### Scenario: Rust compatibility helpers
- **WHEN** existing Rust convenience helpers remain useful for compatibility or
  concise application code
- **THEN** they may remain public
- **AND** they are treated as secondary conveniences rather than the required
  API shape for future ports
