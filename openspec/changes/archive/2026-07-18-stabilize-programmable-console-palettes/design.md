## Context

FVision styles are authored as RGB or indexed colors and rendered through a retained cell surface. Truecolor terminal emulators can emit those RGB values directly, but Linux virtual consoles and Windows native consoles expose only sixteen physical colors. The recent Linux fix introduced a logical `ColorTable16` hint and palette-aware quantization, but it used `PIO_CMAP`, which changes the Linux kernel's default palette for every virtual console. A follow-up then applied the kernel's ANSI-to-VGA attribute permutation to the palette byte array even though Linux's palette control already accepts logical ANSI order. That left the installed table and renderer quantization model disagreeing and corrupted both dark and classic output.

The constrained host needs one coherent answer to three questions for every frame:

1. Which logical ANSI16 RGB table is physically active?
2. How does this host translate logical ANSI indexes into its native representation?
3. Which table must RGB quantization use before emitting or storing an index?

The answer must remain synchronized across runtime theme changes and session teardown. Ordinary terminal emulators, FreeBSD console handling, and custom output drivers must remain independent of programmable-console behavior.

## Goals / Non-Goals

**Goals:**

- Keep `ColorTable16` in one documented logical ANSI order on every platform.
- Install a dark-mode table only on hosts where FVision owns a programmable 16-color console palette.
- Keep palette installation and RGB-to-index quantization synchronized.
- Restore the Linux VT's configured default palette and the exact captured Windows native table when leaving a custom theme or ending the session.
- Preserve readable surface hierarchy and distinguish important syntax roles within sixteen colors.
- Make failed or unsupported palette programming degrade to the host's normal ANSI16 table without preventing application startup or rendering.
- Cover ordering, quantization, transitions, fallback, and restoration with tests that do not require a physical console where practical.

**Non-Goals:**

- Reprogramming an ANSI terminal emulator's user-configured palette.
- Guaranteeing exact truecolor reproduction on a sixteen-color display.
- Adding unvalidated FreeBSD console palette controls.
- Requiring custom output drivers to consume or install `ColorTable16` hints.
- Preserving a pre-existing Linux per-VT palette installed by an unrelated OSC sequence; Linux exposes a reset to the configured kernel default but no matching query for that per-VT state.

## Decisions

### `ColorTable16` is always logical ANSI order

Entries `0..=7` represent normal ANSI black, red, green, yellow, blue, magenta, cyan, and white; entries `8..=15` are their bright counterparts. Theme code, surface metadata, quantization, and host-independent tests use only this order.

Linux palette controls already accept this logical order. Windows native `ColorTable` uses VGA attribute-bit order, so only the Windows adapter performs the ANSI-to-VGA permutation. This avoids duplicating ambiguous slot conversions in themes or renderers.

Alternative considered: store host-native tables. Rejected because it would make a public/core color type platform-dependent and would force theme authors to understand backend details.

### Linux uses console-local palette control

The Linux virtual-console session writes the kernel-supported `OSC P n rrggbb` sequence for each logical slot when a custom table becomes active. It writes `OSC R` when returning to a theme without a custom table and during teardown or unwinding. Palette updates are emitted as one buffered operation and followed by render-cache invalidation.

`GIO_CMAP` may be used read-only to learn the configured kernel default table for accurate classic-theme quantization. `PIO_CMAP` is removed because the kernel applies it to the default palette and every allocated virtual console, making an application-local theme change a global system mutation.

Alternative considered: retain `PIO_CMAP` with save/restore. Rejected because crashes, signals, concurrent VTs, and theme transitions can expose global palette changes even if ordinary teardown restores successfully.

Alternative considered: never program the Linux palette. Rejected because the canonical VGA table cannot represent the dark surface hierarchy adequately and produced black or bright-gray slabs.

### Windows native adapts and restores at its API boundary

The Windows native output session retains the exact original native `ColorTable`, derives a logical table for quantization, and applies a theme table after converting logical ANSI slots to VGA attribute slots. Runtime transitions restore the captured native table before repainting themes without a custom table. Teardown restores the captured table exactly.

Windows virtual-terminal output remains an ordinary ANSI/VT path and does not use the native table adapter.

### The active physical table drives quantization

Before a constrained-console frame is rendered, the output session resolves the requested table to the table actually active on the host. The ANSI/native renderer then quantizes all RGB colors against that resolved table. A table transition invalidates retained output state so a complete repaint emits indexes valid for the new table.

If installation fails, the session resets or retains the host table, switches quantization back to the host/default logical table, invalidates output state, and continues. The renderer never quantizes against a requested table that was not successfully activated.

### Dark ANSI16 uses a deliberately curated gamut

The dark table is not selected solely by nearest-color clustering. Its sixteen slots reserve colors for:

- dark field/desktop and dialog/panel hierarchy;
- normal, bright, disabled, and muted foregrounds;
- selection/accent blue;
- keyword purple, type cyan, string warm red/orange, number green, warning red, and hotkey/yellow families.

The exact allocation may collapse less important near-duplicates, but comments/muted text must not quantize to the string color, and the principal syntax categories shown by the example highlighter must remain distinguishable. Tests assert resolved slot relationships and readability rather than terminal-screenshot pixel identity.

### Palette metadata remains optional output information

The retained surface may carry an optional logical table hint. Output drivers that do not own a programmable palette ignore it. This keeps custom LCD, GUI, memory, embedded, terminal-emulator, and FreeBSD drivers source-compatible and prevents theme selection from requiring terminal APIs in the core runtime.

## Risks / Trade-offs

- **Linux process termination with `SIGKILL` can leave a per-VT dark palette active** -> Normal return, errors, and unwinding reset through the session guard; `OSC R` remains a simple manual recovery and does not affect other VTs.
- **The Linux console may reject or not implement palette OSC sequences** -> Treat activation as optional, retain/reset the default table, and continue with canonical/default ANSI16 degradation.
- **Sixteen colors cannot preserve every RGB distinction** -> Reserve slots by semantic importance and test critical contrast/distinction explicitly.
- **Changing a physical table changes the appearance of explicit indexed colors** -> `Color::Indexed(0..15)` continues to mean a logical physical ANSI slot; explicit RGB colors are quantized to the active table. Document this distinction through the palette contract.
- **Windows behavior cannot be visually verified on the current macOS host** -> Add pure conversion/state tests and Windows cross-compilation, then retain real-host validation as a release-matrix check.

## Migration Plan

1. Remove the incorrect Linux ANSI/VGA byte permutation and replace Linux palette writes with console-local OSC control.
2. Refine the dark table and add host-independent quantization assertions.
3. Add runtime transition state to Linux output and verify dark-to-classic, dark-to-monochrome, failure, and teardown behavior.
4. Extend Windows native output to consume the same logical table contract with native-order conversion and exact restoration.
5. Run the full host build/test matrix and manually verify Linux console dark, classic, monochrome, transitions, and process exit.

Rollback is straightforward: revert the change and retain canonical ANSI16 degradation. The currently committed `PIO_CMAP` implementation must not remain as the fallback because it mutates global console state.

## Open Questions

None. The Linux visual result still requires real-console confirmation after implementation, but no design choice depends on that confirmation.
