## Context

FVision began with a porting-oriented vocabulary, but the current Rust crate is
an independently implemented toolkit with substantially different architecture,
features, and portability goals. The project has not been released, so this is
the right point to remove historical API fossils instead of preserving them as
permanent compatibility aliases.

The cleanup crosses package metadata, public Rust symbols, widget dispatch,
examples, tests, comments, and active OpenSpec material. It must not alter
runtime behavior, serialized `.fvui` syntax, numeric command identifiers,
option bit values, palette role values, or internal engineering history.

## Goals / Non-Goals

**Goals:**

- Describe FVision directly in active code and documentation.
- Retain one accurate public statement about the project's inspirations and
  independent implementation.
- Give the unreleased Rust API descriptive names that future standalone ports
  can model idiomatically.
- Replace global prefix-based constant families with associated constants.
- Keep behavior and wire-level values stable while making the naming break.
- Establish an enforceable boundary between active product language and
  preserved engineering history.

**Non-Goals:**

- Rewriting Git history, `PORT_CONTEXT.md`, or archived OpenSpec changes.
- Claiming source compatibility with any earlier implementation.
- Renaming FVision, the crate, or the `.fvui` language.
- Redesigning themes, controls, command routing, layouts, or backends.
- Adding deprecated aliases for the names removed by this change.

## Decisions

### 1. Keep one public inspiration statement

Public project-level material may state that FVision is inspired by Borland's
Turbo Vision library distributed with Turbo Pascal 6 and by the later Free
Pascal implementation. The same material must make clear that FVision is
independently implemented and contains no copied Pascal source.

Other active material will describe behavior in FVision terms. Comparisons,
source-file correspondence, compatibility targets, and port-progress language
will be removed from package metadata, code comments, examples, test names,
current OpenSpec project context, and canonical specifications.

`PORT_CONTEXT.md`, archived OpenSpec changes, and Git history are exempt because
they are chronological engineering evidence. New entries may mention this
cleanup without rewriting earlier entries.

### 2. Use canonical descriptive control names

The Rust API will use the following canonical names and remove the old symbols:

| Removed name | Canonical name |
| --- | --- |
| `ListDlg` | `ListDialog` |
| `InputLong` | `IntegerInput` |
| `EditListBox` | `EditableListBox` |
| `ChDirDialog` | `ChangeDirectoryDialog` |
| `ChDirDialogCaptions` | `ChangeDirectoryDialogCaptions` |
| `EditChDirDialog` | `EditableChangeDirectoryDialog` |
| `ChDirDialogResult` | `ChangeDirectoryDialogResult` |
| `DirListBox` | `DirectoryListBox` |

This includes concrete types, enum variants, conversion implementations,
imports, public re-exports, helper signatures, tests, examples, and internal
identifiers where the old spelling would remain visible to maintainers.

The `.fvui` component vocabulary is language-neutral and does not need to mirror
Rust type names mechanically. Existing serialized component names remain
unchanged unless they themselves contain an obsolete public term.

### 3. Rename the classic theme API without changing colors

`ThemeMode::Color` becomes `ThemeMode::Classic`, and `Theme::color()` becomes
`Theme::classic()`. User-visible and active specification text uses `Classic`,
`Monochrome`, and `Dark` for the three built-in families.

This is strictly a naming change. Palette roles, RGB values, ANSI mappings,
monochrome structure, runtime switching, and backend adaptation remain intact.

### 4. Move constant families onto their owning types

Built-in commands become associated constants such as `CommandId::QUIT` and
`CommandId::OK`. Message-box, file-dialog, list-dialog, and status-line flags
become associated constants on their existing option types. The old `CM_*`,
`MF_*`, `FD_*`, `LD_*`, and `SD_*` globals are removed.

`HC_NO_CONTEXT` becomes the module-level `NO_HELP_CONTEXT`, because a help
context is currently a scalar alias rather than a newtype with an appropriate
associated namespace.

All retained command numeric values and option bit values remain unchanged.
The unused `CM_DOS_SHELL` command is removed without replacement.

### 5. Update active internals atomically

The rename is applied in one change across public facades, preludes, retained
widget dispatch, declarative integration, application helpers, examples, tests,
and docs. There is no transition period where both names exist, which prevents
the obsolete vocabulary from becoming part of the first released API.

Compile-focused API tests will exercise the canonical imports and associated
constants. Existing behavioral tests continue to protect runtime equivalence.

### 6. Replace historical comments with local invariants

Comments that currently cite another class or source file will explain the
actual invariant, algorithm, host ABI, terminal standard, or compatibility
constraint implemented by the Rust code. Backend tables must cite the relevant
platform interface or standard where one exists.

The obsolete `flo_notes.txt` comparison inventory is deleted. Any still-useful
facts are moved to current project-facing docs or comments before deletion.

### 7. Verify the terminology boundary mechanically

A repository scan will cover package metadata, `src`, examples, tests, current
OpenSpec project files, and canonical specs. The scan excludes Git metadata,
`PORT_CONTEXT.md`, and `openspec/changes/archive`. The approved public
inspiration statement is the only intentional active match for the historical
project names.

## Risks / Trade-offs

- **Large mechanical diff:** Dispatch code contains many enum arms and type
  conversions. The change is broad but low in semantic complexity; formatting,
  compiler errors, and the full test suite provide strong verification.
- **Intentional caller breakage:** Existing local callers must update imports and
  constants. The project is unreleased, and retaining aliases would undermine
  the cleanup, so the break is accepted.
- **Associated-constant discoverability:** Rust users gain IDE discovery and
  namespacing, while ports may choose their language's idiomatic equivalent.
- **Historical references can reappear:** The scoped scan and canonical specs
  make the desired boundary explicit and repeatable.
- **Over-neutralizing technical history:** The exemption preserves evidence
  where it is useful while keeping active product material focused.

## Migration Plan

1. Rename theme modes, controls, result types, widget variants, and exports.
2. Move command and option constants to their owning types while preserving
   values; remove `CM_DOS_SHELL`.
3. Update all internal callers, examples, tests, declarative integration, and
   first-read API material until the old symbols no longer compile internally.
4. Rewrite active project identity, comments, labels, and canonical OpenSpec
   wording; remove `flo_notes.txt` after preserving any useful current facts.
5. Run formatting, compilation, tests, clippy, documentation checks, OpenSpec
   validation, and the scoped terminology scan.
6. Append the completed change and verification evidence to `PORT_CONTEXT.md`,
   archive the OpenSpec change, and commit the complete changeset.

Because the library is unreleased, rollback is a normal Git revert of the whole
changeset rather than a compatibility layer.

## Open Questions

None. The public identity boundary, breaking-change policy, canonical names,
and behavior-preservation constraints are agreed.
