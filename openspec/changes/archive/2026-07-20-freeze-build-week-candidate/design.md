## Context

The responsive `.fvui` Inspector, submission narrative, package scripts, and
human handoff material already exist. The repository is clean at the start of
this change, the `/feedback` identifier is recorded, and no library behavior is
known to require further work before packaging. A few active public documents
still call the Details checkbox a button or refer to the superseded
release-console concept.

The next stage builds no-rebuild packages on three native hosts. Those packages
must all identify one source revision, but a tracked document cannot contain
the hash of the commit that adds that same hash. Host validation and archive
checksums are also only known after the tracked candidate exists.

## Goals / Non-Goals

**Goals:**

- Make every active evaluator-facing claim match the accepted Inspector.
- Establish one clean tracked candidate before native package generation.
- Re-run the complete project gate after the last tracked edits.
- Generate revision, commit count, range statistics, provenance, and checksums
  from the frozen Git state rather than maintaining moving values by hand.
- Make it obvious that rehearsal artifacts from older revisions are not
  publishable.

**Non-Goals:**

- Change library, widget, declarative-language, renderer, palette, or backend
  behavior.
- Build or smoke-test the final macOS, Linux, or Windows package.
- Create GitHub, release, YouTube, Devpost, or legal-account artifacts.
- Commit generated `dist/` output or post-candidate host notes.
- Add a general release, signing, CI, or reproducible-build system.

## Decisions

### 1. The freeze commit is authoritative tracked state

The commit produced after this change is the candidate. From that point until
submission, package scripts must run against a clean checkout of that exact
revision. Any required tracked correction invalidates the candidate; the
correction is committed and this freeze gate is repeated.

An alternative was to commit host-validation results after packaging. That
would move repository HEAD away from the revision recorded in package names
and `BUILD-INFO.txt`, requiring another package cycle or ambiguous “code
candidate” and “documentation candidate” identities. Host results therefore
remain generated/external handoff evidence for this submission.

### 2. Do not write the candidate hash into tracked documentation

Tracked documents state the baseline, evidence method, and acceptance rules.
`evidence.sh`, `evidence.ps1`, and the package scripts read `HEAD` after the
candidate exists and record the full revision, short revision, eligible commit
count, range statistics, compiler, target, host, and package hashes.

This avoids a self-referential follow-up commit and makes each package's
provenance independently checkable against Git.

### 3. Public consistency is checked semantically, not by broad historical rewrite

The apply pass scans the root README and active `docs/build-week` material for
superseded Inspector/control terminology, placeholders, baseline claims,
platform statements, feedback-ID wording, and licensing statements. It edits
only active evaluator material. Historical `PORT_CONTEXT.md` entries, archived
OpenSpec changes, and Git history remain evidence and are not rewritten.

Repository and video placeholders remain because those URLs do not exist yet.
The feedback ID is expected to be present because it has already been supplied.

### 4. The final gate reuses the project's strongest existing checks

The candidate gate includes formatting, workspace/all-target/all-feature debug
and optimized tests, Clippy with warnings denied, rustdoc with warnings denied,
compile-focused public and custom-host checks already used by the project,
strict OpenSpec validation, `git diff --check`, and a package-input/secret scan.
The generated evidence script is run and compared with direct Git commands.

Native package execution is deliberately later because this host cannot
authoritatively validate all three target systems.

### 5. Rehearsal artifacts are disposable

`dist/` remains ignored. Before final packaging, outputs whose names identify a
revision other than the frozen candidate are removed or placed outside the
publication set. The existing macOS `fa1544f4` rehearsal must never be labeled
as the final evaluator package.

## Risks / Trade-offs

- **[A defect appears during native smoke testing]** -> Treat the candidate as
  invalid, make the smallest tracked fix, and repeat the full freeze gate and
  all affected packages.
- **[External host notes are lost]** -> Record package hashes and validation in
  the owner handoff records and release workspace immediately; package
  `BUILD-INFO.txt` remains the source for target/revision provenance.
- **[A placeholder is mistaken for missing candidate work]** -> Permit only the
  repository and public-video placeholders that necessarily depend on later
  account-controlled publication.
- **[The final gate consumes deadline time]** -> Keep it to existing commands
  and documentation checks; do not add architecture or product work.
- **[An obsolete archive is published accidentally]** -> Check every artifact
  filename and embedded full revision against the frozen candidate before
  publication.

## Migration Plan

1. Correct and scan active evaluator-facing documents.
2. Run the complete verification and evidence-consistency gate.
3. Record the accepted state in `PORT_CONTEXT.md` and archive this OpenSpec
   change.
4. Commit the archive and implementation together; that commit becomes the
   candidate unless the commit process itself reveals a defect.
5. Build all native packages from a clean checkout of that exact commit.

Rollback is a normal commit revert before packaging. After packages exist, any
tracked rollback or correction creates a new candidate and invalidates packages
from the prior revision.

## Open Questions

None. Repository publication, native host selection, video publication, legal
attestation, and final form submission remain explicit later handoff work.
