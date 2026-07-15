## Why

Build-compiled `.fvui` currently avoids runtime parsing but still exposes component properties, actions, and models through string names, untyped `UiValue` values, and raw `MountedFvui` handles. Generating an idiomatic typed Rust boundary completes the compile-time integration and catches host/UI contract mistakes during compilation instead of during event dispatch.

## What Changes

- Generate one owning Rust `Ui` handle per compiled entry, with typed immutable and mutable views for each direct root component instance.
- Generate Rust enums, records, optional-value conversions, and typed observable-model helpers for portable types crossing a component/host boundary.
- Generate direction-aware property APIs: readable accessors for host-visible properties, setters and mount-time builder inputs for host-writable properties, and no host API for private properties.
- Generate typed action callbacks and a typed dispatch outcome so command-loop applications do not inspect `ActionId` or `Vec<UiValue>` values.
- Resolve generated bindings through compile-time component, property, action, and root-instance metadata instead of repeated runtime string lookup.
- Scope initial property overrides to a specific semantic root-instance path; retain unqualified initialization only as an unambiguous single-root convenience.
- Preserve explicit access to raw `MountedFvui` and configured custom factories as an escape hatch.
- Define deterministic Rust identifier conversion, keyword handling, fallback names for unkeyed roots, and build diagnostics for generated-name collisions.
- **BREAKING**: generated entry modules return typed prepared/mounted entry handles from their primary preparation and mounting operations; explicitly named raw operations retain the prior generic handles.
- Do not add `.fvui` syntax, scripting, automatic event-loop ownership, generated access to internal controls, or generators for non-Rust ports.

## Capabilities

### New Capabilities
- `rust-fvui-bindings`: Typed generated Rust entry handles, component views, portable value/model mappings, property access, actions, dispatch, naming, and raw escape hatches.

### Modified Capabilities
- `rust-fvui-build`: Generated inclusion and mounting gain typed entry handles, path-scoped initialization, and a new versioned support boundary while preserving explicit raw mounting and runtime/generated parity.

## Impact

- `fvision-build` code generation and compile diagnostics expand beyond normalized-document constructors.
- The hidden `fvision` generated-code support ABI gains typed ID-based property, action, model, preparation, and mounting operations.
- `MountedFvui`, `CompiledFvuiRequest`, and model conversion support gain additive low-level operations used by generated code.
- Generated examples and fixture crates move to the typed API and add compile/runtime coverage for all portable boundary types, directions, multiple roots, callbacks, dispatch outcomes, naming collisions, and custom factories.
- Runtime-loaded `.fvui` remains available and continues to use the generic reflective API.
