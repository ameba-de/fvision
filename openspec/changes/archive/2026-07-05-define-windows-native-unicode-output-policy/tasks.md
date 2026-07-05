## 1. Fallback Policy Shape

- [x] 1.1 Re-check the native Windows `CHAR_INFO` conversion path and the existing backend glyph fallback helpers.
- [x] 1.2 Decide whether the one-code-unit fallback helper lives in `src/backend/windows.rs` or reuses shared `src/backend/glyph.rs` internals.
- [x] 1.3 Define the exact fallback outputs for empty symbols, single BMP symbols, known FVision UI glyphs, non-BMP symbols, and multi-scalar graphemes.

## 2. Native Windows Output Implementation

- [x] 2.1 Add a pure helper that converts a cell symbol string to a native Windows one-code-unit display character.
- [x] 2.2 Update native `CHAR_INFO` conversion to use the full cell symbol string instead of casting the first Unicode scalar to `u16`.
- [x] 2.3 Preserve existing style-to-attribute mapping for fallback cells.
- [x] 2.4 Confirm the Windows VT/ANSI output path still uses the UTF-8 glyph writer and is not routed through the native fallback helper.

## 3. Regression Tests

- [x] 3.1 Add tests for empty symbol fallback, direct BMP output, and known UI glyph fallback.
- [x] 3.2 Add tests proving non-BMP symbols and multi-scalar graphemes do not truncate to unrelated UTF-16 code units.
- [x] 3.3 Add or confirm a test proving the ANSI/VT renderer still emits Unicode text for emoji-capable output.
- [x] 3.4 Add Windows-only `CHAR_INFO` conversion coverage where the platform module is compiled.

## 4. Validation And Handoff

- [x] 4.1 Run `cargo fmt --all --check`.
- [x] 4.2 Run `cargo test --quiet`.
- [x] 4.3 Run `cargo clippy --all-targets --all-features -- -D warnings`.
- [x] 4.4 Run `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps`.
- [x] 4.5 Run `openspec validate define-windows-native-unicode-output-policy --strict`.
- [x] 4.6 Run `openspec validate --all --strict`.
- [x] 4.7 Update `PORT_CONTEXT.md` with the implemented policy and record any Windows manual validation still pending.
