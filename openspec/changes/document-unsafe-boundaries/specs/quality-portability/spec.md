## ADDED Requirements

### Requirement: Unsafe Boundary Documentation
Production unsafe code and foreign-interface boundary code SHALL document the
local invariants that make each unsafe operation valid, bounded, or recoverable.

#### Scenario: Unsafe block documents local invariant
- **WHEN** production code uses an unsafe block or unsafe expression
- **THEN** the nearby source documents the safety invariant for that operation
- **AND** the explanation identifies the relevant contract such as pointer
  validity, initialized memory, union tag, signal safety, descriptor ownership,
  ioctl value type, C string termination, or OS restoration behavior

#### Scenario: Wrapper centralizes repeated unsafe contract
- **WHEN** multiple call sites use the same unsafe OS or foreign-interface
  contract through a local helper
- **THEN** the helper documents the shared invariant
- **AND** callers do not need to repeat the same low-level explanation unless
  they add a new precondition

#### Scenario: Documentation pass preserves behavior
- **WHEN** unsafe-boundary documentation is added after review
- **THEN** runtime behavior and public API remain unchanged
- **AND** any code cleanup discovered during the pass is local, behavior
  preserving, and validated by normal project gates
