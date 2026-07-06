## Context

Declarative components currently have typed properties, defaults, instance assignments, registry expansion, and local binding into contained form controls. After expansion, however, mounted UI metadata exposes field and action keys as flat strings. A reusable component containing a `name` field and `save` action can therefore only be used safely once unless the component author manually invents unique inner keys for each use.

The mounted UI layer already carries diagnostic context strings and action command conflict checks. This change adds a user-facing semantic scope to component instances so application code can address repeated components by stable, predictable keys.

## Goals / Non-Goals

**Goals:**

- Allow component instances to opt into a semantic binding scope such as `profile`.
- Prefix mounted field and action keys produced inside a scoped component instance, for example `profile.name` and `profile.save`.
- Preserve local component property binding before scope prefixes are applied.
- Keep existing unscoped component instances source-compatible and behavior-compatible.
- Support the same capability through builders and the text DSL.

**Non-Goals:**

- No live reconciliation or reactive component update system.
- No general expression language or callback binding.
- No property interpolation into arbitrary text, titles, or labels.
- No change to palette, rendering, widget focus, or backend behavior.

## Decisions

1. **Use an optional component instance scope/key.**

   The Rust builder should expose this as an optional semantic key on `UiComponentInstanceSpec`, for example `.key("profile")`. The text DSL should accept a scoped instance form such as `component profile: "ProfileEditor" { ... }` while preserving the existing `component "ProfileEditor" { ... }` form.

   Alternative considered: use a normal property named `id` or `key`. That would collide with user component properties and make scoping look like ordinary component state. A dedicated instance-level scope keeps the concept separate.

2. **Apply scope prefixes after local property binding.**

   Component expansion should continue to create a local state from component property defaults plus instance assignments. The component UI is bound using local property names first. Only after that binding should mounted field/action keys inside the expanded subtree be prefixed by active component scopes.

   Alternative considered: require component authors to write scoped field keys inside the component. That prevents genuine reuse and pushes a repetitive, error-prone responsibility onto every component definition.

3. **Use dot-separated full semantic keys.**

   A field `name` inside component instance scope `profile` becomes `profile.name`. Nested scoped component instances append additional segments, such as `settings.credentials.user`. Unscoped nested instances do not add a segment, but still inherit any ancestor scope.

   Alternative considered: expose a structured path API only. That may be useful later, but flat dot-separated keys fit the current `FormState`, `MountedUi::field`, and action-result APIs.

4. **Keep unscoped compatibility.**

   An unscoped component outside any scoped ancestor keeps the current flat mounted keys. This avoids breaking existing examples and tests while giving applications an explicit escape hatch for reusable components.

## Risks / Trade-offs

- **Risk: scoped and unscoped instances can still be mixed into confusing trees.** → Mitigation: document that reusable components should use an instance scope when mounted more than once, and report conflicts for scoped mounted bindings when the full keys collide.
- **Risk: generated command identity may accidentally remain flat.** → Mitigation: apply the scoped action key before tracked command generation so modeless action commands are based on the full semantic action key.
- **Risk: dots inside scope names would make path parsing ambiguous.** → Mitigation: validate scope names as single semantic key segments rather than arbitrary strings.
- **Risk: prefixing at the wrong phase can break property binding.** → Mitigation: tests must cover a component property named `name` binding to an inner `name` field that is later exposed as `profile.name`.
