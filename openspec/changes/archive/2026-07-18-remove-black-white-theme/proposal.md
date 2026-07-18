## Why

FVision still exposes a separate black/white theme inherited from Free Vision even though the application, canonical palette design, and intended future ports use only classic Turbo Vision color, TP6-style monochrome, and dark mode. Keeping the legacy mode expands the public API and theme-resolution matrix while also making the real monochrome constructor depend on an obsolete intermediate identity.

## What Changes

- **BREAKING** Remove the public `Theme::black_white()` preset, `SyntaxTheme::black_white()` preset, and `ThemeMode::BlackWhite` variant.
- Make TP6-style monochrome an independent built-in mode rather than an overlay on a separately observable black/white mode.
- Remove black/white-only syntax degradation, scrollbar resolution, and tests while preserving the current rendering and behavior of classic color, monochrome, and dark mode.
- Define the supported built-in visual-mode set as exactly classic color, TP6-style monochrome, and dark mode for the Rust implementation and future standalone ports.
- Keep custom `Theme` values and application overrides supported; callers needing a one-bit-oriented presentation start from the structural monochrome theme.
- Do not redesign palette roles, retune surviving themes, alter host-specific color adaptation, or rewrite historical OpenSpec archives and `PORT_CONTEXT.md` entries that document the Free Vision provenance.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `theme-palettes`: Restrict the built-in visual modes to classic color, TP6-style monochrome, and dark mode, with no separate legacy black/white family.
- `public-api`: Remove the legacy black/white constructors and mode variant from the supported theme API.

## Impact

- Affects `ThemeMode`, `Theme` and `SyntaxTheme` construction, syntax-color degradation, scrollbar theme selection, and theme-focused tests in `src/core/theme.rs`.
- Rust callers using the unreleased black/white API must migrate to `Theme::monochrome()` and apply explicit overrides when needed.
- Existing uses of `Theme::color()`, `Theme::monochrome()`, `Theme::dark()`, custom themes, runtime switching, and backend palette adaptation retain their behavior.
- No dependency, terminal-driver contract, declarative-language, or generated-binding change is required.
