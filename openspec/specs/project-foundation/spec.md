# Project Foundation Specification

## Purpose

This capability defines the stable project boundaries, source-of-truth policy,
and portability stance for FVision.

## Requirements

### Requirement: Rust Reference Implementation

The Rust crate SHALL be treated as the behavioral reference for future language
ports while allowing those ports to use idiomatic internal implementation
strategies.

#### Scenario: Port preserves behavior
- **WHEN** a future Python, MISRA-C++, or Ada implementation is written
- **THEN** it preserves the user-visible runtime, widget, input, rendering, and palette behavior described by OpenSpec
- **AND** it may use different internal object models, ownership strategies, or module boundaries

### Requirement: Port Context As Evidence

The project SHALL use `PORT_CONTEXT.md` as a chronological evidence log, not as
the stable requirements source.

#### Scenario: Stable behavior is needed
- **WHEN** an implementation or port needs to know required behavior
- **THEN** it reads the matching OpenSpec capability
- **AND** it may consult `PORT_CONTEXT.md` for history, rationale, and manual platform observations

### Requirement: Pascal Streaming Out Of Scope

Rust v1 SHALL NOT provide Pascal-compatible object streaming, object
registration, binary resource loading, or binary widget-tree persistence.

#### Scenario: UI persistence is requested later
- **WHEN** persistence becomes a product requirement
- **THEN** it is specified as a native FVision feature
- **AND** it is not constrained by Pascal `TStream` binary compatibility

### Requirement: Shared Manual Later

The project SHALL postpone large-form end-user manual work until it can cover
the Rust implementation and planned ports coherently.

#### Scenario: Documentation is requested before ports
- **WHEN** docs are needed for immediate development
- **THEN** concise examples, specs, and code comments may be added
- **AND** the final Turbo Vision style step-by-step manual remains a later cross-language artifact
