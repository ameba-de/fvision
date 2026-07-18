## Why

Programmable 16-color consoles currently render dark mode inconsistently and can corrupt both dark and classic TurboVision colors during runtime theme switches. The palette contract must distinguish logical ANSI slots from host-native storage order, keep quantization synchronized with the installed table, and restore host state without globally rewriting unrelated consoles.

## What Changes

- Define the 16-color palette exchanged between themes and backends in logical ANSI order, independent of each host's native attribute or hardware order.
- Give the Linux virtual-console backend a console-local palette lifecycle for dark mode, including deterministic reset on theme changes, normal teardown, and unwinding.
- Adapt logical ANSI slots to Windows native console attribute slots at the Windows boundary and allow native output to follow runtime theme palette changes.
- Revise the dark 16-color gamut and quantization expectations so critical surfaces and syntax roles remain readable and meaningfully distinct.
- Make runtime switches among dark, classic TurboVision color, and monochrome repaint against the palette that is actually active on the host.
- Add host-independent conversion, transition, restoration, and quantization tests plus Linux and Windows compile checks.
- Correct the currently committed Linux ANSI/VGA slot permutation regression as part of the coherent host-boundary implementation.

Non-goals:

- Reprogramming the palettes of ordinary ANSI terminal emulators.
- Adding palette programming to the FreeBSD console without a separately validated host contract.
- Requiring custom, embedded, GUI, memory, or LCD output drivers to support programmable palettes.
- Making a 16-color console reproduce every truecolor RGB value exactly.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `theme-palettes`: Define logical 16-color tables, readable dark-console degradation, and safe runtime transitions among built-in theme families.
- `backend-hosts`: Define host-local palette programming, native slot adaptation, fallback behavior, and restoration for Linux and Windows programmable consoles.
- `rendering-model`: Require ANSI16 color quantization and emitted color indexes to use the same table that is active on the output host.

## Impact

- Affects theme metadata, retained surface palette hints, ANSI16 color conversion, Unix output-session lifecycle, Linux virtual-console control output, and Windows native console rendering.
- The public `ColorTable16` type retains logical ANSI ordering; host-native order remains private to each backend.
- No new dependency is expected. Linux remains compatible with glibc and musl, and hosts that cannot program a palette keep a conservative canonical ANSI16 fallback.
