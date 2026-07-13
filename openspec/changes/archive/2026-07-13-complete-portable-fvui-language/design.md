## Context

FVision currently has three declarative authoring paths: Rust builders, `macro_rules!` helpers, and a hand-written runtime text parser. They converge on `FormSpec`, `UiSpec`, component specifications, and eventually ordinary `WidgetNode` values. This successfully proved semantic construction, stable keys, component expansion, `@children`, tracked actions, and retained constraint layout.

The present text model is nevertheless a Rust-shaped construction format rather than a complete portable language. It stores typed form values as strings, exposes `usize`, substitutes component properties during expansion, directly parses a small fixed node enum, covers only five form controls, and retains no expression dependency graph. `MountedUi` is a snapshot used for explicit state readback rather than a live component interface.

The Rust implementation is the reference, but `.fvui` must remain usable unchanged by future Python, MISRA-C++, and Ada ports. Runtime parsing is acceptable for Rust and Python but cannot be mandatory for embedded or high-assurance targets. The frontend must therefore end in a language-neutral normalized model that both a runtime lowerer and future ahead-of-time generators can consume.

## Goals / Non-Goals

**Goals:**

- Define and implement a coherent `.fvui` 1.0 frontend with deterministic, language-neutral syntax and semantics.
- Cover stable general-purpose FVision controls through consistent typed schemas.
- Retain component property state and update bindings, models, and conditionals incrementally over the existing retained widget tree.
- Route typed semantic actions to host code without embedding business logic in `.fvui`.
- Produce portable normalized semantics and conformance fixtures suitable for every planned port and later code generators.
- Keep validation atomic: no invalid document may partially mutate the application tree.

**Non-Goals:**

- Rust compile-time macros that read `.fvui`, generated Rust component wrappers, or generators for other languages.
- Local imperative assignment handlers such as `clicked => page = page + 1`.
- A general scripting language, arbitrary host-function calls, or business logic in `.fvui`.
- Arbitrary visual repeaters or a general virtual-tree diff engine; list/tree models and conditional branches provide the 1.0 dynamic structure.
- Backend, terminal, palette, or platform-driver changes.
- Making service-style file, color, directory, message, and command-palette dialogs ordinary static child controls.

## Decisions

### 1. Split the frontend into syntax, semantics, and target lowering

The current `FormSpecTextParser` will be replaced by explicit stages:

```text
source files
    -> lexer + recoverable parser
    -> spanned syntax tree
    -> import/name resolution
    -> type and binding analysis
    -> normalized portable document
    -> Rust runtime lowering
    -> retained widgets + mounted component runtime
```

Syntax nodes preserve source spans and authored names. The normalized document uses resolved declaration IDs, fixed portable types, desugared controls and layouts, expression dependency IDs, action signatures, and source-map references. It contains no `WidgetNode`, Rust closure, function pointer, `usize`, or backend command ID.

Alternative considered: continue extending the current parser directly into `UiSpec`. Rejected because parsing, component expansion, validation, and Rust widget construction would remain inseparable and difficult for other ports to reproduce.

### 2. Make `.fvui` version 1 explicit and allow a clean pre-release break

Every source file begins with:

```fvui
fvui 1;
```

Imports are explicit and relative to the importing source through a resolver:

```fvui
import { ProfileEditor, Person } from "profile.fvui";
```

The runtime file loader supplies a filesystem resolver. Inline text with imports must provide a logical source name and resolver; plain inline text remains valid only when self-contained. Resolvers own sandboxing or virtual-resource policy.

The new parser is introduced beside the old headerless parser long enough to migrate tests and examples, then the old text grammar is removed before this change completes. Builders and macro helpers may continue to construct supported semantic data, but they do not constrain the canonical grammar.

For the existing Rust-native helper subset, equivalence is maintained at the typed-value and retained-control behavior boundary: tracked native fields expose portable `UiValue` values, while `FormSpec`, `UiSpec`, and their macros remain Rust construction APIs. They are not serialized back into source and do not create another parser or canonical language contract.

Alternative considered: preserve every headerless pre-release document indefinitely. Rejected because there is no released compatibility promise and dual semantics would burden all future ports.

### 3. Use fixed nominal portable types

The canonical type set is:

- `bool`
- `int`, exactly signed 64-bit
- `string`, Unicode scalar-value text
- declared nominal `enum`
- `optional<T>`
- declared nominal `record`
- `model<T>` where `T` is a portable row or node record

Integers use checked arithmetic. Overflow is a defined evaluation error, never wrapping or target-dependent. Model indices and sizes cross the language boundary as nonnegative `int` values with range checks. Rust may use efficient native indices internally after validation.

The Rust runtime receives a typed `UiValue` representation and typed property store. Existing `FormState` remains available as a compatibility adapter for semantic form APIs but is no longer the canonical property representation.

Alternative considered: retain strings plus per-control parsing. Rejected because it delays type errors, loses enum/model structure, and cannot support portable expressions or generated typed APIs.

### 4. Retain component instances and directional properties at runtime

Components declare `in`, `out`, `in-out`, and private properties, plus typed actions. Representative source is:

```fvui
component ProfileEditor {
    in property<string> title = "Profile";
    in-out property<string> name = "";
    out property<bool> valid;
    private property<bool> advanced = false;

    action save(string name);

    window profile {
        title: self.title;
        column {
            input name_field { value <=> self.name; }
            button save_button {
                text: "~S~ave";
                enabled: self.valid;
                on activated: self.save(self.name);
            }
            @children
        }
    }
}
```

`self` names the current component instance. Component instances create independent property stores and binding environments. Component assignments may be literals, one-way expressions, two-way bindings, or typed action forwarding. Existing binding scopes continue to define stable semantic field/action paths but no longer substitute for component instance identity.

Alternative considered: continue expanding components to value-substituted nodes. Rejected because host property updates and component-local reactive state would be impossible after mounting.

### 5. Compile pure expressions and explicit binding directions

`:` introduces a one-way expression binding. `<=>` introduces a two-way binding to one writable property reference. Event connections use `on <event>: <typed-action-call>;` and contain no statement block.

The expression grammar uses a Pratt parser and supports literals, references, model-item fields, unary/binary typed operators, conditional expressions, string composition, and a small documented set of pure conversions and formatting functions. Semantic analysis resolves every reference, type-checks every operator and action call, records dependencies, and rejects one-way cycles. Two-way bindings form explicit equivalence edges rather than two competing expression nodes.

The runtime compiles normalized expression trees to compact operations keyed by integer property IDs. It reevaluates only bindings whose dependencies changed. A transaction queue coalesces repeated writes, compares typed old/new values, and imposes a defensive evaluation limit even though static cycle analysis is primary.

Alternative considered: evaluate source ASTs and resolve names on every update. Rejected because it adds string lookup and tree walking to interactive paths and gives future generated targets the wrong execution model.

### 6. Keep imperative behavior in typed host actions

Actions are semantic component interface members. Their normalized identity and argument types are portable; Rust `CommandId` mapping is an internal adapter. Buttons and command-producing controls map activation to actions, while controls with richer events expose typed event schemas.

The mounted runtime returns a component handle that can set/read permitted properties, subscribe host handlers to actions, and expose existing semantic field/action lookup where useful. Host handlers may update component properties, application data, open utility dialogs, or close windows. `.fvui` itself cannot perform local assignments in version 1.

Alternative considered: add assignment statements and control flow to event handlers now. Deferred because it expands the language, evaluator, diagnostics, and porting burden before the portable declarative foundation is stable.

### 7. Resolve every control through a typed schema

Both standard and custom control syntax normalize through a `ControlSchema` concept containing:

- portable type name and aliases
- constructible and bindable properties with defaults and write directions
- events with typed arguments
- allowed child shape and content slots
- common semantic identity/help/enabled/visibility/layout properties
- property update impact: paint, measure/arrange, focus/input, model, or structure

The syntax tree represents control type names uniformly. Semantic analysis resolves built-ins from the standard schema catalog and extensions from a supplied registry. The normalized model stores resolved portable control IDs and typed property/event bindings. Rust lowering uses standard adapters for built-ins and registered native factories for extensions.

Existing concise form declarations may survive as syntax sugar, but they normalize to the same label/input/cluster/button/control nodes and typed bindings. Specialized service dialogs remain host API operations triggered by actions.

The standard catalog also supplies the nominal built-ins `Visibility`,
`Alignment`, `BorderStyle`, and `SizeTarget`. Responsive shells encode a target
enum plus an optional integer amount and independent min/max constraints;
direct layout children encode per-axis min/preferred/max/stretch metadata,
visibility, and grid placement. These values lower to the existing retained
constraint primitives rather than becoming target-specific geometry strings.

Alternative considered: add one parser branch and one new `UiNodeSpec` variant per widget. Rejected because it repeats property parsing rules, produces inconsistent APIs, and makes custom controls impossible.

### 8. Preserve retained widget performance with compiled mutation targets

At mount time, each bound control property becomes a compact target containing the retained widget identity, property adapter, and invalidation impact. Runtime updates do not search the whole widget tree by authored strings or rebuild a `UiSpec`.

Standard adapters call ordinary widget setters and existing retained layout invalidation. Paint-only changes damage the control; intrinsic-size or visibility changes invalidate the required layout ancestry; enabled/focus changes refresh routing; model changes update the relevant collection control. Action dispatch uses an integer action identity mapped back to its semantic component/action metadata.

Alternative considered: remount the declarative document whenever state changes. Rejected because it loses focus/editor state, performs excess allocation, and conflicts with the retained runtime.

### 9. Implement conditional branches as retained inactive alternatives

Both conditional branches are semantically analyzed and lowered into a retained conditional container. Only the selected branch participates in layout, focus, input, and rendering. Inactive branch state remains retained, so toggling a condition does not discard editor contents or rebuild unrelated controls. A condition change switches participation and invalidates the containing layout region.

This provides useful dynamic UI without solving arbitrary keyed child reconciliation. General visual repeaters remain deferred.

Alternative considered: destroy and recreate the branch on every toggle. Rejected because it creates surprising state loss and unnecessary allocation.

### 10. Use observable typed models for lists and trees

A `model<T>` property references an observable model with typed record rows. Models support reset, insert, remove, replace, move, and field-change notifications. Rows may expose a stable key; otherwise index identity is used with documented selection behavior. Tree models additionally expose parent/children and expansion identity.

List and tree schemas bind model fields to their existing retained controls. The Rust implementation may adapt existing vectors into an owned model and expose host adapter traits, but those traits are not part of the portable language definition.

Alternative considered: require a general visual repeater for list/tree data. Deferred because existing text controls already own efficient scrolling, selection, and rendering and do not need arbitrary child widgets per row.

### 11. Make source resolution and mounting atomic

The compiler frontend owns a source table and accumulates recoverable syntax and semantic diagnostics with file, line, column, category, and related spans. Import resolution, declaration collection, type analysis, component/control resolution, dependency analysis, and lowering preparation finish before the application root is mutated.

`UiSource` gains a document request carrying source identity, resolver, initial typed properties, and custom schemas/factories. Existing convenience paths delegate to it. Only a successfully normalized and lowered build result is appended to the root.

Alternative considered: preserve parse-and-push helper loops that append nodes incrementally. Rejected because later errors could leave partial UI and custom/import resolution needs whole-document context.

### 12. Use a shared fixture corpus as the portability boundary

The repository gains:

```text
data/fvui/grammar/
data/fvui/valid/
data/fvui/invalid/
data/fvui/normalized/
data/fvui/runtime/
```

Valid fixtures pair source with a deterministic normalized representation. Invalid fixtures declare diagnostic categories and source spans rather than requiring every port to copy English wording exactly. Runtime fixtures describe binding transitions, action emissions, condition switches, model changes, and expected retained outcomes.

The Rust frontend provides a deterministic normalized printer used by tests and future compiler tooling. The printer is a conformance/debug format, not a promise that ports share Rust serialization code.

Alternative considered: make Rust unit tests the only language definition. Rejected because other ports could not independently verify semantic compatibility.

## Risks / Trade-offs

- **[Large cross-cutting change]** -> Implement in fixture-led vertical slices, keep each stage independently tested, and migrate/remove the old parser only after the new path covers all canonical examples.
- **[Language design accidentally follows Rust internals]** -> Keep normalized types fixed and language-neutral, reject `usize`/function pointers/commands, and review fixtures as if implementing them in Ada.
- **[Reactive updates introduce event loops]** -> Static dependency/cycle checks, explicit two-way equivalence edges, old/new comparison, queued transactions, and a defensive evaluation limit.
- **[Control completeness creates a giant hot-path dispatch]** -> Resolve schemas and adapters once at analysis/mount time; use integer property/action IDs during updates.
- **[Inactive conditionals consume memory]** -> Accept retained branch state for predictable behavior in 1.0; revisit lazy branch retention only with explicit state semantics.
- **[Model adapters diverge across ports]** -> Specify observable operations and selection/key behavior in fixtures while allowing idiomatic native interfaces.
- **[Custom controls weaken portability]** -> Require an identical portable name/schema in every target and fail validation when a target lacks the extension.
- **[Import paths create host security issues]** -> Put all source access behind a resolver whose host controls roots, virtual resources, and traversal policy.
- **[Pre-release break disrupts current examples]** -> Migrate the small existing DSL corpus in-tree and document the clean 1.0 syntax; do not carry a permanent compatibility parser.

## Migration Plan

1. Freeze representative `.fvui` 1.0 syntax and normalized/diagnostic fixtures before replacing runtime behavior.
2. Add spanned syntax, source resolution, portable values, semantic analysis, and normalized printing beside the old parser.
3. Add schema-driven standard controls and lower static `.fvui` 1.0 documents through the existing retained runtime.
4. Add retained component properties, expression dependencies, binding transactions, and typed host actions.
5. Add conditional containers, observable list/tree models, and custom-control registration.
6. Migrate all declarative examples and tests, adapt existing builders/forms where useful, then remove the headerless text parser and obsolete string-only canonical paths.
7. Run full debug/release, lint, documentation, coverage-sensitive, resize/performance, and platform-portability validation plus the shared `.fvui` corpus before archive.

Because the library is unreleased, rollback is commit-level: retain the old parser until the new static path is proven, and revert an incomplete vertical slice rather than shipping dual canonical grammars. Once migration removes the old parser, the repository history remains the rollback source.

## Open Questions

- Exact standard control property/event names will be locked by the first fixture task and reviewed for consistency before broad implementation; the architecture and feature boundary are not blocked by those spellings.
- Rust compile-time generation, generated component wrapper ergonomics, other-port compiler packaging, local assignment handlers, named/fallback slots, and general visual repeaters intentionally require later OpenSpec changes.
