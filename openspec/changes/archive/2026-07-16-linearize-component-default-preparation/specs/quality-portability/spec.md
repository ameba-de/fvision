## ADDED Requirements

### Requirement: Component Default Preparation Scaling

Component preparation SHALL avoid repeated whole-property passes and SHALL
scale with declared properties, default dependency edges, and normalized
expression work rather than the square of property count.

#### Scenario: Large constant-default component
- **WHEN** a reusable component declares many independent constant defaults
- **THEN** preparation evaluates each default once
- **AND** it does not clone or republish the complete property map once per property

#### Scenario: Large dependency chain
- **WHEN** many defaults form one valid acyclic dependency chain
- **THEN** preparation completes without recursive graph traversal
- **AND** each dependency edge contributes bounded ordering work

#### Scenario: Performance evidence
- **WHEN** the audit's increasing-property preparation shape is measured in an optimized build
- **THEN** the recorded post-change curve no longer exhibits the prior repeated-pass quadratic growth
