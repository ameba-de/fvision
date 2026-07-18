## ADDED Requirements

### Requirement: Explicit Modal Shortcut Policy

The public action and shortcut API SHALL let application authors explicitly mark a registered shortcut as modal-interrupting without relying on a reserved command identifier.

#### Scenario: Custom interrupting command
- **WHEN** application code registers a custom command shortcut with modal interruption enabled
- **THEN** the runtime can recognize that shortcut during a modal flow
- **AND** future language ports can express the same policy without Rust-specific behavior

#### Scenario: Safe default
- **WHEN** application code registers an action shortcut without specifying a modal policy
- **THEN** the shortcut is blocked by active modal execution as before

#### Scenario: Policy does not force enablement
- **WHEN** a modal-interrupting shortcut is disabled through static action metadata or dynamic command state
- **THEN** the public policy does not override that disabled state

#### Scenario: Surface-independent registration
- **WHEN** an application installs modal-interrupting shortcut metadata
- **THEN** the shortcut behavior does not depend on a menu item or status item being visible
