## Why

Valid but deeply nested `.fvui` controls, component chains, and import graphs
can currently overflow the Rust process stack and abort runtime loading or a
Cargo build. Accidental implementation limits must be replaced by explicit
portable ceilings and recoverable diagnostics before Rust becomes the
behavioral reference for other ports.

## What Changes

- Define version-1 limits for syntax nesting, expanded control depth,
  component expansion depth, active import depth, and total source count.
- Publish stable diagnostic categories and exact inclusive counting rules for
  every limit.
- Reject excessive syntax before recursive parsing can consume the host stack.
- Bound import traversal before descending or adding a source beyond the
  portable limits.
- Validate component expansion and final retained control depth before
  lowering constructs widgets.
- Keep runtime-loaded and build-compiled `.fvui` on the same diagnostics and
  normalized behavior.
- Add just-below, at-limit, and above-limit regressions, including process-safe
  probes for the audit's former abort shapes.
- Keep ordinary practical documents and wide sibling collections unaffected.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `fvui-language`: define bounded source, import, component-expansion, and
  retained-control complexity for portable `.fvui` 1.0.
- `rust-fvui-build`: require build-time translation to report the same bounded
  diagnostics without aborting or publishing partial output.

## Impact

- Affects the `.fvui` parser, multi-source compiler, semantic structural
  validation, retained lowering preconditions, build-helper diagnostics,
  conformance tests/fixtures, language documentation, and `PORT_CONTEXT.md`.
- Adds public Rust constants describing the portable v1 limits.
- No grammar, type, action, model, layout, renderer, backend, palette, or
  generated binding API is redesigned.
- Native Rust builders remain host-language APIs; this change bounds canonical
  `.fvui` runtime/build inputs.
- No new dependency or worker thread is introduced.
