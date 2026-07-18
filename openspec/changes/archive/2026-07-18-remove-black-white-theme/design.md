## Context

The current Rust theme model exposes four `ThemeMode` values and four presets, but only classic color, TP6-style monochrome, and dark mode are intended product features. The fourth mode, `BlackWhite`, came from Free Vision's `apBlackWhite` palette. It is not offered by the palette-switching demo or required by the canonical specification.

`Theme::monochrome()` currently constructs `Theme::black_white()` and then applies TP6-specific structural and style overrides. The legacy identity therefore remains observable through public constructors, syntax-theme selection, custom syntax rules, and mode-specific scrollbar and color-degradation branches even though it is conceptually only historical scaffolding.

The crate is unreleased and has no compatibility promise. The Rust implementation is also the behavioral reference for future standalone Python, MISRA-C++, and Ada ports, so removing the extra mode now avoids multiplying an unnecessary API and test matrix.

## Goals / Non-Goals

**Goals:**

- Expose exactly three built-in visual modes: classic color, TP6-style monochrome, and dark mode.
- Remove every live public and internal semantic reference to the legacy black/white mode.
- Make monochrome construction independent and named entirely in terms of the supported monochrome policy.
- Preserve the current final styles, glyphs, structural behavior, and host adaptation of all three surviving themes.
- Leave application-created `Theme` values and explicit style overrides available.

**Non-Goals:**

- Retune monochrome, classic, or dark colors and control chrome.
- Redesign the `Theme` data model, palette-family propagation, or host color adapters.
- Add a generic theme registry or serialized theme format.
- Rewrite archived OpenSpec changes or chronological `PORT_CONTEXT.md` history that records the Free Vision origin.

## Decisions

### Remove the legacy mode rather than deprecating it

Delete `ThemeMode::BlackWhite`, `Theme::black_white()`, and `SyntaxTheme::black_white()` in the same change. The project is unreleased, the mode is not part of the intended product surface, and deprecation would preserve the unwanted branch in every future port.

Alternative considered: keep a deprecated public alias. Rejected because it would retain compatibility obligations and would not reduce exhaustive mode handling.

### Build monochrome directly

Start the monochrome preset from the ordinary theme initialization and apply the complete final TP6 monochrome policy directly. Private helpers are acceptable when they divide the setup by supported monochrome responsibilities, but no hidden mode, helper, or intermediate value will retain a black/white semantic identity.

The implementation should preserve the current resolved `Theme::monochrome()` result rather than reinterpret the historical black/white values. Assignments overwritten by the existing monochrome overlay may be eliminated once final behavior is covered.

Alternative considered: rename `black_white()` to a private `monochrome_base()` and keep the two-stage implementation unchanged. Rejected as the primary design because the inherited phase mixes obsolete and final semantics and makes future maintenance harder to reason about.

### Collapse mode-specific resolution to three cases

Custom syntax colors continue to pass through the existing monochrome degradation policy, including the rule that monochrome syntax foregrounds never become black. The separate black/white brightness threshold is removed.

Black/white-only scrollbar branches are removed. Monochrome scrollbars retain their existing window and dialog policies. Other mode matches become exhaustive across `Color`, `Monochrome`, and `Dark`.

### Keep history, remove live contract

Canonical theme and public-API specifications will state the three supported built-in modes. Archived changes and old journal entries mentioning Free Vision's black/white palette remain unchanged because they record provenance rather than current requirements.

## Risks / Trade-offs

- **Risk: Combining the two-stage constructor changes a surviving monochrome style.** → Preserve existing monochrome rendering tests, replace black/white-only tests with monochrome assertions where they cover still-required behavior, and add focused checks for mode-specific syntax degradation and scrollbar selection.
- **Risk: External experimental callers stop compiling.** → Treat this as an intentional breaking cleanup before release; migrate to `Theme::monochrome()` and explicit overrides.
- **Risk: A removed branch concealed a backend dependency.** → Repository-wide references show the legacy mode is confined to theme construction and tests; nevertheless run all targets, clippy, documentation, and strict OpenSpec validation.
- **Trade-off: Direct monochrome setup remains sizeable.** → Prefer small private helpers grouped around monochrome responsibilities if they improve readability, but do not introduce a generic abstraction solely for this removal.

## Migration Plan

1. Replace external `Theme::black_white()` calls with `Theme::monochrome()`.
2. Replace `ThemeMode::BlackWhite` custom syntax rules or matches with `ThemeMode::Monochrome` when one-bit structural behavior is intended.
3. Apply explicit theme role overrides after constructing monochrome when an application wants a stricter two-color presentation.

Rollback is a normal source revert before release; no persisted data or wire format is involved.

## Open Questions

None.
