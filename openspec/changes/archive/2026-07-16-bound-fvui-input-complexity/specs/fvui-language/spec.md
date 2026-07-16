## ADDED Requirements

### Requirement: Bounded Portable Source Complexity

Canonical `.fvui` 1.0 implementations SHALL accept source through the defined
inclusive complexity maxima and SHALL reject the first construct beyond a
maximum with a recoverable stable diagnostic rather than panicking, aborting,
overflowing a host stack, or publishing partial output.

The maxima SHALL be 128 active syntax-nesting constructs, 32 expanded retained
structural steps on one root-to-leaf path, 16 active component instances on one
expansion path, 256 active imported sources including the root source, and
4,096 distinct logical sources including the root source.

#### Scenario: Syntax nesting boundary
- **WHEN** a source uses at most 128 active nested syntax constructs
- **THEN** syntax depth alone does not reject it
- **AND** the first construct that would create depth 129 produces `syntax-nesting-limit` at that construct

#### Scenario: Expanded control boundary
- **WHEN** normalized root content expands to at most 32 retained structural steps on every root-to-leaf path
- **THEN** control depth alone does not reject it
- **AND** the first node that would create depth 33 produces `control-depth-limit` at that node

#### Scenario: Component expansion boundary
- **WHEN** a root-to-leaf expansion path contains at most 16 active component instances
- **THEN** component depth alone does not reject it
- **AND** the instance that would create depth 17 produces `component-expansion-limit`

#### Scenario: Projected content participates in depth
- **WHEN** caller content is inserted through `@children`
- **THEN** retained and component depth are measured at the projection position
- **AND** projection cannot bypass either structural limit

#### Scenario: Import depth boundary
- **WHEN** an active import chain contains at most 256 sources including its root
- **THEN** import depth alone does not reject it
- **AND** the edge that would add source 257 produces `import-depth-limit`

#### Scenario: Source count boundary
- **WHEN** one compilation contains at most 4,096 distinct logical sources including its root
- **THEN** source count alone does not reject it
- **AND** the import that would add source 4,097 produces `source-count-limit`

#### Scenario: Alias does not consume a second source slot
- **WHEN** several imports resolve to one existing logical source identity
- **THEN** that source is counted once
- **AND** normal duplicate and cycle rules still apply

#### Scenario: Limit failure is non-destructive
- **WHEN** any portable complexity limit is exceeded
- **THEN** runtime preparation constructs and mounts no partial retained UI
- **AND** build translation publishes no partial or stale generated output

#### Scenario: Wide shallow source remains valid
- **WHEN** a source has many sibling controls or declarations but remains within every defined depth and source-count maximum
- **THEN** these depth limits do not impose an unrelated sibling-count rejection
