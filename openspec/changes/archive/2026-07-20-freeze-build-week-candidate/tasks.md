## 1. Reconcile Submission Material

- [x] 1.1 Update active public-facing documentation to describe the current Details checkbox and `.fvui` Inspector showcase accurately.
- [x] 1.2 Scan active submission documents for stale feature names, unresolved placeholders, inconsistent platform or license claims, and obsolete release-console wording while preserving historical engineering records.
- [x] 1.3 Confirm that allowed external-action placeholders for repository, packages, video, and submission metadata remain clearly identified rather than presented as completed work.

## 2. Verify the Candidate

- [x] 2.1 Run formatting, full debug and release workspace tests across all targets and features, Clippy with warnings denied, and rustdoc with warnings denied.
- [x] 2.2 Run the repository's compile-time `.fvui`, public API, custom-host, cross-target, strict OpenSpec, and package-input checks applicable on the current host.
- [x] 2.3 Generate Build Week evidence and verify its revision, commit count, diff summary, and recent history against direct Git queries.
- [x] 2.4 Scan candidate package inputs for secrets and ensure obsolete rehearsal artifacts are excluded from any publishable package set.

## 3. Freeze and Record the Candidate

- [x] 3.1 Update `PORT_CONTEXT.md` with the final verification results, generated-evidence procedure, and rule that any later tracked edit invalidates the candidate.
- [x] 3.2 Prepare this completed OpenSpec change for archive; the subsequent archive commit becomes the authoritative candidate revision.
- [x] 3.3 Keep native package builds, platform smoke-test notes, checksums, repository publication, video production, and legal submission actions external to the candidate commit while deriving every package from that exact clean revision.
