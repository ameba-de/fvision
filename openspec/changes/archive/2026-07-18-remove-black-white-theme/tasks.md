## 1. Theme Model Cleanup

- [x] 1.1 Remove `ThemeMode::BlackWhite`, `Theme::black_white()`, and `SyntaxTheme::black_white()` from the public theme model and resolve every exhaustive mode match across the remaining three variants.
- [x] 1.2 Make `Theme::monochrome()` construct the complete TP6-style theme directly, using only monochrome-named private helpers where useful and preserving its current resolved styles and structural flags.
- [x] 1.3 Remove black/white-only syntax degradation and scrollbar selection while retaining the existing monochrome degradation and scrollbar policies.

## 2. Regression Coverage

- [x] 2.1 Remove black/white-only tests and convert still-relevant palette-chain or control assertions into monochrome coverage.
- [x] 2.2 Add or strengthen tests proving the built-in mode set, monochrome syntax foreground policy, monochrome scrollbar contexts, and representative TP6 control/frame rendering remain correct.
- [x] 2.3 Confirm classic color and dark-mode theme construction and representative rendering remain unchanged.

## 3. Contract And Validation

- [x] 3.1 Update public documentation and `PORT_CONTEXT.md` to describe exactly the three supported built-in themes and the intentional pre-release API removal without rewriting historical entries.
- [x] 3.2 Run formatting, the complete workspace/all-target test suite, clippy with warnings denied, rustdoc with warnings denied, strict OpenSpec validation, and `git diff --check`.
- [x] 3.3 Manually switch among classic color, TP6-style monochrome, and dark mode in `hello_window`, confirming all three repaint correctly and no legacy black/white choice is present.
