## ADDED Requirements

### Requirement: Independent Project Identity

Active project material SHALL describe FVision as an independent implementation
and SHALL describe its behavior and architecture directly rather than as a
compatibility target or source translation.

#### Scenario: Public origin statement
- **WHEN** project-level public documentation explains FVision's origin
- **THEN** it may state that FVision is inspired by Borland's Turbo Vision library distributed with Turbo Pascal 6 and by the later Free Pascal implementation
- **AND** it states that FVision is independently implemented without copied Pascal source

#### Scenario: Active implementation material
- **WHEN** package metadata, source comments, examples, tests, current project context, or canonical specifications describe a feature
- **THEN** they describe the FVision behavior, local invariant, architecture, host ABI, or applicable standard directly
- **AND** they do not present another implementation as the current source of truth or compatibility target

#### Scenario: Internal engineering history
- **WHEN** historical rationale or chronological evidence is needed
- **THEN** `PORT_CONTEXT.md`, archived OpenSpec changes, and Git history may retain their original terminology
- **AND** those records are not treated as current product requirements

### Requirement: Legacy Object Streaming Out Of Scope

Rust v1 SHALL NOT provide compatibility with legacy object streaming, object
registration, binary resource loading, or binary widget-tree persistence
formats from other toolkits.

#### Scenario: UI persistence is requested later
- **WHEN** persistence becomes a product requirement
- **THEN** it is specified as a native FVision feature
- **AND** it is not constrained by a foreign toolkit's binary object format

## MODIFIED Requirements

### Requirement: Shared Manual Later

The project SHALL postpone large-form end-user manual work until it can cover
the Rust implementation and planned ports coherently.

#### Scenario: Documentation is requested before ports
- **WHEN** docs are needed for immediate development
- **THEN** concise examples, specs, and code comments may be added
- **AND** the final step-by-step application manual remains a later cross-language artifact

## REMOVED Requirements

### Requirement: Pascal Streaming Out Of Scope

**Reason**: The behavior remains required, but the requirement name and wording unnecessarily frame a native FVision boundary around a particular implementation history.

**Migration**: Use `Legacy Object Streaming Out Of Scope`, which preserves the native-persistence boundary without historical coupling.
