## 1. Retained Runtime Foundations

- [x] 1.1 Replace ambiguous root-wide initial-property matching with structured root-path/property targets while preserving unqualified single-root convenience.
- [x] 1.2 Add atomic errors and focused tests for missing, non-writable, type-mismatched, and multiply matched initial properties in runtime-loaded and compiled requests.
- [x] 1.3 Add hidden ID-based generated-support operations for property reads/writes, action registration, root resolution, dispatch, and model access without weakening the reflective public checks.
- [x] 1.4 Introduce `fvui_codegen_v2`, retain the compatibility check, and add matching/mismatched generated-runtime ABI compile tests.

## 2. Rust Name And Type Planning

- [x] 2.1 Split binding generation from normalized-document expression emission and build a deterministic per-entry Rust symbol/name plan.
- [x] 2.2 Implement snake-case, UpperCamelCase, Rust-keyword, and unkeyed-root mappings with diagnostics carrying both spans for every final-name collision.
- [x] 2.3 Compute portable nominal types reachable from direct root properties, actions, and model items, including recursive optional/record/model references.
- [x] 2.4 Add golden/determinism tests for declaration ordering, keywords, case collisions, multiple roots, imports, and byte-identical repeated generation.

## 3. Generated Values And Properties

- [x] 3.1 Emit public Rust enums and records with the specified derives, field/variant names, and document-local `UiValue` conversions.
- [x] 3.2 Emit primitive, optional, enum, record, and nested conversion paths with clear invariant diagnostics for impossible generated/runtime mismatches.
- [x] 3.3 Emit immutable and mutable direct-root component views that cache instance identity and expose direction-correct typed getters, setters, and callback registration surfaces.
- [x] 3.4 Verify setters use emitted semantic IDs and the existing retained transaction, including changed/unchanged results, bindings, conditionals, custom-factory failures, and no repeated string lookup.

## 4. Typed Preparation And Mounting

- [x] 4.1 Emit `UiBuilder`, `PreparedUi`, and owning `Ui` types that wrap the existing compiled request, prepared bundle, and mounted retained state.
- [x] 4.2 Generate root-specific builder initializers, resolve and cache every direct root exactly once after mount, and cover keyed, unkeyed, and multiple-root entries.
- [x] 4.3 Preserve custom native factory configuration and atomic preparation/mount failure through the typed builder.
- [x] 4.4 Change primary generated prepare/mount operations to typed wrappers and add explicit raw operations plus `as_mounted`, `as_mounted_mut`, and `into_mounted` escape hatches.

## 5. Typed Observable Models

- [x] 5.1 Emit typed list/tree row builders, typed model registration, and copyable document-specific model identities for every reachable `model<T>` property.
- [x] 5.2 Support concise one-property initialization and explicit registration of one model identity shared by several compatible root properties.
- [x] 5.3 Emit typed list and tree mutation views that delegate reset, insert, remove, move, replace, field, key, expansion, and hierarchy operations to `MountedFvui`.
- [x] 5.4 Test model type rejection, shared identity, list/tree kind errors, revisions/notifications, and targeted retained refresh against the generic runtime path.

## 6. Typed Actions And Event Routing

- [x] 6.1 Emit typed `on_<action>` adapters for every direct-root action, including primitive, optional, enum, and record parameters.
- [x] 6.2 Emit per-entry typed `Action` and `DispatchOutcome` enums and convert command and richer-control dispatch without losing unhandled or local-mutation outcomes.
- [x] 6.3 Test action forwarding, callback and returned-value agreement, duplicate root action names, argument order/types, local assignments, and synchronous non-reentrant behavior.

## 7. Integration, Documentation, And Quality Gates

- [x] 7.1 Expand the generated fixture to compile and execute all portable boundary types, property directions, multiple roots, typed models, callbacks, typed dispatch, imports, and custom controls.
- [x] 7.2 Add build-failure fixtures for name collisions, unsupported generated invariants, ambiguous raw initialization, and ABI mismatch without stale or partial output.
- [x] 7.3 Convert `examples/fvui_build` and `fvision-build` documentation to the typed builder/handle API while showing runtime loading and explicit raw escape hatches.
- [x] 7.4 Run formatting, debug and release workspace tests, strict Clippy, warning-denied rustdoc, generated-example execution, coverage analysis, and `git diff --check`; address regressions without slowing rendering/event hot paths.
- [x] 7.5 Update `PORT_CONTEXT.md`, complete every task checkbox, and strictly validate the active OpenSpec change and all curated specs before archiving.
