## Why

Resize suspension currently forces an explicit black background, which conflicts with terminals configured with another default background and defeats translucent terminal backgrounds. A resize blank should mean the host's natural empty surface, not a palette choice made by FVision.

## What Changes

- Define resize blanking as clearing to the output host's configured default background and attributes.
- Make ANSI output reset to the terminal default style before clearing instead of selecting indexed black.
- Make native-console blanking use the console's current/default attributes rather than FVision's default cell style.
- Keep custom output blanking host-defined so LCD, GUI, translucent, and other integrations can expose their own natural empty surface.
- Preserve the existing 100 ms resize suspension and final repaint behavior.
- Add regressions proving no explicit foreground/background color is emitted by ANSI blanking and retained output is still invalidated.
- Non-goals: theme-derived resize backgrounds, desktop-pattern rendering during resize, terminal-specific transparency detection, and changes to resize timing.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `backend-hosts`: Change resize-safe output blanking from explicit black to each host's configured/default blank attributes.
- `rendering-model`: Define the resize suspension frame as a host-default blank that preserves terminal background configuration and transparency where the host supports it.

## Impact

The ANSI resize-blank control sequence, native Windows console clearing path, output-driver contract comments, renderer/backend tests, stable specifications, and `PORT_CONTEXT.md` are affected. Existing custom drivers remain source-compatible. No dependency or public method signature changes are expected.
