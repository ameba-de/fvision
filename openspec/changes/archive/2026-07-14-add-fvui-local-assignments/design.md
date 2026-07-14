## Context

Canonical `.fvui` currently parses every control/component event target as one
typed action call. The normalized model stores that call directly, and the
retained runtime maps a widget command or richer control event back to it.
Property mutation already has a dependency-indexed transaction path used by
host writes and two-way controls, but an event cannot invoke that path without
round-tripping through host code.

The language is unreleased and remains at `fvui 1`; the shared conformance
fixtures define the portable behavior expected from the future Python,
MISRA-C++, and Ada ports.

## Goals / Non-Goals

**Goals:**

- Express one small, deterministic component-local state change directly in an
  event handler.
- Reuse the existing expression type system and retained property transaction.
- Preserve host actions as the only route to application business logic.
- Give runtime consumers an unambiguous result for unhandled commands, local
  mutations, and typed actions.
- Keep syntax, normalized data, diagnostics, and runtime fixtures portable.

**Non-Goals:**

- Statement blocks or multiple statements in one handler.
- Compound assignment, increment/decrement operators, local variables,
  conditions, loops, arbitrary functions, or other scripting constructs.
- Writes to control properties, model rows/fields, imported state, child
  component state, or host-owned `in` properties.
- Assignment targets in concise form action rows, whose default/action/cancel
  semantics continue to emit typed actions.
- Rust compile-time `.fvui` compilation, generated wrappers, or changes to
  other language ports.

## Decisions

### Event handlers become a two-variant typed construct

The grammar changes from an action-call-only event target to exactly one event
handler:

```text
event_binding = "on", identifier, ":", event_handler, ";" ;
event_handler = action_call | assignment ;
assignment    = "self", ".", identifier, "=", expression ;
```

The existing action syntax remains source-compatible:

```fvui
on activated: self.accepted(self.page);
```

The new alternative is intentionally one assignment:

```fvui
on activated: self.page = self.page + 1;
```

This is preferred over introducing braces now because a statement sequence
would require ordering, partial-failure, and transaction-atomicity semantics
that are unnecessary for the targeted local behaviors.

### Assignment targets use component property direction

Semantic analysis resolves the target as one property in the lexical `self`
component. `private`, `out`, and `in-out` are UI-writable; `in` remains
host-writable and UI-read-only. The right-hand expression must have the exact
compatible portable property type and is normalized with its normal property
dependencies. Other reference shapes are rejected rather than generalized
into l-values.

### Expressions remain pure

Assignment is a handler operation around a pure expression, not an expression
operator. The right side keeps existing deterministic evaluation, checked
integer arithmetic, conversion, and error behavior. An error while evaluating
the right side occurs before the target property is written.

### Normalized handlers are language-neutral tagged data

Syntax and normalized models represent an event handler as either:

- a resolved typed action call, or
- a resolved property ID plus normalized right-hand expression.

Control events and component action-forwarding bindings use the same handler
shape. A child action may therefore be consumed by a parent-local assignment,
while an action-call handler continues forwarding toward the host. Concise form
actions remain action-call-only.

### Retained dispatch receives mutation context and returns an outcome

Mounted command and richer-control-event dispatch require mutable retained-root
context so an assignment can use the existing property transaction. Dispatch
returns a public outcome with three states:

- unhandled,
- handled local mutation, including whether the value actually changed, or
- emitted typed host action.

For an assignment, the runtime evaluates the right side against current
component state, calls the same dependency-directed transaction used by host
writes and two-way controls, and does not invoke host action callbacks. For an
action call, existing forwarding, argument validation, and callbacks remain
unchanged. The event is fully handled before the next frame is rendered.

Changing the current mounted dispatch signature is acceptable because the
crate is unreleased and an explicit outcome is less error-prone than treating a
successful local mutation as the same `None` used for an unknown command.

### Conformance owns the language extension

The former invalid local-assignment fixture becomes valid. New invalid fixtures
cover `in` targets, non-`self`/non-property targets, and type mismatch. The
normalized expectation records the handler variant and dependencies; runtime
fixtures prove unchanged writes, reactive binding/conditional updates,
component-instance isolation, and explicit dispatch outcomes. The language
reference removes local assignment from its deferred list while keeping
statement blocks and scripting deferred.

## Risks / Trade-offs

- **Mounted dispatch API changes** -> Update all in-tree callers together and
  cover both command and richer-control-event paths with focused tests.
- **Assignment could be mistaken for general scripting** -> Keep the grammar
  to one `self.property = pure_expression` handler and provide stable rejection
  diagnostics for every broader form.
- **Component forwarding scope could be ambiguous** -> Resolve `self` in the
  lexical component containing the handler, matching existing action
  forwarding scope.
- **Ports could implement mutation outside normal reactivity** -> Require the
  shared runtime fixture to observe the same dependency-directed updates and
  no component remount.
- **Adding syntax within `fvui 1` changes an earlier fixture** -> The language
  is unreleased; update the canonical grammar and conformance corpus together
  and retain the explicit major-version mechanism for post-release changes.

## Migration Plan

Update parser, semantics, normalized data, retained dispatch, examples, and
fixtures in one change. Existing `.fvui` action handlers remain valid. Rust
callers of mounted dispatch are migrated to pass root context and match the new
outcome. Rollback is the inverse code/fixture change because no persisted user
data or external protocol is involved.

## Open Questions

None. Statement sequences and Rust compile-time integration require separate
future exploration and proposals.
