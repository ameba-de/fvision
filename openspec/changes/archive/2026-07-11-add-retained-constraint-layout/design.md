## Context

FVision's retained widgets already store local rectangles, but declarative
`row` and `column` nodes are currently build-time helpers: they calculate child
coordinates, append the ordinary children to a window, and disappear. Dialogs
also disable their grow control and recenter their unchanged rectangle when the
terminal changes size. This prevents nested content from responding to either
terminal resizing or user-driven dialog resizing.

There is no released API compatibility constraint. The design can therefore
remove coordinate-authored UI rather than maintaining an absolute-placement
mode beside a modern layout system. The resulting behavioral model must remain
portable to planned Python, MISRA-C++, and Ada implementations and must use
integer terminal cells deterministically.

## Goals / Non-Goals

**Goals:**

- Establish one retained constraint-layout model for imperative widgets,
  declarative UI, built-in dialogs, and future language ports.
- Make widget rectangles an arrangement result rather than application-authored
  child coordinates.
- Support responsive dialogs with content, cell, percentage, and fill sizing;
  min/max constraints; viewport margins; and user resizing.
- Support persistent row, column, and grid containers plus fixed and weighted
  spacers.
- Recalculate only layout subtrees whose geometry or constraints changed while
  preserving the existing damage-based renderer.
- Produce stable results across platforms despite integer division and very
  small terminal sizes.

**Non-Goals:**

- Full declarative state reconciliation or a general reactive property engine.
- Overlay/stack layout, wrapping flow layout, or breakpoint/container-query
  syntax without a demonstrated use case.
- Automatic scrolling for every overflowing dialog.
- Palette, glyph, terminal-driver, or backend protocol redesign.
- Preserving unreleased exact-bounds constructors and declarative escape
  hatches.

## Decisions

### 1. Retained widgets expose measurement and arrangement

Every layout participant reports minimum, preferred, and maximum dimensions
plus horizontal and vertical stretch weights. Measurement accepts available
space because text wrapping and nested layouts can make height depend on width.
Arrangement assigns the final local rectangle and recursively arranges retained
container children.

Rows, columns, grids, border boxes, tabs, headless notebooks, dialogs, and
windows remain present in the retained tree. They must not flatten their
children into coordinates during construction. Internally assigned rectangles
remain available to rendering, clipping, hit testing, caret placement, and
event routing.

Alternative considered: retain flattened widgets and save separate declarative
layout metadata. This would duplicate ownership and routing structure, fail for
imperatively built UI, and complicate all future ports.

### 2. Public authoring is constraint-based only

Public builders and the declarative DSL no longer accept child `x`/`y`
placement or exact dialog rectangles. Fixed dimensions remain expressible as a
constraint whose minimum, target, and maximum are equal. Low-level renderer and
backend geometry types are unaffected.

Alternative considered: support responsive and absolute dialogs as two modes.
This would double the container APIs, tests, examples, and migration burden and
would allow absolute placement to persist accidentally.

### 3. Size targets are explicit per axis

Each dialog/window axis has one target:

- `content`: use the measured preferred content size and serve as the omitted
  default.
- `cells(n)`: request an exact cell count before environmental clamping.
- `percent(p)`: request a percentage of the usable desktop axis.
- `fill`: request the complete usable desktop axis.

Independent minimum and maximum constraints clamp the target. Percentages are
calculated against the desktop content area after menu and status bars are
excluded. Viewport margins then define the physical envelope that the dialog
may occupy. If declared constraints exceed that envelope, the physical
envelope wins.

The text DSL may express these naturally as `width: content`, `width: 50%`,
`width: 40`, or `width: fill`, alongside `min-width` and `max-width`. An API may
also expose a `clamp(min, target, max)` convenience without creating another
runtime policy.

Alternative considered: infer a responsive percentage from a preferred cell
size. The original design viewport is unknowable, so such inference would be
arbitrary.

### 4. User-requested size overrides automatic targets without destroying them

When a user resizes an eligible dialog, its requested width and height become
runtime overrides. Terminal changes preserve those requested cell sizes while
they fit and temporarily clamp them when they do not. An explicit reset clears
the overrides and reapplies the authored content/percentage/fill policy.

The grow control and size command are enabled only on axes where constraints
permit more than one size. This prevents meaningless resize affordances on
truly fixed message boxes.

### 5. Viewport margin and content padding are separate

Viewport margin reserves cells between a top-level dialog and the usable
desktop edge. Content padding reserves cells inside a container around its
children. Margin constrains top-level sizing and centering; padding participates
in normal measurement and arrangement.

### 6. Stretch uses one shared weighted-surplus algorithm

Rows distribute horizontal surplus and columns distribute vertical surplus
among children with nonzero main-axis stretch. Stretchable controls and
weighted spacers participate in the same calculation. Allocation begins after
minimum/preferred requirements and fixed gaps are satisfied and does not exceed
a child's maximum.

Fractional shares are converted to cells with the largest-remainder method;
ties resolve in source order. This guarantees that all available cells are
accounted for and that repeated layout produces identical geometry.

A fixed spacer has identical minimum, preferred, and maximum main-axis size and
zero weight. A weighted spacer has zero minimum/preferred size, unbounded
maximum, and a positive weight. A minimum-sized weighted spacer composes both
behaviors without allowing contradictory `size` and `weight` declarations.

### 7. Overflow is clipped rather than implicitly scrolled

The actual dialog rectangle never escapes its viewport envelope. If the
terminal is smaller than the aggregate minimum requirements, layout preserves
deterministic child geometry and clips drawing and hit testing at container
boundaries. It does not overlap or silently collapse fixed spacers. Applications
that must expose oversized content use an explicit scrolling container.

### 8. Visibility distinguishes hidden and collapsed

A hidden widget does not render or receive input but retains its allocated
layout space. A collapsed widget does not render, receive input, contribute
constraints, or consume spacing. Changing collapsed state invalidates layout;
changing hidden state requires rendering/focus repair but not layout.

### 9. Layout invalidation is distinct from render damage

Terminal/user resize, changed size constraints, changed measurable content,
collapsed-state changes, and subtree insertion/removal/replacement mark the
nearest retained layout root dirty. A layout pass remeasures and arranges that
subtree, compares old and new rectangles, and damages their union. Palette,
focus, selection, caret, and other visual-only changes do not trigger layout.

The initial implementation may relayout an entire top-level dialog/window when
one descendant changes. This avoids parent pointers and keeps correctness
simple; finer-grained invalidation can be added after profiling.

### 10. Standard widgets provide semantic defaults

Labels, buttons, check/radio controls, and similar content-sized controls do
not stretch on their main content axis by default. Inputs and drop-downs
stretch horizontally. Editors, lists, trees, tabs, and notebooks stretch on
both axes. Layout containers stretch inside parents. All defaults remain
overridable through the same constraint model.

## Risks / Trade-offs

- [Large cross-cutting migration] -> Introduce and test measurement primitives
  first, then retained containers, then shell widgets, then declarative
  authoring and built-in dialogs; do not expose a half-migrated public API.
- [Measure/arrange loops caused by width-dependent content] -> Make measurement
  side-effect free, arrange only after constraints settle, and test wrapped
  text and nested layouts explicitly.
- [Tiny terminals produce unusable clipped controls] -> Keep geometry safe and
  deterministic, document minimum sizes, and use explicit scroll containers in
  dialogs that must remain operable below their natural minimum.
- [More layout work on events] -> Separate layout invalidation from render
  damage and verify that visual-only events do not invoke measurement.
- [Integer rounding causes visible jitter] -> Use largest-remainder allocation
  with source-order tie breaking and cover resize sequences in tests.
- [Removing coordinate APIs touches many tests/examples] -> Migrate repository
  callers in the same change and use compile failures to locate remaining
  public absolute-placement paths.

## Migration Plan

1. Add language-neutral constraint, size-target, visibility, measurement, and
   arrangement primitives with allocation tests.
2. Introduce retained row, column, grid, and spacer widget nodes and route
   rendering/events through their arranged child trees.
3. Make standard controls measurable and migrate border boxes, tabs, notebooks,
   windows, and dialogs to retained child layout.
4. Add responsive top-level sizing, viewport margins, grow eligibility, user
   overrides, reset behavior, and root-resize integration.
5. Replace declarative build-time layout lowering with retained layout nodes;
   update builder, macro, parser, schema, mounting, and component projection.
6. Migrate all utility dialogs and examples, then remove exact-bounds and
   coordinate-authored public APIs.
7. Run the complete test suite, lints, coverage-sensitive tests, and interactive
   resize checks across representative terminal sizes and palettes.

Because the crate is unreleased, rollback is a source-level revert rather than
a compatibility layer. The change should not archive until no repository
caller depends on the removed placement APIs.

## Open Questions

None currently. Additional container kinds and adaptive breakpoint syntax are
deliberately deferred until concrete UI requirements demonstrate them.
