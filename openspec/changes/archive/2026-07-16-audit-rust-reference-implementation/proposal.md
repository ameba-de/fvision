## Why

The Rust implementation has changed substantially since the July 5 deep quality
audit, adding retained constraint layout, resize stabilization, a complete
portable `.fvui` frontend and runtime, build-time Rust translation, and typed
generated Rust APIs. Before Rust is treated as the behavioral reference for
independent Python, MISRA-C++, and Ada implementations, these new surfaces need
a deliberate second-generation audit for correctness, performance, safety,
portability, API consistency, and specification quality.

## What Changes

- Run a report-only expert audit of the current Rust reference implementation,
  using the archived July 5 audit and its follow-up changes as a baseline.
- Reconcile every previous finding and verify that completed dispositions still
  hold after subsequent architectural growth.
- Review dangerous constructs, retained runtime invariants, rendering and event
  hot paths, layout behavior, the portable `.fvui` compiler/runtime, generated
  Rust code, public APIs, tests, specifications, and host portability.
- Measure performance where practical and distinguish measured defects from
  hypotheses and host-dependent validation needs.
- Produce a durable `audit-report.md` with ranked findings, evidence,
  confidence, impact, suggested action, cross-language relevance, and explicit
  disposition.
- Organize proposed remediation into later OpenSpec change candidates in
  dependency order.
- Keep this change strictly report-only: no production fixes, opportunistic
  refactors, public API changes, or permanent benchmark infrastructure are
  included.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `quality-portability`: define a renewed reference-implementation audit,
  baseline reconciliation, evidence and confidence requirements, measured
  performance review, generated-code scrutiny, and strict separation between
  audit reporting and later remediation.

## Impact

- Adds an active OpenSpec audit plan and, during apply, an
  `audit-report.md` artifact containing the review evidence and findings.
- Reads the full Rust workspace, generated fixtures, examples, portable `.fvui`
  corpus, canonical specifications, and archived audit history.
- Runs existing validation, coverage, static-analysis, and targeted measurement
  commands; it may create disposable measurement artifacts outside tracked
  source.
- Does not change production code, public APIs, portable `.fvui` behavior,
  dependencies, generated output contracts, or platform drivers.
- Findings that require fixes, architecture changes, benchmarks, or real-host
  validation are deferred to separately proposed changes after the audit is
  archived.
