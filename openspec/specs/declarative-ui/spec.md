# Declarative UI Specification

## Purpose

This capability defines the high-level declarative authoring layer. The
declarative layer describes UI built from the existing widget library, rather
than becoming a low-level rectangle/static-text drawing language.

## Requirements

### Requirement: Existing Controls As Primary Target

The declarative layer SHALL primarily construct semantic FVision controls such
as forms, dialogs, buttons, inputs, choices, lists, tabs, and document
components.

#### Scenario: Declarative form
- **WHEN** a declarative form declares a text field, checkbox, choice, select field, and action row
- **THEN** the runtime builds the matching existing widgets
- **AND** the form result can be read through typed semantic keys

### Requirement: Multiple Authoring Forms

The declarative layer SHALL support ergonomic builder APIs, macro-assisted Rust
construction where appropriate, and a Slint-like text DSL.

#### Scenario: Text DSL parsing
- **WHEN** a valid declarative text document is parsed
- **THEN** it produces a semantic UI specification
- **AND** duplicate properties, invalid components, and invalid values are reported as input errors

### Requirement: Stable Semantic Keys

Declarative widgets and form fields SHALL use stable semantic keys so reordering
the source document does not change how application code reads results.

#### Scenario: Reordered form fields
- **WHEN** a form changes the order of fields without changing their keys
- **THEN** result lookup by key continues to return the same semantic values

### Requirement: Component Expansion

The declarative document model SHALL support named components that expand into
ordinary widget trees before runtime insertion.

#### Scenario: Component reference
- **WHEN** a declarative document references a valid component
- **THEN** the component is expanded before retained widgets are appended to the root

### Requirement: Runtime Integration

Applications SHALL be able to execute declarative specs through normal
application modal/modeless flows and route resulting commands through the
existing runtime.

#### Scenario: Declarative modal form
- **WHEN** application code runs a declarative form as a modal dialog
- **THEN** the result reports which semantic action was selected
- **AND** field values can be read with validation feedback

### Requirement: Reconciliation Is Future Work

The current declarative layer SHALL NOT be assumed to provide full Slint-style
live reconciliation unless a future change explicitly specifies it.

#### Scenario: Program state changes
- **WHEN** application state changes after a declarative UI has been built
- **THEN** current behavior may require explicit update logic
- **AND** automatic tree reconciliation remains a future capability
