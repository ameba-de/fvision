## 1. Logical Palette And Quantization

- [x] 1.1 Keep `ColorTable16` and all host-independent conversion code in documented logical ANSI order, removing the incorrect Linux ANSI/VGA byte permutation.
- [x] 1.2 Refine the dark sixteen-color gamut so constrained output preserves surface contrast and distinct keyword, type, string, number, comment, muted, and ordinary foreground families.
- [x] 1.3 Add host-independent tests for logical slot meaning, critical dark-role quantization, indexed-color behavior, and active-table RGB conversion.

## 2. Linux Console-Local Lifecycle

- [x] 2.1 Replace Linux `PIO_CMAP` mutation with buffered console-local `OSC P` palette activation and `OSC R` reset while retaining optional read-only default-table discovery.
- [x] 2.2 Synchronize Linux palette activation, fallback/default table selection, render-cache invalidation, runtime theme transitions, and session teardown.
- [x] 2.3 Add pure and mocked-writer tests for Linux palette sequence order, no-op transitions, dark-to-default reset, activation failure fallback, and teardown restoration.

## 3. Windows Native Lifecycle

- [x] 3.1 Add private conversion between logical ANSI table order and Windows native VGA attribute order with exact round-trip tests.
- [x] 3.2 Make Windows native palette installation and RGB quantization follow runtime surface table hints while preserving the exact captured native table for reset and teardown.
- [x] 3.3 Add Windows-native state tests for dark activation, return to the captured table, cache invalidation, and unchanged virtual-terminal behavior.

## 4. Regression And Portability Validation

- [x] 4.1 Test repeated dark, classic TurboVision, and monochrome transitions so every repaint uses indexes for the physically active table.
- [x] 4.2 Run formatting, full workspace tests, clippy, documentation checks, musl Linux checks, Windows checks, custom-host checks, and OpenSpec strict validation.
- [x] 4.3 Preserve colored button mnemonics on Linux consoles by suppressing the legacy underline attribute that replaces their foreground.
- [x] 4.4 Preserve the dark alarm-dialog and secondary-window surfaces as dedicated red and blue ANSI16 entries, including while dragging.
- [x] 4.5 Keep dark button faces distinct from dialog surfaces by sharing the nearby hotkey/function gold family and dedicating a gray entry to button chrome.
- [x] 4.6 Update `PORT_CONTEXT.md` with the palette ordering and lifecycle decisions, then manually verify Linux-console dark, classic, monochrome, transitions, and post-exit shell colors.
