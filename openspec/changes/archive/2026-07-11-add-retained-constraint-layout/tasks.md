## 1. Constraint Model And Allocation

- [x] 1.1 Add portable size-constraint, axis-target, viewport-margin, visibility, and measure-context types with invariant validation.
- [x] 1.2 Implement content, fixed-cell, percentage, and fill target resolution with min/max and physical-envelope clamping tests.
- [x] 1.3 Implement deterministic weighted allocation with maximum redistribution, largest remainders, source-order ties, and exhaustive edge-case tests.
- [x] 1.4 Define layout invalidation and measure/arrange result signaling separately from ordinary render damage.

## 2. Retained Layout Widgets

- [x] 2.1 Add retained layout widget ownership and dispatch without flattening children into their containing window.
- [x] 2.2 Implement retained row and column measurement/arrangement with padding, spacing, alignment, child constraints, and weighted stretch.
- [x] 2.3 Implement retained grid measurement/arrangement with tracks, spans, padding, spacing, and resize tests.
- [x] 2.4 Implement fixed, weighted, and minimum-sized weighted spacers and reject contradictory exact-size-plus-weight definitions.
- [x] 2.5 Add hidden and collapsed behavior to measurement, focus/input eligibility, spacing, rendering, and layout invalidation.
- [x] 2.6 Enforce deterministic clipping and hit testing when aggregate minimum size exceeds a container's client bounds.

## 3. Standard Control Measurement

- [x] 3.1 Give content-sized labels, static text, buttons, check/radio controls, progress controls, and related widgets intrinsic constraints and nonstretch defaults.
- [x] 3.2 Give inputs and drop-downs intrinsic constraints with horizontal stretch defaults.
- [x] 3.3 Give editors, list boxes, trees, tab controls, and notebooks intrinsic constraints with two-axis stretch defaults.
- [x] 3.4 Make measurable text and editor-like content account for available width without introducing measurement side effects.
- [x] 3.5 Add public constraint overrides that compose consistently with each standard widget's semantic defaults.

## 4. Composite And Shell Layout

- [x] 4.1 Migrate border boxes to retain and arrange an optional client layout inside single, double, and collapsed-line borders.
- [x] 4.2 Migrate visible tabs and headless notebooks to retain and arrange page content while preserving page-switch damage and input behavior.
- [x] 4.3 Migrate window client ownership and frame measurement/arrangement to the retained layout contract.
- [x] 4.4 Migrate dialogs to responsive content layout and enable grow/size interactions only on dimensions whose effective constraints allow resizing.
- [x] 4.5 Implement content, cell, percentage, and fill top-level sizing with viewport margins against the root's usable desktop.
- [x] 4.6 Implement user-requested size overrides, temporary terminal clamping, restoration, and explicit reset behavior.
- [x] 4.7 Route terminal root resize through retained top-level layout while preserving popup cleanup, focus repair, and exact render damage.

## 5. Declarative Authoring

- [x] 5.1 Replace build-time `UiLayoutSpec` coordinate lowering with retained row, column, grid, and spacer node construction.
- [x] 5.2 Add builder APIs for constraints, size targets, viewport margins, stretch, fixed/weighted spacers, hidden, and collapsed state.
- [x] 5.3 Add equivalent macro DSL syntax and compile-time validation for all retained layout properties.
- [x] 5.4 Add equivalent text DSL parsing, diagnostics, and schema inspection for all retained layout properties.
- [x] 5.5 Preserve retained layout information through binding, component expansion, `@children` projection, tracked mounting, and semantic action/field identity.
- [x] 5.6 Verify that layout-affecting mounted updates invalidate layout without introducing general automatic tree reconciliation.

## 6. Repository Migration And API Removal

- [x] 6.1 Migrate form-dialog builders and form content placement from calculated coordinates to retained semantic layouts.
- [x] 6.2 Migrate file, directory, color, character, command-palette, list, message, timed, and other standard utility dialogs.
- [x] 6.3 Migrate `hello_window` galleries, demos, and all examples to responsive retained layouts and representative size policies.
- [x] 6.4 Migrate internal tests and remaining repository callers away from public child coordinates and exact dialog bounds.
- [x] 6.5 Remove public/declarative exact-bounds and coordinate-placement APIs and verify no parallel legacy layout mode remains.
- [x] 6.6 Update public exports, API documentation, and human-readable module comments for the final constraint-layout model.

## 7. Correctness, Rendering, And Performance Verification

- [x] 7.1 Add nested layout tests covering growth, shrinkage, min/max constraints, margins, visibility, clipping, and repeated resize stability.
- [x] 7.2 Add event/focus/hit-test tests proving arranged geometry and clipping are used after resize and page changes.
- [x] 7.3 Add damage tests proving rearrangement damages old/new unions while visual-only changes do not invoke measurement.
- [x] 7.4 Add regression tests for dialog move/size commands, modal/modeless flows, tabs, editors, scrollbars, and palette switching after migration.
- [x] 7.5 Profile representative render/event paths and remove avoidable repeated measurement or full-tree layout work.
- [x] 7.6 Run formatting, the complete test suite, clippy, and coverage-sensitive checks with no new warnings.
- [x] 7.7 Manually exercise responsive dialogs at narrow, classic 80-column, wide, and dynamically resized terminal dimensions on available terminal and console backends.
- [x] 7.8 Record the completed architecture, API removals, validation results, and any deferred container features in `PORT_CONTEXT.md` before archive.
