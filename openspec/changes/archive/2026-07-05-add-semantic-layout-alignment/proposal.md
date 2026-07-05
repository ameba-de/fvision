## Why

The declarative layer can already describe semantic controls and stack them
vertically, but it does not yet give authors a Slint-like way to express common
layout intent such as rows, columns, spacing, padding, and alignment. Adding a
small semantic layout vocabulary lets declarative UIs become useful for real
screens without falling back to rectangle-first widget placement.

## What Changes

- Add semantic layout containers for vertical and horizontal composition.
- Add portable layout properties for gap, padding, and alignment.
- Let layout containers host the existing semantic declarative nodes: forms,
  text, sections, tabs, windows, and component instances.
- Support the layout vocabulary through the builder API, macro DSL, and text
  DSL.
- Keep exact `Rect` bounds as an escape hatch for legacy/exact layouts, not the
  primary declarative authoring style.
- Do not add a constraint solver, flexbox clone, live reconciliation, or new
  low-level drawing/widget toolkit.

## Capabilities

### New Capabilities

- None.

### Modified Capabilities

- `declarative-ui`: add semantic layout/alignment containers to the
  declarative authoring model while preserving the existing-controls-first
  design.

## Impact

- Affects declarative UI specs, builders, macro/text parsers, schemas, tests,
  and examples.
- Should lower into the existing retained widget tree and widget library.
- Should not affect terminal drivers, palettes, input decoding, backend
  behavior, or the core `WidgetNode` dispatch architecture.
