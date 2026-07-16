## ADDED Requirements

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
