# Deep Quality Audit Report

Change: `deep-quality-audit`  
Status: Complete  
Date started: 2026-07-03
Date completed: 2026-07-03

## Summary

This audit reviews the Rust crate as the reference implementation for later
Python, MISRA-C++, and Ada ports. The review is intentionally broader than a
lint pass: it covers dangerous constructs, runtime correctness, render/event
performance, portability, public API shape, complexity, test quality, and
behavior/spec alignment.

The codebase is in good enough shape to treat Rust as the reference
implementation. The audit found no P0/P1 issue and no evidence of an
externally-triggerable panic in the reviewed production paths. It did find a
small cached-render/focus-state bug in top-level close handling, a small editor
draw hot-path inefficiency, and two invariant-only `expect` sites that were
better written without panics. The larger remaining items are design-sensitive
follow-ups, not blockers for feature work.

## Scope And Review Tracks

- Baseline validation gates
- Dangerous construct and error-handling review
- Runtime correctness review
- Rendering and performance review
- Portability and cross-language review
- API, complexity, and test-quality review
- Finding triage and follow-up planning

## Repository Context

- Total Rust source size: `94,323` lines under `src/`.
- Largest production modules:
  - `src/widgets/widget_node.rs`: 5,082 lines
  - `src/core/theme.rs`: 3,246 lines
  - `src/widgets/root.rs`: 3,178 lines
  - `src/app/mod.rs`: 3,080 lines
  - `src/widgets/editor.rs`: 2,536 lines
  - `src/backend/unix.rs`: 2,057 lines
  - `src/declarative/runtime.rs`: 1,997 lines
  - `src/widgets/special_chars.rs`: 1,776 lines
  - `src/widgets/window.rs`: 1,623 lines
  - `src/backend/capabilities.rs`: 1,509 lines
- Largest test modules:
  - `src/widgets/tests.rs`: 17,185 lines
  - `src/declarative/tests.rs`: 4,454 lines
  - `src/backend/tests.rs`: 4,033 lines
  - `src/app/tests.rs`: 2,827 lines

## High-Risk Review Surfaces

### Native/Unsafe Boundary

Production `unsafe` occurrences are concentrated in:

- `src/backend/windows.rs`: Win32 console handles, modes, input records,
  unions, cursor info, screen-buffer/color-table APIs
- `src/backend/unix.rs`: signal handling, self-pipe, file descriptors,
  `poll`, terminal size, raw mode, Linux modifier state ioctl
- `src/backend/freebsd_console.rs`: FreeBSD keyboard ioctl/keymap handling
- `src/backend/linux_console.rs`: Linux console ioctl/state restoration
- `src/backend/gpm.rs`: `/dev/gpmctl` path and packet integration
- `src/backend/sysmouse.rs`: FreeBSD sysmouse ioctl/packet integration
- `src/backend/capabilities.rs`: tty-name probing
- `src/widgets/file_dialog_support.rs` and `src/widgets/status_views.rs`:
  local-time FFI

### Error-Handling Hotspots

Production `panic!`, `unwrap`, and `expect` usage is limited but needs review
because terminal/backend code is externally influenced. Non-test occurrences
are present in:

- `src/backend/freebsd_console.rs`
- `src/backend/gpm.rs`
- `src/backend/terminfo.rs`
- `src/backend/windows.rs`
- `src/backend/unix.rs`
- `src/backend/mod.rs`
- `src/backend/color.rs`
- `src/backend/control.rs`
- `src/backend/input.rs`
- `src/widgets/root.rs`
- `src/widgets/window.rs`
- `src/widgets/chdir_dialogs.rs`
- `src/widgets/editor.rs`
- `src/widgets/status.rs`
- `src/core/cell.rs`

### Hot Path / Complexity Surfaces

- `Root::render`, render cache invalidation, damage thresholding
- `WidgetNode` event/draw/command dispatch and route helpers
- editor drawing, syntax-cache invalidation, selection/cursor export
- ANSI/backend diff rendering and cursor updates
- command availability and disabled-state synchronization
- large data/control dialogs: file dialogs, change-directory tree, color
  dialog, special-character dialog, command palette
- declarative parser/runtime/component expansion

## Existing Quality Contract

The existing `quality-portability` spec already requires:

- behavior-driven regression coverage for manual bugs where practical
- manual platform validation notes when automated console validation is not
  practical
- avoiding avoidable hot-path work in render/event/backend paths
- keeping OpenSpec requirements portable across future language ports
- treating coverage as a tool rather than a numeric goal

The `deep-quality-audit` spec delta adds explicit requirements for:

- deep quality audit scope and report output
- dangerous construct review
- production panic/unwrap/expect classification
- hot-path review
- portability/custom-host review
- finding triage into fixes, follow-ups, manual validation, or no-action

## Validation Gates

| Gate | Result | Notes |
| --- | --- | --- |
| `cargo fmt --all --check` | Passed | Clean formatting. |
| Targeted affected tests | Passed | Close-cache regression, sysmouse parser tests, and decode-byte filter run completed before full gates. |
| `cargo test --quiet` | Passed | 884 library tests, 2 additional tests, and doctests passed. |
| `cargo test --release --quiet` | Passed | 884 library tests, 2 additional tests, and doctests passed in release mode. |
| `cargo clippy --all-targets --all-features -- -D warnings` | Passed after small fix | Initial run found test-only `clippy::filter_map_bool_then` in `src/widgets/tests.rs`; fixed and reran cleanly. |
| `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps` | Passed | Documentation built without warnings. |
| `openspec validate deep-quality-audit --strict` | Passed | Active change validates. |
| `openspec validate --all --strict` | Passed | 12 items passed, including this active change. |

## Findings

Findings are added during review. Each finding uses:

- Severity: P0 critical, P1 high, P2 medium, P3 low
- Category: correctness, unsafe/FFI, portability, performance,
  API/usability, maintainability/complexity, test quality, documentation/spec
  gap
- Evidence: file/line references or command output
- Suggested action
- Disposition

### F-001: Unsafe Invariants Are Mostly Implicit

- Severity: P2
- Category: unsafe/FFI, maintainability/complexity
- Evidence:
  - `src/backend/unix.rs`: signal handler, raw fd, `poll`, termios, `ioctl`
  - `src/backend/windows.rs`: Win32 handles, input-record unions,
    screen-buffer APIs, mode/color-table restoration
  - `src/backend/freebsd_console.rs` and `src/backend/linux_console.rs`:
    keyboard mode/keymap ioctls
  - `src/backend/gpm.rs` and `src/backend/sysmouse.rs`: native mouse packet
    paths and ioctls
  - `src/widgets/file_dialog_support.rs` and `src/widgets/status_views.rs`:
    `localtime_r` / `MaybeUninit`
- Risk:
  - The current unsafe code is concentrated in the expected places and mostly
    behind wrappers/guards, but the specific safety invariants are not written
    next to most unsafe blocks.
  - This makes future ports and later backend edits rely on archaeology through
    tests and `PORT_CONTEXT.md` rather than local code facts.
- Suggested action:
  - Add a follow-up "unsafe boundary documentation" pass that introduces
    concise `SAFETY:` comments for each unsafe wrapper/block and verifies them
    against tests/manual validation notes.
- Disposition: accepted follow-up candidate; not fixed in this audit because it
  is a broad comment/invariant documentation pass rather than a local behavior
  fix.

### F-002: Windows Native Console Has No Explicit Non-BMP Cell Fallback

- Severity: P3
- Category: portability, rendering
- Evidence:
  - `src/backend/windows.rs`: `write_surface_native` converts each rendered
    cell to a Win32 `CHAR_INFO`.
  - `char_info_for_cell` stores `ch as u16`, while `cell_symbol` can return a
    Unicode scalar value outside the BMP.
- Risk:
  - `WriteConsoleOutputW` accepts one UTF-16 code unit per cell. A non-BMP
    scalar, such as many emoji, cannot be represented as one code unit.
  - The current cast truncates instead of choosing a visible fallback glyph.
    This is primarily a native Windows console rendering edge because the ANSI
    path writes UTF-8 text and console fonts/platforms already decide glyph
    availability.
- Suggested action:
  - Add a Windows-targeted follow-up that defines the native-console fallback
    for non-BMP cell symbols and validates it on Windows Terminal and the
    classic/native console path.
- Disposition: accepted follow-up; not changed here because the current host
  cannot compile or visually validate the Windows backend.

### F-003: Top-Level Close Did Not Damage Removed Window Area

- Severity: P2
- Category: correctness, rendering
- Evidence:
  - `src/widgets/root.rs`: `Root::handle_internal_window_command(CM_CLOSE)`
    removed the focused top-level dialog/window/edit-window shell without
    marking the shell's old bounds dirty.
  - The same path did not clear focus, pointer capture, or modal state when
    those ids belonged to the removed shell.
- Risk:
  - Cached rendering could keep stale cells from the closed top-level shell
    until a later full repaint.
  - Focus or pointer-capture ids could refer to removed widgets until
    subsequent focus repair.
- Suggested action:
  - Mark the target shell's expanded top-level bounds dirty before removal,
    unregister the focus-order entry, and clear focus/capture/modal ids that
    belonged to the removed shell.
  - Add a cached-render regression test comparing the cached surface against a
    full render after close.
- Disposition: fixed in this audit.

### F-004: Editor Draw Recomputed Display Width For Every Grapheme

- Severity: P3
- Category: performance
- Evidence:
  - `src/widgets/editor.rs`: `Editor::draw` called
    `display_width_up_to_char(line, cell.start_char)` for each grapheme cell.
- Risk:
  - The visible-line render path repeatedly rescanned the same line and
    allocated grapheme cells inside each prefix-width calculation.
  - This is most visible on long lines with syntax highlighting and horizontal
    scrolling.
- Suggested action:
  - Carry the current display column while iterating the already-created
    grapheme cells.
- Disposition: fixed in this audit.

### F-005: `Application` Compatibility Helpers Remain Broad

- Severity: P3
- Category: API/usability, maintainability/complexity
- Evidence:
  - `src/app/mod.rs` remains a large facade because it preserves many
    convenience methods and compatibility entry points.
  - Cleaner request-object APIs such as `UiSource`, `PushUiRequest`, and
    `CommandPaletteRequest` now exist beside the older matrix.
- Risk:
  - New users may see too many equivalent entry points if they start in the
    facade instead of the small examples/prelude.
  - Future ports could accidentally copy the full compatibility matrix before
    the simpler request-object direction is established.
- Suggested action:
  - Keep compatibility helpers for Rust, but make request objects the preferred
    documented path in future manual/spec work.
  - Do not remove or churn the helper matrix in this audit.
- Disposition: accepted follow-up/documentation direction.

### F-006: `WidgetNode` Is Still The Main Dispatch Hub

- Severity: P3
- Category: maintainability/complexity, performance hypothesis
- Evidence:
  - `src/widgets/widget_node.rs` is the largest production module and contains
    draw/event/command/state dispatch for most widget variants.
  - Recent route helpers reduced some duplicate traversals, but the enum hub is
    still large.
- Risk:
  - The shape is straightforward and performant enough at current scale, but it
    increases review load and makes future cross-language ports more tedious.
- Suggested action:
  - Keep it stable for now. Consider a shared composite/container abstraction,
    generated dispatch, or a `WidgetId` path index only when a concrete feature
    or measurement justifies the churn.
- Disposition: no immediate action; accepted future architecture candidate.

## Dangerous Construct Inventory

| Area | Boundary Type | Reviewed Surface | Initial Assessment |
| --- | --- | --- | --- |
| `backend/unix.rs` | libc, signal handling, raw fd, termios, poll, ioctl | `signal`, self-pipe, `write`, `pipe`, `fcntl`, `close`, `read`, `poll`, `TIOCGWINSZ`, `tcgetattr`, `tcsetattr`, `isatty`, `TIOCLINUX` | Expected Unix backend boundary; guarded teardown exists, but safety invariants are implicit. |
| `backend/windows.rs` | Win32 console API and unions | wait/read console input, `INPUT_RECORD` union access, cursor info, screen-buffer output, color table, handle/mode APIs | Expected Windows backend boundary; handle errors are mapped, guard teardown exists, union access depends on `EventType`. |
| `backend/freebsd_console.rs` | FreeBSD keyboard ioctls | `KDGKBMODE`, `KDSKBMODE`, `GIO_KEYMAP`, `K_CODE` restore | Expected console-only boundary; best-effort drop restore; needs real FreeBSD validation notes. |
| `backend/linux_console.rs` | Linux keyboard ioctls | `KDGKBMODE`, `KDSKBMODE`, `KDGKBENT`, `KDGKBSENT`, `K_MEDIUMRAW` restore | Expected console-only boundary; best-effort drop restore; Linux console manual validation remains important. |
| `backend/gpm.rs` | GPM Unix socket and tty probing | `ttyname_r`, native-endian packet serialization/parsing | Dependency-free GPM path; tests cover parser/layout, host availability remains manual. |
| `backend/sysmouse.rs` | FreeBSD sysmouse ioctls and packet parser | `MOUSE_GETLEVEL`, `MOUSE_SETLEVEL`, packet decoder | Expected FreeBSD mouse boundary; parser is safe code after ioctl setup; host config validation remains manual. |
| `backend/capabilities.rs` | tty probing | `ttyname_r`, `CStr::from_ptr` | Conservative runtime probe helper; bounded buffer, null-terminated result comes from `ttyname_r`. |
| `widgets/file_dialog_support.rs`, `widgets/status_views.rs` | local time FFI | `time`, `localtime_r`, `MaybeUninit<tm>` | Small Unix time-formatting helpers; return fallback on failure. |

## Dangerous Construct Review Notes

### Unix Terminal/Session Code

- Raw mode, alternate screen, mouse reporting, focus reporting, bracketed
  paste, cursor visibility, cursor shape, and autowrap all use guard types with
  best-effort restoration in `Drop`.
- The resize path uses a self-pipe and a signal handler that only stores an
  atomic flag and writes one byte. `poll` handles `EINTR`, drains the resize
  pipe, and propagates real descriptor errors.
- File descriptors created for the resize pipe are closed on setup failure and
  on guard drop. Poll errors are translated into `io::Error` with the source
  name preserved.
- No externally-triggerable panic was found in this path. The main weakness is
  documentary: most unsafe blocks do not state their local safety invariants
  next to the code.

### Windows Console Code

- Standard handles are checked for null and `INVALID_HANDLE_VALUE` before use.
- Console input record union access is gated by `EventType`, and failed Win32
  calls are mapped to `io::Error`.
- Input mode, cursor info, and palette changes use best-effort restoration on
  guard drop.
- Timeout conversions clamp before converting to Win32 integer timeout values.
- No immediate unsafe bug was found in the reviewed code. The notable
  portability issue is the native console's missing explicit non-BMP cell
  fallback, recorded as F-002.

### Linux/FreeBSD Console And Native Mouse Code

- Linux and FreeBSD keyboard guards read the original keyboard mode first,
  enter console-specific raw/mediumraw modes, and restore the original mode on
  drop.
- GPM parsing uses dependency-free native-endian packet helpers with parser
  tests. The path remains host-availability dependent and needs real-console
  validation when changed.
- FreeBSD sysmouse setup handles missing/unavailable devices as optional host
  capability absence, restores the original mouse level on drop, and keeps
  packet parsing in safe code after ioctl setup.
- The sysmouse packet decoder had an invariant-only `expect` after a length
  check; this audit replaced it with ordinary `Option` propagation.

## Runtime Correctness Review Notes

- Focus routing, modal/modeless lifetime, close semantics, command dispatch,
  and command-output routing were reviewed together because stale focus and
  unexpected application exit bugs usually cross those boundaries.
- Top-level close handling had one real cached-render/focus-state bug, recorded
  as F-003 and fixed in this audit.
- Command availability now flows through borrowed `CommandContext`, avoiding the
  older scattered command-state cloning. Button disabled-state synchronization
  is still explicit after consumed events and command-set changes; no
  correctness issue was found in the current shape.
- Keyboard hotkeys preserve the important manual-test rules discovered earlier:
  mnemonic matching is case-insensitive for Alt characters, status/menu
  collisions are avoided in `hello_window`, headless tabs do not allow user
  Ctrl+PgUp/Ctrl+PgDn page changes, and programmatic tab-page changes remain
  available.
- Mouse capture, drag state, hover/click routing, and software pointer overlay
  clear or redraw on theme changes, modal/popup transitions, resize, and input
  release paths. No stale-capture bug was found beyond the fixed close path.
- Editor/input behavior was reviewed around undo/redo invariants, focus-gated
  cursor export, selection, scrollbars, validation feedback, and syntax-cache
  invalidation. The syntax cache retokenizes from the changed line until lexer
  state stabilizes, which is the right model for real language highlighters.

## Rendering And Performance Review Notes

- `Root::render_cached_with_internal` reuses the cached `Surface` unless the
  cache is dirty or the root size changes. Theme/full repaint paths set the
  dirty flag; smaller widget changes append damage regions.
- Damage coalescing is deliberately simple and bounded by
  `Root::MAX_RENDER_DAMAGE_REGIONS`. The O(n²) merge is acceptable while the
  threshold is 16 and the fallback is a conservative merged region.
- ANSI backend rendering diffs against the previous surface, skips unchanged
  frames, has a cursor-only path, and caches the last emitted style to avoid
  unnecessary resets.
- The main hot-path issue found was F-004 in `Editor::draw`; it was fixed by
  carrying the display column while iterating grapheme cells.
- `WidgetNode` dispatch remains large but no measured performance problem was
  found. The route/path/index ideas should stay as future architecture work
  until a profile or feature makes them worthwhile.
- Large dialogs and data widgets were reviewed for obvious scaling cliffs. No
  urgent issue was found. The special-character and file/change-directory
  dialogs are intentionally feature-heavy; their current costs are mostly
  bounded by visible rows or user-triggered refreshes.

## Portability And Cross-Language Review Notes

- `InputDriver` and `OutputDriver` remain the important custom-host boundary.
  They are not forced through terminal-specific setup, and output drivers can
  choose whether they need the software mouse cursor overlay.
- `TerminalSessionOptions` and runtime terminal probing apply to the built-in
  terminal drivers. Embedded/LCD/custom hosts can bypass that layer by
  supplying their own drivers.
- Terminal detection covers runtime Linux console, FreeBSD console, GPM,
  sysmouse, terminfo evidence, profile overrides, Windows VT/native paths, and
  memory/custom drivers.
- Locale/Unicode assumptions are explicit enough for the current targets:
  UTF-8/UTF8 locale detection is used for Unix terminals, Linux console
  defaults modern UTF-8 behavior, and old CP437-style assumptions are limited
  to fallback glyph choices rather than text encoding.
- The remaining portability gaps require real machines or target-specific
  builds: Windows native console non-BMP fallback, Windows Terminal/native
  palette behavior, Linux console plus GPM on a host with working mouse config,
  FreeBSD console plus sysmouse on a host with working mouse config, and known
  macOS terminal-emulator modifier limitations.

## API, Complexity, Tests, And Examples Review Notes

- The public API now has a cleaner path for new code: root/prelude exports,
  semantic builders, `Into<WidgetNode>` child insertion, `UiSource` /
  `PushUiRequest`, `CommandPaletteRequest`, and small `KeyEvent` constructors.
- The old application/helper matrix remains intentionally available for
  compatibility, but future documentation should point new users at the
  request-object and semantic-builder style first.
- Declarative UI remains aligned with the project direction: it should express
  existing controls and semantic structure first. Exact rectangles/static text
  remain useful escape hatches, not the primary declarative model.
- The largest modules have explanations rather than immediate split pressure:
  `widget_node.rs` is the dispatch hub, `theme.rs` is data-heavy theme mapping,
  `app/mod.rs` is a compatibility facade, and `root.rs` is the runtime/render
  core.
- The large `src/widgets/tests.rs` file is acceptable as a behavior regression
  sink. Splitting can be done later for navigation, but the tests themselves
  are mostly black-box behavior checks rather than fragile implementation
  assertions.
- Small first-read examples exist (`minimal_window`, `minimal_declarative`,
  `memory_driver`, `custom_driver`, `declarative_form`,
  `declarative_document`). `hello_window` is intentionally a large palette and
  regression playground, not a starter example.

## Production Panic / Unwrap / Expect Classification

| Location | Classification | Assessment |
| --- | --- | --- |
| `backend/mod.rs` unsupported `HostDriver::split` | Programmer error / compatibility fallback | `try_split` exposes the recoverable path. Direct `split` panic preserves the trait's infallible legacy shape on unsupported targets. |
| `backend/color.rs` ANSI16 nearest-color lookup | Invariant-checked | Static ANSI16 palette is non-empty. |
| `backend/input.rs` ASCII control decoder | Fixed | Removed the duplicate `is_some` plus `expect`; behavior now uses a single `if let`. |
| `backend/unix.rs` and `backend/windows.rs` timeout conversions | Invariant-checked | Timeout is clamped before integer conversion. |
| `backend/sysmouse.rs` packet byte pop | Fixed | Replaced invariant-only `expect` with `?` in the `Option` parser. |
| `widgets/editor.rs` undo pop | Invariant-checked | `can_undo` requires at least two snapshots before popping. |
| `widgets/root.rs` damage union and render cache | Invariant-checked | Damage list is non-empty after threshold check; render cache is populated before callback in the render path. |
| `widgets/window.rs` window-number digit | Invariant-checked | Drawing returns early unless the number is in `1..10`. |
| `widgets/status.rs` help-context conversion | Programmer error | Constructor expects status range values to fit the project's help-context type. |
| `widgets/chdir_dialogs.rs` outline path expectations | Invariant-checked | Paths are constructed internally while building the directory tree. |
| Embedded `#[cfg(test)]` unwrap/expect/panic sites | Test-only | Left as-is because they are assertions in parser/backend/widget regression tests. |

## Immediate Fixes Applied

- Replaced a test-only `filter_map(... bool::then ...)` helper in
  `src/widgets/tests.rs` with `filter(...).map(...)` so the strict clippy gate
  passes on Rust 1.96/clippy.
- Removed an invariant-only `expect` from the ASCII control-byte decoder in
  `src/backend/input.rs`.
- Removed an invariant-only `expect` from the FreeBSD sysmouse packet decoder
  in `src/backend/sysmouse.rs`.
- Fixed top-level close handling so removed windows/dialogs damage their old
  cached-render region and clear stale focus, pointer capture, and modal ids.
- Added a cached-render regression test that closes a window and compares the
  cached surface with a full render.
- Removed repeated display-width rescans from the editor draw loop by carrying
  the current grapheme display column.

## Follow-Up Candidates

- Unsafe boundary documentation pass: add concise `SAFETY:` comments to the
  backend/FFI wrappers and verify the stated invariants against tests and
  manual platform notes.
- Windows native-console non-BMP glyph fallback: define and validate the
  fallback behavior for cells whose first scalar cannot fit in one UTF-16 code
  unit.
- API/manual direction: make request-object APIs and semantic builders the
  documented "first path", while retaining the compatibility helper matrix.
- Widget dispatch architecture: consider a shared composite/container
  abstraction, generated dispatch, or `WidgetId` path index only when a later
  feature or measurement justifies it.
- Declarative layout/alignment: design this as a semantic-control feature, not
  as a rectangle-first mini toolkit.

## Manual Validation Tasks

- Validate the Windows native-console non-BMP fallback after it is implemented,
  including Windows Terminal and the classic/native console path.
- Re-run the Windows Terminal/native-console palette, keyboard, mouse, and
  fallback-glyph smoke tests after the next Windows-side backend pass.
- Re-run Linux console plus GPM on a real Linux console with a working mouse
  daemon configuration.
- Re-run FreeBSD console plus sysmouse on a FreeBSD host with a working mouse
  configuration.
- Keep macOS terminal-emulator modifier limitations documented as environment
  behavior unless a direct decoder regression is captured.

## No-Action Rationale

- The damage-region coalescer is intentionally simple. Its merge is bounded by
  a threshold of 16 regions, so optimizing it now would add complexity without
  evidence.
- `hello_window` stays large because it is the manual palette/regression
  playground. Smaller examples already exist for first-read API use.
- `theme.rs` is large but mostly declarative theme data and mapping. Splitting
  it during this audit would create churn without reducing runtime risk.
- `src/widgets/tests.rs` is large but valuable as a behavior regression sink.
  Split later for navigation if needed, not for quality optics.
