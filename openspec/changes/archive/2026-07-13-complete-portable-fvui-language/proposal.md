## Why

FVision's current text DSL proves the semantic approach but still exposes only a subset of the widget library, performs mostly one-time string-backed binding, and has no frozen cross-language contract. Before Rust-specific compile-time generation or the Python, MISRA-C++, and Ada ports begin, `.fvui` needs a complete, language-neutral 1.0 definition that every port can consume with equivalent behavior.

## What Changes

- Define `.fvui` as the canonical portable UI source language, independent of Rust builders, macros, and runtime implementation details.
- Add a versioned grammar, fixed portable value types, normalized semantic model, source diagnostics, and shared valid/invalid conformance fixtures.
- Extend components with typed directional properties, pure deterministic expressions, one-way and two-way bindings, typed host actions, imports, and the existing default `@children` projection.
- Add declarative coverage for FVision's stable general-purpose controls, including model-backed list/tree controls and conditional UI, while keeping specialized utility dialogs action-driven rather than ordinary child nodes.
- Add retained reactive updates so property changes update only affected control, layout, or conditional subtrees without reparsing or remounting the entire document.
- Add a portable custom-control registration and schema boundary so applications can use the same named extension in every conforming port.
- **BREAKING**: replace Rust-specific canonical DSL concepts such as `usize` and string-backed typed state with fixed, language-neutral value semantics; existing pre-release `.fvui` syntax and declarative data types may be tightened where required for a coherent 1.0 language.
- Decouple canonical `.fvui` completeness from the existing Rust macro DSL. Rust compile-time `.fvui` translation, generated component APIs, other-language generators, local assignment handlers, general scripting, and arbitrary visual repeaters remain separate future changes.

## Capabilities

### New Capabilities

- `fvui-language`: Portable `.fvui` grammar, types, expressions, modules/imports, component interfaces, normalized semantics, diagnostics, versioning, and cross-port conformance.

### Modified Capabilities

- `declarative-ui`: Complete standard-control lowering, typed reactive property bindings, typed host-action routing, conditional/model behavior, custom-control integration, and separation of canonical text semantics from language-specific authoring helpers.

## Impact

- Major changes under `src/declarative/`, with targeted integration in `src/app/`, retained widget mutation APIs, layout invalidation, command routing, and public exports.
- New portable language and conformance fixtures under the repository's data/test surface, plus migration of declarative examples to canonical `.fvui` 1.0.
- Existing Rust builder and macro APIs may require adaptation to the new typed semantic model but are not required to become the canonical or complete authoring surface in this change.
- No backend, terminal protocol, palette, or platform-driver redesign is included.
