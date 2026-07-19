## Why

The Build Week inspector and submission materials are functionally complete,
but a few public descriptions still refer to superseded controls and an older
showcase concept. Before native evaluator packages are built, the repository
needs one clean, verified candidate whose revision can remain fixed across
macOS, Linux, and Windows packaging and whose generated evidence agrees with
Git history.

## What Changes

- Reconcile public README and Build Week material with the accepted `.fvui`
  Inspector, including the stateful Details checkbox and current product name.
- Scan submission-facing text for stale control, showcase, platform, licensing,
  baseline, feedback-ID, and evaluator-instruction claims.
- Define a final-candidate verification gate covering formatting, debug and
  optimized tests, strict linting and documentation, OpenSpec validation,
  repository cleanliness, generated Git evidence, and package-input review.
- Treat Git and package-generated `BUILD-INFO` / Build Week evidence as the
  authority for the candidate revision rather than embedding a
  self-referential commit hash in tracked documentation.
- Establish that no tracked change follows the candidate commit: package
  creation, checksums, and host validation are generated or external evidence;
  any discovered tracked defect invalidates the candidate and requires the
  freeze gate to run again.
- Identify existing rehearsal packages as obsolete so they cannot be confused
  with artifacts generated from the accepted candidate.
- Keep native package construction, host smoke testing, repository/release
  publication, video production, legal attestations, and Devpost submission
  outside this change.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `evaluation-package`: Require submission-facing material to match the
  accepted inspector and define a clean, reproducible, non-self-referential
  candidate freeze before evaluator packages are produced.

## Impact

This change affects the root README, `docs/build-week/*`, final verification
commands, generated Git-evidence inspection, `PORT_CONTEXT.md`, and the
evaluation-package specification. It does not change library behavior, public
APIs, the `.fvui` language, palettes, terminal drivers, package formats, or
dependencies.
