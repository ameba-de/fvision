## ADDED Requirements

### Requirement: Modal Command Interruption

The runtime SHALL allow an explicitly modal-interrupting application shortcut to terminate the active modal flow and return its command without enabling ordinary application surfaces behind the modal.

#### Scenario: Interrupt active modal
- **WHEN** an enabled modal-interrupting shortcut is activated during modal execution
- **THEN** the modal loop terminates with the shortcut's command
- **AND** the modal child is removed before application command handling resumes
- **AND** pre-modal focus and rendering state are restored consistently

#### Scenario: Typed modal helper preserves command
- **WHEN** a modal-interrupting shortcut terminates a standard typed dialog helper
- **THEN** the helper result preserves the exact application command as a command or bubbled-command outcome
- **AND** it does not reinterpret the command as accept, cancel, or dismissal

#### Scenario: Layered convenience helper preserves command
- **WHEN** a convenience helper wraps another modal helper that returns an interrupting command
- **THEN** each helper layer forwards the same command unchanged

#### Scenario: Transactional modal interruption
- **WHEN** an interrupting command terminates a modal helper that has staged or previewed state
- **THEN** the helper restores the state required by its cancellation contract
- **AND** it returns the interrupting command for application handling

#### Scenario: Ordinary modal confinement remains
- **WHEN** a modal dialog is active and no enabled modal-interrupting shortcut matches
- **THEN** focus, pointer input, ordinary shortcuts, menus, ordinary status interaction, and window commands remain confined or blocked according to existing modal behavior
