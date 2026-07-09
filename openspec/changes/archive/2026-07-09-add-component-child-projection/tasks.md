## 1. Semantic Model And Public Builder Surface

- [x] 1.1 Add a first-class default child-slot semantic node, node kind,
  builder helper, and schema/introspection coverage without giving the slot a
  retained widget identity.
- [x] 1.2 Extend component instances with ordered semantic node/node-list
  insertion and read-only schema access, keeping child nodes separate from
  property assignments.
- [x] 1.3 Update semantic binding, validation, sizing, lowering, mounted
  binding, and exhaustive node dispatch so unresolved slots fail explicitly
  and successful expansion leaves none behind.

## 2. Text DSL Authoring

- [x] 2.1 Extend the lexer and component-definition parser with context-aware
  Slint-like `@children` syntax.
- [x] 2.2 Parse component instance property assignments and direct semantic
  child nodes in the same block while preserving existing assignment-only
  documents and diagnostics.
- [x] 2.3 Add parser/schema tests for slot placement, mixed properties and
  children, ordering, and invalid slot contexts.

## 3. Projection And Component Expansion

- [x] 3.1 Validate zero-or-one child slots across each complete component
  template, including nested semantic containers and forwarded instance
  content.
- [x] 3.2 Bind component-local template state before splicing unbound caller
  nodes into the slot, preserving source order and removing empty slots
  without phantom layout items.
- [x] 3.3 Apply the enclosing instance binding scope to projected content and
  preserve nested scope composition and existing duplicate mounted-key
  validation.
- [x] 3.4 Validate recursion through component-definition dependencies so
  direct and indirect definition cycles fail while finite caller-authored
  same-wrapper nesting succeeds.
- [x] 3.5 Reject instance children supplied to components without a slot and
  provide precise errors for duplicate, misplaced, or unresolved slots.

## 4. Behavioral Regression Coverage

- [x] 4.1 Cover ordered multi-node projection, empty projection, nested layout
  placement, and projection forwarding through another component.
- [x] 4.2 Cover caller-owned binding when component properties and projected
  fields share a key, plus application state binding after expansion.
- [x] 4.3 Cover scoped projected fields/actions, nested projected component
  scopes, tracked mounting, and duplicate-key failures.
- [x] 4.4 Cover finite same-wrapper nesting, direct/indirect definition cycles,
  multiple slots, slots outside templates, leaf components receiving children,
  and compatibility of existing childless components.

## 5. Documentation And Validation

- [x] 5.1 Document the public slot/instance-child APIs and record the completed
  feature, exclusions, and validation results in `PORT_CONTEXT.md`.
- [x] 5.2 Run targeted declarative tests, the full test suite, formatting,
  strict clippy, rustdoc warnings, and strict OpenSpec validation for the
  change and the complete specification set.
