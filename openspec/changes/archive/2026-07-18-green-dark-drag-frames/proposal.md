## Why

Dark mode currently renders move/resize borders with the same bright foreground used by an ordinary active frame. This weakens interaction feedback and is especially confusing on a FreeBSD console, where active and inactive double borders already fall back to similar single-line glyphs.

## What Changes

- Render the complete border of a dark-mode window or dialog in green while it is being moved or resized.
- Continue using the existing single-line dragging glyph set for pointer movement, pointer resizing, and keyboard move/resize mode.
- Apply the behavior consistently to primary and secondary windows and dialogs on every output driver.
- Keep dragging titles, content, icons, and shadows on their existing dark-theme roles except where an icon is already green.
- Leave classic color and TP6-like monochrome behavior unchanged.
- Do not add a FreeBSD-specific color mapping or backend branch.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `theme-palettes`: Define green, single-line move/resize border feedback for every dark-mode frame family.

## Impact

- Dark frame-role definitions in `src/core/theme.rs`.
- Theme and widget rendering tests for pointer and keyboard dragging states.
- No public API, dependency, backend protocol, or persisted data changes.
