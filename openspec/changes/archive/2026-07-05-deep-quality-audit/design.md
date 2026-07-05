## Context

FVision has grown from platform/runtime exploration into a usable reference
crate with terminal backends, console-specific paths, a broad widget library,
theme/palette switching, declarative UI support, and substantial regression
coverage. The next language ports will inherit architectural decisions from
this Rust version, so a deep quality pass should look beyond ordinary lint
failures and ask whether the code is safe, portable, understandable, and stable
enough to serve as the reference.

The repository already has a `quality-portability` spec that says coverage is a
tool, render paths must avoid unnecessary work, and platform behavior needs
manual validation when automation cannot cover it. This change turns those
principles into a concrete audit workflow and output format.

## Goals / Non-Goals

**Goals:**

- Review the project from multiple expert angles: correctness, unsafe/FFI,
  host portability, rendering/event performance, API usability, complexity,
  regression coverage, and cross-language portability.
- Produce a durable audit report that can be archived with the change and used
  as input for follow-up OpenSpec changes.
- Make small low-risk fixes when they are obviously correct, well-scoped, and
  do not change public behavior.
- Identify large or design-sensitive work as follow-up proposals instead of
  mixing it into the audit.
- Keep the review useful for future ports by distinguishing behavior
  requirements from Rust-specific implementation details.

**Non-Goals:**

- Do not use this change as a broad refactor bucket.
- Do not redesign backends, widgets, declarative UI, palette handling, or public
  API unless the audit uncovers an urgent correctness/safety issue.
- Do not chase coverage percentages for their own sake.
- Do not add new runtime dependencies merely to run the audit.
- Do not require all manual platform testing to happen inside this change; when
  platform access is unavailable, record concrete manual validation tasks.

## Decisions

### Decision: Produce an archived audit report

The audit SHALL produce an `audit-report.md` artifact in the change directory.
That report is the primary deliverable, not an ad hoc chat summary.

Alternatives considered:

- Only fix issues found during review. Rejected because this loses context and
  makes it hard to separate accepted fixes from deferred design work.
- Put all findings directly into `PORT_CONTEXT.md`. Rejected because the context
  file is chronological memory, while the audit needs a structured review
  artifact.

### Decision: Use risk categories and disposition states

Every finding should have a category, severity, evidence, suggested action, and
disposition. Suggested categories:

- correctness
- unsafe/FFI
- portability
- performance
- API/usability
- maintainability/complexity
- test quality
- documentation/spec gap

Suggested dispositions:

- fixed in this change
- accepted follow-up
- documented/manual validation needed
- rejected/no action with rationale

This keeps the audit honest: an observation either becomes a fix, a follow-up,
or an explicit non-action.

### Decision: Audit tracks are ordered by risk, not source tree order

The apply pass should begin with gates and dangerous constructs, then move
through runtime correctness, rendering/performance, portability, API usability,
complexity, and tests. Source-tree order is useful for coverage, but risk order
finds sharper issues earlier.

### Decision: Small fixes are allowed, large fixes become follow-ups

Small fixes may be applied when they are clearly correct, covered by existing or
new focused tests, and do not change public behavior. Larger items should be
recorded as follow-up OpenSpec candidates, especially when they affect driver
contracts, widget dispatch architecture, damage tracking, public APIs, or
cross-language spec behavior.

### Decision: Tooling is evidence, not the whole review

The audit should run normal project gates and useful optional tools where
available, but tool output is not the audit. Manual code review is required for
unsafe blocks, FFI invariants, hot paths, and behavior/spec alignment.

Expected baseline gates:

- `cargo fmt --all --check`
- `cargo test --quiet`
- `cargo test --release --quiet`
- `cargo clippy --all-targets --all-features -- -D warnings`
- `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps`
- `openspec validate --all --strict`

Optional tools may be used if locally available and low-friction:

- coverage reports for weak behavior areas
- targeted benchmarks or timing probes for hot paths
- dependency/license/security scanners for dependency review

## Risks / Trade-offs

- [Risk] The audit discovers many findings and becomes too broad. →
  Mitigation: rank findings, fix only small low-risk items, and move large work
  into follow-up changes.
- [Risk] Review becomes Rust-internal and unhelpful to later ports. →
  Mitigation: label Rust-specific implementation findings separately from
  behavior/spec findings.
- [Risk] Tool-driven cleanup introduces churn without quality benefit. →
  Mitigation: require a risk explanation for fixes; leave low-value lint/style
  churn alone.
- [Risk] Performance concerns are guessed rather than measured. →
  Mitigation: distinguish proven hot-path issues from hypotheses and suggest
  measurement tasks when needed.
- [Risk] Platform-dependent findings cannot be verified immediately. →
  Mitigation: record exact manual validation steps and host requirements.
