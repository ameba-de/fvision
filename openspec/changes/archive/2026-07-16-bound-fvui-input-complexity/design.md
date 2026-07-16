## Context

The audit reproduced two process-aborting paths:

- retained preparation succeeded at nested `Column` depth 70 but overflowed
  around depth 80; parse-only and semantic-only probes survived depth 200,
  localizing the low ceiling to recursive retained lowering/construction/drop;
- a linear import chain succeeded at 5,000 sources but overflowed at 20,000
  because source compilation recursively visits imports.

Other recursive frontend paths include expression/type parsing, semantic node
normalization, component-cycle traversal, normalized printing, and property
dependency traversal. Future Python, MISRA-C++, and Ada implementations must
not acquire unrelated accidental ceilings.

## Goals / Non-Goals

**Goals:**

- Turn excessive but otherwise valid `.fvui` input into deterministic
  diagnostics rather than panic, abort, recursion exception, or undefined
  behavior.
- Define exact portable v1 limits large enough for real applications.
- Reject before retained widget construction can create a dangerously deep
  ownership tree.
- Preserve one behavior for runtime loading, build translation, and generated
  Rust preparation.
- Keep wide, shallow documents linear and unaffected.

**Non-Goals:**

- Supporting arbitrarily deep source through fully iterative AST and widget
  ownership.
- Applying portable `.fvui` limits to Rust-native builder values.
- Limiting source bytes, sibling controls, properties, model rows, expression
  operation count, or runtime reactive transactions in this change.
- Fixing the separate quadratic component-default evaluator.
- Changing stack sizes or spawning parser/compiler worker threads.

## Decisions

### 1. Publish five inclusive portable limits

`.fvui` 1.0 uses these inclusive maxima:

- syntax nesting: 128 active nested syntax constructs;
- expanded control depth: 32 retained structural steps on one root-to-leaf
  path, with the first root control at depth 1;
- component expansion depth: 16 active component instances on one expansion
  path;
- import depth: 256 active sources including the root source;
- source count: 4,096 distinct logical sources including the root source.

The limits are exposed by the Rust `fvui` module and documented
language-neutrally. Implementations may use stricter internal recursion
thresholds only if they still accept every portable input at these maxima.

Alternative considered: choose limits dynamically from available stack size.
That would make source portability and build reproducibility host-dependent.

### 2. Give each dimension one stable diagnostic category

The categories are:

- `syntax-nesting-limit`;
- `control-depth-limit`;
- `component-expansion-limit`;
- `import-depth-limit`; and
- `source-count-limit`.

The primary span is the first source construct or import edge that would exceed
the relevant maximum. The English message includes the numeric limit, but
cross-port conformance compares category and span rather than exact wording.

At-limit input succeeds. The first above-limit construct in deterministic
source/import order is rejected.

### 3. Preflight syntax and guard recursive parser forms

After lexing, balanced brace/bracket/parenthesis nesting is checked before
recursive node or expression parsing. Recursive type and expression forms also
use a parser recursion counter so unary chains and nested generic type wrappers
cannot bypass delimiter preflight.

When syntax exceeds the limit, parsing returns no document and preserves lexer
diagnostics plus one `syntax-nesting-limit` diagnostic. It does not build and
then drop an over-deep AST.

### 4. Bound imports before descent and source insertion

The compiler retains deterministic depth-first import order but checks:

- active source-chain length before descending into a new source; and
- distinct logical source count before inserting a new source.

An import is resolved far enough to establish its stable logical identity.
An over-depth new source is not inserted or descended, and a resolved new
source beyond the count limit is not inserted. Existing logical sources used
for cycle or duplicate handling do not consume a second source-count slot.

The compiler continues processing independent imports so diagnostics remain
useful, but each dimension is reported at most once per compilation to avoid
unbounded diagnostic floods.

Alternative considered: rewrite import traversal fully iteratively and allow
unbounded depth. Total-source memory still needs a portable ceiling, and an
unbounded contract would remain unsuitable for independent implementations.

### 5. Validate expanded structure before retained lowering

After normalization, semantic analysis walks root and component templates with
projection semantics to measure:

- active component instance depth; and
- expanded retained structural depth, counting controls, conditionals, and
  component expansion boundaries that consume recursive lowering stack.

Traversal stops at the first excess and adds the matching diagnostic. Retained
preparation already refuses any analysis containing diagnostics, so no partial
widget tree is constructed or dropped.

Component and property cycle checks use bounded or iterative graph traversal so
the validation machinery itself cannot overflow on a long shallow declaration
graph.

Retained lowering also keeps recursive dispatch frames small and boxes
transient `WidgetNode` return values. This preserves the public unboxed widget
tree while avoiding large enum return slots in every recursive lowering frame.

### 6. Share runtime and build tests

Focused frontend tests cover every limit just below, exactly at, and one above.
Retained tests exercise the former nested-control abort shape. Build-helper
tests verify the same categories are formatted and no generated output is
published. A disposable release probe may repeat the audit's deeper values to
confirm process survival, but permanent tests stay near the portable bounds.

## Risks / Trade-offs

- **[Limits reject an unusual generated UI]** -> The maxima are well above
  ordinary hand-authored structure; wide sibling collections remain
  unrestricted by this change.
- **[Counting differs across ports]** -> The spec defines inclusive maxima,
  root/source counting, retained depth, component depth, and offending spans;
  conformance fixtures exercise boundaries.
- **[Semantic validation duplicates lowering structure]** -> Keep the
  validator read-only and narrow, sharing node classification helpers where
  practical; tests compare accepted boundary inputs through actual lowering.
- **[Diagnostics cascade after a limit]** -> Suppress repeated diagnostics per
  dimension and skip the offending branch/source.
- **[Recursive normalized values still drop deeply]** -> Syntax is capped at
  128 and expanded retained construction at 32 before lowering; graph
  traversals are bounded or iterative.

## Migration Plan

1. Add public portable limit constants and boundary-test builders.
2. Add parser preflight/recursion guards and syntax boundary tests.
3. Add import depth/source-count checks and compiler diagnostics.
4. Add semantic expanded-depth/component-depth validation before lowering.
5. Harden recursive component/property graph checks.
6. Add retained and build-helper process-safe regressions.
7. Update language/spec/context documentation and run all project gates.

Rollback before release is a normal source revert. Existing practical source
files require no migration.

## Open Questions

None. The chosen limits are intentionally conservative relative to practical UI
structure and generous relative to the former accidental failure points.
