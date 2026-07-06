## ADDED Requirements

### Requirement: Component Instance Binding Scopes

Declarative component instances SHALL support an optional semantic binding scope that namespaces mounted fields and actions produced by that instance.

#### Scenario: Scoped component field keys
- **WHEN** a component instance with scope `profile` contains a local form field keyed `name`
- **THEN** tracked mounted state exposes that field as `profile.name`
- **AND** the local component property and form-field binding still use `name` while the component is expanded

#### Scenario: Scoped component action keys
- **WHEN** a component instance with scope `profile` contains a local action keyed `save`
- **THEN** tracked mounted action metadata exposes that action as `profile.save`
- **AND** modeless tracked command generation uses the scoped action key for distinct command identity

#### Scenario: Unscoped component compatibility
- **WHEN** an existing component instance has no binding scope and no scoped ancestor
- **THEN** mounted fields and actions keep their existing flat semantic keys
- **AND** existing unscoped component documents remain source-compatible

### Requirement: Nested Component Binding Scopes

Declarative component binding scopes SHALL compose through nested component instances using dot-separated semantic key segments.

#### Scenario: Nested scoped component
- **WHEN** a component instance with scope `settings` contains another component instance with scope `credentials`
- **AND** the nested component contains a local field keyed `user`
- **THEN** tracked mounted state exposes that field as `settings.credentials.user`

#### Scenario: Unscoped nested component inherits ancestor scope
- **WHEN** a component instance with scope `profile` contains an unscoped component instance
- **AND** the nested component contains a local action keyed `reset`
- **THEN** tracked mounted action metadata exposes that action as `profile.reset`

### Requirement: Component Scope Authoring

The declarative builder API and text DSL SHALL allow component instance scopes to be declared without treating the scope as a component property.

#### Scenario: Builder scoped instance
- **WHEN** builder-style declarative code creates a component instance with component name `ProfileEditor` and scope `profile`
- **THEN** the resulting component instance records `ProfileEditor` as the referenced component
- **AND** it records `profile` as the instance binding scope
- **AND** component property assignments remain separate from the scope

#### Scenario: Text DSL scoped instance
- **WHEN** a declarative text document contains a scoped component instance such as `component profile: "ProfileEditor" { ... }`
- **THEN** parsing produces a component instance referencing `ProfileEditor`
- **AND** the instance binding scope is `profile`
- **AND** assignments inside the block remain component property assignments

#### Scenario: Existing text DSL instance
- **WHEN** a declarative text document contains the existing unscoped form `component "ProfileEditor" { ... }`
- **THEN** parsing continues to produce an unscoped component instance

### Requirement: Scoped Mounted Binding Validation

Tracked declarative mounting SHALL reject scoped component bindings that would create ambiguous full mounted keys.

#### Scenario: Duplicate scoped field key
- **WHEN** tracked mounting would expose two scoped fields with the same full semantic key
- **THEN** mounting fails with a validation error identifying the conflicting key

#### Scenario: Duplicate scoped action key
- **WHEN** tracked mounting would expose two scoped actions with the same full semantic action key but different retained commands or widget identities
- **THEN** mounting fails with a validation error identifying the conflicting key

#### Scenario: Invalid scope segment
- **WHEN** a component instance declares an empty scope or a scope segment that cannot be used as one semantic key path segment
- **THEN** component validation or DSL parsing fails before runtime insertion
