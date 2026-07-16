## Why

Retained `.fvui` component preparation currently performs one full property
scan for every declared property and republishes a cloned state map after each
scan. Measured startup cost grows quadratically and default-expression errors
are silently ignored, even though semantic analysis already records an acyclic
dependency graph.

## What Changes

- Define deterministic construction-time semantics for component property
  defaults and their dependencies.
- Reject default dependency cycles before mounting and preserve the existing
  semantic diagnostic.
- Evaluate each acyclic default exactly once in dependency order.
- Report default-expression evaluation failures and leave the UI unprepared
  rather than substituting a silent type default.
- Preserve the existing ordering in which component defaults initialize local
  state before instance and host-provided initial assignments override public
  properties.
- Share the same preparation algorithm between runtime-loaded and
  build-generated `.fvui`.
- Add dependency-order, forward-reference, failure, parity, and large-component
  scaling regressions.
- Do not turn defaults into live reactive bindings, change expression syntax,
  add normalized-model fields, or redesign ordinary property transactions.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `fvui-language`: define component property default dependency, evaluation
  order, override, cycle, and failure semantics.
- `quality-portability`: require component preparation to scale with declared
  defaults and dependency edges rather than the square of property count.

## Impact

- Primarily affects `src/declarative/fvui/retained.rs`, focused semantic and
  retained tests, generated/runtime parity coverage, performance evidence,
  canonical specs, and `PORT_CONTEXT.md`.
- No public Rust API, `.fvui` grammar, normalized data structure, generated
  binding signature, widget, layout, backend, or palette contract changes.
- Previously silent runtime failures in a property default become explicit
  preparation errors.
