## Why

Monochrome buttons in ordinary windows render their mnemonic character black on the window's black button background, making the character disappear. Dialog buttons already use a visible bright mnemonic role.

## What Changes

- Give desktop and ordinary-window Monochrome buttons a bright mnemonic foreground.
- Replace Monochrome button brackets with state markers inside the button bounds.
- Keep default retained button allocation stable across runtime theme switches.
- Preserve the existing focused inverse treatment, one-row chrome, and disabled-button behavior.
- Add cell-level coverage for normal, default, and focused Monochrome window buttons and cached focus repainting.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `theme-palettes`: Monochrome button mnemonics remain visible in every shell context and focus state.

## Impact

This is a palette-role correction, a compact Monochrome chrome treatment, and a correction for theme-dependent retained reflow. Public APIs do not change.
