## ADDED Requirements

### Requirement: Reference Implementation Re-Audit
The project SHALL repeat expert quality review when substantial architectural
growth occurs after a prior audit and before the implementation is used as the
behavioral reference for independent language ports.

#### Scenario: Prior audit exists
- **WHEN** a reference-implementation audit begins after an earlier audit
- **THEN** the new audit reconciles the earlier findings and dispositions
- **AND** it concentrates additional depth on code and behavior added since the
  earlier baseline

#### Scenario: Independent language ports consume the result
- **WHEN** audit findings are relevant to future Python, MISRA-C++, or Ada
  implementations
- **THEN** the report distinguishes portable required behavior from Rust-only
  implementation and API concerns
- **AND** it does not describe those standalone implementations as bindings to
  the Rust library

### Requirement: Report-Only Audit Separation
A report-only audit SHALL preserve the reviewed implementation snapshot and
defer all production fixes, refactors, test changes, dependency changes, and
permanent measurement infrastructure to later changes.

#### Scenario: Defect is discovered
- **WHEN** the audit confirms a defect with an apparently simple fix
- **THEN** the defect is recorded as a finding rather than fixed inside the
  audit
- **AND** its recommended remediation is assigned to a later change

#### Scenario: Measurement needs temporary support
- **WHEN** performance or scaling evidence requires a purpose-built probe
- **THEN** the probe remains disposable and outside tracked production or test
  source
- **AND** the report records enough methodology to reproduce the measurement

### Requirement: Audit Evidence And Confidence
Every audit finding SHALL state its evidence, confidence, impact, recommended
action, remediation class, disposition, and portability scope.

#### Scenario: Confirmed finding
- **WHEN** a finding is reproducible through code inspection, an existing test,
  a command, or a controlled measurement
- **THEN** the report identifies the exact evidence and trigger
- **AND** distinguishes the observed result from inferred impact

#### Scenario: Unmeasured or host-dependent concern
- **WHEN** available evidence supports only a performance hypothesis or requires
  unavailable real-host validation
- **THEN** the report labels that limitation explicitly
- **AND** does not present the concern as a confirmed defect

#### Scenario: Observation needs no action
- **WHEN** the audit considers a recurring concern acceptable
- **THEN** the report records an explicit no-action rationale

### Requirement: Compiler And Generated-Code Audit
Reference-implementation audits SHALL review portable source processing and
language-specific generated output as trust boundaries when those facilities
exist.

#### Scenario: Portable source is malformed or adversarial
- **WHEN** the audit examines lexer, parser, resolver, semantic analysis,
  normalization, or build translation
- **THEN** it checks diagnostic quality, bounded failure, import and path
  handling, cycle behavior, and resistance to partial or stale output

#### Scenario: Host-language source is generated
- **WHEN** portable UI input produces generated host-language source
- **THEN** the audit checks escaping, deterministic naming, collision handling,
  type and direction preservation, compatibility boundaries, and generated
  invariant failures

### Requirement: Scenario-Based Performance Evidence
Audit performance conclusions SHALL be based on representative scenarios and
shall distinguish measured behavior from static hypotheses.

#### Scenario: Runtime hot path is reviewed
- **WHEN** rendering, event routing, retained mutation, model updates, layout,
  resize handling, or backend output is assessed
- **THEN** the audit records whether costs are bounded, cached, localized, or
  scaling risks
- **AND** any claimed performance defect includes measurement or a clearly
  labeled measurement follow-up

#### Scenario: Compiler path is reviewed
- **WHEN** portable UI parsing, semantic analysis, normalization, code
  generation, or generated Rust compilation is assessed
- **THEN** the audit considers increasing input sizes and records elapsed time,
  output size, allocation/traversal evidence, or an explicit measurement gap

### Requirement: Audit Remediation Batches
The completed audit SHALL organize accepted findings into later remediation
batches without implementing them.

#### Scenario: Findings depend on one another
- **WHEN** multiple findings share an architectural cause or one fix must
  precede another
- **THEN** the report groups them into dependency-ordered follow-up candidates

#### Scenario: Platform validation remains
- **WHEN** a finding or uncertainty requires Windows, Linux console, FreeBSD
  console, terminal-emulator, or custom-host validation
- **THEN** the report provides a concrete manual test matrix separate from code
  remediation
