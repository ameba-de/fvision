## Why

Declarative components currently expand only their fixed template and property
assignments, so they cannot act as reusable wrappers around semantic content
supplied by the component user. A default child-projection slot is needed for
container components such as labeled panels, framed regions, and reusable
layout shells.

## What Changes

- Allow a component definition to declare one explicit default child slot with
  Slint-like `@children` text DSL syntax.
- Allow component instances to carry zero or more caller-supplied semantic UI
  nodes in addition to property assignments.
- Replace the slot with the supplied nodes, in order, during component
  expansion before retained widgets are built.
- Preserve caller ownership of projected nodes: component-local property
  binding does not bind projected content, while the component instance's
  semantic binding scope still applies to it.
- Support nested wrappers and forwarding one component's projected children
  through another component instance.
- Reject slots outside component definitions, multiple default slots,
  instance children supplied to a component without a slot, and unresolved
  slots after expansion.
- Keep named slots, implicit child placement, live reconciliation, and new
  low-level controls outside this change.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `declarative-ui`: Components gain an explicit default child-projection slot
  and component instances gain caller-supplied semantic child content.

## Impact

- Declarative component, node, schema, parser, and component-expansion models.
- Builder APIs for defining a child slot and supplying instance children.
- Slint-like text DSL lexing, parsing, validation, and diagnostics.
- Component recursion handling, binding-scope propagation, and regression
  coverage for nested and forwarded projection.
- No runtime driver, palette, retained-widget event, or rendering contract
  changes; projection is resolved before retained widget construction.
