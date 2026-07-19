## Context

Button mnemonic rendering takes the mnemonic foreground from the button hotkey role but intentionally keeps the active button body's background. The Monochrome desktop/window role currently uses black foreground, while the ordinary button body also uses black background. The dialog role already uses bright white and remains readable.

Focused and default Monochrome markers are painted one cell outside the button's layout bounds. Besides leaving stale cells after cached focus changes, this requires every retained layout to reserve otherwise invisible horizontal padding around edge-aligned buttons.

## Goals / Non-Goals

**Goals:**

- Keep mnemonics visible on normal and focused Monochrome buttons in ordinary windows.
- Apply the same correction to desktop-context buttons, which share the black body background.
- Keep every normal, default, and focused marker inside the authored button width.
- Keep surrounding responsive layout geometry stable when the runtime theme changes.
- Preserve all existing structural Monochrome button behavior.

**Non-Goals:**

- Redesigning dialog buttons or button chrome.
- Changing focus, commands, sizing, or runtime theme switching.

## Decision

Set the desktop and window button hotkey roles to bright white on black, matching the readable dialog mnemonic foreground. Rendering will continue to inherit the current button body's background, so focused buttons retain the intended contrasting mnemonic cell.

In Monochrome, keep normal buttons as `[ label ]`, replace those brackets with `→ label ←` for an effective default button, and replace them with `» label «` for a focused button. Marker glyphs retain their marker style. This keeps all persistent state chrome inside the button's authored width.

Keep layout-bound lookup unchanged and use a distinct visual-damage lookup for the temporary pressed offset. A Monochrome button expands damage one cell to the right because pressing still shifts the complete button right by one cell. Other widgets retain their exact layout damage.

Bounds-free standard buttons reserve a theme-independent two-row band. Raised Classic and Dark buttons use both rows for face and shadow; Monochrome draws its one-row structural chrome in the first row and leaves the second row as the containing surface. Explicitly authored nonzero heights remain authoritative. This avoids redistributing vertical space into stretched siblings when only the palette changes.

## Risks / Trade-offs

- Normal window mnemonics use the same brightness as surrounding button text. This is preferable to an invisible mnemonic and preserves the no-bold Monochrome policy.
- Replacing brackets is intentionally less literal than the historical outboard-marker treatment, but composes reliably in modern retained layouts without special spacer rules.
- Monochrome reserves one visually empty row under bounds-free buttons. The small cost gives applications stable geometry across live theme switches and avoids surprising movement in flexible layouts.
