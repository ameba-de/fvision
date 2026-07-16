## Context

Semantic analysis assigns globally stable property IDs, records every default
expression's direct property dependencies, and rejects dependency cycles.
Retained lowering nevertheless initializes each instance by scanning all
properties `property_count` times. After every scan it clones the complete
property map into instance state so later passes can observe prior values.

That algorithm eventually resolves forward references in acyclic graphs, but
its work is quadratic even when every default is constant. It also ignores
evaluation errors and leaves the property's portable type default in place.
Both runtime-loaded and generated `.fvui` reach this same lowerer, which
explains their matching measured curve.

## Goals / Non-Goals

**Goals:**

- Evaluate every declared component default once.
- Respect direct and transitive dependency order independently of source order.
- Preserve deterministic ordering for unrelated defaults.
- Keep construction defaults before instance/host initial overrides.
- Reject cycles and runtime default-evaluation failures before mounting.
- Preserve runtime/generated behavior and public APIs.

**Non-Goals:**

- Making defaults reactive after construction.
- Recomputing dependent defaults when an instance assignment overrides one of
  their inputs.
- Changing property directions, expression grammar, normalized expression
  representation, or ordinary mounted transactions.
- Persisting a language-specific sort order in the portable normalized model.

## Decisions

### 1. Derive one dependency order per normalized component

`Lowerer` prepares a cached source-index order for every component before any
instances are lowered. For properties with defaults, Kahn's algorithm counts
dependencies on other defaulted properties and records reverse dependent
edges. Dependencies on properties without defaults are already available
through their portable type value and therefore do not delay evaluation.

Among simultaneously ready defaults, source declaration order is used as the
deterministic tie-breaker. The result is work proportional to properties and
dependency edges, plus ordered-map/set overhead, rather than repeated complete
passes.

Deriving the order in semantic analysis and storing it in
`NormalizedComponent` was rejected because dependencies already contain all
portable information, and adding an implementation-oriented cache field would
expand generated ABI/source without improving language semantics.

A changed-dependency work queue was also considered. It would avoid a separate
sort but can reevaluate defaults whose inputs change during construction. Since
the graph is static and acyclic, a topological order gives the stronger
exactly-once guarantee.

### 2. Publish each evaluated value directly to instance state

The instance begins with one map containing portable type defaults. Each
default is evaluated in the cached order and inserted directly into that map.
The next expression therefore sees all prerequisite defaults without cloning or
republishing the entire map.

After defaults complete, authored instance assignments and host initial values
retain their existing override order. Defaults remain initializers, not hidden
reactive bindings.

### 3. Fail explicitly on invalid default preparation

Although the source frontend rejects dependency cycles, the lowerer also
detects an incomplete topological order as a defensive generated-document
invariant and returns a lowering error. Any checked arithmetic, conversion,
model access, or other default-expression evaluation failure is propagated
instead of silently retaining the type default.

The prepared tree is not returned until lowering succeeds, so these failures
cannot partially mount widgets or expose a half-initialized component.

### 4. Measure the shared path, not two implementations

Focused tests cover constants, reverse-order chains, branching dependencies,
non-default dependencies, cycles, evaluation failures, and override ordering.
Generated/runtime parity tests prove both entry paths still call the same
lowerer. A disposable release-mode measurement repeats the audit's large
component shape and records before/after scaling without adding a permanent
benchmark dependency.

## Risks / Trade-offs

- **[Unrelated defaults change relative order]** -> Ready defaults are selected
  by source index, preserving deterministic declaration order where
  dependencies do not constrain it.
- **[Malformed generated documents bypass semantic cycle checks]** -> The
  lowerer validates that every default entered the order and returns a
  recoverable error otherwise.
- **[Previously ignored default errors become visible]** -> This is deliberate:
  preparation now reports the source-defined evaluation failure instead of
  constructing misleading state.
- **[Large expressions still cost more than property count]** -> The guarantee
  is one evaluation per default; expression work remains proportional to the
  authored normalized expression.

## Migration Plan

1. Add a deterministic component-default ordering helper and focused tests.
2. Cache orders when constructing the lowerer.
3. Replace repeated scans/map clones with exactly-once ordered evaluation.
4. Add failure, override, runtime/generated parity, and large-shape coverage.
5. Measure release scaling, run project gates, update context/specs, archive,
   and commit.

No source or API migration is required. A document that relied on a silently
ignored failing default must correct that default.

## Open Questions

None.
