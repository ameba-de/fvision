# Evaluation Package Specification

## Purpose

This capability defines the focused evaluator experience, repository entry
point, evidence, and reproducible packages used to present FVision publicly.
## Requirements
### Requirement: Focused Build-Compiled Showcase

The project SHALL provide a focused interactive showcase whose user interface
is defined in portable `.fvui` source and compiled into typed Rust bindings at
build time.

#### Scenario: Evaluator runs the showcase
- **WHEN** an evaluator launches the showcase executable
- **THEN** it opens a coherent interactive FVision application rather than a test transcript or regression-control inventory
- **AND** the visible experience demonstrates responsive layout, ordinary control interaction, and runtime theme switching
- **AND** concise on-screen text explains that editing and validating `.fvui` source produces the results shown alongside it

#### Scenario: Declarative toolchain is demonstrated
- **WHEN** the showcase is built from source
- **THEN** its `.fvui` source is parsed and translated during the Rust build
- **AND** its host code uses generated typed bindings, a local declarative assignment, and a typed host action
- **AND** the typed action runs FVision's actual parser and semantic analyzer on the editable source and returns a document summary or structured diagnostics

#### Scenario: Evaluator edits source in a dedicated window
- **WHEN** the evaluator activates `Edit File`
- **THEN** the current example opens in one responsive editable window with syntax highlighting
- **AND** activating `Edit File` again brings the existing editor forward instead of creating a duplicate
- **AND** validation reads the dedicated editor's live buffer while that window exists
- **AND** loading an example synchronizes the embedded source pane and the dedicated editor

#### Scenario: Evaluator toggles details
- **WHEN** the evaluator changes the `Details` checkbox
- **THEN** the checkbox visibly reports whether details are enabled
- **AND** the conditional details summary follows the same declarative state without a host action
- **AND** keyboard and mouse toggles synchronize that state before the next render

#### Scenario: Terminal size changes
- **WHEN** the evaluator resizes the terminal within the showcase's documented minimum size
- **THEN** the responsive layout adapts without requiring fixed absolute placement
- **AND** the primary interaction remains reachable

#### Scenario: Evaluator switches themes
- **WHEN** the evaluator switches between Classic, Monochrome, and Dark
- **THEN** automatic buttons retain the same face width and label padding
- **AND** colored button shadows occupy reserved visual overflow rather than reducing the face
- **AND** button rows retain stable spacing without theme-dependent reflow

### Requirement: Evaluator Repository Entry Point

The repository SHALL provide a concise English root README that lets a new
developer understand, build, run, and evaluate FVision without reading the
internal engineering journal.

#### Scenario: First repository visit
- **WHEN** an evaluator opens the repository
- **THEN** the README explains the problem, intended audience, principal capabilities, architecture, and supported-platform scope
- **AND** it provides a first-read `.fvui` example and direct showcase instructions

#### Scenario: Build and test from source
- **WHEN** a developer chooses to build the project
- **THEN** the README states the Rust requirement, build commands, test commands, and any platform-specific runtime prerequisites
- **AND** it distinguishes runtime-loaded `.fvui` from build-compiled typed Rust integration

#### Scenario: Licensing and project origin
- **WHEN** the README describes ownership or origin
- **THEN** it states the repository's GPL-3.0-only terms and separately available commercial licensing accurately
- **AND** any inspiration statement follows the canonical independent-project wording

### Requirement: Transparent Build Week Evidence

The submission package SHALL distinguish the pre-existing FVision foundation
from work completed during the Build Week submission period and SHALL document
meaningful Codex and GPT-5.6 use without claiming that the whole library was
created during the event.

#### Scenario: Eligible work is reviewed
- **WHEN** an evaluator reads the README or Build Week evidence document
- **THEN** it can identify the dated baseline commit, eligible commit range, and grouped eligible accomplishments
- **AND** the recorded counts and commit identifiers match Git history at the final submission candidate

#### Scenario: Collaboration is evaluated
- **WHEN** the submission explains how the project was built
- **THEN** it identifies work accelerated by Codex and GPT-5.6
- **AND** it identifies consequential product, engineering, portability, and design decisions made by the human project owner

### Requirement: No-Rebuild Evaluation Artifacts

The project SHALL prepare architecture-labeled showcase packages for macOS
ARM64, Linux x86-64, and Windows x86-64 so evaluators can run the project
without rebuilding it.

#### Scenario: Package contents
- **WHEN** an evaluation package is assembled
- **THEN** it contains the showcase executable, concise testing instructions, applicable license material, build provenance, and a SHA-256 checksum
- **AND** its filename identifies the operating system and CPU architecture

#### Scenario: Linux distribution independence
- **WHEN** the Linux x86-64 package is produced
- **THEN** its executable is statically linked with musl for use on ordinary x86-64 Linux systems independent of the distribution's selected C library
- **AND** the package does not imply that FVision itself is musl-specific or x86-64-specific

#### Scenario: Native host package
- **WHEN** the macOS or Windows package is produced
- **THEN** it is built for macOS ARM64 or Windows x86-64 respectively
- **AND** it is validated on the corresponding host before being described as tested

### Requirement: Submission Material Drafts

The repository SHALL contain enough draft material to complete the external
submission accurately while leaving account-controlled and legal actions to an
authorized human representative.

#### Scenario: Devpost copy is prepared
- **WHEN** the project owner begins the submission form
- **THEN** an English project description, feature summary, testing path, Codex/GPT-5.6 explanation, and judging-criteria narrative are available for review

#### Scenario: Demonstration is recorded
- **WHEN** the project owner prepares the public demonstration video
- **THEN** a timed script and shot list fit within three minutes and cover the product, its use of Codex and GPT-5.6, and the eligible Build Week extension
- **AND** the plan does not depend on copyrighted music or unrelated third-party material

#### Scenario: Human-owned completion data
- **WHEN** repository publication, judge access, `/feedback` identification, organization representation, voice recording, YouTube upload, legal attestation, or final form submission is required
- **THEN** the preparation material marks that item as awaiting the authorized human
- **AND** it does not invent an identifier, URL, authorization, or legal assertion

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
