## Context

FVision's declarative components are named templates containing a semantic
`UiSpec`. Instances currently provide only typed property assignments. During
expansion the component template is cloned, bound to component-local property
state, recursively expanded, and finally lowered into the existing retained
widget tree.

Container components need a controlled place where semantic nodes authored by
the instance caller are inserted. This is content projection, equivalent to
Slint's default `@children` placement. Projection must compose with the recent
component binding-scope work without turning into live reconciliation or a new
runtime container abstraction.

## Goals / Non-Goals

**Goals:**

- Represent one explicit default child slot in a component template.
- Let an instance provide an ordered list of existing semantic UI nodes.
- Resolve projection completely during component expansion.
- Keep projected nodes caller-owned for property/state binding while applying
  the enclosing instance's semantic binding scope.
- Support nested wrappers, forwarding, and finite caller-authored nesting of
  the same wrapper component.
- Provide builder, schema/introspection, and text DSL support with useful
  validation errors.

**Non-Goals:**

- Named or multiple independently addressable slots.
- Implicit top-level placement when a component omits `@children`.
- Fallback slot content, conditional projection, repetition, or live tree
  reconciliation.
- New retained controls, layout algorithms, rendering behavior, or driver
  behavior.
- Adding component declaration support to the Rust macro DSL; components are
  currently defined through builders or the text document DSL.

## Decisions

### Use a first-class semantic slot node

Add a child-slot node to the declarative semantic model, including node-kind
and schema inspection support, plus a compact builder helper. The node carries
no retained widget identity and must be eliminated by component expansion.

This is preferable to encoding a magic component name or layout property:
every semantic container already owns `UiNodeSpec` children, so a real node can
appear at any legal nesting depth and can be validated uniformly.

### Use explicit `@children` placement and direct instance child nodes

The text DSL accepts `@children` only while parsing a component definition.
Inside a component instance block, an identifier followed by `:` remains a
property assignment; other recognized UI-node statements are caller-supplied
children. This preserves existing documents while allowing properties and
children in the same instance block.

The builder instance model gains ordered node/node-list insertion matching the
existing semantic container vocabulary. Introspection exposes those nodes
without conflating them with property assignments.

An explicit slot is required. A component without a slot remains a leaf
component, and supplying children to it is an error rather than silently
dropping or ambiguously appending them to a multi-root template.

### Bind template content before inserting caller content

Expansion first binds component-local properties into the component's own
template nodes. It then replaces the slot with the instance's unbound child
nodes and recursively expands the result.

This ordering prevents a component property named `title`, for example, from
changing a caller-supplied form field that happens to use the same key. Normal
application state binding can still bind the fully expanded UI through the
existing path.

### Apply the instance binding scope across the projection boundary

The instance scope is active while both fixed template nodes and projected
nodes are expanded. A projected field `name` inside an instance scoped as
`panel` therefore mounts as `panel.name`; nested component scopes continue to
compose with dot-separated segments.

Caller ownership controls property binding, not mounted-key namespace. This
keeps repeated wrapper instances unambiguous and agrees with the existing
meaning of a component instance scope.

### Splice children rather than creating a runtime wrapper

The slot expands to zero or more sibling semantic nodes in source order. In a
row or column, those nodes participate directly in the containing layout, so
an empty slot creates no phantom child or gap. No slot node reaches lowering,
mounted binding collection, event routing, drawing, or a backend.

### Validate recursion from component definitions, not caller nesting

The current active-expansion stack treats any repeated component name as
recursive. With projection that would incorrectly reject a finite caller tree
such as a framed component containing another framed component.

Cycle validation therefore follows component references authored in component
definitions. Definition cycles such as `A -> A` or `A -> B -> A` remain
errors, while finite repeated instances introduced by caller-supplied content
are allowed. Slot forwarding through another component remains finite under
the same rule.

### Keep one optional default slot

A component definition may contain no slot or exactly one slot across its
entire semantic template, including nested layouts, sections, tabs, windows,
and child content forwarded into another component. Multiple occurrences are
rejected because duplicating caller content would duplicate semantic fields,
actions, and explicit widget identities. Named slots can later provide an
explicit model if multiple insertion regions are needed.

## Risks / Trade-offs

- **Broad enum-match surface:** Adding a semantic node kind touches parser,
  schema, validation, binding, expansion, sizing, and lowering matches.
  **Mitigation:** make unexpanded slot handling explicit and add exhaustive
  tests that no slot survives successful expansion.
- **Property/child grammar ambiguity:** Instance blocks now contain two kinds
  of statements. **Mitigation:** retain `name: value;` for assignments and
  accept children only through already recognized UI-node syntax.
- **Recursion-rule change:** Moving from a dynamic name stack to definition
  dependency validation could weaken cycle detection if nested template nodes
  are skipped. **Mitigation:** traverse every semantic container and instance
  child list in component definitions, with direct and indirect cycle tests.
- **Duplicate mounted keys or widget ids:** Projection can place caller nodes
  into repeated wrappers. **Mitigation:** preserve existing binding-scope and
  mounted-duplicate validation; do not invent implicit ids or renaming rules.
- **Future named slots:** A single default slot may later need extension.
  **Mitigation:** model the default slot explicitly rather than baking
  placement into a particular layout or component root.

## Migration Plan

The change is additive. Existing components have no slot and existing
instances have no child nodes, so their parsing and expansion remain
unchanged. If implementation must be rolled back, documents using
`@children` fail during parsing rather than changing the behavior of older
documents.

## Open Questions

None for the initial default-slot feature. Named slots and macro component
authoring remain separate future design questions.
