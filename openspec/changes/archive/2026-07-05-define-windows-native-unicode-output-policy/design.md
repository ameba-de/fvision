## Context

FVision's retained renderer stores each visible cell as a UTF-8 string so
widgets and editors can represent graphemes, emoji sequences, and box-drawing
symbols uniformly. The ANSI/VT backend can stream UTF-8 text and already has
wide-glyph row repaint handling for terminals where such glyphs occupy more
than one cell.

The native Windows console renderer uses `WriteConsoleOutputW`, which takes a
buffer of `CHAR_INFO` records. Each `CHAR_INFO` contains one `WCHAR` for the
cell. That API cannot represent a non-BMP scalar or a multi-code-unit grapheme
inside one cell record. The current Rust code takes the first `char` and casts
it to `u16`, which makes the limitation accidental and can truncate non-BMP
symbols into unrelated code units.

## Goals / Non-Goals

**Goals:**

- Make Windows Unicode output behavior explicit for both built-in Windows
  output families.
- Preserve real Unicode/emoji output on the Windows VT path.
- Ensure the native Windows console path never writes a truncated non-BMP code
  unit into `CHAR_INFO`.
- Add a small deterministic fallback helper that is easy to port to Python,
  MISRA-C++, and Ada.
- Preserve existing styles, palette mapping, cursor handling, input handling,
  and host detection.

**Non-Goals:**

- Do not replace the native `WriteConsoleOutputW` renderer in this change.
- Do not promise full emoji rendering on native `CHAR_INFO` output.
- Do not redesign glyph-width calculation, font fallback, palette mapping, or
  Windows host detection.
- Do not change the public `Cell` model or widget APIs.

## Decisions

### Keep VT Output As The Full Unicode Path

Windows virtual-terminal output should continue to use the ANSI/VT renderer,
which writes UTF-8 text and lets the terminal decide glyph availability and
font fallback. This is the path that can preserve emoji.

Alternative considered: force the native console path to handle surrogate
pairs. Rejected because `CHAR_INFO` exposes one UTF-16 code unit per cell, so a
surrogate-pair solution does not fit the current buffer model without replacing
the renderer strategy.

### Add A Native Console Cell-Glyph Helper

The native Windows renderer should convert the full cell symbol string through
a helper before creating `CHAR_INFO`. The helper should:

- map an empty cell symbol to space
- emit a symbol directly only when it is representable as one UTF-16 code unit
  for the native console cell
- use an existing UI/ASCII fallback for known line drawing, arrows, checkboxes,
  checkerboard, and similar FVision UI glyphs where available
- otherwise use a visible default fallback, expected to be `?`

The helper should be pure and unit-testable. It can live in `windows.rs` if the
policy is Windows-native-only, or it can reuse/move existing glyph fallback
logic from `backend/glyph.rs` if that avoids duplicating the UI fallback table.

Alternative considered: keep using the first BMP scalar for every multi-scalar
grapheme. Rejected as the primary rule because it would keep the accidental
"take the first character" behavior for composed symbols. It may still be an
explicit fallback for carefully selected cases if tests define that behavior.

### Preserve Style Separately From Glyph Fallback

Fallback is only about the cell's displayed code unit. The native console
attribute computation should continue to derive colors, bold/intensity,
underline, and reverse-video behavior from the original cell style.

Alternative considered: use a special fallback style to signal replacement.
Rejected because it would make missing glyphs visually disruptive and would
mix glyph capability policy with palette semantics.

### Validate Without Requiring Windows For Pure Policy

Most policy tests should exercise a pure conversion helper and can run on any
host. Windows-only tests can additionally verify the `CHAR_INFO` conversion
when the Windows module is compiled. Manual testing remains necessary for the
visual distinction between Windows Terminal VT output and native console
output.

Alternative considered: rely only on Windows manual testing. Rejected because
the bug is a deterministic conversion rule and should stay covered in normal
CI-like test runs where possible.

## Risks / Trade-offs

- Native console fallback is less rich than VT emoji output -> Mitigate by
  keeping Windows VT as the full Unicode path and documenting native console as
  a one-code-unit fallback host.
- Reusing the existing ASCII fallback table may require changing helper
  visibility -> Mitigate by keeping any visibility increase `pub(super)` or
  local to `backend`, with no public API exposure.
- A fallback character such as `?` is less visually polished than a tofu box or
  a semantic emoji approximation -> Mitigate by making the default explicit and
  keeping room for later per-symbol improvements without changing the contract.
- Multi-scalar BMP graphemes such as text-plus-variation-selector can have
  ambiguous native-console approximations -> Mitigate with tests for the cases
  chosen in this change and avoid claiming exact grapheme preservation in the
  native console path.
