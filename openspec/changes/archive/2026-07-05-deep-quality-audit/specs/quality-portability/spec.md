## ADDED Requirements

### Requirement: Deep Quality Audit
The project SHALL support deliberate expert review passes that examine
correctness, safety, portability, performance, API usability, complexity, and
test quality before major porting or public-stability milestones.

#### Scenario: Audit scope is established
- **WHEN** a deep quality audit begins
- **THEN** the audit defines the review tracks it will cover
- **AND** the audit distinguishes small safe fixes from larger follow-up work

#### Scenario: Audit report is produced
- **WHEN** a deep quality audit completes
- **THEN** it produces a written report with findings, severity, evidence, and
  recommended actions
- **AND** each finding has an explicit disposition

### Requirement: Dangerous Construct Review
The project SHALL review dangerous constructs and host-boundary code with
stricter scrutiny than ordinary safe application logic.

#### Scenario: Unsafe or foreign interface code
- **WHEN** an audit encounters unsafe code, native console calls, terminal
  ioctls, signal handling, raw file descriptors, or platform packet parsing
- **THEN** the audit records the invariants that make the code sound
- **AND** missing tests, missing restoration paths, or unchecked assumptions are
  reported as findings

#### Scenario: Production panic candidate
- **WHEN** production code contains a panic, unchecked unwrap, or unchecked
  expectation
- **THEN** the audit classifies whether it is unreachable by invariant,
  recoverable error, programmer error, or a bug
- **AND** recoverable or externally-triggerable cases are reported as findings

### Requirement: Hot Path Review
The project SHALL review rendering, event routing, input decoding, cursor
handling, and backend flushing paths for avoidable work before accepting
testability or maintainability refactors as complete.

#### Scenario: Allocation or traversal in hot path
- **WHEN** a review finds allocation, cloning, full-tree traversal, or full
  surface work in a hot path
- **THEN** it records whether the work is necessary, bounded, cached, or a
  performance risk
- **AND** suspected risks are either measured, fixed, or documented as follow-up
  candidates

#### Scenario: Damage and cache behavior
- **WHEN** a change or review touches rendering cache, damage tracking, or
  backend diff output
- **THEN** it verifies that unrelated UI regions are not unnecessarily redrawn
  where the current architecture can avoid it

### Requirement: Portability Review
The project SHALL review behavior that may differ across Unix terminals, Linux
console, FreeBSD console, Windows console, memory hosts, and custom embedded
hosts.

#### Scenario: Platform-specific assumption
- **WHEN** code assumes a terminal family, OS API, locale, color model,
  filesystem convention, byte order, or keyboard/mouse encoding
- **THEN** the audit records whether that assumption is intentional,
  capability-gated, and covered by automated or manual validation

#### Scenario: Custom host path
- **WHEN** a feature depends on low-level terminal behavior
- **THEN** the audit checks that custom host integrations can still provide
  equivalent behavior through the public/custom driver boundary

### Requirement: Audit Finding Triage
Audit findings SHALL be triaged into immediate fixes, follow-up changes,
manual-validation tasks, or explicit non-actions.

#### Scenario: Small safe finding
- **WHEN** a finding has a clear local fix that does not change public behavior
  or architecture
- **THEN** it may be fixed in the audit change
- **AND** focused regression coverage is added when practical

#### Scenario: Design-sensitive finding
- **WHEN** a finding affects public API, driver contracts, widget dispatch,
  rendering architecture, declarative UI semantics, or cross-language behavior
- **THEN** it is recorded as a follow-up OpenSpec candidate rather than hidden
  inside the audit change

#### Scenario: No-action finding
- **WHEN** the audit decides not to act on an observation
- **THEN** the report records the rationale so the same concern does not need
  to be rediscovered without context
