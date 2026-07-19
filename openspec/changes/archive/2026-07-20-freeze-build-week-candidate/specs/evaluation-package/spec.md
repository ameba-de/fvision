## ADDED Requirements

### Requirement: Frozen Submission Candidate

The project SHALL establish one clean, verified tracked revision before final
native evaluator packages are produced.

#### Scenario: Evaluator material is reconciled
- **WHEN** the submission candidate is prepared
- **THEN** active README and submission material describe the accepted Inspector controls, workflow, platform scope, project origin, licensing, Build Week baseline, and supplied feedback identifier consistently
- **AND** historical engineering records are not rewritten merely to modernize active public wording
- **AND** only values that necessarily depend on later account-controlled publication remain placeholders

#### Scenario: Candidate passes the final gate
- **WHEN** a revision is accepted as the submission candidate
- **THEN** formatting, debug and optimized tests, strict linting and documentation, relevant compile checks, strict OpenSpec validation, diff checks, and package-input review pass
- **AND** the source tree is clean before a final package is assembled

#### Scenario: Evidence identifies the candidate
- **WHEN** Build Week evidence or an evaluator package is generated
- **THEN** its candidate revision, eligible commit count, range statistics, provenance, and checksums are derived from Git and package inputs after the candidate commit exists
- **AND** tracked documentation does not require a self-referential candidate hash
- **AND** generated values agree with direct inspection of the frozen Git range

#### Scenario: Candidate remains fixed during packaging
- **WHEN** macOS, Linux, or Windows evaluator packages are assembled
- **THEN** each package is produced from a clean checkout of the same frozen candidate revision
- **AND** rehearsal artifacts from other revisions are excluded from publication
- **AND** any required tracked correction invalidates the candidate and requires the final gate and affected packaging to be repeated

#### Scenario: Post-candidate actions remain external
- **WHEN** archive checksums, native host observations, repository URLs, video URLs, legal attestations, or Devpost completion data become available after the candidate is committed
- **THEN** they are retained as generated, release, or authorized-human evidence without moving the tracked candidate revision
