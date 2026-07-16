# `.fvui` 1.0 Language Contract

This document defines the canonical, language-neutral source syntax used by
all FVision ports. It is an implementation contract and conformance reference,
not the eventual tutorial/manual.

## Source And Version

- Source files are UTF-8.
- Identifiers are portable ASCII: `[A-Za-z_][A-Za-z0-9_]*`.
- User-visible text and string values may contain any Unicode scalar value.
- Every source starts with `fvui 1;`.
- `#` and `//` start line comments.
- Source locations count Unicode scalar values, starting at line 1, column 1.
- A source file may contain imports, type declarations, component declarations,
  and at most one root `ui` block. Imported library files may omit `ui`.

## Import Resolution

Import strings are portable relative paths. Absolute paths and explicit parent
components are invalid. A filesystem-backed resolver canonicalizes its
configured root and each existing target, rejects targets outside that root,
and returns the target's canonical root-relative path as source identity.
Filesystem aliases are allowed when their target remains inside the root; all
aliases of one target therefore participate in duplicate and cycle handling as
one source. Resource and in-memory resolvers preserve the same relative-path
and stable-identity behavior without requiring filesystem mechanics.

## Portable Complexity Limits

Canonical `.fvui` 1.0 uses inclusive, language-neutral complexity limits:

- 128 active nested syntax constructs;
- 32 expanded retained structural steps on one root-to-leaf path, counting the
  first root control as depth 1;
- 16 active component instances on one expansion path;
- 256 active imported sources in one chain, including the root source; and
- 4,096 distinct logical sources in one compilation, including the root.

The first construct beyond a limit is rejected recoverably with, respectively,
`syntax-nesting-limit`, `control-depth-limit`,
`component-expansion-limit`, `import-depth-limit`, or `source-count-limit`.
The diagnostic span identifies that first excessive construct or import edge.
Projected `@children` content is measured at its expansion position. Existing
source aliases count once by logical identity. Runtime loading and build-time
translation use the same limits and must not construct or publish partial
output after a limit diagnostic.

## Lexical Grammar

```ebnf
identifier     = ascii_letter | "_", { ascii_letter | digit | "_" } ;
qualified_name = identifier, { ".", identifier } ;
integer        = [ "-" ], digit, { digit } ;
string         = '"', { string_char | escape }, '"' ;
escape         = "\\n" | "\\r" | "\\t" | "\\\\" | "\\\""
               | "\\0" | "\\u{", hex_digit, { hex_digit }, "}" ;
comment        = ( "#" | "//" ), { any_char_except_newline } ;
```

Whitespace and comments separate tokens and are otherwise insignificant.
The punctuation tokens are `{ } ( ) [ ] < > , . : ; ?`. The operator tokens
are `=`, `<=>`, `=>`, `!`, `-`, `*`, `/`, `%`, `+`, `<=`, `>=`, `==`, `!=`,
`&&`, and `||`. Lexers consume the longest valid token.

Unknown escapes, surrogate scalar values, overlong Unicode escapes, integer
overflow, and unterminated strings are errors. Integers are signed 64-bit and
all arithmetic is checked.

## Document Grammar

The grammar below is normative in structure. The control catalog defines which
properties, events, and children are valid for each resolved control type.

```ebnf
document          = version, { import | enum_decl | record_decl
                    | component_decl }, [ ui_decl ], eof ;
version           = "fvui", integer, ";" ;
import            = "import", "{", import_names, "}", "from", string, ";" ;
import_names      = identifier, { ",", identifier }, [ "," ] ;

enum_decl         = "enum", identifier, "{", enum_items, "}" ;
enum_items        = identifier, { ",", identifier }, [ "," ] ;
record_decl       = "record", identifier, "{", { field_decl }, "}" ;
field_decl        = type, identifier, ";" ;

component_decl    = "component", identifier, "{",
                    { property_decl | action_decl | node }, "}" ;
property_decl     = direction, "property", "<", type, ">", identifier,
                    [ "=", expression ], ";" ;
direction         = "in" | "out" | "in-out" | "private" ;
action_decl       = "action", identifier, "(", [ parameters ], ")", ";" ;
parameters        = parameter, { ",", parameter }, [ "," ] ;
parameter         = type, identifier ;

type              = "bool" | "int" | "string" | qualified_name
                  | "optional", "<", type, ">"
                  | "model", "<", type, ">" ;

ui_decl           = "ui", "{", { node }, "}" ;
node              = control_node | conditional_node | children_slot
                  | concise_form ;
control_node      = qualified_name, [ identifier ], "{", { node_member }, "}" ;
node_member       = property_binding | event_binding | node ;
property_binding  = identifier, ( ":" | "<=>" ), expression, ";" ;
event_binding     = "on", identifier, ":", event_handler, ";" ;
event_handler     = action_call | assignment ;
action_call       = reference, "(", [ arguments ], ")" ;
assignment        = "self", ".", identifier, "=", expression ;
arguments         = expression, { ",", expression }, [ "," ] ;
children_slot     = "@children", [ ";" ] ;

conditional_node  = "when", expression, "{", { node }, "}",
                    [ "else", "{", { node }, "}" ] ;

concise_form       = "form", identifier, string, "{",
                     { form_field | form_action }, "}" ;
form_field         = form_field_kind, identifier, ":", string,
                     [ "=", expression ], "<=>", reference, ";" ;
form_field_kind    = "text" | "integer" | "checkbox" | "choice"
                   | "select" ;
form_action        = form_action_kind, identifier, ":", string, "=>",
                     action_call, ";" ;
form_action_kind   = "default" | "action" | "cancel" ;
```

`@children` is valid exactly once inside a component template. Caller content
is projected at that position. Named slots, implicit projection, and fallback
slot content are not part of version 1.

## Concise Form Sugar

Forms remain a semantic convenience, not a separate runtime. This source:

```fvui
form account "Account" {
    text name: "~N~ame" <=> self.name;
    integer age: "~A~ge" <=> self.age;
    checkbox logs: "~L~ogs" <=> self.logs;
    choice mode: "~M~ode" = ["Fast", "Safe"] <=> self.mode;
    select theme: "~T~heme" = ["Color", "Mono", "Dark"] <=> self.theme;
    default save: "~S~ave" => self.save(self.name);
    cancel cancel: "Cancel" => self.cancel();
}
```

normalizes to a `Form` containing standard field, label, input/cluster/select,
layout, and button controls. `:` supplies a one-way initial expression, `<=>`
supplies a writable two-way property reference, and `=>` connects an action row
to a typed host action. Form sugar cannot express behavior unavailable to its
expanded standard controls.

## Expressions

Expressions are pure and deterministic. Highest precedence appears first:

| Precedence | Operators/forms | Result |
| --- | --- | --- |
| 1 | literals, references, calls, indexing, field access, parentheses | typed value |
| 2 | `!`, unary `-` | bool/int |
| 3 | `*`, `/`, `%` | checked int |
| 4 | `+`, `-` | checked int or string concatenation for `+` |
| 5 | `<`, `<=`, `>`, `>=` | bool |
| 6 | `==`, `!=` | bool |
| 7 | `&&` | bool |
| 8 | `||` | bool |
| 9 | `condition ? when_true : when_false` | common branch type |

References begin with `self`, an imported/type name where permitted, or the
model-item name supplied by a collection schema. A two-way binding expression
must be exactly one writable property reference. Pure built-ins in version 1
are `string(value)`, `int(value)`, `format(template, values...)`, `length(value)`,
`min(int, int)`, `max(int, int)`, and `clamp(int, int, int)`.

No expression may mutate state, perform I/O, call arbitrary host code, allocate
unbounded work, or depend on target integer width. Division by zero, overflow,
and failed explicit conversion are defined evaluation errors.

## Portable Types

- `bool`: `true` or `false`.
- `int`: signed two's-complement mathematical range `-2^63..2^63-1`; operations
  are checked rather than wrapping.
- `string`: a sequence of Unicode scalar values. Display width is a retained
  control/layout concern, not a string-length semantic.
- `enum`: nominal declaration; values use `Type.Item`.
- `optional<T>`: either `none` or one `T` value.
- `record`: nominal named fields in declaration order.
- `model<T>`: observable ordered records with optional stable row keys. Tree
  schemas additionally define hierarchical child relationships.

Target-sized integers, pointers, closures, backend command identifiers, native
object references, and language-specific exceptions are not portable values.

Four nominal enums are built into every version-1 compilation and cannot be
redeclared:

- `Visibility`: `visible`, `hidden`, `collapsed`
- `Alignment`: `start`, `center`, `end`, `stretch`
- `BorderStyle`: `none`, `single`, `double`
- `SizeTarget`: `content`, `cells`, `percent`, `fill`

Enum values remain qualified, for example `Visibility.collapsed` and
`SizeTarget.percent`.

## Retained Layout

`Row`, `Column`, and `Grid` remain in the retained tree. `gap` and `padding`
are nonnegative cell counts. Linear containers accept `align`; grids accept a
positive `columns` count. A direct layout child may declare:

- `min_width`, `width`, `max_width`, and `width_stretch`
- `min_height`, `height`, `max_height`, and `height_stretch`
- `visible`
- `grid_row`, `grid_column`, `row_span`, and `column_span` when inside a grid

Omitted axis members preserve the control's intrinsic constraints. An authored
`width` or `height` is the preferred size; minimum, maximum, and stretch remain
independent. Hidden children retain their allocated space. Collapsed children
consume neither size nor adjacent gap. Layout properties may use one-way
component bindings and update their containing retained layout without
remounting it.

`Spacer` reserves `size` cells when `weight` is zero. A nonzero `weight`
receives main-axis surplus proportionally after reserving `minimum` (and
`size`, if larger).

`Window` and `Dialog` use responsive axis policies. With no explicit target,
an omitted `width`/`height` uses content size and a supplied value implies a
cell target. Explicit targets use:

```fvui
Dialog shell {
    width_target: SizeTarget.percent;
    width: 75;
    min_width: 60;
    max_width: 120;
    height_target: SizeTarget.fill;
    viewport_margin: 2;
    Column body {}
}
```

`SizeTarget.cells` and `SizeTarget.percent` require the corresponding numeric
axis value; percentages are in `0..=100`. `content` and `fill` do not take one.
Physical terminal bounds and `viewport_margin` always clamp the result after
the authored minimum and maximum. `resizable` controls user-driven resizing;
terminal-driven responsive layout remains active either way.

## Binding And Action Semantics

- `property: expression;` is one-way. Dependencies update the target.
- `property <=> self.value;` is two-way and requires a writable compatible
  `out`, `in-out`, or private property plus an editable control property.
- `in` properties are host-writable and UI-read-only.
- `out` properties are UI-writable and host-readable.
- `in-out` properties are writable by host and UI.
- `private` properties are visible only inside their component instance.
- `on event: self.action(arguments);` forwards one typed control event to one
  declared host action.
- `on event: self.property = expression;` performs one component-local write.
  The target must be exactly one lexical `self` property declared `out`,
  `in-out`, or `private`; `in` remains UI-read-only. The right side uses the
  existing pure typed expression language and is evaluated from current
  instance state before the target is changed.
- Component-instance action forwarding uses the same handler alternatives, so
  a parent may consume a child action with one assignment to the parent's
  lexical `self`. Concise form action rows remain action-call-only.

One-way dependency cycles are invalid. Two-way bindings form an equivalence
group with deterministic transaction propagation. Local assignments use that
same dependency transaction and report whether retained state changed. Host
action handlers continue to own business logic and unrelated application
state. An event handler is never a statement block: multiple statements,
compound assignment, local variables, generalized l-values, and control/model
field mutation are rejected.

## Conditional And Model Semantics

`when` retains both analyzed branches but only the active branch participates
in layout, focus, input, and rendering. Inactive branch state is preserved.
List and tree controls consume `model<T>` through their schemas and receive
reset/insert/remove/replace/move/field-change notifications. Arbitrary visual
repeaters are not part of version 1.

## Diagnostics And Normalization

Diagnostics have a stable category, primary source span, optional related
spans, and human text. Port conformance compares category and spans, not exact
English wording. Semantic normalization resolves names/types/control schemas,
desugars forms, assigns deterministic declaration/property/action IDs, records
dependencies, and contains no target-language runtime objects.

## Native Helpers And Runtime Boundary

`.fvui` is the only portable text grammar. A port may additionally provide
native builders, macros, generated wrappers, or direct normalized-model APIs,
but their syntax is local to that implementation. In Rust, `UiSpec`,
`FormSpec`, `FormState`, and the associated macros are such native helpers;
they are not parsed as `.fvui` and do not define language compatibility.

Canonical runtime-loaded source produces typed `UiValue` properties, typed
actions, observable models, and stable semantic component/control paths.
Rust-native tracked forms can expose supported field values through the same
portable `UiValue` primitives, while retaining their existing Rust-specific
form API.

## Shared Conformance Corpus

`data/fvui/manifest.tsv` is the port-neutral fixture index. Its entries cover
valid source, rejected source, normalized output, diagnostic category/span
expectations, and runtime transition scripts. Files under `runtime/` use a
tab-separated operation log so every port can replay the same property,
action, assignment outcome, conditional, list, and tree transitions without
importing Rust code.
Fixture paths are relative to `data/fvui`; unlisted expectation files and
missing manifest targets are conformance failures.

## Explicitly Deferred

- Statement blocks, multiple statements, compound assignment, and local variables
- General scripting and arbitrary host functions
- Generic visual repeaters and general tree reconciliation
- Named or fallback slots
- Inline Rust procedural-macro syntax and generated typed component wrappers
- Python, MISRA-C++, and Ada generators or runtime implementations
