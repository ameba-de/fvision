## Context

The audit reproduced a panic from
`Surface::new(Size::new(0, 5)).rows().count()`: `Surface::rows` uses
`slice::chunks(width)`, whose chunk size must be non-zero. `Surface` itself
otherwise permits empty dimensions and safely stores no cells.

Host size and surface size have different roles. An empty `Surface` is a valid
portable value useful for custom hosts and boundary code. An empty host
measurement is not a usable retained layout viewport and should not replace
the application's last valid bounds.

## Goals / Non-Goals

**Goals:**

- Make every public `Surface` dimension combination safe and deterministic.
- Preserve the two-dimensional row contract even when width is zero.
- Keep transient zero-axis host measurements away from retained layout and
  output presentation.
- Preserve existing behavior for every non-empty size.
- Keep custom I/O implementations source-compatible.

**Non-Goals:**

- Requiring built-in terminal/native output APIs to present a zero-sized frame.
- Clamping zero dimensions to one cell and thereby inventing geometry.
- Changing general clipping, layout, resize quiet-period duration, or renderer
  diff policy.
- Adding a new host-size error type.

## Decisions

### 1. A zero-width surface has `height` empty rows

`Surface::rows()` remains an exact-size iterator:

- `0xN` yields exactly `N` empty slices;
- `Nx0` yields zero rows;
- `0x0` yields zero rows; and
- non-empty surfaces preserve their current row slices.

This maintains the invariant that row count equals surface height. Returning
zero rows for `0xN` would erase the declared vertical dimension and make custom
row-oriented hosts infer a different size from iteration.

The implementation uses a small dedicated iterator rather than fabricating
cells or special-casing callers.

### 2. Empty surfaces remain valid values

`get` and `set` return `None` for every coordinate on an empty axis. `clear`,
clone, equality, and row iteration remain safe no-ops or value operations.
`Surface::new` does not clamp or reject dimensions.

### 3. Empty host measurements are ignored, not clamped

Application startup and resize handling accept only sizes whose width and
height are both non-zero. An empty initial output probe keeps the application's
current/authored bounds. A standalone empty resize event neither changes root
bounds nor asks the output to blank/present an empty frame.

During an active valid resize burst, an empty resize observation counts as
continued host activity and resets the quiet deadline, but it does not replace
the latest non-empty size and is not passed to output blanking. The eventual
frame uses the latest valid size.

Clamping to `1xN` or `Nx1` was rejected because it creates synthetic geometry
that can trigger misleading relayout and output calls.

## Risks / Trade-offs

- **[A host reports only empty sizes forever]** -> The application retains its
  configured last usable size and waits for ordinary input or a later valid
  resize; it does not invent geometry.
- **[Repeated empty rows all reference the same empty slice]** -> Empty slices
  have no mutable content and row index comes from iterator position, so this
  is observationally correct.
- **[A direct platform backend call receives an empty surface]** -> Core
  iteration remains safe, but the application contract prevents built-in
  presentation from depending on host APIs that reject zero geometry.

## Migration Plan

1. Add a dedicated exact-size surface row iterator and dimension regressions.
2. Ignore empty initial and immediate resize sizes in `Application`.
3. Preserve the latest valid size across empty observations in timed bursts.
4. Add custom row-output and resize tests.
5. Update canonical specs/context and run all project gates.

No caller migration is required.

## Open Questions

None.
