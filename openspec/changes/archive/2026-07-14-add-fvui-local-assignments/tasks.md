## 1. Portable Frontend And Normalization

- [x] 1.1 Replace action-call-only event syntax with a two-variant action-call or single-assignment handler AST and parser while preserving existing action source.
- [x] 1.2 Resolve assignment targets as lexical `self` properties, accept only `private`/`out`/`in-out`, enforce compatible right-hand expression types, and add stable diagnostics for every rejected target or broader statement form.
- [x] 1.3 Extend the language-neutral normalized event and component-forwarding model with resolved assignment handlers, dependencies, spans, and deterministic normalized printing.

## 2. Retained Runtime Dispatch

- [x] 2.1 Generalize mounted command and richer-control-event mappings from action calls to typed event handlers, including parent-local consumption of forwarded child actions.
- [x] 2.2 Add an explicit public mounted dispatch outcome for unhandled commands, local mutations, and typed actions; pass retained-root mutation context through command/control-event dispatch and migrate all in-tree callers.
- [x] 2.3 Evaluate assignment expressions against current component-instance state, apply writes through the existing dependency transaction, report unchanged writes accurately, preserve instance isolation, and leave the target unchanged on right-hand evaluation failure.

## 3. Portable Corpus, Documentation, And Examples

- [x] 3.1 Promote the existing local-assignment source to valid coverage and add invalid target/direction/type/statement fixtures plus normalized and runtime transition expectations to the shared manifest.
- [x] 3.2 Update the canonical grammar, binding/action semantics, deferred-feature list, control documentation where relevant, and public API comments for local assignments and dispatch outcomes.
- [x] 3.3 Update runtime examples and the `hello_window` `.fvui` inspector so at least one visible component-local behavior uses assignment without a host action round trip.
- [x] 3.4 Record the final portable semantics, API boundary, validation results, and still-deferred statement-block/compile-time work in `PORT_CONTEXT.md`.

## 4. Verification And Quality Gates

- [x] 4.1 Add focused lexer/parser/semantic tests for valid assignment syntax, action compatibility, lexical scope, property directions, type errors, and rejection of statement blocks or generalized l-values.
- [x] 4.2 Add retained-runtime tests for direct command and richer event dispatch, repeated current-state evaluation, reactive binding/conditional/layout updates, unchanged writes, evaluation errors, component isolation, and parent assignment from a child action.
- [x] 4.3 Run the complete shared conformance corpus, formatting, debug all-target tests, optimized library tests, strict Clippy, rustdoc warnings, diff checks, coverage review of changed modules, and strict OpenSpec validation.
