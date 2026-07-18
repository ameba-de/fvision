## Why

FVision is now an independent, substantially broader toolkit, but its active documentation, examples, comments, tests, and parts of its unreleased public API still describe the implementation through historical Pascal names and compatibility language. Before release and future standalone language ports, the project should describe its own behavior directly and expose a coherent modern API while retaining one accurate public inspiration statement and preserving internal engineering history.

## What Changes

- Replace active porting, compatibility-target, `FV-style`, Pascal-class, and source-file language with direct descriptions of FVision behavior and architecture.
- Keep one concise public origin statement: FVision is inspired by Borland's Turbo Vision library distributed with Turbo Pascal 6 and by the later Free Pascal implementation, while being independently implemented without copied Pascal source.
- Rename the classic theme API and presentation from generic/historical color terminology to `Classic`, including **BREAKING** replacement of `ThemeMode::Color` with `ThemeMode::Classic` and `Theme::color()` with `Theme::classic()`.
- **BREAKING** replace Pascal-shaped public control names with descriptive names, including `ListDlg` with `ListDialog`, `InputLong` with `IntegerInput`, `EditListBox` with `EditableListBox`, and the `ChDirDialog` family with a `ChangeDirectoryDialog` family.
- **BREAKING** move built-in `CM_*` command constants onto `CommandId`, move `MF_*`, `FD_*`, `LD_*`, and `SD_*` flags onto their option types, and replace `HC_NO_CONTEXT` with `NO_HELP_CONTEXT`.
- Remove the unused legacy `CM_DOS_SHELL` command rather than carrying it into future ports.
- Rename user-visible demo labels, status hints, test names, and comments to behavior-focused language while preserving their current behavior and assertions.
- Replace obsolete comparison inventory such as `flo_notes.txt` with current project-facing documentation where its information remains useful.
- Re-anchor terminal-table and backend comments to the actual host ABI, standard, or local invariant rather than another implementation.
- Preserve `PORT_CONTEXT.md`, archived OpenSpec changes, and Git history unchanged as internal engineering history.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `project-foundation`: Define FVision as an independent implementation with a concise inspiration statement, neutral active project terminology, and an explicit internal-history exemption.
- `public-api`: Replace historical public names and free constant families with the canonical pre-release API names and associated constants that future ports should model idiomatically.
- `theme-palettes`: Rename the classic built-in theme mode and constructor without changing its palette, rendering, structural behavior, or runtime switching semantics.

## Impact

- Affects crate/package metadata, crate-level documentation, examples, current OpenSpec project context and canonical specifications, source comments, tests, public re-exports, widget variants, and application helper signatures.
- Produces intentional compile-time breakage for callers using the unreleased historical names; no compatibility aliases will remain.
- Keeps existing command numeric values, option bit values, serialized `.fvui` language, FVision branding, rendering output, input behavior, backend behavior, and theme role values unchanged, except that the unused DOS-shell command is removed.
- Does not rewrite Git history, `PORT_CONTEXT.md`, or archived OpenSpec artifacts; redesign palettes or widgets; rename the crate or `.fvui`; or introduce compatibility with either Pascal implementation.
