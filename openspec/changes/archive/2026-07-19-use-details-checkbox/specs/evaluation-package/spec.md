## MODIFIED Requirements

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
