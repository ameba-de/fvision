# Rust Reference Implementation Audit Report

Change: `audit-rust-reference-implementation`  
Status: Complete  
Audit date: 2026-07-16  
Audited commit: `b18287f55f977d22e23cb18d9c9e54a9ccb0471e`

## Executive Summary

The Rust workspace remains a strong reference-implementation candidate, but the
audited snapshot should not yet be frozen as the behavioral reference for the
independent Python, MISRA-C++, and Ada implementations.

The normal quality gates are healthy: formatting, debug and optimized tests,
strict Clippy, warning-denied rustdoc, generated-example execution, and
workspace coverage all pass on the audit host. Rendering and retained-update
tests provide good evidence that unchanged and localized updates stay
localized. The build compiler publishes generated output atomically and the
runtime-loaded and generated Rust paths share one retained implementation.

The audit nevertheless confirmed one P1 correctness defect and five P2
correctness, portability, bounded-failure, or performance defects:

1. a failed retained dependency evaluation can leave the initiating property
   committed, violating the specified atomic host-property transaction;
2. the filesystem source resolver can escape its configured root through a
   symlink;
3. valid but deeply nested UI/component/import structures can abort the process
   with stack overflow instead of producing a bounded diagnostic;
4. iterating rows of a zero-width public `Surface` panics;
5. a supported custom-host/no-OS target does not compile because FreeBSD layout
   declarations use target-specific `libc` aliases unconditionally; and
6. component property defaults are prepared with a confirmed quadratic
   repeated-pass algorithm.

The first five affect portable behavior or the promised custom-host boundary
and should be fixed before Rust is declared the stable behavioral reference.
The quadratic default preparation should be fixed before large generated
components become an established performance contract. Release metadata is
also not ready: publication is disabled, the declared LGPL license conflicts
with the currently recorded GPLv3/commercial plan, and MSRV/repository/readme
metadata is absent.

No P0 issue was found. No new unsafe/FFI invariant regression was found. The
remaining `Application` compatibility surface and `WidgetNode` dispatch hub are
recorded as deliberate non-blocking design debt rather than defects.

## Scope

The review covered:

- the July 5 audit findings and their completed follow-ups;
- workspace configuration, dependencies, release metadata, tests, coverage,
  lints, docs, generated examples, and target-specific compilation;
- Unix, Windows, Linux-console, FreeBSD-console, GPM, sysmouse, capability, and
  local-time unsafe/FFI boundaries;
- externally influenced panic, indexing, arithmetic, recursion, filesystem,
  import, and output-publication paths;
- `Application`, `Root`, `WidgetNode`, focus, capture, modal/modeless lifetime,
  commands, editors, models, and retained state;
- constraint layout, rendering, damage, resize stabilization, software cursor,
  palettes, and backend diff output;
- the portable `.fvui` lexer, parser, source resolver, semantic analysis,
  normalization, retained lowering, local assignments, actions, models, and
  child projection;
- Cargo build translation, generated source, typed Rust bindings, naming,
  conversions, invariant failures, and compatibility versions;
- runtime/compiler scaling with disposable probes; and
- API consistency, module complexity, comments, specifications, future-port
  guidance, and real-host validation needs.

This change is report-only. It did not edit production code, tests, manifests,
dependencies, canonical behavior specs, examples, or permanent benchmark
infrastructure.

## Methodology

Evidence came from four sources:

1. existing debug/release tests, lints, docs, examples, and coverage;
2. source and specification inspection, including the archived July 5 report;
3. disposable release-mode probes under `/tmp/fvision-audit-probe`; and
4. available cross-target compilation on the installed
   `wasm32-unknown-unknown` target.

Timing probes ran on the same process for repeated runtime operations where
possible. Generated Rust compilation used a shared warmed target directory so
the reported increasing-input comparisons do not primarily measure dependency
compilation. Timings are useful for scaling shape, not portable absolute
budgets.

## Finding Schema

Every finding records:

- stable ID;
- severity: P0 critical, P1 high, P2 medium, or P3 low;
- category and subsystem;
- confidence;
- exact evidence and trigger;
- observed result separately from inferred impact;
- recommendation;
- remediation class;
- portability scope; and
- disposition/dependency order.

Host-dependent concerns without captured evidence are listed in the manual
matrix, not reported as confirmed defects.

## Repository And Tool Context

| Item | Value |
| --- | --- |
| Host | macOS Darwin 25.5.0, arm64 |
| Rust | `rustc 1.96.0 (ac68faa20 2026-05-25)` |
| Cargo | `cargo 1.96.0 (30a34c682 2026-05-25)` |
| Installed targets | `aarch64-apple-darwin`, `wasm32-unknown-unknown` |
| Workspace resolver | Cargo resolver 3 |
| Workspace members | `fvision`, `fvision-build`, generated build fixture, generated example |
| Cargo features | no crate-defined feature matrix |
| Main dependencies | `libc 0.2.186`, `unicode-segmentation 1.13.3`, `unicode-width 0.2.2` |
| Windows dependency | `windows-sys 0.59.0` with console/input features |
| Duplicate dependencies | none reported by `cargo tree -d` |
| Optional audit tools | `cargo-llvm-cov` available; `cargo-deny`, `cargo-audit`, `cargo-machete`, and `cargo-geiger` not found |
| Total Rust source | 115,185 lines under `src` and `fvision-build/src` |
| Production Rust source | approximately 85,915 lines after excluding primary test modules |

Largest modules:

| Module | Lines | Role |
| --- | ---: | --- |
| `src/widgets/tests.rs` | 17,412 | widget regression suite |
| `src/widgets/widget_node.rs` | 6,015 | widget enum dispatch/state hub |
| `src/declarative/fvui/retained.rs` | 5,017 | retained portable runtime/lowering |
| `src/declarative/tests.rs` | 4,441 | native declarative tests |
| `src/backend/tests.rs` | 4,192 | backend/input/render tests |
| `src/widgets/root.rs` | 3,507 | retained root/render/event ownership |
| `src/core/theme.rs` | 3,246 | themes and palettes |
| `src/app/mod.rs` | 2,846 | application facade and dialogs |
| `src/widgets/editor.rs` | 2,609 | editor and syntax highlighting |
| `src/app/tests.rs` | 2,429 | application regressions |
| `src/declarative/ui.rs` | 2,285 | Rust-native declarative UI |
| `src/backend/unix.rs` | 2,103 | Unix terminal/session backend |
| `src/declarative/fvui/semantic.rs` | 2,072 | portable semantic analysis |
| `src/declarative/runtime.rs` | 2,056 | native declarative runtime |
| `fvision-build/src/codegen/bindings.rs` | 1,288 | typed generated Rust bindings |

## Architectural Delta Since July 5

The post-audit implementation added:

- retained row/column/grid constraint layout, margins, alignment, visibility,
  size targets, weighted spacers, and responsive top-level sizing;
- terminal resize quiet-period stabilization and host-default blanking;
- component child projection with `@children`;
- a canonical portable `.fvui 1.0` source model with imports, diagnostics,
  typed declarations, expressions, components, actions, bindings, conditionals,
  models, layout metadata, and conformance fixtures;
- retained `.fvui` transactions, local assignments, typed action dispatch,
  custom-control factories, and incremental list/tree model updates;
- Cargo build-time translation with import tracking, deterministic generated
  source, output hashing, and atomic publication; and
- typed generated Rust bindings for roots, properties, actions, models, and
  dispatch outcomes.

The delta is large enough that the July 5 conclusion could not simply be
carried forward without rechecking the new trust boundaries.

## Validation Gates

| Gate | Result | Notes |
| --- | --- | --- |
| `cargo fmt --all -- --check` | Passed | No formatting delta. |
| `cargo test --workspace --all-targets --all-features` | Passed | 948 root tests, 10 `hello_window` tests, 17 build-helper tests, 7 fixture tests, and examples. |
| `cargo test --release --workspace --lib --all-features` | Passed | Optimized root/build/fixture libraries passed. |
| `cargo clippy --workspace --all-targets --all-features -- -D warnings` | Passed | No warning or Clippy finding. |
| `RUSTDOCFLAGS='-D warnings' cargo doc --workspace --no-deps --all-features` | Passed | Public docs build cleanly. |
| `cargo run -p fvision-fvui-build-example` | Passed | Printed `mounted 1 generated component(s): Typed at Rust compile time`. |
| `cargo llvm-cov --workspace --all-targets --all-features --summary-only --quiet` | Passed | 81.74% line, 80.48% function, 80.74% region; branch coverage unavailable. |
| `git diff --check` | Passed | Checked before report writing and again at completion. |
| `cargo check --workspace --all-features --target wasm32-unknown-unknown` | Failed | Confirmed F-105 in unconditional FreeBSD C layout aliases. |

The single coverage-only ignored test is
`widgets::tests::timed_dialog_expands_close_gadget_for_two_digits`.
Instrumentation can consume a full second before the first render and alter the
deliberately live countdown assertion. It remains active in normal tests.

Selected coverage values:

| Module | Line coverage | Interpretation |
| --- | ---: | --- |
| workspace total | 81.74% | healthy overall, not a release criterion by itself |
| `src/app/mod.rs` | 61.94% | facade/error/host branches remain expensive to synthesize |
| `src/backend/unix.rs` | 31.13% | native host/error paths require platform evidence |
| `src/core/event.rs` | 22.22% | simple data surface; percentage overstates risk |
| `src/widgets/widget_node.rs` | 57.16% | much behavior covered indirectly through widget/root tests |
| `src/declarative/fvui/retained.rs` | 83.91% | strong normal-path coverage; audit found missing failure atomicity |
| `fvision-build/src/codegen/bindings.rs` | 89.53% | strong generated-binding coverage |
| `src/renderer.rs` | 96.21% | diff/render core strongly covered |

No invasive production hooks are recommended merely to increase these
percentages.

## Previous Audit Reconciliation

| Previous item | Current classification | Evidence |
| --- | --- | --- |
| F-001 unsafe invariants implicit | Resolved and still holding | Current unsafe blocks/wrappers have local `SAFETY:` explanations; ownership/restoration guards remain. |
| F-002 Windows native non-BMP policy | Source/test resolved; real-host validation pending | Native `CHAR_INFO` conversion now has an explicit fallback policy and Windows-only tests. |
| F-003 top-level close cache/focus cleanup | Resolved | Regression coverage remains and root cache paths were re-reviewed. |
| F-004 editor display-width rescanning | Resolved | Current editor carries display position through drawing; no repeat prefix scan was found. |
| F-005 broad `Application` API | Improved, still deliberate compatibility debt | Request objects, primary prelude, runtime `.fvui`, and generated bindings provide clearer preferred paths. |
| F-006 `WidgetNode` dispatch hub | Still explicit no-action | File grew to 6,015 lines, but cache/damage tests and simple scaling probes do not show a dispatch bottleneck. |

The previous real-host queue remains relevant. New `.fvui`, resize blanking,
typed generated bindings, and custom-host zero-dimension scenarios have been
added to the matrix below.

## Dangerous Constructs And Failure Boundaries

### Unsafe And FFI

Production unsafe remains concentrated in expected boundary modules:

- `backend/unix.rs`: signal/self-pipe, fd ownership, `poll`, termios, terminal
  size, reads, Linux modifier ioctl;
- `backend/windows.rs`: Win32 handles, modes, tagged `INPUT_RECORD` unions,
  cursor, palette, and screen-buffer APIs;
- `backend/linux_console.rs` and `backend/freebsd_console.rs`: keyboard
  mode/keymap ioctls and restoration;
- `backend/gpm.rs` and `backend/sysmouse.rs`: tty probing, socket/packet and
  ioctl integration;
- `backend/capabilities.rs`: `ttyname_r`;
- `widgets/file_dialog_support.rs` and `widgets/status_views.rs`:
  `localtime_r` with `MaybeUninit`.

The audit found:

- local safety comments at union, pointer, initialized-storage, and C-string
  boundaries;
- best-effort drop restoration for termios, keyboard modes, console modes,
  cursor, palette, alternate screen, mouse/focus/paste reporting, autowrap, and
  sysmouse level;
- bounded packet reads and tests for GPM/sysmouse parsing; and
- error propagation for externally failing host calls.

No new unsafe finding is recorded. Real-host restoration behavior remains a
manual validation dependency.

### Production Panics And Invariants

Reviewed non-test candidates fall into these classes:

- internal invariant after an explicit guard: editor undo stack, root damage
  list, render cache population, expression stack final value;
- programmer/API misuse: requesting `AutoHost` where no built-in host exists;
- generated compiler/runtime ABI disagreement: generated property/root/action
  and model invariants;
- grammar/normalization invariants following successful validation; and
- test-only helper/assertion code located in implementation modules.

No additional externally triggerable panic was confirmed except the explicit
zero-width and recursion findings below. `String` code-generation
`write!`/`writeln!` unwraps are infallible for `fmt::Write` on `String`.

### Filesystem And Generated Output

Build output uses a new temporary file, flush/sync, rename, content hash, and
tests for failed rebuild preservation and stale generated selection. Generated
source and typed names are deterministic and collision checked. The confirmed
filesystem issue is resolver root escape through symlinks, not output
publication.

## Findings

### F-101: Failed Reactive Evaluation Partially Commits State

- Severity: P1
- Category/subsystem: correctness; retained `.fvui` transactions
- Confidence: confirmed
- Evidence:
  - `src/declarative/fvui/retained.rs:1472`: `MountedFvui::transact`
  - the target property is inserted at line 1496 before dependent expressions
    are evaluated and applied;
  - disposable source defined `result = string(10 / self.divisor)` and changed
    `divisor` from 2 to 0;
  - observed result:
    `Err(Lowering("division by zero"))`, followed by
    `divisor == Ok(Int(0))`.
- Observed result:
  - the API reports failure, but the initiating retained property remains
    changed;
  - an earlier dependent target could also be applied before a later dependent
    fails.
- Impact:
  - violates `declarative-ui`'s requirement that host property changes are
    atomic;
  - callers cannot safely retry or reason that an error preserved prior state;
  - the same transaction machinery is used by host writes, generated setters,
    local assignments, and editable two-way paths.
- Recommendation:
  - stage all affected property values, binding evaluations, model/control
    mutations, and invalidation impact before commit, or implement complete
    rollback;
  - add failure regressions for host, generated, local-assignment, and two-way
    entry paths, including a failure after at least one earlier dependency was
    evaluated.
- Remediation class: focused correctness refactor
- Portability scope: portable required behavior; every implementation needs
  failure atomicity, though the staging technique is language-specific.
- Disposition: first remediation batch; reference-implementation blocker.

### F-102: Filesystem Resolver Root Can Be Escaped Through Symlinks

- Severity: P2
- Category/subsystem: correctness/security boundary; `.fvui` imports
- Confidence: confirmed
- Evidence:
  - `src/declarative/fvui/resolver.rs:74-102` rejects absolute and lexical
    `..` paths, then calls `read_to_string` on `root.join(relative)`;
  - a disposable resolver root containing `link -> outside-directory`
    successfully resolved `link/secret.fvui`;
  - observed output:
    `ESCAPED logical="link/secret.fvui" bytes=13`.
- Observed result:
  - `FileSourceResolver` reads a file outside the directory it documents as
    its root.
- Impact:
  - build scripts or runtime loaders can consume unintended files;
  - canonical identity, duplicate detection, dependency tracking, and
    diagnostics can describe the escaped file as if it were inside the root.
- Recommendation:
  - define the portable resolver-root and symlink policy;
  - canonicalize the configured root and existing resolved files, require the
    result to remain a descendant, and retain useful missing-import tracking;
  - add direct, nested, and symlink-chain escape tests.
- Remediation class: direct correctness fix plus small spec clarification
- Portability scope: portable import behavior; filesystem mechanics differ by
  implementation.
- Disposition: second remediation batch; reference-implementation blocker.

### F-103: Deep Valid Inputs Abort With Stack Overflow

- Severity: P2
- Category/subsystem: bounded failure/robustness; retained lowering and imports
- Confidence: confirmed
- Evidence:
  - release-mode nested `Column` documents prepared successfully through depth
    70 but aborted with `thread 'main' has overflowed its stack` at depth 80;
  - parse-only and semantic-analysis-only probes succeeded at depth 200,
    localizing the low-depth failure to retained lowering/construction/drop;
  - a linear import chain succeeded at 5,000 sources but aborted at 20,000;
  - recursive traversal is visible in retained `lower_nodes` and source
    compilation/import traversal.
- Observed result:
  - syntactically and semantically valid user-authored input can abort the
    process rather than return a diagnostic.
- Impact:
  - runtime loading and Cargo builds are vulnerable to accidental or
    adversarial deep input;
  - future ports could choose incompatible accidental limits unless the
    portable contract defines them.
- Recommendation:
  - define explicit portable limits for syntax nesting, component expansion,
    control depth, import depth/source count, and related diagnostic wording;
  - reject before recursive lowering/drop can exhaust the stack;
  - use iterative traversal where practical and test just-below/at/above each
    limit in runtime and build paths.
- Remediation class: design proposal followed by bounded-failure implementation
- Portability scope: portable language/tooling behavior.
- Disposition: second remediation batch; reference-implementation blocker.

### F-104: Zero-Width Surface Row Iteration Panics

- Severity: P2
- Category/subsystem: correctness/host portability; core surface
- Confidence: confirmed
- Evidence:
  - `src/core/cell.rs:156-158` calls
    `self.cells.chunks(self.size.width as usize)`;
  - `Surface::new(Size::new(0, 5)).rows().count()` panics because slice chunk
    size must be non-zero.
- Observed result:
  - a public surface with width zero can be constructed, but its public row
    iterator panics.
- Impact:
  - custom outputs commonly iterate rows;
  - transient minimized/initial sizes and embedded/LCD hosts can report an
    empty axis;
  - the memory backend did not expose the panic because it clones the surface,
    while row-oriented outputs can.
- Recommendation:
  - define row semantics for `0xN`, `Nx0`, and `0x0`;
  - make `rows()` non-panicking and normalize or ignore invalid transient host
    resize dimensions at the application/backend boundary;
  - add custom-output tests for all empty-axis combinations.
- Remediation class: direct correctness fix
- Portability scope: portable core/host contract.
- Disposition: second remediation batch; reference-implementation blocker.

### F-105: Advertised Custom-Host Target Does Not Compile

- Severity: P2
- Category/subsystem: portability/build; backend boundary
- Confidence: confirmed
- Evidence:
  - `cargo check --workspace --all-features --target wasm32-unknown-unknown`
    fails in `src/backend/freebsd_console.rs:20-29`;
  - `libc::c_uint`, `c_uchar`, and `c_ushort` are not available for the
    no-OS target;
  - the FreeBSD layout structs are compiled unconditionally even though their
    ioctl implementation is host-gated;
  - `backend-hosts` and `quality-portability` explicitly preserve custom and
    embedded host integrations.
- Observed result:
  - a non-Unix/non-Windows target cannot compile the library far enough to use
    only custom input/output drivers.
- Impact:
  - contradicts the documented custom-host boundary;
  - blocks plausible embedded, GUI-shell, and WebAssembly-style hosts from
    reusing the portable core.
- Recommendation:
  - use portable `core::ffi`/`std::ffi` layout aliases where appropriate or
    cfg-gate FreeBSD-only layout declarations;
  - add a no-built-in-host compile gate in CI, using wasm or another maintained
    target;
  - keep `AutoHost` unsupported at runtime while allowing explicit custom
    drivers to compile.
- Remediation class: direct portability fix plus compile-gate coverage
- Portability scope: Rust implementation of a portable host capability.
- Disposition: second remediation batch; reference-implementation blocker.

### F-106: Component Default Preparation Is Quadratic

- Severity: P2
- Category/subsystem: performance; retained `.fvui` component preparation
- Confidence: confirmed
- Evidence:
  - `src/declarative/fvui/retained.rs:2105-2114` performs
    `component.properties.len()` full passes over every property;
  - release-mode equivalent runtime/generated preparation measurements:

| Properties | Runtime-loaded prepare | Build-generated prepare |
| ---: | ---: | ---: |
| 10 | 0.212 ms | 0.072 ms |
| 100 | 1.803 ms | 1.257 ms |
| 200 | 5.678 ms | 4.357 ms |
| 300 | 10.648 ms | 9.206 ms |
| 500 | 26.998 ms | 24.222 ms |
| 1,000 | 96.196 ms | 90.185 ms |
| 2,000 | 371.260 ms | 358.629 ms |

- Observed result:
  - both runtime and generated paths show the same approximately quadratic
    retained-mount cost; generation removes frontend work but not the repeated
    default evaluation.
- Impact:
  - large reusable components can add visible startup/mount latency;
  - repeated evaluation can also obscure deterministic dependency/cycle
    semantics.
- Recommendation:
  - derive a dependency order for acyclic defaults or use a changed-dependency
    work queue;
  - reject cycles during semantic analysis with source diagnostics;
  - evaluate each acyclic default once and retain parity between runtime and
    generated paths.
- Remediation class: focused performance/correctness refactor
- Portability scope: expected portable scaling and cycle behavior; algorithm is
  implementation-specific.
- Disposition: third remediation batch; should be fixed before large-component
  behavior is treated as stable.

### F-107: Release Metadata Does Not Match The Intended Product

- Severity: P3
- Category/subsystem: release readiness/documentation; Cargo workspace
- Confidence: confirmed
- Evidence:
  - root and `fvision-build` manifests declare `LGPL-2.1-or-later` and
    `publish = false`;
  - no `rust-version`, repository, homepage, documentation, readme, or license
    file is configured;
  - the recorded product direction is GPLv3 for Rust/Python with a separate
    commercial license, while MISRA-C++ and Ada are commercial-only.
- Observed result:
  - the source tree cannot yet be treated as release metadata for the intended
    licensing/distribution model.
- Impact:
  - package consumers and future port work can derive the wrong legal and MSRV
    assumptions;
  - reproducibility depends on an informal Rust-version convention.
- Recommendation:
  - make an explicit licensing decision, add the corresponding license files,
    set MSRV/toolchain policy, and complete package metadata when publication
    planning begins.
- Remediation class: release-policy proposal
- Portability scope: Rust packaging plus cross-project licensing guidance.
- Disposition: non-runtime release blocker; schedule after correctness batches
  and before public release.

## Performance Evidence

### Rendering And Interaction

Existing regressions provide stronger evidence than noisy terminal timing for
the current hot path:

- unchanged cached frames reuse the prior surface;
- ANSI diff output emits zero cells/bytes for an unchanged frame;
- cursor-only updates do not redraw the frame;
- focus changes damage only the affected controls in representative tests;
- top-level movement/close produces exact cached/full-render equivalence;
- damage regions are capped and coalesced; and
- model row/tree mutations and independent retained property updates are
  localized by revision/dependency indexes.

No measured reason was found to restructure `WidgetNode` dispatch or add a
global widget-path index now.

### Portable Frontend Scaling

Simple sibling controls scaled approximately linearly:

| Sibling controls | Source size | Mean prepare time |
| ---: | ---: | ---: |
| 100 | 2.9 KiB | 0.631 ms |
| 1,000 | 30.8 KiB | 5.948 ms |
| 5,000 | 162.8 KiB | 30.668 ms |
| 10,000 | 327.8 KiB | 61.992 ms |

Import chains also scaled roughly linearly before the bounded-failure problem:

| Imports | Mean compile time |
| ---: | ---: |
| 100 | 0.136 ms |
| 500 | 0.715 ms |
| 1,000 | 1.509 ms |
| 2,000 | 4.183 ms |
| 5,000 | 15.183 ms |

At 20,000 imports the process aborted with stack overflow, which is reported as
F-103 rather than a timing concern.

### Build Generation And Rust Compilation

Disposable generation measurements:

| Properties/controls | `.fvui` size | Generated Rust size | Build helper |
| ---: | ---: | ---: | ---: |
| 10 | 899 B | 48,172 B | 13.116 ms |
| 100 | 8,459 B | 252,948 B | 17.224 ms |
| 500 | 43,659 B | 1,173,526 B | 16.261 ms |

Warmed shared-target `cargo check` times for generated consumers:

| Properties/controls | Check time |
| ---: | ---: |
| 10 | 0.37 s |
| 100 | 0.58 s |
| 500 | 1.38 s |

Generated source growth is linear and expected for current typed bindings.
Build-helper time was flat enough in this sample. Rust compilation cost grows
with emitted API size, but no separate defect is recorded without a concrete
product-size budget. The confirmed retained default cost is F-106.

## Runtime, Layout, Compiler, And Generated-Code Assessment

### Runtime State And Interaction

Focus repair, pointer capture, modal/modeless lifetime, top-level close,
software pointer overlay, cursor focus gating, command availability, and
modeless command routing have substantial regression coverage. Observable list
and tree models maintain stable identity, revisions, subscriptions, targeted
updates, and checked mutation errors.

The principal state defect is F-101. Normal successful transactions avoid
unchanged writes, use dependency indexes, and share behavior with generated
setters; failure staging is the missing boundary.

Component scopes, instance isolation, action forwarding, child projection, and
local assignments follow normalized IDs and retained instance state. No second
runtime was introduced by code generation.

### Layout And Rendering

Measure/arrange code uses saturating arithmetic, deterministic weighted
redistribution, explicit min/preferred/max constraints, grid spans, margins,
alignment, collapsed visibility, and bounded top-level sizing. Tests cover tiny
and large viewports, focus eligibility, dialog resizing, localized page
changes, palette changes, movement, close, resize quiet periods, and
host-default blanking.

The public empty-surface contract is the confirmed gap. Real terminal resize
appearance remains host-dependent and belongs in the matrix.

### `.fvui` Frontend

Lexer/parser/semantic/normalization tests cover malformed syntax, Unicode,
escapes, comments, types, directions, assignments, bindings, action signatures,
models, components, source spans, deterministic normalized output, and shared
conformance fixtures.

Missing bounded-depth/source-count behavior and canonical symlink/root behavior
are specification gaps exposed by F-102/F-103. They should be made
language-neutral before independent ports select accidental policies.

### Build Compiler And Typed Rust

The build path:

- tracks entry/import files and missing imports;
- preserves previous generated output on failure;
- writes and renames atomically;
- hashes generated content;
- emits deterministic normalized documents and typed bindings;
- escapes source strings/Unicode through Rust string generation;
- plans Rust keyword/case/collision-safe names with diagnostics;
- preserves primitive, optional, enum, record, model, property-direction,
  action, root, factory, and raw-runtime surfaces; and
- checks helper/runtime codegen compatibility.

Generated invariant panics are limited to impossible generator/runtime
disagreement after a successful matching build. Malformed user source fails in
the frontend/build helper. Runtime and generated preparation share the same
retained state machine, which is good for semantic parity and also means
F-101/F-106 affect both paths consistently.

## API, Style, Complexity, And Documentation

The preferred user paths are now materially clearer:

- small root/prelude construction for imperative widgets;
- request-object APIs for dialogs and Rust-native declarative mounting;
- canonical runtime `.fvui` request/text/file preparation;
- optional Cargo build translation; and
- typed generated roots/properties/actions/models with raw retained escape
  hatches.

The `Application` facade still contains a broad compatibility/convenience
matrix. Removing it now would create churn without improving portable behavior.
Documentation and future ports should foreground the narrow request-object
paths and should not reproduce every Rust convenience overload.

Large modules mix responsibilities, especially `WidgetNode`, retained `.fvui`,
theme, root, and application code. The audit did not convert size into a
finding without a measured defect or recurring change failure. F-106 is a
specific call-path issue and can be fixed without a speculative module split.

Comments are strongest around unsafe boundaries, complex rendering/layout
algorithms, and public contracts. Some large dispatch/helper surfaces remain
laborious to read, but no stale comment or misleading public contract warranted
a separate defect beyond the import/custom-host/release findings.

Rust-specific concepts that future standalone ports should not copy blindly
include ownership/borrowing shapes, trait/prelude organization, Cargo build
scripts, generated Rust naming, enum-dispatch structure, and the compatibility
method matrix. Portable behavior that must be shared includes source grammar,
types, actions, transactions, failure atomicity, model identity, layout
rounding, import containment/limits, control behavior, themes, input semantics,
and custom-host capabilities.

## Test And Specification Assessment

High-risk behavior is covered through unit, integration, conformance,
generated-fixture, generated-example, compile-failure-style helper tests, and
manual host notes. Important gaps exposed by this audit are:

- failed dependent transaction rollback/staging;
- symlink-root containment;
- explicit nesting/import/source limits and diagnostics;
- zero-dimension surface/custom-host behavior; and
- a maintained no-built-in-host compile target.

Coverage is weakest where host APIs and failures require real consoles. Adding
unsafe mocks or performance hooks solely for percentage would be lower value
than the direct boundary tests and manual matrix.

Canonical specs align well with successful behavior, but currently
under-specify:

- atomic behavior when a dependent evaluation fails after the initiating write;
- canonical filesystem-root/symlink identity;
- resource and nesting limits; and
- empty-axis host/surface semantics.

These should be resolved as portable requirements, not Rust-only comments.

## Explicit No-Action Decisions

### `WidgetNode` Dispatch Hub

The file is large and central, but enum dispatch remains direct and predictable.
Localized render/update tests and simple scaling evidence do not show it as a
runtime bottleneck. Splitting or generating dispatch would create substantial
churn across behavior that is already tested. Revisit only with a concrete
feature-friction history or profile.

### `Application` Compatibility Matrix

The facade remains broad, but preferred request objects and preludes now exist.
Keep current Rust compatibility surfaces additive; do not make future ports
copy them. Treat documentation ordering, not deletion, as the current action.

### Invariant Panics

Internal guarded invariants and generated generator/runtime mismatch panics are
acceptable. Turning every one into a recoverable public error would obscure
programmer/compiler defects and complicate hot paths. Externally reachable
panics are instead addressed specifically by F-103/F-104.

### Coverage Percentage

Low-covered native host/error paths are not a reason to inject abstraction or
slow critical paths. Improve coverage when a concrete remediation naturally
creates a focused boundary test.

### Generated Source Volume

Typed generated source grows linearly and warmed Rust compilation cost rises
accordingly. Without a product budget or problematic representative application
this is expected cost, not a defect.

## Manual Platform Validation Matrix

| Host | Scenarios | Expected evidence |
| --- | --- | --- |
| Windows Terminal, VT output | auto-host selection; emoji/non-BMP; RGB palettes; Alt mnemonics; Ctrl/Shift function keys; mouse click/drag/wheel; rapid resize blank/repaint; generated `.fvui` sample | no truncation artifacts, correct palette restore, complete input records, stable resize |
| Windows native/classic console | `CHAR_INFO` fallback; 16-color palette setup/restore; cursor restore; key/mouse records; tiny/zero transient sizes; generated/runtime parity | visible fallback for unsupported cell symbols, no stale modes/palette/cursor |
| Linux terminal emulator | runtime/generated `.fvui`, all palettes, Unicode/fallback glyphs, resize quiet period, mouse, hotkeys | no layout/damage artifacts and correct default-background blanking |
| Linux virtual console with GPM | medium-raw keymap; Ctrl/Shift F1-F12; Shift arrows; Alt mnemonics; GPM pointer/click/drag/wheel; resize; restore after normal/error exit | correct modifiers and software cursor; keyboard/mouse/tty restored |
| FreeBSD terminal emulator | normal ANSI input/render, mouse, palettes, runtime/generated `.fvui` | same behavior as other capable terminal emulators |
| FreeBSD console with sysmouse | keymap Ctrl/Shift F1-F12; Ctrl PgUp/PgDn; Alt mnemonics; sysmouse pointer/click/drag/wheel; console glyph fallbacks; restore | keymap and mouse work when host daemon is configured; console state restored |
| macOS Alacritty and Terminal | known host-reserved Ctrl-Fn distinctions; palettes; runtime/generated `.fvui`; rapid horizontal/vertical resize; transparent/default background | library hotkeys work when terminal supplies them; resize stays blank/stable without forced black |
| Custom memory/embedded/LCD host | explicit custom input/output; no timed input; no blanking; software pointer; Unicode/fallback policy; `0xN`, `Nx0`, `0x0`; resize and periodic events | custom host compiles without built-in backend, no empty-size panic, immediate fallback behavior remains usable |

Platform claims should be updated only from captured native-host results. The
macOS audit host cannot replace Windows/Linux-console/FreeBSD-console runs.

## Remediation Batches

### Batch 1: Transaction Failure Atomicity

1. Specify full transaction failure atomicity.
2. Stage or rollback retained property/binding/model/control changes.
3. Add runtime/generated/local/two-way failure regressions.
4. Recheck success-path localization and unchanged reporting.

This batch is first because later `.fvui` work must be able to trust state after
an error.

### Batch 2: Portable Containment And Bounded Host/Input Behavior

1. Define resolver root/canonical/symlink behavior and fix F-102.
2. Define source/nesting/component/import limits and fix F-103.
3. Define empty-axis surface/resize semantics and fix F-104.
4. Restore no-built-in-host compilation and add a compile gate for F-105.

These can be separate OpenSpec changes if review size requires it, but their
shared outcome is a bounded portable/custom-host contract.

### Batch 3: Component Default Dependency Evaluation

1. Specify default dependency/cycle behavior.
2. Replace repeated full passes with dependency ordering/work queues.
3. Add scaling regressions and runtime/generated parity checks.

### Batch 4: Release Policy And Metadata

1. Decide and record actual license strategy.
2. Add license files and align all manifests/projects.
3. establish MSRV/toolchain policy;
4. complete repository/readme/documentation/package metadata.

### Batch 5: Real-Host Validation

Run the manual matrix after code stabilization. Record host configuration,
terminal/conhost versions, console fonts, daemon setup, exact commands, and
screenshots/logs for failures. Do not fold host-specific workarounds into
portable behavior without evidence.

## Reference-Implementation Readiness

Rust is architecturally suitable to remain the reference implementation:

- it has one portable normalized/retained semantic path;
- runtime loading and generated Rust share that path;
- tests and conformance fixtures are broad;
- rendering and incremental update behavior are well established; and
- the portable-vs-Rust-specific boundary is generally clear.

It is not yet ready to be frozen as the behavioral reference. The blockers are:

1. F-101 transaction failure atomicity;
2. F-102 import root containment;
3. F-103 bounded deep-input failure;
4. F-104 empty-axis surface behavior; and
5. F-105 custom-host target compilation.

F-106 is significant quality/performance debt and should be addressed before
large applications establish expectations. F-107 is required before release,
not before continued feature work.

After Batches 1-3 pass the existing gates and focused regressions, the Rust
implementation can reasonably serve as the behavioral source for standalone
ports, with native-host validation continuing as an explicit parallel track.

## Limitations

- No native Windows, Linux virtual-console/GPM, or FreeBSD console/sysmouse
  host was available during this audit.
- The installed no-OS target provided compile evidence but not a full embedded
  runtime.
- Performance measurements are from one Apple Silicon macOS host and establish
  scaling shapes rather than universal budgets.
- Supply-chain advisory/license scanners were not installed and were not added
  because this audit is report-only.
- No fuzzing campaign was added; adversarial behavior was sampled with focused
  disposable nesting/import/path probes.

## Repository Delta Verification

The audited implementation snapshot remained unchanged. Tracked edits produced
by this apply are limited to:

- this active OpenSpec change and its task completion state; and
- the concise completion entry in `PORT_CONTEXT.md`.

Disposable probes remain outside the repository under `/tmp`.
