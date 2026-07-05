## Context

The declarative layer currently compiles semantic nodes into the retained
widget tree. Forms, text, sections, tabs, windows, and components already work,
but nested content is mainly placed by a simple vertical stack plus a few
control-specific sizing rules. Exact bounds exist as an escape hatch, but they
are the wrong primary abstraction for the Slint-like layer.

## Goals / Non-Goals

**Goals:**

- Add a semantic layout node that can arrange existing declarative controls in
  columns and rows.
- Support gap, padding, and alignment without making authors think in raw
  rectangles.
- Keep builder APIs, macro DSL, and text DSL aligned.
- Lower layouts into the existing retained widget tree.

**Non-Goals:**

- No constraint solver, flexbox clone, percentage layout, or weighted tracks in
  this first slice.
- No new low-level drawing toolkit and no rectangle-first control construction
  DSL.
- No live reconciliation or automatic data-binding refresh beyond the existing
  explicit build/update model.
- No terminal/backend, palette, or widget dispatch refactor.

## Decisions

- Represent layout as a semantic node, tentatively `UiLayoutSpec`, with a
  direction of `Column` or `Row`. This keeps layout at the same level as
  `UiSectionSpec`, `UiTabsSpec`, and `UiWindowSpec`.
- Expose convenience builders such as `column()` and `row()`, plus `.column(...)`
  and `.row(...)` methods on UI containers. This matches the existing semantic
  builder style.
- Use a small portable property set:
  - `gap`: cell spacing between children on the main axis
  - `padding`: inset applied before child layout
  - `align`: `start`, `center`, `end`, or `stretch` on the cross axis
- Start with deterministic row sizing. A row divides available main-axis space
  among children after padding and gaps. This is simple, portable, and good
  enough for side-by-side form/section demos; weighted tracks can be specified
  later if real applications need them.
- Preserve exact bounds as an escape hatch. Inside a semantic layout, the layout
  container is responsible for child origins and available size; exact bounds
  should not become the normal authoring model.
- Reuse the current lowering path by replacing the ad hoc vertical-stack helper
  with a small layout pass that can place nodes into `Vec<WidgetNode>` or a
  `Window`.

## Risks / Trade-offs

- [Risk] Row sizing may be too simple for complex screens. -> Mitigate by
  keeping the model extensible for future weight/fill/min-size properties.
- [Risk] Alignment semantics can become ambiguous for controls whose preferred
  width is not known. -> Mitigate by treating `stretch` as the default and
  making non-stretch alignment depend only on preferred sizes that the semantic
  node can report.
- [Risk] Text DSL, macro DSL, and builder API may drift. -> Mitigate by
  adding parity tests for all three authoring paths.
- [Risk] The layout pass could accidentally change existing vertical stacking.
  -> Mitigate with regression tests for existing window, section, tabs, text,
  and form lowering before adding row/column cases.
