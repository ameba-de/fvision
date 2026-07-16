## ADDED Requirements

### Requirement: No-Built-In-Host Compile Gate

The Rust reference implementation SHALL maintain a compile-only validation
target that provides no built-in Unix or Windows terminal host.

#### Scenario: Workspace portability gate
- **WHEN** the normal portability validation is run
- **THEN** the all-feature workspace compiles for the maintained no-built-in-host target

#### Scenario: Public custom-host consumer gate
- **WHEN** the custom-driver example is checked for the same target
- **THEN** public application, widget, event, surface, and driver APIs compile together
- **AND** the gate does not claim that the example is runnable through an automatic built-in host
