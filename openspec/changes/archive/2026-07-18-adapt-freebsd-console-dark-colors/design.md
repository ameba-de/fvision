## Context

FVision's dark theme carries a logical `ColorTable16` whose slots were selected for programmable consoles. Linux and native Windows can install corresponding physical RGB values, then quantize theme RGB colors to indexes interpreted by that installed table. A real FreeBSD `vt(4)` console instead exposes a fixed kernel color table to terminal applications. It accepts ordinary ANSI color selection but provides no safe application-local runtime palette replacement contract.

The generic ANSI16 fallback currently quantizes dark RGB values against a canonical VGA table. That loses theme semantics: gold hotkeys and several syntax colors become gray, blue accents become cyan, and dark surface levels collapse. Quantizing against FreeBSD's physical RGB values alone does not solve this because nearest-color distance still favors gray for many deliberately desaturated theme colors.

FreeBSD stable/15 sources confirm the constraint:

- `sys/dev/vt/colors/vt_termcolors.c` initializes a fixed sixteen-color table and accepts only boot-time `kern.vt.color.N.rgb` tunables.
- `sys/dev/vt/vt_core.c` does not expose framebuffer palette mutation through the console tty.
- `sys/dev/vt/hw/fb/vt_fb.c` owns an internal color map but provides no suitable per-application runtime palette lifecycle.
- FreeBSD `vt(4)` implements bold by selecting the bright counterpart of the foreground slot, so emitting bold can invalidate a deliberate fixed-slot choice.

The adaptation must be limited to a detected real FreeBSD console. Alacritty and other terminal emulators on FreeBSD retain their negotiated ANSI256 or truecolor behavior.

## Goals / Non-Goals

**Goals:**

- Make the built-in dark theme readable and semantically recognizable on a real FreeBSD console.
- Preserve critical dark-theme distinctions using the console's fixed ANSI slots rather than unsafe palette mutation.
- Keep indexed application colors stable and keep the adaptation at the output boundary.
- Ensure runtime theme switching fully invalidates output state when the adapter changes.
- Prevent FreeBSD's bold-as-bright behavior from changing curated foreground slots.
- Cover the policy with host-independent unit tests that can run without a FreeBSD machine, followed by manual real-console validation.

**Non-Goals:**

- Programming FreeBSD kernel, loader, framebuffer-global, or virtual-console palettes.
- Discovering or supporting every administrator-defined `kern.vt.color.N.rgb` boot palette.
- Changing classic color or TP6 monochrome appearance.
- Applying console degradation to terminal emulators on FreeBSD.
- Replacing the general `ColorTable16` programmable-console contract or exposing a new public theme API.
- Achieving truecolor fidelity on a fixed sixteen-color display.

## Decisions

### 1. Model FreeBSD dark output as a fixed-palette adapter

The backend will select a distinct internal FreeBSD-dark ANSI16 adaptation only when all of these are true:

- terminal family is `FreeBsdConsole`;
- output mode is ANSI16; and
- the retained frame requests the built-in dark logical table.

The adapter is not reported as an active physical `ColorTable16`, and it emits no palette-control sequence. This preserves the meaning of the existing programmable-console state.

**Alternative considered:** install a palette through framebuffer ioctls or loader tunables. Rejected because the available mechanisms are absent from the console tty contract, global or driver-specific, privilege-sensitive, and incompatible with runtime theme switching.

### 2. Resolve RGB through semantic dark slots before host remapping

For `Color::Rgb`, the adapter first chooses the nearest slot in the built-in dark logical table. It then maps that logical role to a curated native FreeBSD ANSI slot. This preserves the semantic intent encoded by the dark table even when the physical RGB value is not the mathematically nearest color.

The initial mapping will preserve these families:

| Dark logical role | FreeBSD fixed-palette family |
| --- | --- |
| field / desktop / shadow | black |
| alarm surface | dark red |
| green syntax / state | green |
| hotkey / function accent | dark yellow |
| selection / secondary window | dark blue |
| keyword | magenta |
| cyan / type | cyan |
| ordinary foreground | light gray |
| dialog / border neutral surfaces | dark gray |
| button face | dark blue, because the fixed palette has no second usable dark neutral |
| disabled button label | black on the dark-blue face; dark gray when a disabled control sits on a black field |
| string / red accent | red |
| number | green family distinct from ordinary text where possible |
| comment / muted | readable subdued slot distinct from warm string text |
| active blue accent | blue family |
| bright foreground | white |

The concrete sixteen-entry map will be a pure, documented constant covered by tests. Manual FreeBSD validation may tune individual slot choices while retaining the semantic groups above.

`Color::Indexed(0..=15)` remains the caller's explicit native ANSI choice and bypasses RGB role remapping. Higher indexed colors continue through the existing constrained-color fallback before host adaptation.

**Alternative considered:** quantize directly against a table of FreeBSD's default RGB values. Rejected because it reproduces the observed semantic collapse and is sensitive to small RGB-distance changes.

### 3. Keep the adapter in shared output-color selection, selected by host profile

Color conversion will accept an internal adaptation policy in addition to color mode and table. The default policy preserves current behavior. The FreeBSD backend selects the dark policy from retained-frame metadata and terminal capabilities; widgets and theme roles remain host-independent.

This avoids scattering FreeBSD-specific colors through widget palettes and leaves future language ports with a clear boundary: theme semantics are portable, while fixed-host degradation is a backend concern.

**Alternative considered:** create a FreeBSD-specific dark `Theme`. Rejected because applications would then need to select themes based on the host and terminal emulators on FreeBSD could accidentally inherit console compromises.

### 4. Treat slot-preserving attributes independently from palette programming

While the FreeBSD dark adapter is active, ANSI bold will be omitted because `vt(4)` turns it into a bright-slot selection. Existing Linux-console underline handling remains Linux-specific. Reverse video remains available because it swaps the already-adapted foreground and background slots rather than silently selecting a different color family.

The existing internal slot-preservation state may be generalized from its Linux-only use, but the public style model does not change.

### 5. Invalidate renderer state when adaptation changes

Entering or leaving the FreeBSD dark adapter will invalidate cached terminal style and retained output state and force a full visible repaint. This prevents old fixed-palette indexes from surviving a dark/classic or dark/monochrome transition.

No palette reset sequence is emitted because no physical palette was modified.

## Risks / Trade-offs

- **[A fixed palette cannot reproduce all dark neutral levels]** -> Prioritize hierarchy and readability over RGB fidelity, document the curated map, and tune it on a real FreeBSD console.
- **[Administrator-defined boot palettes can differ from FreeBSD defaults]** -> Preserve explicit indexed colors, avoid claiming exact RGB output, and document that the built-in adapter targets the standard semantic ANSI arrangement.
- **[Classifying RGB through the dark table could affect custom themes]** -> Activate only for the exact built-in dark table hint; all other tables retain existing fallback behavior.
- **[Bold suppression removes emphasis]** -> Preserve foreground color, which carries more semantic information on `vt(4)`; use existing non-bold visual state distinctions.
- **[Host-specific branches could leak into FreeBSD terminal emulators]** -> Key all behavior on `TerminalFamily::FreeBsdConsole`, with explicit isolation tests for ordinary FreeBSD POSIX terminals.
- **[A map tuned from source RGB values may still look different with another console font or display]** -> Validate structure and contrast on the user's real console and keep the map as one small pure constant that is easy to adjust.

## Migration Plan

1. Add pure fixed-palette adaptation and mapping tests.
2. Integrate policy selection into FreeBSD-console ANSI output and style emission.
3. Add runtime transition and terminal-emulator isolation tests.
4. Run the full workspace, clippy, rustdoc, and OpenSpec validation suites.
5. Manually compare classic, monochrome, and dark themes on a real FreeBSD console and dark mode in Alacritty on FreeBSD.

Rollback is a direct removal of the adapter selection; no host palette state or persistent system configuration is changed.

## Open Questions

No blocking design questions remain. The exact native slot chosen for muted comments and the unavoidable second-neutral fallback will be tuned during real-console manual validation without changing the contract.
