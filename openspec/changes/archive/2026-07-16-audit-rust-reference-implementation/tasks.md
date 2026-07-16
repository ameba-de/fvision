## 1. Report Setup And Baseline

- [x] 1.1 Create `audit-report.md` with sections for executive summary, scope, methodology, limitations, repository delta, validation gates, previous-finding reconciliation, review tracks, performance evidence, findings, no-action decisions, platform matrix, and remediation batches.
- [x] 1.2 Record the audited commit, working-tree state, Rust/Cargo/tool versions, host OS/architecture, enabled features, workspace members, dependencies, source size, and largest production/test/generated modules.
- [x] 1.3 Summarize the architectural delta since the July 5 audit, emphasizing retained constraint layout, resize stabilization, portable `.fvui`, local assignments, build translation, and typed generated Rust bindings.
- [x] 1.4 Copy the fixed finding schema into the report and verify that the audit will change only OpenSpec artifacts, task checkboxes, `PORT_CONTEXT.md`, and disposable files outside tracked source.

## 2. Baseline Gates And Static Inventories

- [x] 2.1 Run workspace formatting, debug tests, release library tests, strict Clippy, warning-denied rustdoc, generated-example execution, coverage, and `git diff --check`; record exact commands, results, ignored tests, and environmental limitations.
- [x] 2.2 Inventory workspace dependencies, enabled target-specific features, build scripts, minimum-Rust assumptions, license/publish metadata, and optional external quality tools without adding dependencies or changing manifests.
- [x] 2.3 Inventory production `unsafe`, FFI calls, raw descriptors/handles, signal handlers, ioctls, union access, pointer conversion, `MaybeUninit`, and restoration guards by subsystem.
- [x] 2.4 Inventory production `panic!`, `unwrap`, `expect`, `unreachable!`, unchecked indexing, lossy casts, arithmetic conversions, recursion, and potentially unbounded loops or allocations.
- [x] 2.5 Inventory cfg-gated and target-specific code that is not compiled or exercised on the audit host and record the strongest available cross-target validation path.

## 3. Previous Audit Reconciliation

- [x] 3.1 Reassess F-001 unsafe-invariant documentation against all current production unsafe/FFI sites and classify the follow-up as resolved, regressed, or incomplete.
- [x] 3.2 Reassess F-002 Windows native-console non-BMP output after the Unicode fallback change and distinguish source/test evidence from pending real-host evidence.
- [x] 3.3 Reassess F-003 top-level close damage/focus cleanup and F-004 editor draw scaling against current code and regressions.
- [x] 3.4 Reassess F-005 public API breadth after the request-object/public-prelude work and the new runtime/generated `.fvui` APIs.
- [x] 3.5 Reassess F-006 `WidgetNode` dispatch-hub complexity using current size, call paths, duplication, change friction, and any available measurements rather than file size alone.
- [x] 3.6 Reconcile the previous real-host validation queue and identify which items remain relevant, were superseded, or gained new scenarios.

## 4. Dangerous Constructs And Failure Boundaries

- [x] 4.1 Review Unix terminal/session code for signal safety, descriptor ownership, poll/timeout behavior, raw-mode and alternate-screen restoration, resize behavior, error propagation, and documented unsafe invariants.
- [x] 4.2 Review Windows VT/native-console code for handle validity, mode/cursor/palette restoration, input-union tags, UTF-16 cell policy, timeout conversions, resize behavior, and documented unsafe invariants.
- [x] 4.3 Review Linux console, FreeBSD console, GPM, sysmouse, terminfo, capability probing, and local-time FFI for ioctl contracts, packet bounds/byte order, restoration, optional-capability behavior, and externally influenced assumptions.
- [x] 4.4 Classify every production panic/unwrap/expect/unreachable candidate as invariant-only, programmer error, recoverable input/host error, externally triggerable defect, or generated-code invariant.
- [x] 4.5 Review filesystem/import/build-output operations for path traversal, symlink/race assumptions, partial writes, stale output, resource cleanup, and diagnostic preservation.
- [x] 4.6 Review arithmetic, indexing, recursion depth, collection growth, Unicode width/grapheme handling, and tiny/huge dimension behavior for overflow, denial-of-service, or panic risks.

## 5. Runtime State And Interaction Correctness

- [x] 5.1 Trace `Application`, `Root`, and `WidgetNode` event/command routing for focus, modal/modeless lifetime, pointer capture, hover, close, command availability, callbacks, and stale widget IDs.
- [x] 5.2 Review retained property transactions for validation-before-write, atomic failure, changed/unchanged reporting, dependency ordering, cycles, two-way groups, conditional visibility, and layout invalidation.
- [x] 5.3 Review component expansion, lexical scopes, `@children` projection, local assignments, action forwarding, callback registration, and instance isolation for ownership or routing ambiguity.
- [x] 5.4 Review observable list/tree models for type identity, stable keys, shared identity, revisions, subscriptions, hierarchy/expansion operations, targeted refresh, and invalid mutation behavior.
- [x] 5.5 Review editor/input state for cursor export, focus gating, selection, undo/redo invariants, syntax-cache invalidation, scrolling, validation, and Unicode editing boundaries.
- [x] 5.6 Compare runtime-loaded and build-generated `.fvui` state transitions for representative property, model, layout, action, local-assignment, custom-control, and failure scenarios.

## 6. Layout, Rendering, Resize, And Backend Review

- [x] 6.1 Review measure/arrange algorithms for minimum/preferred/maximum constraints, fixed and weighted spacers, capped surplus redistribution, grids/spans, alignment, padding/spacing, hidden/collapsed state, and deterministic rounding.
- [x] 6.2 Exercise and inspect tiny, exact-fit, large, and rapidly changing viewport behavior for dialogs, windows, tabs, nested layouts, clipping, focus eligibility, and user-requested size preservation.
- [x] 6.3 Review render-cache invalidation, damage generation/coalescing, focus and cursor changes, software pointer overlay, theme/palette changes, top-level movement/close, and unrelated-region redraw.
- [x] 6.4 Review backend diff rendering, style caching, cursor-only updates, autowrap, default-background resize clearing, wide graphemes, fallback glyphs, and terminal capability gates.
- [x] 6.5 Review resize coalescing and quiet-period behavior for event starvation, stale layouts, redraw artifacts, periodic redraw interaction, custom drivers, and terminals without timed input.
- [x] 6.6 Record platform-dependent rendering/input observations as confirmed findings only when supported by captured evidence; otherwise add them to the manual matrix.

## 7. Portable `.fvui` Frontend And Retained Lowering

- [x] 7.1 Review lexer/parser behavior for malformed Unicode, escapes, comments, numeric boundaries, recovery, diagnostic spans, unsupported versions, and adversarial nesting or token counts.
- [x] 7.2 Review source resolution and imports for canonical identity, relative paths, cycles, duplicate sources, missing files, diagnostics, deterministic ordering, and bounded recursion.
- [x] 7.3 Review semantic analysis for declaration identity, name resolution, type checking, directions, bindings, local assignments, action signatures, model types, component recursion, and control-schema validation.
- [x] 7.4 Review normalization for deterministic IDs/order, complete semantic preservation, source spans, dependency graphs, two-way groups, layout metadata, and portable print/corpus stability.
- [x] 7.5 Review retained lowering for atomic preparation/mount, custom factories, root scoping, property/model initialization, control construction, command allocation, update adapters, and runtime error surfaces.
- [x] 7.6 Compare canonical OpenSpec and `.fvui` language/control documentation with implementation and conformance fixtures; record underspecified, Rust-specific, or contradictory behavior.

## 8. Build Compiler And Typed Generated Rust

- [x] 8.1 Review Cargo dependency tracking, import tracking, missing-import recovery, module naming, output hashing, atomic publication, stale-file selection, and multi-entry failure behavior.
- [x] 8.2 Review normalized-document emission for complete variant coverage, string/Unicode/source escaping, deterministic output, source spans, and resistance to generated Rust injection.
- [x] 8.3 Review typed name planning for Rust keywords, snake/camel conversion, unkeyed roots, namespace separation, generated prefixes/suffixes, second-order collisions, and diagnostics carrying both source spans.
- [x] 8.4 Review generated primitive/optional/enum/record/model conversions, property-direction surfaces, root caching, action callbacks, dispatch outcomes, custom factories, and raw escape hatches.
- [x] 8.5 Classify generated invariant panics and verify that malformed user input fails during frontend/build validation while runtime panics remain limited to impossible generator/runtime disagreement.
- [x] 8.6 Review `fvui_codegen_v1`/`v2` compatibility, helper/runtime version mismatch behavior, generated source visibility, and whether generated operations preserve one retained state machine.
- [x] 8.7 Assess generated API usability from an external crate: setup, builder flow, multiple roots, models, callbacks, dispatch, errors, raw interoperability, diagnostics, and documentation examples.

## 9. Performance And Scaling Evidence

- [x] 9.1 Define reproducible disposable runtime/compiler measurement inputs, repetitions, build modes, target directories, and acceptance limits without editing tracked benchmark or test source.
- [x] 9.2 Measure or instrument unchanged rendering, localized damage, property mutation, model row/tree mutation, focus/command routing, and backend diff output; record allocation/traversal evidence where practical.
- [x] 9.3 Measure retained row/column/grid layout and nested component trees at increasing sizes, including resize bursts and visibility/content changes, and identify scaling shape.
- [x] 9.4 Measure `.fvui` lex/parse/resolve/semantic/normalize behavior across increasing document, declaration, binding, model, nesting, and import-graph sizes.
- [x] 9.5 Measure generated source size, build-helper elapsed time, and Rust compilation cost for representative increasing typed-boundary documents using disposable output/target directories.
- [x] 9.6 Compare runtime-loaded and build-generated startup/mount costs for equivalent documents while separating parsing cost, Rust compilation cost, and retained mounting cost.
- [x] 9.7 Reconcile static hot-path hypotheses with measurements and convert unsupported concerns into explicit measurement follow-ups rather than confirmed findings.

## 10. API, Style, Complexity, And Documentation

- [x] 10.1 Review public construction, builder, request, setter, getter, error, identifier, command, model, driver, runtime `.fvui`, and generated `.fvui` APIs for consistency and unnecessary concept changes.
- [x] 10.2 Review crate/prelude/module exports and examples for a clear primary path, advanced escape hatches, accidental internals, and avoidable API matrix noise.
- [x] 10.3 Review large modules and call paths for mixed responsibilities, duplication, unnecessary abstraction, repeated traversal/conversion, and opportunities to simplify without assuming that size alone is a defect.
- [x] 10.4 Review comments and documentation for module purpose, public contracts, non-obvious invariants, complex algorithms, safety assumptions, and stale or narration-only comments.
- [x] 10.5 Review naming, error vocabulary, result/option conventions, ownership/lifetime ergonomics, and generated API style for internally inconsistent patterns that increase user learning cost.
- [x] 10.6 Identify Rust-specific conveniences that future standalone ports should not copy and portable behavior that needs stronger language-neutral specification.

## 11. Tests, Specifications, And Portability

- [x] 11.1 Map high-risk behavior to existing unit, integration, conformance, compile-failure, generated-fixture, example, and manual tests; identify meaningful negative and boundary gaps.
- [x] 11.2 Review tests for implementation coupling, duplicated assertions, weak or vacuous checks, ignored/platform-gated coverage, nondeterminism, and performance-distorting testability hooks.
- [x] 11.3 Review coverage by risk and subsystem rather than percentage alone, explaining important low-covered host/error paths and rejecting invasive low-value coverage work.
- [x] 11.4 Compare implementation and examples against every canonical OpenSpec capability touched by post-July architecture; record missing, contradictory, or accidentally Rust-specific requirements.
- [x] 11.5 Review assumptions about terminal families, locale, Unicode, filesystem conventions, byte order, integer widths, clocks, colors, keyboard/mouse encodings, and custom embedded/LCD hosts.
- [x] 11.6 Produce a concrete manual validation matrix for Windows VT/native console, Linux console/GPM, FreeBSD console/sysmouse, representative terminal emulators, and a fully custom memory/embedded-style host.

## 12. Finding Triage And Completion

- [x] 12.1 Normalize and deduplicate all observations into the fixed finding schema, assigning severity, confidence, subsystem, evidence, impact, recommendation, remediation class, portability scope, and disposition.
- [x] 12.2 Ensure every performance claim is measured or explicitly labeled a hypothesis and every platform claim is evidenced or labeled a manual-validation dependency.
- [x] 12.3 Record explicit no-action rationale for acceptable large modules, compatibility surfaces, invariant panics, coverage gaps, or architectural patterns likely to be questioned again.
- [x] 12.4 Group accepted findings into dependency-ordered remediation batches for direct fixes, focused refactors, design proposals, measurement work, and real-host validation.
- [x] 12.5 Complete the executive assessment of whether Rust is ready to remain the behavioral reference implementation and list any blockers separately from non-blocking quality debt.
- [x] 12.6 Remove all report placeholders, verify that no production/test/manifest/spec implementation files changed, and run final OpenSpec validation plus `git diff --check`.
- [x] 12.7 Update `PORT_CONTEXT.md` with the audit result, important findings, validation limitations, report location, and recommended next remediation session.
