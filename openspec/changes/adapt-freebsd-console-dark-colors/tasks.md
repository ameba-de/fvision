## 1. Fixed-Palette Color Adaptation

- [x] 1.1 Add an internal constrained-color adaptation policy and a documented pure mapping from built-in dark logical slots to readable FreeBSD console ANSI slots.
- [x] 1.2 Route RGB colors through dark logical-slot classification and the FreeBSD map while preserving explicit ANSI indexes and existing behavior for all default policies.
- [x] 1.3 Add focused unit tests for every dark logical slot, representative theme RGB colors, explicit indexed colors, and default-policy regression behavior.

## 2. FreeBSD Console Integration

- [x] 2.1 Select the dark fixed-palette policy only for ANSI16 `TerminalFamily::FreeBsdConsole` frames carrying the built-in dark table, without emitting palette installation or restoration sequences.
- [x] 2.2 Suppress FreeBSD `vt(4)` bold foreground brightening while adapted slots are active and retain existing Linux underline and terminal-emulator attribute behavior.
- [x] 2.3 Invalidate cached renderer state and force a coherent repaint when runtime theme switching enters or leaves the FreeBSD dark adapter.

## 3. Regression Coverage

- [x] 3.1 Add renderer-output tests for dark surfaces, hotkeys, buttons, alert and secondary-window colors, and representative syntax roles under the FreeBSD console profile.
- [x] 3.2 Add transition tests for dark-to-classic and dark-to-monochrome behavior, including absence of palette control output and stale adapted indexes.
- [x] 3.3 Add isolation tests proving FreeBSD terminal emulators, Linux console palette programming, custom outputs, classic color, and monochrome retain their existing behavior.

## 4. Validation And Project Memory

- [x] 4.1 Run formatting, the full workspace test suite, clippy, rustdoc, and strict OpenSpec validation.
- [x] 4.2 Update `PORT_CONTEXT.md` with the FreeBSD fixed-palette constraint, chosen adaptation policy, source evidence, and remaining manual test instructions.
- [ ] 4.3 Manually compare classic, monochrome, and dark mode on a real FreeBSD console, then verify dark mode in Alacritty on FreeBSD remains unchanged; record any slot tuning needed before archive.
