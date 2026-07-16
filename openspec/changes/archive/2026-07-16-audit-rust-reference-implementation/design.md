## Context

The archived July 5 deep quality audit concluded that the Rust crate was in good
shape as a reference implementation and produced six findings. Its immediate
fixes and the accepted unsafe-boundary, Windows Unicode, and public-API
follow-ups are complete. The `WidgetNode` dispatch-hub observation remained an
explicit non-action pending evidence, while real-console validation remained a
host-testing concern.

The implementation has since grown substantially. The main additions are
retained constraint layout, resize stabilization, declarative component child
projection, a complete portable `.fvui` frontend and retained runtime, local
assignments, Cargo build-time translation, and typed generated Rust bindings.
These additions affect the exact areas most likely to create expensive
cross-language mistakes: state transactions, layout arithmetic, compiler
invariants, generated code, API contracts, performance scaling, and the
boundary between portable behavior and Rust implementation technique.

This change plans and executes an audit, not remediation. The audit must leave a
stable body of evidence that another session can turn into one or more focused
fix proposals without reconstructing what was observed.

## Goals / Non-Goals

**Goals:**

- Reconcile the July 5 findings and completed follow-ups against the current
  implementation.
- Review correctness, dangerous constructs, performance, style, API usability,
  maintainability, tests, specifications, and portability across the complete
  current Rust workspace.
- Give extra scrutiny to the post-audit layout, `.fvui`, retained-runtime,
  build-compiler, and typed-code-generation surfaces.
- Measure performance and scaling where practical, while clearly separating
  measurements from hypotheses.
- Determine whether portable behavior is sufficiently explicit for independent
  Python, MISRA-C++, and Ada implementations.
- Produce a complete `audit-report.md` whose findings are ranked, evidenced,
  reproducible where possible, and ready for later remediation planning.

**Non-Goals:**

- Fixing any finding during the audit, even when the fix appears local.
- Refactoring production or test code, changing APIs, or altering
  specifications to conceal an implementation mismatch.
- Adding permanent benchmark, fuzzing, profiling, or CI infrastructure.
- Completing real-host platform validation when the required host is not
  available.
- Designing or implementing the Python, MISRA-C++, or Ada ports.
- Treating coverage percentage, source-file size, or lint output alone as a
  defect.

## Decisions

### 1. Use the July 5 audit as a baseline, not a checklist to repeat blindly

The report will begin with a reconciliation table for findings F-001 through
F-006 and their follow-ups. Each item will be classified as still resolved,
regressed, superseded, still deferred, or requiring host validation.

The main review effort then follows the architectural delta since that audit.
This avoids spending equal time on mature unchanged code and newly introduced
high-risk machinery.

Alternative considered: start a completely fresh audit without consulting the
previous report. That would provide nominal independence but would waste
evidence, lose regression context, and encourage duplicate findings with
different names.

### 2. Keep the audit change strictly report-only

Tracked changes during apply are limited to the audit artifacts, task status,
and the concise `PORT_CONTEXT.md` completion record. Existing tests, static
analysis, examples, and temporary measurement programs may be run, but
production code, tests, dependencies, canonical specs, and permanent tooling
are not edited.

Every defect, missing test, documentation weakness, or straightforward cleanup
is recorded as a finding. This preserves an honest snapshot and allows
remediation to be grouped by risk and dependency afterward.

Alternative considered: retain the previous audit rule allowing tiny safe
fixes. That worked for isolated findings, but the current objective explicitly
separates audit, triage, and remediation sessions. Mixing them would make it
harder to compare evidence and review the eventual fixes independently.

### 3. Organize review into layered tracks

The audit uses the following tracks:

1. baseline reconciliation and repository-delta inventory;
2. validation gates and dependency/build configuration;
3. dangerous constructs and externally influenced failure paths;
4. retained runtime, state, focus, capture, command, and model correctness;
5. layout, rendering, resize, cursor, and backend behavior;
6. `.fvui` lexer/parser/resolver/semantic/normalization correctness;
7. build-time translation, generated Rust safety, determinism, and ABI
   compatibility;
8. performance and scaling;
9. API usability, consistency, style, comments, and architectural complexity;
10. tests, examples, specification alignment, and cross-language portability;
11. real-host validation matrix and final triage.

Review may proceed in parallel by track, but findings must be normalized into
one report format before completion.

### 4. Distinguish portable behavior from Rust-specific implementation quality

Each finding states whether it affects:

- portable FVision behavior that every implementation must preserve;
- the Rust public API or generated Rust API;
- Rust-only implementation quality;
- one platform backend;
- test/tooling quality; or
- future-port guidance only.

This prevents future standalone ports from copying Rust ownership, enum,
trait, module, or generated-code techniques merely because they appeared in an
audit finding. Conversely, a portable behavioral ambiguity cannot be dismissed
as a Rust refactoring concern.

### 5. Use a fixed finding and evidence schema

Every report finding includes:

- stable finding ID;
- P0 critical, P1 high, P2 medium, or P3 low severity;
- category and subsystem;
- confidence: confirmed, strong evidence, hypothesis, or manual-validation
  dependency;
- exact evidence, trigger, and impact;
- reproduction or measurement method where applicable;
- recommended action;
- remediation class: direct fix, focused refactor, design proposal,
  performance measurement, platform validation, or explicit no-action;
- cross-language relevance; and
- disposition/dependency ordering.

Observations that are not actionable still receive an explicit no-action
rationale if they are likely to be rediscovered.

### 6. Measure performance with scenario-based, disposable probes

Performance review covers both runtime and compiler paths.

Runtime scenarios include unchanged frames, localized property mutation, model
row/tree updates, focus and command routing, retained layout at increasing tree
sizes, resize bursts, damage generation, and backend diff output.

Compiler scenarios include increasing document/import sizes, parse and semantic
analysis, normalization, generated-source size, build-helper elapsed time,
Rust compilation cost of representative generated bindings, and startup
comparison between runtime-loaded and build-generated `.fvui`.

Measurements record release/debug mode, input size, repetitions, host, and
limitations. Temporary probes belong outside tracked source. Timing noise or
single-run differences are not findings without a defensible scaling or
user-visible effect.

Alternative considered: infer performance from call-path inspection alone.
Inspection remains useful for hypotheses, but the previous audit correctly
deferred `WidgetNode` restructuring because it lacked measured harm.

### 7. Treat generated code and build scripts as a trust boundary

The audit reviews source escaping, identifier planning, collision detection,
path/import handling, stale and partial output, deterministic generation,
generated invariant panics, runtime ABI checks, and adversarial document
shapes. It also reviews whether generated APIs preserve direction, type, root,
action, and model semantics without introducing a second runtime.

This track distinguishes malformed user-authored `.fvui` errors, internal
compiler invariant failures, and externally triggerable build failures.

### 8. Keep host-dependent validation explicit

Code review and cross-target compilation may identify risks for Windows native
console, Windows VT, Linux console/GPM, FreeBSD console/sysmouse, terminal
emulators, and custom embedded/LCD hosts. A claim requiring physical or
configured host behavior is labeled as a manual-validation dependency unless
captured evidence proves it.

The report includes a concrete matrix of commands, interactions, and expected
behavior for later host runs. Lack of host access is not itself a code defect.

### 9. Make the report the only audit deliverable

`audit-report.md` contains:

- executive summary and release/reference-implementation assessment;
- scope, methodology, repository delta, and limitations;
- validation and dependency gates;
- previous-finding reconciliation;
- review-track evidence;
- performance measurements;
- ranked findings;
- API/style and cross-language assessment;
- manual platform matrix;
- no-action decisions; and
- remediation batches in dependency order.

The report must contain no placeholders when the change is marked complete.
Later changes may quote or link its findings, but fixes are not hidden in this
audit.

## Risks / Trade-offs

- **[The audit becomes too broad to finish]** → Use the post-July delta to
  prioritize depth, record coverage by track, and make limitations explicit.
- **[Reviewers produce duplicate or contradictory findings]** → Normalize all
  findings through the fixed evidence schema and reconcile them before final
  triage.
- **[Timing measurements are noisy or host-specific]** → Record methodology,
  repeat measurements, prefer scaling evidence, and label uncertain results as
  hypotheses.
- **[Report-only discipline leaves obvious bugs unfixed temporarily]** → Mark
  severity clearly and stop the audit early only for a P0 issue requiring
  immediate user attention; remediation still receives a separate change.
- **[Rust details leak into future-port requirements]** → Tag every finding by
  portability scope and compare behavioral claims with canonical OpenSpec.
- **[Cross-platform code cannot be fully verified locally]** → Use source
  review and target compilation where available, then provide a precise manual
  validation matrix.
- **[Large files are mistaken for architectural defects]** → Require evidence
  of correctness risk, change friction, duplication, or measured cost before
  recommending a split.

## Migration Plan

1. Create the empty report structure and capture the repository/baseline
   inventory.
2. Run validation and static inventories without editing implementation files.
3. Execute each review track and collect evidence.
4. Normalize, deduplicate, and rank findings.
5. Produce remediation batches and the manual-host matrix.
6. Complete the report, update `PORT_CONTEXT.md`, validate OpenSpec, and
   archive the audit.
7. Start separate exploration/proposal sessions for accepted remediation
   batches.

Rollback is simply removal of the active audit change before archive; the audit
does not alter runtime behavior.

## Open Questions

None. The audit scope, report-only boundary, evidence model, and separation from
later remediation are intentionally fixed before apply.
