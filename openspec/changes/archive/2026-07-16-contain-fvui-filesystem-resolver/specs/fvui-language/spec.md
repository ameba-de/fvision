## ADDED Requirements

### Requirement: Contained Filesystem Import Resolution

A filesystem-backed `.fvui` source resolver SHALL keep every imported source
inside its configured filesystem root after resolving filesystem aliases, and
SHALL use stable canonical root-relative source identity.

#### Scenario: Nested in-root import
- **WHEN** a relative import resolves to an existing file whose canonical target is inside the canonical configured root
- **THEN** the resolver loads that source
- **AND** returns its canonical root-relative path as the logical source name

#### Scenario: In-root filesystem alias
- **WHEN** one or more filesystem aliases resolve to a target that remains inside the canonical configured root
- **THEN** the import is accepted
- **AND** every alias of that target receives the same canonical logical source identity

#### Scenario: Filesystem alias escapes the root
- **WHEN** a direct, intermediate, or chained filesystem alias resolves an import target outside the canonical configured root
- **THEN** the resolver rejects the import before reading source text
- **AND** reports a permission-denied resolution failure

#### Scenario: Resolver root is itself an alias
- **WHEN** the configured resolver root contains filesystem aliases
- **THEN** containment is evaluated against the root's canonical filesystem identity
- **AND** valid descendants retain canonical root-relative logical names

#### Scenario: Missing or unreadable target
- **WHEN** an otherwise valid relative import target is missing or unreadable
- **THEN** the resolver preserves the relevant filesystem error
- **AND** compilation reports the normal missing-import diagnostic

#### Scenario: Lexically invalid import
- **WHEN** an import request is absolute or contains an explicit parent component
- **THEN** the resolver rejects it before filesystem access
- **AND** canonical containment does not broaden the portable relative-import syntax
