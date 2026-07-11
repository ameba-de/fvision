## Why

FVision currently lowers semantic rows and columns into fixed child rectangles
once, so dialogs and their contents cannot adapt coherently when users resize a
window or the terminal changes size. Because the library is unreleased, this is
the right time to replace coordinate-authored UI with one modern retained
constraint-layout model instead of preserving the DOS-era placement model as a
permanent compatibility path.

## What Changes

- Add a retained constraint-layout engine with measurement and arrangement
  phases, minimum/preferred/maximum sizes, alignment, and weighted stretch on
  both axes.
- Make rows, columns, grids, fixed spacers, weighted spacers, border boxes,
  tabs, headless notebooks, dialogs, and windows persistent layout participants
  that recompute child geometry when their available area changes.
- Add dialog size targets for content sizing, fixed cells, viewport
  percentages, and filling the available desktop, with independent minimum and
  maximum constraints and terminal-specific viewport margins.
- Make ordinary dialogs user-resizable when their constraints permit it;
  remember a user-requested size while temporarily clamping the actual size to
  the available terminal.
- Distinguish hidden controls that retain layout space from collapsed controls
  that are removed from layout.
- Define deterministic integer-cell distribution for weighted stretch and
  remainder cells.
- Relayout only for geometry- or constraint-affecting changes; visual state
  such as focus, selection, palette, and caret changes remain render-only.
- **BREAKING** Remove public/declarative absolute child placement and exact
  dialog-bounds authoring. Rectangles remain an internal layout result used by
  rendering, hit testing, and backend integration.
- **BREAKING** Migrate built-in dialogs, standard controls, and examples to the
  retained layout contract instead of preserving a parallel legacy layout
  system.
- Keep palette definitions, terminal backend contracts, general declarative
  state reconciliation, and unrelated widget behavior outside this change.

## Capabilities

### New Capabilities
- `constraint-layout`: Retained measurement, arrangement, size constraints,
  responsive sizing policies, spacers, overflow, visibility, and relayout
  behavior shared by imperative and declarative UI.

### Modified Capabilities
- `core-runtime`: Make widget geometry the arranged result of retained layout
  and propagate resize and layout invalidation through retained subtrees.
- `declarative-ui`: Replace one-shot semantic layout lowering and exact-bounds
  escape hatches with retained constraint-layout authoring across builders,
  macros, and the text DSL.
- `widget-library`: Give standard controls and shell widgets intrinsic size
  constraints, retained container layout, responsive dialog behavior, and
  layout-aware visibility.

## Impact

This affects the core widget trait/dispatch surface, container ownership,
dialog and window sizing, root resize handling, focus/hit-testing geometry,
declarative schemas and parsers, standard utility dialogs, examples, and a
large portion of geometry-focused tests. It deliberately changes unreleased
public APIs that currently accept exact bounds or construct child controls at
coordinates. No new external dependency or backend protocol is required, and
the language-neutral constraint model becomes part of the reference behavior
for the planned Python, MISRA-C++, and Ada ports.
