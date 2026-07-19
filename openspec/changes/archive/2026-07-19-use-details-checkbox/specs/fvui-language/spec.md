## ADDED Requirements

### Requirement: Static Finite-Choice Options

Standard finite-choice controls SHALL accept portable string arrays as their
construction-time option labels.

#### Scenario: Direct checkbox options
- **WHEN** a `CheckGroup` is declared with a static string array and a two-way selected bit mask
- **THEN** semantic validation accepts the array
- **AND** the mounted control displays those labels and initializes the selected mask

#### Scenario: Direct checkbox interaction
- **WHEN** keyboard or mouse input changes a two-way-bound `CheckGroup` mask
- **THEN** the mounted runtime synchronizes the new mask through its retained property transaction
- **AND** dependent bindings update without a host action or a public control event

#### Scenario: Other finite-choice controls
- **WHEN** a `DropDown`, `RadioGroup`, or `MultiCheckGroup` is declared with a static string array
- **THEN** the same portable array typing rules apply
- **AND** accepting the array does not imply runtime observable-model mutation support
