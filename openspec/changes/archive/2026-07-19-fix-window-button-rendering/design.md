## Context

Raised color buttons use a two-row terminal-cell rendering: the face occupies the first row and a half-block shadow occupies the second. `WidgetNode::measure` currently reports one row for bounds-free buttons, so retained rows clip the shadow. Separately, the Classic primary-window control theme defines blue, bracket-era button roles while the dialog control theme contains the completed raised green button treatment.

Theme application can change button structure: Classic and Dark use raised shadows, while Monochrome uses bracket and marker chrome on one row. Measurement therefore needs to observe the resolved button structure, and a runtime theme change may invalidate retained layout.

## Goals / Non-Goals

**Goals:**

- Make standard buttons visually complete in both windows and dialogs.
- Reuse the established Classic dialog-button roles in a Classic blue window while adapting the shadow's transparent half to the containing window background.
- Reserve two rows for bounds-free raised buttons and one row for bounds-free structural Monochrome buttons.
- Recompute retained layout when runtime theme switching changes intrinsic control geometry.

**Non-Goals:**

- Changing explicit fixed bounds supplied by application code.
- Changing button commands, focus, pointer behavior, or `.fvui` grammar.
- Replacing the showcase window with a dialog.
- Redesigning secondary or alert palette families beyond preserving coherent parent-background shadow blending.

## Decisions

1. **Button state colors are control semantics, not shell semantics.** The Classic primary-window button copies the normal, default, focused, disabled, pressed, hotkey, chrome, and emphasis roles from the Classic dialog button. Its shadow keeps the same black foreground but uses the blue window background so half-block cells blend into their actual parent.

2. **Intrinsic height follows resolved structure.** A bounds-free button reports height two only when its resolved chrome uses the raised color-button path with shadows enabled. Explicit nonzero heights remain authoritative, and Monochrome's bracket chrome remains one row.

3. **Theme changes refresh retained measurement.** Theme propagation runs before initial responsive arrangement, and runtime theme replacement refreshes retained layout after applying the new control roles. This keeps geometry synchronized without adding work to ordinary rendering.

4. **Regression tests cover behavior rather than the showcase implementation.** Widget tests verify the Classic window face and shadow, color/Monochrome intrinsic heights, and theme-driven rearrangement. The showcase remains an additional manual visual probe.

## Risks / Trade-offs

- **[Risk] Theme switching can move content by one row.** This is required when the active structural button policy changes; retained layout refresh is limited to explicit theme changes.
- **[Risk] Existing responsive layouts may become one row taller.** They were previously clipping required button chrome; shell constraints will continue to clamp normally.
- **[Risk] Copying dialog button roles could accidentally copy a dialog background into half-block shadows.** The window shadow role is explicitly rebuilt against the window background and covered by a cell-level test.
