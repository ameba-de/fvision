## Context

`MountedFvui::transact` currently uses one queue for both dependency evaluation
and mutation. It immediately writes component properties, updates each
`RuntimeBinding::last_value`, and applies control, conditional, layout, model,
and custom-control changes to `Root`. Any later expression, conversion, target,
factory, or evaluation-limit error therefore returns after some state has
already changed.

The same function is reached by runtime host setters, generated Rust setters,
local assignments, forwarded assignments, and editable two-way controls. The
portable contract already calls host property changes atomic and requires local
assignments to use the same transaction.

`Root` and `WidgetNode` are cloneable, so cloning the entire retained tree would
offer simple rollback. That would make every reactive update scale with the
whole UI and copy render caches, widget state, editor contents, and unrelated
windows. This conflicts with the dependency-directed runtime and is not an
acceptable default.

Custom controls are the hardest boundary. Their current `update` callback owns
`&mut Root` and may return an error after arbitrary mutation. No runtime wrapper
can provide atomic failure semantics around that contract without cloning the
whole tree.

## Goals / Non-Goals

**Goals:**

- Guarantee that every recoverable transaction error leaves component
  properties, binding caches, retained controls, layout, conditional state,
  model-target registrations, focus, and damage exactly as they were.
- Preserve one shared transaction path for runtime, generated, local,
  forwarded, and two-way writes.
- Keep successful work proportional to the affected dependency closure rather
  than the complete UI.
- Coalesce repeated evaluations and target writes so one transaction commits
  only final values.
- Make custom-control updates compatible with the same atomic contract.
- Preserve current public setter result types and generated setter signatures.

**Non-Goals:**

- Changing `.fvui` syntax, property directions, expression semantics, models,
  actions, layout policy, or command routing.
- Fixing the separate component-default preparation algorithm or defining new
  default-expression cycle behavior.
- Making arbitrary host callbacks transactional.
- Recovering from panics or from a custom factory that violates its documented
  infallible commit contract.
- Cloning or remounting the complete `Root` for ordinary property updates.

## Decisions

### 1. Split transactions into preparation and commit

`transact` will first build a sparse `TransactionPlan` without mutating
`MountedFvui` or `Root`. Preparation contains:

- final staged values for changed `PropertyKey`s;
- final staged `last_value` entries for affected runtime bindings;
- converted and validated retained mutations;
- staged model-target registration changes; and
- final changed/unchanged status.

Only after dependency evaluation, conversion, target validation, custom
validation, and the evaluation limit all succeed will the plan be committed.

Alternative considered: save and restore individual values while retaining the
current interleaved algorithm. This is fragile because root mutations affect
focus, damage, command state, layout caches, and custom code, and rollback
would itself need fallible inverse operations.

### 2. Evaluate expressions against a sparse property overlay

Runtime expression evaluation will resolve a property from the transaction
overlay first and the mounted instance state second. The dependency queue will
update only this overlay during preparation.

Binding comparisons use the binding value already staged in the current
transaction, falling back to the mounted `last_value`. If several dependency
changes cause the same binding or target to be evaluated repeatedly, only its
final value reaches commit.

Alternative considered: clone the complete instance map. It is much cheaper
than cloning `Root`, but still makes one local edit copy every component value
and obscures the intended dependency-directed cost.

### 3. Represent root changes as validated prepared mutations

Preparation converts each target into an internal mutation variant containing
the final concrete Rust value needed by commit. Read-only root inspection
verifies that the target widget exists, supports the property, and accepts
indices/ranges. Model text/tree projections and layout options are computed
before commit.

Commit helpers are internal and infallible after successful validation. A
failure at commit is an implementation invariant violation rather than a
recoverable transaction error.

Repeated writes to the same binding target are coalesced by stable target
identity. Commit order is deterministic and follows dependency discovery for
distinct targets.

Alternative considered: call existing fallible setters during commit and
rollback on error. That recreates the original partial-commit problem and
requires inverse operations for every widget.

### 4. Change custom factories to validate then apply

The public custom-control factory contract will replace the fallible mutating
update with two phases:

1. a read-only validation method receives `&Root`, widget identity, property,
   value, and impact and returns a recoverable result;
2. an application method receives `&mut Root` and the already validated update
   and has no recoverable error result.

The default implementation continues to describe construction-only properties.
Factories that support reactive properties must opt into both phases. The
runtime calls validation while preparing the transaction and application only
during commit.

This is intentionally breaking. Preserving a callback that can mutate and then
return `Err` would make the advertised atomic guarantee false.

Alternative considered: retain the old callback and clone `Root` only when a
transaction touches a custom control. That creates surprising whole-tree cost,
still cannot roll back factory-owned external state, and rewards a contract
that is unsafe for future ports.

### 5. Define errors and net-change reporting precisely

All recoverable failures during preparation return the existing `FvuiError`
surface and commit nothing. This includes:

- expression evaluation and typed conversion;
- evaluation-limit exhaustion;
- missing or incompatible retained targets;
- invalid layout, conditional, selection, progress, or model values;
- missing model/factory registrations; and
- custom-control validation rejection.

The returned boolean reports whether final committed state differs from the
pre-transaction state. A chain that stages changes but settles back to its
original values reports `false` and performs no root mutation.

### 6. Test all transaction entry points and late failure

Focused tests will cover:

- runtime `set_property`;
- generated typed setters through the build fixture;
- local and forwarded assignments;
- editable two-way synchronization;
- built-in control/layout/conditional/model targets;
- custom-control validation;
- evaluation-limit failure; and
- a transaction where an earlier dependent target is valid but a later
  dependency fails.

Tests will snapshot relevant mounted values, binding caches through observable
behavior, widget state, focus, damage/render output, and model-target routing
before failure and verify exact preservation afterward.

## Risks / Trade-offs

- **[Prepared mutation validation drifts from commit behavior]** -> Centralize
  conversion and target lookup so validation produces the exact typed mutation
  consumed by commit; add one test per mutation family.
- **[The sparse work queue evaluates a binding too often]** -> Track staged
  binding values and coalesce final target mutations; retain the existing hard
  evaluation limit.
- **[Commit order changes visible focus or damage behavior]** -> Preserve
  deterministic dependency order for distinct targets and test successful
  transactions against current behavior.
- **[Custom factories perform side effects during validation]** -> Document
  validation as read-only and provide only `&Root`; external interior
  mutability remains a factory contract responsibility.
- **[Custom factory migration breaks examples/users]** -> The crate is
  unreleased; update all in-tree implementations and document the direct
  method migration in the public trait.
- **[Plan allocation adds overhead to small writes]** -> Use sparse maps and
  vectors sized from the affected dependency closure; avoid full-tree clones
  and verify unchanged/localized update regressions remain healthy.

## Migration Plan

1. Add failing atomicity regressions for the confirmed host-setter example and
   late dependent failure.
2. Introduce the sparse property overlay and transaction-plan types.
3. Convert built-in target families to prepared mutations and infallible commit
   helpers.
4. Migrate the custom-control factory trait and all in-tree factories.
5. Route every existing transaction entry point through prepare/commit.
6. Add generated, local, forwarded, two-way, custom, limit, and net-zero tests.
7. Run focused `.fvui`, generated fixture, widget/root, full debug/release,
   Clippy, rustdoc, coverage-risk review, and strict OpenSpec validation.

Rollback before release is a normal source revert. There is no persisted data
or file-format migration.

## Open Questions

None. Full recoverable-error atomicity and a sparse prepare/commit design are
required; retaining the old mutating/fallible custom callback is incompatible
with that guarantee.
