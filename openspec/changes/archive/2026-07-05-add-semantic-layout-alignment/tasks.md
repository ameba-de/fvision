## 1. Semantic Model

- [x] 1.1 Add layout direction, alignment, padding, and layout spec types to the declarative model.
- [x] 1.2 Add layout nodes to `UiNodeSpec`, schemas, component expansion, binding, state/action schema traversal, and validation.
- [x] 1.3 Add builder helpers such as `column()`, `row()`, and container `.column(...)` / `.row(...)` methods.

## 2. Layout Lowering

- [x] 2.1 Extract the current vertical semantic-node stacking into a reusable layout pass.
- [x] 2.2 Implement column layout with padding, gap, and cross-axis alignment.
- [x] 2.3 Implement row layout with padding, gap, deterministic child slots, and cross-axis alignment.
- [x] 2.4 Preserve existing exact-bounds APIs as escape hatches without making raw rectangles the primary layout path.

## 3. Authoring Forms

- [x] 3.1 Extend the text DSL parser for `column` and `row` blocks plus `gap`, `padding`, and `align` properties.
- [x] 3.2 Extend the macro DSL for equivalent `column` and `row` blocks.
- [x] 3.3 Export the new semantic layout types and helpers through the existing declarative facade and prelude.

## 4. Tests And Examples

- [x] 4.1 Add unit tests for builder, schema, validation, binding traversal, and component expansion of layout nodes.
- [x] 4.2 Add lowering/render tests for column layout, row layout, nested layouts, padding, gap, and alignment.
- [x] 4.3 Add parser and macro tests proving authoring parity with builder-created layouts.
- [x] 4.4 Add or update a small declarative example that demonstrates semantic layout without raw rectangles.

## 5. Validation

- [x] 5.1 Update `PORT_CONTEXT.md` with the semantic layout/alignment decision.
- [x] 5.2 Run formatting, tests, clippy, rustdoc, and OpenSpec validation.
