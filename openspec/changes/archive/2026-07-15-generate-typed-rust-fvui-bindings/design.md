## Context

`fvision-build` already compiles canonical `.fvui` through the shared frontend and emits deterministic Rust that reconstructs the exact `NormalizedDocument`. Generated entry modules currently stop at `prepare[_with]` and `mount[_with]`, returning generic `PreparedFvui` and `MountedFvui` values. Consequently, host code still resolves root paths and property/action names at runtime, converts `UiValue` manually, and unpacks untyped action vectors.

The normalized document contains all information needed to generate a Rust host contract: component/property/action IDs, directions, portable types, direct root instances, model item types, and source spans. The retained runtime must remain the only owner of mounted state and update behavior. Generated bindings therefore need to be typed facades over that runtime, not a parallel generated widget implementation.

One existing mismatch must be corrected along the way. `CompiledFvuiRequest::initial_property` documents semantic-path targeting, but the lowerer currently applies every unqualified name to every direct root declaring that name. Multiple typed roots require explicit target identity.

## Goals / Non-Goals

**Goals:**
- Make ordinary build-generated `.fvui` use type checked and Rust-idiomatic.
- Cover every portable boundary type, property direction, root action, and observable model kind.
- Preserve one retained state store, one dependency graph, and one event-routing implementation.
- Eliminate repeated string lookup from generated property/action operations.
- Keep command-loop dispatch explicit and provide both callbacks and typed outcomes.
- Keep raw reflective APIs available for unusual host integration and debugging.
- Produce deterministic generated source and source-oriented build diagnostics.

**Non-Goals:**
- Changing `.fvui` 1.0 syntax or semantics.
- Generating APIs for nested implementation controls or arbitrary internal component instances.
- Giving generated handles ownership of `Application` or its event loop.
- Supporting reentrant UI mutation from inside a synchronously running action callback.
- Adding general scripting, statement blocks, or business logic to `.fvui`.
- Generating Python, MISRA-C++, or Ada bindings in this change.

## Decisions

### 1. Generate one aggregate `Ui` owner per entry

Each entry module will generate an owning `Ui` around one `MountedFvui`, a `UiBuilder`, a typed prepared wrapper, typed root views, portable nominal types, and typed action/dispatch enums. A representative module is:

```rust
pub mod generated_ui {
    pub struct Ui { /* MountedFvui plus cached root IDs */ }
    pub struct UiBuilder { /* scoped initial values, models, factories */ }
    pub struct PreparedUi { /* PreparedFvui plus generated metadata */ }
    pub struct MainProbeRef<'a> { /* immutable typed view */ }
    pub struct MainProbeMut<'a> { /* mutable typed view */ }
    pub enum Action { MainAccepted { page: i64 } }
    pub enum DispatchOutcome { Unhandled, LocalMutation { changed: bool }, Action(Action) }
}
```

Direct root component keys become accessors such as `ui.main()` and `ui.main_mut()`. An unkeyed direct root receives `root_<source-index>`. Root names are checked together for collisions. Nested components and controls remain implementation details even though the raw mounted escape hatch can still inspect semantic paths.

The generated owner resolves each direct root instance once immediately after mounting and stores its `ComponentInstanceId`. Component/property/action/type IDs are emitted as constants. Subsequent generated calls perform no path or declaration-name lookup.

Alternative considered: generate one independent owner for every component declaration, as Slint does for exported components. FVision's canonical entry currently mounts one `ui` root that may contain several windows, dialogs, menu surfaces, and components. Synthesizing independently mountable component roots would change portable language/runtime semantics, so an entry-level aggregate is the honest boundary for this change.

### 2. Use direction-aware root views and a mount builder

An immutable root view provides owned native getters. A mutable root view provides setters and callback registration. Setters accept mutable application access, enter the existing retained transaction, and return `Result<bool, FvuiError>` so custom-factory or retained-update failures remain visible. A typical API is:

```rust
let mut builder = generated_ui::Ui::builder();
builder.main().page(0).rows_model(rows);
let mut ui = builder.mount(&mut application)?;

let page: i64 = ui.main().page();
ui.main_mut().set_page(&mut application, 2)?;
ui.main_mut().on_accepted(|page| { /* host work */ });
```

Generated getters are infallible because all mutation paths type check values and the generated/runtime ABI check guarantees matching metadata. If raw state and generated metadata nevertheless violate that invariant, the hidden support boundary emits a detailed invariant panic identifying the root, property, expected type, and actual value. User-originated update failures remain ordinary `Result` values.

`in` and `in-out` properties receive builder initializers and setters. All non-private directions receive getters. `out` receives no host mutation API, and `private` is omitted entirely.

Alternative considered: make every getter return `Result<T, FvuiError>`. That protects against an internal invariant failure but makes the common generated API permanently reflective and fallible. The runtime already guarantees initialized, type-correct stores, so an invariant failure is a library/code-generation defect rather than recoverable application input.

### 3. Generate native values and document-local conversion code

The generated module maps primitive values directly (`bool`, `i64`, `String`, `Option<T>`) and emits public enums and records for nominal portable types reachable from root properties, actions, or model rows. Generated records use public typed fields and derive `Clone`, `Debug`, `PartialEq`, and `Eq`; enums derive those traits plus `Copy` when all representation is fieldless.

Document-local hidden conversion functions translate nominal values to and from `UiValue` using emitted `TypeId` and variant/field positions. Primitive conversion helpers live in the versioned runtime support module. Keeping nominal conversion local avoids a new generally implementable public conversion trait and prevents user implementations from forging document-specific nominal identities.

Strings and records are returned as owned values. This can clone at a host getter boundary, but avoids exposing borrows tied to a temporary generated view and does not affect rendering or binding evaluation hot paths.

### 4. Introduce typed model definitions and handles

The generated module provides document-typed list/tree model builders, typed row/tree-row values, and a copyable typed model identity. `UiBuilder` owns model payload registration. It supports both a concise property initializer that registers one model and an explicit registration operation returning a handle that can be assigned to several compatible root properties.

After mounting, generated model views translate typed rows and delegate insert, remove, move, replace, field, reset, and tree operations to `MountedFvui`. This retains existing key validation, revisions, notifications, targeted refresh, and list/tree distinction. The generator does not create a second observable collection or clone a model for each property.

Alternative considered: map model properties only to raw `ModelId`. That leaves record conversion and every mutation untyped, making `model<T>` the largest hole in the generated contract.

### 5. Provide callbacks and typed dispatch outcomes

For each root action, generated mutable views expose `on_<action>` with native arguments. The closure adapter is registered against emitted `ActionId` and performs generated invariant conversion before invoking the host closure.

Generated `dispatch_command` and `dispatch_control_event` delegate to `MountedFvui` and convert its outcome:
- `Unhandled` remains unhandled.
- `LocalMutation { changed }` remains a local mutation.
- A root `FvuiActionEvent` becomes one generated `Action` variant containing typed arguments.

This gives callback-oriented hosts a Slint-like surface while command-loop hosts can match a typed result without callbacks. Callbacks run synchronously and must not re-enter the same `Ui`; hosts can mutate external state or perform UI changes after dispatch returns. A future application-owned dispatcher/weak-handle design may address reentrancy, but it is not required here.

### 6. Make initial properties structurally root-scoped

Low-level document requests will distinguish unqualified convenience overrides from structured root-path/property overrides. Generated builders always emit the structured form using the normalized direct-root semantic path and emitted property identity.

During preparation:
- a scoped override applies only to the named root and validates direction/type;
- an unqualified override applies when exactly one root declaration can receive it;
- more than one match produces an atomic ambiguity error listing the root paths;
- no match or a non-writable property remains an error.

Both runtime-loaded and compiled requests use the same lowerer behavior so runtime/generated parity remains meaningful. Existing single-root unqualified callers continue to work.

### 7. Define deterministic Rust naming and collision diagnostics

Source identifiers are ASCII. Property/action/root keys become snake-case Rust identifiers, nominal types and action variants become UpperCamelCase, and Rust keywords use raw identifiers where the syntactic position permits them. Unkeyed roots use `root_<index>` based on their direct source position.

The generator builds a symbol table for each Rust namespace before emission. Distinct source declarations that produce the same final spelling fail build translation with diagnostics at both source spans. The generator never silently appends an unstable collision suffix. Ordering follows normalized declaration/source order, preserving byte-for-byte determinism.

### 8. Add a versioned typed support ABI and raw escape hatches

Generated typed code targets a new private `fvui_codegen_v2` support module. It exposes only the document constructor/runtime types and ID-based operations needed by generated source. The existing compatibility constant remains a compile-time equality check. The v1 module can remain temporarily for old generated output, while new output exclusively references v2.

Primary `prepare`, `prepare_with`, `mount`, and `mount_with` operations return typed wrappers. Explicit `prepare_raw`, `prepare_raw_with`, `mount_raw`, and `mount_raw_with` operations preserve the generic handles. `Ui` also offers `as_mounted`, `as_mounted_mut`, and `into_mounted` escape hatches.

No new external runtime dependency is required. Code generation may be split into document emission, Rust-name planning, type emission, and binding emission modules to keep the existing emitter testable.

## Risks / Trade-offs

- **[Generated source becomes substantially larger]** → Emit shared primitive/runtime operations in `fvui_codegen_v2`, keep document-specific code limited to nominal conversion and thin methods, and measure representative output size.
- **[Rust name conversion can create surprising API changes]** → Document the mapping, prefer explicit root keys, diagnose collisions, and lock generated source with golden tests.
- **[Multiple roots and identical property names can expose initialization bugs]** → Introduce structured root targets first and test typed/raw/runtime-loaded parity before generating builder methods.
- **[Typed model support expands the implementation surface]** → Centralize all actual mutations in existing `MountedFvui`; generated models only convert values and carry typed identity.
- **[Callbacks cannot safely re-enter the mutably borrowed UI]** → Document synchronous non-reentrancy and provide typed dispatch outcomes as the primary command-loop integration.
- **[Raw escape hatches can weaken static guarantees]** → Keep them explicit and advanced; generated getters diagnose any resulting internal type invariant violation clearly.
- **[Changing primary generated mount return types breaks the just-added example API]** → The project is unreleased; update all examples/fixtures in this changeset and retain explicitly named raw operations for migration.

## Migration Plan

1. Add scoped initialization and ID-based generated-support operations without changing emitted modules.
2. Add name planning and portable type/model conversion emission with focused source-level tests.
3. Emit typed prepared/entry/root/action APIs and raw compatibility operations.
4. Convert the build fixture and runnable example to typed builders, property access, callbacks, typed dispatch, and models.
5. Run runtime/generated parity, compile-failure, workspace debug/release, Clippy, rustdoc, coverage, and generated-output determinism checks.
6. Bump generated output to `fvui_codegen_v2`; rollback remains possible by restoring v1 module emission and generic mount names because retained document construction is unchanged.

## Open Questions

None. Reentrant component handles, generated access to nested controls, independently mountable component declarations, and non-Rust host bindings are intentionally separate future design topics.
