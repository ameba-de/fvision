## Why

The native Windows console output path currently converts each rendered cell's
first Unicode scalar to one `CHAR_INFO.UnicodeChar` code unit. That truncates
non-BMP symbols such as many emoji instead of preserving them through the VT
path or replacing them with an intentional native-console fallback.

This needs to be defined now because Windows is one of the reference platforms
for the Rust implementation, and the later Python, MISRA-C++, and Ada ports
should inherit an explicit host-output policy rather than an accidental cast.

## What Changes

- Define Windows Unicode output behavior separately for the two built-in
  Windows output families:
  - Windows virtual-terminal output preserves UTF-8/Unicode text where the host
    supports VT output.
  - Windows native console output never truncates non-BMP cell symbols.
- Add a deterministic native-console fallback policy for graphemes that cannot
  fit into one UTF-16 code unit in `CHAR_INFO`.
- Preserve existing cell style, palette, cursor, input, and host-detection
  behavior.
- Add tests for representable BMP output, non-BMP fallback output, and
  multi-scalar grapheme fallback behavior.
- Record manual Windows validation expectations for Windows Terminal and the
  native console path.
- Non-goals:
  - no Windows host-detection redesign
  - no replacement of the native console renderer with a VT/text-run renderer
  - no public API changes
  - no promise that native `CHAR_INFO` output can display full emoji
  - no palette or font fallback redesign

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `backend-hosts`: clarify the Windows VT/native split for Unicode output and
  require native-console fallback instead of truncation.
- `rendering-model`: define one-code-unit host fallback behavior for cell
  symbols that cannot be represented directly.

## Impact

- Affected code:
  - `src/backend/windows.rs`
  - likely Windows-only backend tests near the native console conversion helper
  - possible shared helper/tests if the fallback policy is placed in
    `src/backend/glyph.rs`
- Expected runtime impact: negligible; native Windows output already converts
  every rendered cell to a `CHAR_INFO` buffer.
- Expected public API impact: none.
- Expected portability impact: positive; the Windows native console limitation
  becomes an explicit renderer contract instead of an implementation accident.
