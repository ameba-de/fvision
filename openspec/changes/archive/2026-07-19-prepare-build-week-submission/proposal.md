## Why

FVision now has a substantial portable declarative UI toolchain, but the
repository does not yet give an evaluator a concise first-read explanation, a
focused runnable product experience, or downloadable demonstrations that can
be tested without rebuilding. The OpenAI Build Week deadline makes that
productization work urgent and provides a useful public-readiness milestone for
the unreleased Rust implementation.

## What Changes

- Add a focused, responsive `.fvui` showcase that is compiled to Rust during
  the build, uses generated typed bindings, and demonstrates local declarative
  state, typed host actions, runtime theme switching, and terminal resizing in
  one coherent application.
- Add a root README with a first-read example, architecture and portability
  overview, setup and testing instructions, supported-platform scope,
  licensing, and an accurate account of Codex/GPT-5.6 collaboration and human
  engineering decisions.
- Record the exact pre-submission baseline and eligible Build Week commit
  evidence, and prepare English Devpost copy plus a sub-three-minute narrated
  demonstration script and shot list.
- Add reproducible packaging for native macOS ARM64, static Linux x86-64, and
  native Windows x86-64 showcase executables, with licenses, build provenance,
  testing instructions, and SHA-256 checksums.
- Fix only build warnings or defects that prevent the documented showcase or
  artifact matrix from building and running cleanly, including the currently
  observed musl timestamp deprecation warning.
- Run final workspace, documentation, portability, artifact, licensing, and
  submission-readiness checks and record the outcome in `PORT_CONTEXT.md`.
- Keep repository publication, Devpost account actions, legal attestations,
  `/feedback` submission, voice recording, YouTube upload, and final form
  submission as explicit human-owned completion steps.

This change does not redesign dialog layouts, alter the declarative language,
add library features, broaden platform promises beyond verified targets, or
create the postponed cross-language manual. Visual/layout refinements noticed
while reviewing the showcase are follow-up OpenSpec changes unless they block
the required demonstration.

## Capabilities

### New Capabilities

- `evaluation-package`: Defines the focused showcase, public repository
  entrypoint, Build Week evidence, reproducible no-rebuild artifacts, and
  evaluator testing contract.

### Modified Capabilities

- `quality-portability`: Adds representative release-artifact construction and
  host-native validation expectations without redefining FVision as tied to a
  specific Linux C library or CPU architecture.

## Impact

- Adds a small build-compiled showcase workspace member and its `.fvui` source.
- Adds public-facing repository and submission-preparation documents.
- Adds artifact packaging scripts/configuration and local distribution output
  conventions; generated binaries remain release deliverables rather than
  source files unless explicitly chosen later.
- May make narrowly scoped warning or packaging fixes in platform-neutral
  library code, with normal regression coverage.
- Does not intentionally change public runtime APIs, widget behavior, palette
  values, terminal-driver contracts, or `.fvui` language semantics.
