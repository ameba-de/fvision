## Why

The real FreeBSD `vt(4)` console cannot install an application-local sixteen-color palette, so the current generic ANSI RGB quantization collapses dark-mode surfaces, hotkeys, syntax roles, and state accents into misleading gray, white, or cyan output. FVision needs a readable, semantically stable dark-mode degradation for that fixed console palette without changing FreeBSD terminal emulators or pretending that `vt(4)` supports runtime palette programming.

## What Changes

- Add a FreeBSD-console-specific dark-color adaptation that maps theme RGB colors through dark logical roles into curated indexes of the fixed FreeBSD console palette.
- Preserve meaningful distinctions for desktop, dialog, field, button, selection, alert, secondary-window, hotkey, disabled, text, and syntax-highlight roles on the real FreeBSD console.
- Keep explicit ANSI indexed colors stable rather than reinterpreting caller-selected indexes.
- Suppress color-changing text attributes, such as FreeBSD `vt(4)` bold foreground brightening, when they would invalidate the curated dark mapping.
- Refresh retained output state when runtime theme changes enable or disable the FreeBSD dark adapter.
- Keep classic color and monochrome behavior unchanged, and apply no FreeBSD-console fallback to Alacritty or other terminal emulators running on FreeBSD.
- Keep the FreeBSD console non-programmable: do not modify loader tunables, framebuffer-global palettes, kernel defaults, or unrelated virtual consoles.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `backend-hosts`: Define the real FreeBSD console as a fixed-palette host with a scoped dark-mode output adapter, while retaining the non-programmable-console lifecycle contract.
- `rendering-model`: Define coherent RGB-to-index adaptation and retained-frame invalidation when a fixed-palette host activates or deactivates a theme-specific degradation policy.
- `theme-palettes`: Require a readable curated dark approximation on supported fixed as well as programmable constrained-color consoles, including FreeBSD-console-specific semantic distinctions.

## Impact

- Affected code is expected in FreeBSD console detection/profile selection, constrained-color quantization or output adaptation, ANSI attribute emission, runtime theme transitions, and focused backend/rendering tests.
- No public application or widget API change is intended.
- No new dependency is expected.
- FreeBSD terminal emulators, Linux console palette programming, Windows console palette handling, custom outputs, classic color, and monochrome remain outside the behavioral change except for regression coverage.
