## Context

Top-level windows and dialogs already expose separate active, inactive, and dragging frame roles. Both pointer movement/resizing and keyboard move/resize mode set the same `Dragging` visual state, and that state already selects the single-line `FrameGlyphs::WINDOW_INACTIVE` glyph set. Dark mode currently assigns a bright-white foreground to each dragging frame, however, so the intended interaction state is weak in rich terminals and can be especially ambiguous on a FreeBSD console where unsupported double-line glyphs already fall back to single lines.

## Goals / Non-Goals

**Goals:**

- Give dark-mode move/resize mode an immediate green border signal.
- Preserve the existing single-line dragging shape and shared pointer/keyboard state path.
- Apply the rule to primary and secondary windows and dialogs independently of output backend.
- Restore the prior active or inactive frame appearance when dragging ends.

**Non-Goals:**

- Changing active or inactive frame colors, including the FreeBSD inactive blue approximation.
- Recoloring dragging titles, content, shadows, or family backgrounds.
- Changing classic color or TP6-like monochrome palettes.
- Adding backend-specific glyph or color branches.

## Decisions

### 1. Express the behavior in dark frame themes

Each dark `FrameTheme` will use the existing dark green role as its `dragging_frame_style` foreground while preserving that frame family's background. The primary window, primary dialog, secondary window, and alert/secondary dialog definitions must all follow the same rule.

This keeps the semantic interaction state in the theme layer and lets truecolor, programmable ANSI16, fixed-palette ANSI16, native Windows, and custom retained-surface outputs apply their existing color conversion. A FreeBSD-only output override was rejected because the same white dragging border is undesirable in Alacritty and other rich outputs.

### 2. Reuse the existing dragging glyph and state machinery

No new glyph set or interaction state is needed. The existing dragging glyphs are single-line, and `Window::frame_visual_state` already gives dragging precedence over focus for pointer movement, pointer growth, and keyboard move/resize mode.

Changing glyph selection in event handlers was rejected because it would duplicate state behavior and risk divergence among movement paths.

### 3. Limit green to frame glyphs

The dragging title remains bright and family backgrounds remain unchanged. Existing green icon roles stay green. This makes the border itself the stable state indicator without flattening title hierarchy or recoloring the client area.

Tests will assert all four dark frame definitions and render at least pointer and keyboard drag states so the contract covers both theme data and actual visual-state selection.

## Risks / Trade-offs

- **[A green border may be less prominent on a custom constrained palette]** -> Keep color conversion in the established backend policy and retain the single-line shape as a second, color-independent signal.
- **[One of the four dark frame families could drift later]** -> Test the primary and secondary window/dialog definitions together.
- **[Theme tests alone could miss an interaction-state regression]** -> Add rendering tests that enter dragging through pointer and keyboard paths and verify restoration afterward.

## Migration Plan

No migration is required. The change affects only built-in dark-theme rendering. Rollback restores the previous bright foreground for dark dragging frames.

## Open Questions

None.
