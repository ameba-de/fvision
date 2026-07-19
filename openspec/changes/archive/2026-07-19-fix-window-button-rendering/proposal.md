## Why

Buttons placed in ordinary windows currently lose the established dialog-button face in the Classic theme, and retained layouts allocate only one row for color buttons even though their raised rendering needs a second shadow row. This makes the same standard control look incomplete or unrecognizable solely because its parent is a window.

## What Changes

- Give buttons in ordinary windows the same complete visual treatment as buttons in dialogs for the active theme, including face, state, hotkey, and shadow roles.
- Make retained layout reserve the complete intrinsic height of raised color buttons so their bottom shadow is not clipped.
- Preserve the one-row structural button treatment used by Monochrome mode.
- Add focused regression coverage for normal-window rendering and intrinsic button measurement.
- Do not change the showcase shell from a window to a dialog in this change; it remains the visual regression case.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `widget-library`: Standard buttons use coherent parent-independent visuals and report the complete intrinsic height needed by their active structural treatment.
- `theme-palettes`: Built-in theme control roles render buttons consistently in windows and dialogs while preserving Monochrome's distinct structure.

## Impact

This affects built-in button theme definitions, retained widget measurement, button rendering tests, and the portable behavioral contract. It does not change public constructors, command behavior, backend contracts, or `.fvui` syntax.
