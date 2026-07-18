## ADDED Requirements

### Requirement: Modal Shortcut Precedence

The input model SHALL distinguish explicitly modal-interrupting application shortcuts from ordinary application shortcuts and modal-local hotkeys.

#### Scenario: Interrupt shortcut wins
- **WHEN** an enabled modal-interrupting application shortcut conflicts with a hotkey inside the active modal dialog
- **THEN** the application shortcut emits its command
- **AND** the modal-local hotkey is not activated

#### Scenario: Ordinary application shortcut remains blocked
- **WHEN** a modal dialog is active and an ordinary application shortcut is pressed
- **THEN** the shortcut does not dispatch its application command
- **AND** the key remains available to the active modal subtree

#### Scenario: Disabled interrupt shortcut
- **WHEN** a modal-interrupting shortcut matches but its action or command is disabled
- **THEN** it does not dispatch or consume the event as an application shortcut

#### Scenario: Interrupt status item click
- **WHEN** a visible status item represents an enabled modal-interrupting action
- **AND** the user clicks and releases that status item during modal execution
- **THEN** the application action emits its command
- **AND** ordinary status items remain blocked by the modal

#### Scenario: Menu mnemonic remains modal
- **WHEN** a modal dialog is active and the user presses a top-level menu mnemonic such as `Alt+f`
- **THEN** the application menu does not open
- **AND** modal focus ownership remains unchanged

#### Scenario: Normal menu precedence remains
- **WHEN** no modal dialog is active and a key conflicts with a top-level menu mnemonic and a registered application shortcut
- **THEN** the existing top-level menu mnemonic precedence is retained
