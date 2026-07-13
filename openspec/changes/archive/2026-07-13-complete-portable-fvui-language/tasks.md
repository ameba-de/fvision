## 1. Freeze The `.fvui` 1.0 Contract

- [x] 1.1 Write the version-1 lexical and syntactic grammar, representative complete document, naming rules, portable type semantics, expression operator table, and explicit deferred-feature list.
- [x] 1.2 Define consistent standard control names, common properties, events, child rules, form sugar, and service-dialog exclusions for every stable general-purpose widget family.
- [x] 1.3 Create the shared valid, invalid, normalized, diagnostic, and runtime fixture directory structure with a manifest format that future ports can consume without Rust code.
- [x] 1.4 Add fixture-harness tests that enumerate every manifest entry, reject orphaned expectations, and compare diagnostic categories and spans independently of English message wording.

## 2. Source, Syntax, And Diagnostics

- [x] 2.1 Split the current parser module into source-table, span, diagnostic, lexer, syntax-tree, parser, and semantic-analysis modules without changing the existing public runtime path yet.
- [x] 2.2 Implement the `fvui 1;` header, Unicode lexical grammar, comments, escapes, fixed-width integer literals, recoverable parsing, and multi-file source diagnostics.
- [x] 2.3 Implement explicit imports and a source-resolver abstraction with filesystem, in-memory, logical-base-path, duplicate-source, missing-import, and import-cycle tests.
- [x] 2.4 Parse version-1 declarations for records, enums, components, directional properties, typed actions, root UI, controls, layouts, conditionals, bindings, event-to-action connections, and `@children`.
- [x] 2.5 Verify valid syntax fixtures and invalid lexical/parser fixtures, including unsupported versions and precise related-source spans.

## 3. Portable Types And Semantic Normalization

- [x] 3.1 Implement typed values for bool, signed 64-bit int, Unicode string, enum, optional, record, and observable model references with checked conversions and arithmetic.
- [x] 3.2 Implement declaration collection, import/name resolution, nominal type resolution, component dependency validation, scoped identity validation, and default `@children` projection analysis.
- [x] 3.3 Implement the pure expression parser and type checker for references, item fields, unary/binary operations, comparisons, booleans, string composition, conditionals, and documented conversion/formatting functions.
- [x] 3.4 Validate directional property writes, one-way expressions, two-way writable references, typed action calls and forwarding, model item access, and component instance assignments.
- [x] 3.5 Build the language-neutral normalized document with resolved integer IDs, source maps, desugared declarations, expression dependencies, action signatures, control references, and no Rust/runtime objects.
- [x] 3.6 Implement static cycle detection, explicit two-way equivalence groups, deterministic normalized printing, and conformance comparisons for equivalent syntax and rejected dependency graphs.

## 4. Schema-Driven Controls

- [x] 4.1 Implement portable control/property/event/child/layout schema types and a standard schema catalog with consistent common identity, help, enabled, visibility, and constraint properties.
- [x] 4.2 Add schemas and semantic validation for layouts, spacers, windows, dialogs, sections, text/labels, buttons, text and numeric inputs, dropdowns, and check/radio/multi-check clusters.
- [x] 4.3 Add schemas and semantic validation for editors, list and tree controls, progress and gauge controls, tabs/headless notebooks, scrolling controls, menus, and status surfaces.
- [x] 4.4 Desugar concise form declarations into the same standard labels, controls, layouts, validation metadata, and actions used by explicit control declarations.
- [x] 4.5 Implement the portable custom-control schema registry, namespaced type resolution, duplicate/conflicting schema checks, and missing-extension diagnostics.
- [x] 4.6 Add a canonical `.fvui` control-gallery fixture that exercises every standard family and validates its complete normalized schemas.

## 5. Static Retained Lowering And Atomic Mounting

- [x] 5.1 Lower normalized static layouts, controls, components, projected children, responsive shells, menus, and status surfaces into the existing retained widget tree with stable semantic identities.
- [x] 5.2 Implement standard control construction adapters and custom-control factories without putting authored string lookup or schema resolution on render/event hot paths.
- [x] 5.3 Add a request-oriented document compiler/mounter carrying source identity, resolver, initial typed properties, and extension registry while keeping self-contained runtime text/file conveniences.
- [x] 5.4 Make parse, import, semantic, component, schema, factory, and lowering failures atomic so the application root is unchanged on every failure path.
- [x] 5.5 Adapt tracked mounted field metadata to portable typed values and keep builder/macro-produced specs as explicitly Rust-native retained helpers with equivalent supported control behavior, without creating a second portable grammar.
- [x] 5.6 Verify static fixture rendering, focus traversal, commands, validation, responsive layout, custom controls, and no-partial-mount behavior with memory drivers.

## 6. Retained Properties, Bindings, And Actions

- [x] 6.1 Implement independent retained component instances with typed private/public property stores and host-readable/writable direction enforcement.
- [x] 6.2 Compile normalized expressions to compact runtime operations and build dependency-indexed update transactions with old/new comparison, coalescing, deterministic ordering, and a defensive evaluation limit.
- [x] 6.3 Implement standard/custom property mutation targets and classify updates as paint, measure/arrange, focus/input, model, or structural invalidation.
- [x] 6.4 Route editable widget changes through valid two-way bindings and verify conversion errors, equivalence propagation, focus preservation, and absence of feedback loops.
- [x] 6.5 Implement typed mounted action identities, arguments, host handler registration, component/action forwarding, and internal adapters from existing retained commands and richer control events.
- [x] 6.6 Add tests proving paint-only locality, targeted layout invalidation, independent component state, nested scopes, action typing, transaction ordering, and no whole-document remount on ordinary property changes.

## 7. Conditional And Model Dynamics

- [x] 7.1 Implement a retained conditional container that preserves both branch states while exposing only the active branch to layout, focus, input, and rendering.
- [x] 7.2 Bind conditional expressions into the dependency graph and test branch switching, focus repair, nested conditions, unchanged-condition stability, and localized damage/layout.
- [x] 7.3 Implement observable typed models with reset, insert, remove, replace, move, field-change, stable-key, subscription, and checked record-schema behavior.
- [x] 7.4 Adapt retained list controls to typed models with incremental visible-row, selection, scrolling, and stable-key behavior.
- [x] 7.5 Adapt retained tree controls to hierarchical typed models with incremental branch, expansion, selection, scrolling, and stable-key behavior.
- [x] 7.6 Add runtime conformance fixtures for property transitions, action emission, conditional switching, list/tree mutations, and retained state preservation.

## 8. Migration And Cleanup

- [x] 8.1 Migrate declarative examples and reusable test documents to self-contained or imported `.fvui` 1.0 files and add a runtime-loaded complete application example.
- [x] 8.2 Update `hello_window` with a `.fvui` 1.0 inspection path covering bindings, actions, conditions, models, custom controls, responsive layout, and all three palettes.
- [x] 8.3 Adapt or deprecate existing `FormState`, `UiSpec`, component, builder, macro, `UiSource`, and mounted APIs so string-backed compatibility helpers are not the canonical typed runtime.
- [x] 8.4 Remove the old headerless text parser and obsolete duplicated parser/lowering branches after all in-tree source is migrated.
- [x] 8.5 Update public module/function comments, rustdoc examples, the curated OpenSpec contract, and `PORT_CONTEXT.md` with the final language/runtime boundaries and deferred code-generation/local-assignment work.

## 9. Quality, Performance, And Portability Validation

- [x] 9.1 Run the entire shared `.fvui` conformance corpus and targeted parser, semantic, control, binding, action, condition, model, custom-control, and atomic-mount test suites.
- [x] 9.2 Add and run performance regressions proving unchanged frames allocate no reactive work, property updates avoid full-tree lookup/remount, model changes scale with affected rows/branches, and layout invalidation remains localized.
- [x] 9.3 Run formatting, full debug all-target tests, optimized library tests, strict Clippy, rustdoc warnings, diff checks, coverage review for new modules, and strict OpenSpec validation.
- [x] 9.4 Validate runtime-loaded `.fvui` manually in available terminal emulators and native Linux/FreeBSD/Windows consoles for focus, input, resize, palette switching, conditional state, models, and action dispatch; record unavailable-host follow-ups explicitly.
- [x] 9.5 Confirm every public standard control is represented by the canonical control catalog or intentionally documented as a host service/internal helper, and confirm every deferred feature remains outside the implementation.
