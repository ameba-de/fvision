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

### Requirement: Shared Manual Later

The project SHALL postpone large-form end-user manual work until it can cover
the Rust implementation and planned ports coherently.

#### Scenario: Documentation is requested before ports
- **WHEN** docs are needed for immediate development
- **THEN** concise examples, specs, and code comments may be added
- **AND** the final step-by-step application manual remains a later cross-language artifact

### Requirement: Source And Commercial Licensing Policy

The Rust reference implementation SHALL be distributed from this repository
under GPL-3.0-only, while AMEBA Technologies GmbH & Co. KG MAY offer alternative
commercial licenses through separate written agreements.

#### Scenario: Repository source is used under the bundled license
- **WHEN** a recipient uses or redistributes the Rust source without a separate commercial agreement
- **THEN** the applicable bundled source license is GPL-3.0-only

#### Scenario: Commercial alternative is requested
- **WHEN** a recipient requires alternative proprietary distribution terms
- **THEN** the repository identifies AMEBA Technologies GmbH & Co. KG as the commercial licensing authority
- **AND** the actual commercial rights exist only in a separately supplied written agreement

#### Scenario: Cargo metadata describes bundled terms
- **WHEN** tooling reads the Rust library package metadata
- **THEN** it reports the standard SPDX expression `GPL-3.0-only`
- **AND** it does not claim that an unwritten commercial contract is bundled with the package

### Requirement: Cross-Port Licensing Direction

Independent language ports SHALL record their own package licensing while
following the planned product split.

#### Scenario: Rust or Python distribution
- **WHEN** the Rust or planned Python implementation is prepared for source distribution
- **THEN** its source-license direction is GPL-3.0-only with separately available commercial licensing

#### Scenario: MISRA-C++ or Ada distribution
- **WHEN** the planned MISRA-C++ or Ada implementation is prepared for distribution
- **THEN** it is treated as a commercial-only independent implementation
- **AND** it does not inherit the Rust package's GPL metadata merely because it implements the same OpenSpec behavior

### Requirement: Rust Support And Pre-Publication Metadata

The Rust workspace SHALL state its verified minimum Rust version and SHALL keep
publication metadata factual while public release infrastructure is absent.

#### Scenario: Supported compiler is checked
- **WHEN** Cargo evaluates the `fvision` or `fvision-build` package
- **THEN** the declared minimum supported Rust version is 1.96

#### Scenario: Packages are not yet public
- **WHEN** the workspace is built before public release
- **THEN** the library packages remain marked non-publishable
- **AND** repository, homepage, hosted-documentation, and package-readme URLs are not populated with placeholders

#### Scenario: Public release is prepared later
- **WHEN** stable hosting, documentation, and publication plans exist
- **THEN** a later release change adds verified URLs and intentionally enables any package publication
