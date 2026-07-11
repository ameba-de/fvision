## Context

The archived resize-stabilization change deliberately blanks capable outputs while dimensions are unstable. Its ANSI implementation selects indexed black before clearing, while native Windows currently builds a default-styled `Surface`. Those choices impose FVision colors on a host operation that should preserve terminal configuration, including non-black and translucent default backgrounds.

## Goals / Non-Goals

**Goals:**

- Make resize blanking reveal the host's configured/default empty surface.
- Preserve terminal transparency and custom default backgrounds.
- Keep the output-driver hook source-compatible and host-owned.
- Preserve resize timing, cache invalidation, and final repaint behavior.

**Non-Goals:**

- Drawing the FVision desktop background or checkerboard during resize.
- Deriving resize colors from the active application theme.
- Detecting transparency or particular terminal products.
- Changing the 100 ms resize quiet period.

## Decisions

### ANSI resets rendition before erase

ANSI blanking emits cursor hiding where supported, `ResetStyle`, `CursorHome`, and `ClearScreen`, then flushes and invalidates retained output. It emits no explicit foreground or background color. Erase therefore uses the terminal's configured default rendition, allowing colored and translucent backgrounds to behave naturally.

Writing spaces was rejected because it is slower, can populate scrollback/reflow state, and still requires choosing attributes. Theme-derived backgrounds were rejected because resize suspension belongs to the host boundary, not the widget palette.

### Native console uses current console attributes

Native Windows blanking fills the visible region with spaces carrying the console buffer's current attributes (`wAttributes`) rather than converting `Style::default()` through FVision's palette. The cursor is hidden and retained output state remains invalidated.

### Custom outputs define their natural blank

The existing `blank_for_resize` hook already lets a custom output decide what blank means. Its documentation and specification will explicitly require a natural host-default empty surface. Drivers that cannot provide one continue returning `false` and retain immediate resize rendering.

## Risks / Trade-offs

- [A terminal does not implement background-color erase conventionally] → Reset rendition first and use only standard home/erase controls; such a terminal still receives its own default behavior rather than a forced color.
- [Native console current attributes were temporarily changed] → Use the attributes reported by the active console buffer at blank time, which is the closest host-defined default available through that API.
- [A custom output interprets blank differently] → Keep semantics host-owned and document that the result must contain no stale application geometry.

## Migration Plan

No API migration is required. Implementations that already override `blank_for_resize` continue to compile; only the documented visual semantics become explicit.

## Open Questions

None.
