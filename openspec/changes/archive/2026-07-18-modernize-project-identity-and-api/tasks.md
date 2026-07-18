## 1. Canonical Theme And Control API

- [x] 1.1 Rename `ThemeMode::Color` to `ThemeMode::Classic` and `Theme::color()` to `Theme::classic()` across public APIs, internals, examples, tests, and active specifications without changing palette data or behavior
- [x] 1.2 Rename `ListDlg`, `InputLong`, and `EditListBox` to `ListDialog`, `IntegerInput`, and `EditableListBox` across concrete types, retained widget variants, conversions, helpers, facades, preludes, declarative integration, examples, and tests
- [x] 1.3 Rename the change-directory control family to `ChangeDirectoryDialog`, `ChangeDirectoryDialogCaptions`, `EditableChangeDirectoryDialog`, `ChangeDirectoryDialogResult`, and `DirectoryListBox` across the complete call and dispatch paths
- [x] 1.4 Remove obsolete aliases and add compile-focused public API tests proving that canonical imports, conversions, constructors, and theme modes are available

## 2. Namespaced Commands And Options

- [x] 2.1 Move retained `CM_*` built-in command values to associated constants on `CommandId`, preserve every numeric identifier, and remove the unused DOS-shell command
- [x] 2.2 Move retained `MF_*`, `FD_*`, `LD_*`, and `SD_*` values to associated constants on their corresponding option types while preserving every bit value
- [x] 2.3 Replace `HC_NO_CONTEXT` with `NO_HELP_CONTEXT` and update public facades, internal consumers, examples, declarative code, and tests
- [x] 2.4 Add tests that pin built-in command numeric values and option bit values through the canonical associated constants

## 3. Active Project Identity

- [x] 3.1 Update Cargo metadata, crate-level docs, README or submission planning material, and current project descriptions to use the approved inspiration and independent-implementation statement
- [x] 3.2 Rewrite active source comments, test names, example labels, status hints, and documentation to describe FVision behavior and local invariants directly
- [x] 3.3 Re-anchor backend tables and terminal comments to host ABIs, standards, or verified local invariants instead of another implementation
- [x] 3.4 Update `openspec/project.md`, `openspec/config.yaml`, and canonical specifications so current requirements no longer define FVision as a source translation or compatibility target
- [x] 3.5 Delete `flo_notes.txt` after relocating any still-current project facts to appropriate active documentation

## 4. Verification And History

- [x] 4.1 Run a scoped terminology scan over package metadata, active docs, `src`, examples, tests, current OpenSpec project files, and canonical specs; retain only the approved public inspiration statement and exclude internal engineering history
- [x] 4.2 Run `cargo fmt --check`, the full test suite, clippy with warnings denied, documentation checks, and all workspace/package compile checks required by the repository
- [x] 4.3 Verify existing behavioral and rendering tests remain unchanged in meaning and inspect the final diff for accidental runtime, `.fvui`, palette-value, command-value, or option-value changes
- [x] 4.4 Validate the OpenSpec change strictly and append the implementation and verification outcome to `PORT_CONTEXT.md` without rewriting earlier history
