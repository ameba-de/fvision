# FVision Rust Port Context

This file is the compact project memory for the Rust port. It is meant to be
kept current so work can resume quickly after context compaction.

## Project Goal

Port Free Vision from the Free Pascal tree into Rust, with a clean and portable
text UI runtime and a higher-level declarative UI layer on top.

Current crate name:

- `fvision`

Source of truth for the original code:

- `/Users/flo/fvision/fpc-3.2.2/packages/fv/src`
- `/Users/flo/fvision/fpc-3.2.2/packages/rtl-console/src`
- `/Users/flo/fvision/fpc-3.2.2/packages/rtl-extra/src/inc/objects.pp`

Primary interest is `packages/fv`, but some console/runtime support comes from
`rtl-console` and a smaller amount of utility/runtime support comes from
`rtl-extra`.

## Important Decision

Pascal object streaming and stream-based UI serialization are out of scope for
Rust v1.

That means we do not try to port:

- `TStream` / object registration / `Load` / `Store` compatibility
- resource-file driven UI construction
- binary persistence of widget trees

Reason:

- It is not core to a TUI library.
- It complicates ownership and type design in Rust.
- A declarative Rust API is a better fit for view construction.

If persistence is ever needed later, it should be designed natively for Rust,
not copied from Pascal object streaming.

## What Free Vision Actually Contains

Free Vision is not just a widget set. It includes:

1. A retained UI tree and focus system
2. An event/message/command system
3. A text rendering model with clipping and z-order
4. An application shell with desktop, menu bar, status line, windows
5. A console backend abstraction implemented through FPC runtime units
6. A large set of standard controls and utility dialogs

The framework spine in Pascal is:

- `drivers.pas`: event types, keyboard/mouse/system event glue, draw buffer helpers
- `views.pas`: `TView`, `TGroup`, `TWindow`, scrolling, list viewing, core drawing
- `dialogs.pas`: input lines, buttons, clusters, list boxes, labels, dialog controls
- `menus.pas`: menus and status line
- `app.pas`: program/application lifecycle and event loop

Second wave units:

- `msgbox.pas`
- `validate.pas`
- `histlist.pas`
- `tabs.pas`
- `outline.pas`
- `statuses.pas`
- `gadgets.pas`

Later or optional:

- `stddlg.pas`
- `editors.pas`
- `resource.pas`
- `memory.pas`

## Rust Architecture Direction

Do not translate Pascal objects literally.

Instead, build three layers:

1. Core runtime
2. Backend interface
3. Declarative API on top

### 1. Core Runtime

The runtime should preserve the behavior that matters:

- retained tree of views/widgets
- focus management
- event dispatch
- commands and broadcasts
- geometry and clipping
- drawing into a cell buffer
- top-level concepts like desktop, dialog, window, menu, status line

Suggested Rust concepts:

- `Rect`, `Point`, `Size`
- `Cell`, `Style`, `Surface`, `Frame`
- `Event`, `CommandId`, `WidgetId`
- `Widget`, `Container`, `Window`, `Dialog`
- `App`, `Runtime`, `CommandSet`
- `FocusPolicy`, `LayoutNode`, `DrawCtx`, `EventCtx`

### 2. Backend Interface

The runtime still needs a clear backend boundary, but that boundary is
internal-only for now rather than a public trait promised to library users.

Suggested backend responsibilities:

- enter/leave raw mode
- query terminal size
- receive keyboard events
- receive mouse events
- receive resize/focus/close events
- set cursor shape/visibility/position
- flush cell buffer diffs to terminal
- optionally support alternate screen

Suggested internal abstraction:

- terminal backend boundary inside `backend`
- normalized backend event types
- backend capability descriptions as needed
- separate `InputDriver` and `OutputDriver` traits for low-level integration
- combined `HostDriver` plus `DriverPair<I, O>` for the common case where a
  terminal, native console, GUI host, or embedded device owns input and output
  together

Current first backend implementation:

- ANSI/VT terminal backend for Unix-like systems and modern Windows terminals

The original Pascal code has per-platform backends in FPC's `rtl-console`. The
Rust port should eventually do the same at the implementation level while
keeping a smaller unified internal model above it.

Current practical status:

- the backend remains internal-only
- the backend now has an internal `TerminalEvent` layer distinct from the
  widget/runtime `Event` type, so terminal-originated resize/focus/close
  signals have a clean place to live before the app decides how to route them
- the current Unix/VT prototype now decodes keyboard input plus common SGR
  mouse reporting sequences
- it now also decodes common VT function-key escape sequences and treats
  `Esc` + printable byte as an `Alt`-modified key event, which is necessary
  for menu mnemonics on terminals where `Alt+f` arrives as `Esc` then `f`
- terminal size is now queried through the backend itself rather than being
  left implicit in the app bounds
- Unix resize handling now uses `SIGWINCH` plus terminal-size re-querying,
  and the blocking stdin read path is resize-aware so a terminal resize can
  wake the loop immediately instead of waiting for another keypress
- the Unix resize wakeup path now uses a self-pipe behind the signal handler
  rather than relying only on interrupted reads; this is important for macOS
  and other Unix systems where blocking terminal reads may be transparently
  restarted across signals
- raw mode now enables VT any-event mouse tracking (`1003` + `1006`) while the
  interactive loop is active and disables it again on teardown; this was
  needed so menu hover can work without a mouse button being held down
- the Unix backend now also enables base button tracking (`1000`) alongside
  motion reporting, because some terminals do not reliably deliver the
  initial mouse-down event with motion mode alone
- the backend now also decodes the older `ESC [ M ...` X10/VT200 mouse packet
  format as a fallback, because some terminals appear to report the initial
  button press in that legacy form even when SGR mouse support is enabled
- earlier stderr-based input tracing turned out to be unreliable during
  alternate-screen/raw-mode rendering, because trace lines can be visually
  scrambled or lost while the app repaints
- the backend now supports file-based tracing instead:
  - enable with `FVISION_TRACE_INPUT=1`
  - optional path override with `FVISION_TRACE_INPUT_FILE=...`
  - default trace path is `/tmp/fvision_input_trace.log`
- terminal cursor handling is now split correctly:
  - the generic terminal text cursor stays hidden for non-text-focused UI
  - focused text-entry controls such as `InputLine` export a real caret
    position to the backend
  - the backend only shows the terminal cursor when such a caret position is
    present, and places it at that logical cell
  - this avoids the stray block/outline cursor artifact the user saw when the
    terminal window was active/inactive
- the widget runtime and backend now meet at the same internal `MouseEvent`
  model, so terminal click input reaches the retained tree without another
  runtime redesign
- rendering is no longer a full "clear screen and repaint everything" pass on
  every frame
  - the ANSI backend now keeps the previous `Surface` and emits only changed
    cells after the first frame
  - full clears happen only on the first frame or when the surface size
    changes
  - this was done because the old brute-force repaint path caused visible
    flicker during mouse movement, especially in Alacritty
  - terminal capability detection is now conservative for non-xterm-like
    environments
  - `TerminalCapabilities::basic_ansi(...)` and `TerminalCapabilities::unknown()`
    provide explicit low-feature profiles for built-in drivers and embedding
    hosts
  - named conservative profiles now exist for `linux_console()`,
    `freebsd_console()`, `windows_native_console()`, and `vt100()`, while
    `basic_ansi(...)` remains the lower-level building block
  - `windows_virtual_terminal()` provides the named rich Windows VT profile so
    future Windows detection paths do not need to spell xterm-like capabilities
    plus a Windows family override by hand
  - `TerminalCapabilities` now has builder-style `with_*` modifiers for each
    field, so tests, built-in profiles, and custom host integrations can tweak
    named profiles without repeating large struct literals
  - `FVISION_TERMINAL_PROFILE` can force a named diagnostic profile
    (`xterm`, `vt100`/`basic_ansi`, `linux`, `freebsd`, or `dumb`) through the
    normal autodetecting startup path, which makes conservative terminal modes
    testable without changing application code
  - profile override parsing also accepts common `TERM`-style aliases for
    those broad families, such as `xterm-256color`, `rxvt-unicode-256color`,
    `pcansi`, `vt220`, `linux-16color`, `linux2.6`, `freebsd-vt`,
    `cons25-m`, and `cons25w`; these aliases now reuse the same family
    matching helpers as automatic `TERM` classification where possible
  - empty or whitespace-only `FVISION_TERMINAL_PROFILE` values are treated as
    unset, while recognized non-empty values preserve their raw diagnostic text
  - unrecognized `FVISION_TERMINAL_PROFILE` values are now preserved in
    `TerminalDetection` as `TerminalProfileOverride::Unrecognized`, so
    diagnostics can distinguish "no override" from "override typo"
  - the forced-profile path is covered at both the terminal detection layer and
    the auto-host construction layer, so `Application::run()`-style startup
    keeps input/output capabilities synchronized under the override too
  - `TerminalSessionPlan` exposes the profile-emitted input/output terminal
    controls as diagnostic names, and `examples/terminal_detection.rs` prints
    the current environment (including terminfo path variables), detection
    result, capabilities, auto-host choice, and default session plan without
    entering raw mode
  - `TerminalControlProfile` is now public diagnostics API; detection,
    auto-host detection, and session plans can report whether the selected
    built-in ANSI writer path is xterm-like, Basic ANSI, or Basic ANSI with ACS
    line-drawing support
  - `TerminalDetection::session_plan()` derives that default terminal session
    plan directly from the detected capabilities, mirroring
    `AutoHostDetection::session_plan()`
  - terminal detection now has family-aware constructors so future Windows VT
    detection can preserve `TerminalFamily::WindowsVirtualTerminal` instead of
    treating every xterm-like path as POSIX
  - forced xterm-like diagnostic profiles now preserve the Windows VT family
    when detection was explicitly built for `WindowsVirtualTerminal`; forced
    conservative profiles (`vt100`/`dumb`) remain platform-neutral so they do
    not accidentally unlock xterm-private controls
  - detection classification now goes through an internal `TerminalDetector`
    helper; this keeps current behavior unchanged while giving future terminfo
    and probe work a focused place to plug in
  - `TerminalDetector` now chooses an internal capability source before
    building capabilities; today that source is either a forced diagnostic
    profile or the existing heuristic fallback, leaving a natural slot for
    terminfo/probes between them
  - the first internal `TerminfoEvidence` model exists for conservative
    terminfo facts such as color count, ACS support, cursor visibility,
    alternate screen, and autowrap control; it intentionally does not infer
    xterm-private mouse/focus/bracketed-paste support
  - Unix builds now have a small compiled-terminfo reader that can load entries
    from standard `TERMINFO`/`TERMINFO_DIRS` locations and feed those
    conservative facts into non-xterm-like detector paths; path search is
    covered by deterministic tests for override, home, and default locations,
    lookup skips unreadable or unparseable entries until a valid compiled entry
    is found,
    and parser fixtures cover the odd boolean-section padding used by compiled
    terminfo entries plus canceled/empty string capabilities
  - terminfo-backed console detection preserves the built-in Linux/FreeBSD
    console glyph choices instead of letting a UTF-8 locale flatten them into
    generic POSIX terminal behavior
  - `TerminalDetection` now reports `TerminalCapabilitySourceKind` so
    diagnostics can distinguish forced profiles, terminfo evidence, and the
    built-in heuristic fallback
  - `TerminalDetection` also reports `TerminalRuntimeProbe`, which records
    stdin/stdout/stderr tty paths, runtime Linux/FreeBSD console identification,
    and Linux `/dev/gpmctl` availability for diagnostics and host setup
  - `TerminalDetection::terminfo_available` reports whether compiled terminfo
    evidence was present even when a forced profile or xterm-like heuristic
    intentionally wins source selection
  - the conservative terminal-control profile now has an ACS-capable variant,
    so terminfo-proven VT/FreeBSD-style line drawing can emit ACS without
    enabling xterm-private session controls
  - `TerminalSessionPlan` now reports the controls the selected control profile
    can actually emit, so diagnostics do not promise terminfo-present controls
    that the conservative ANSI profile intentionally filters
  - Unix session setup now uses that same profile-filtered control list before
    creating session guards, avoiding no-op guards for controls that conservative
    profiles intentionally cannot emit
  - the terminal-detection path remains specific to built-in terminal hosts;
    fully custom hosts such as embedded LCD/keypad integrations should continue
    to implement `InputDriver`/`OutputDriver` directly and combine them with
    `DriverPair`
  - input escape decoding now respects those capability profiles for private
    terminal features:
    - focus reporting sequences are only decoded when focus reporting is
      enabled, except FreeBSD console sequences that intentionally reuse those
      byte patterns for keys
    - mouse packets are only decoded for profiles that advertise mouse support
    - VT/basic ANSI profiles still decode ordinary cursor keys but reject
      xterm-private focus and mouse sequences
  - session-control planning now matches the decoder capability model:
    conservative Linux/FreeBSD/VT profiles plan no xterm-private session
    controls, including focus/mouse/bracketed-paste/autowrap/cursor visibility
    controls
  - FreeBSD console follow-up from real hardware/VM testing:
    - plain F5 and F6 reach the ANSI byte decoder and work
    - Ctrl+F5 and Shift+F6 do not reach Rust as distinguishable escape
      sequences in the current FreeBSD console path
    - Ctrl+PgUp/PgDn do not work on the FreeBSD console either, but remain the
      intended generic tab-cycling binding; do not add an F-key fallback unless
      that decision is revisited explicitly
    - Alt+q and Alt+m still do not work on the tested FreeBSD console even
      after Rust learned to decode both Esc-prefixed Meta and high-bit Meta
      bytes, which suggests the console/keymap path is not currently emitting
      tty-visible Alt information for those keys
    - the failed `Esc [ 1 ; modifier M..X` hypothesis was backed out; this is
      not an escape-table problem unless tracing proves the console emits a
      different sequence
    - FV's Unix keyboard layer gets full console modifiers on Linux by querying
      kernel shift state and rewriting plain function-key scans; the FreeBSD
      console likely needs a native keyboard path such as `K_CODE`/`sys/kbio.h`
      or another platform-specific console API, because plain tty bytes may not
      contain enough modifier information for Shift/Ctrl function keys,
      Ctrl+PgUp/PgDn, or Alt mnemonics
    - postpone this until FreeBSD source/probe time; required next steps:
      - use `/usr/src` on the FreeBSD machine if installed and matching
        `freebsd-version -kru`; otherwise check out the matching `freebsd-src`
        branch/tag rather than blindly using `main`
      - inspect `sys/sys/kbio.h`, `sys/dev/kbd/kbd.c`,
        `sys/dev/usb/input/ukbd.c`, `sys/dev/atkbdc/atkbd.c`, and
        `usr.sbin/kbdcontrol/kbdcontrol.c`
        - stable/15 source inspection is complete locally in
          `freebsd-src-stable15/` (scratch/reference, not intended for
          commit)
        - `sys/sys/ioccom.h` confirms the relevant ioctl encoding:
          `KDGKBMODE = _IOR('K', 6, int)`, `KDSKBMODE = _IOWINT('K', 7)`,
          and `GIO_KEYMAP = _IO('k', 6)`
        - `usr.sbin/kbdcontrol/kbdcontrol.c` confirms keymap state indexes:
          base, shift, control, shift-control, alt, alt-shift, alt-control,
          alt-control-shift
        - `sys/dev/vt/vt_core.c` and `sys/dev/syscons/syscons.c` both route
          `KDGKBMODE`/`KDSKBMODE` through the active console tty, so user-space
          code should use stdin/the controlling tty instead of opening random
          `/dev/kbd*` devices
        - `sys/dev/kbd/kbd.c`, `sys/dev/usb/input/ukbd.c`, and
          `sys/dev/atkbdc/atkbd.c` confirm that `K_CODE` exposes byte-sized
          keycodes with `0x80` marking key release; modifiers therefore need
          to be tracked in the Rust decoder
      - confirm whether a user process attached to the active console can save
        the old keyboard mode, set `K_CODE` with `KDSKBMODE`, read key
        press/release codes, and restore the old mode reliably
        - `examples/freebsd_console_probe.rs` is the first verification tool:
          run it on the FreeBSD console and test F5/F6, Shift+F6,
          Ctrl+F1..Ctrl+F12, Ctrl+PgUp/PgDn, Alt+q, and Alt+m; exit with Esc
          twice
      - write a tiny FreeBSD-only probe before touching the main driver; it
        should log F5, F6, Shift+F6, Ctrl+F5, Ctrl+F1..Ctrl+F12,
        Ctrl+PgUp/PgDn, Alt+q, and Alt+m, including both press and release
        bytes/codes if the kernel exposes them
      - design the Rust path as a `cfg(target_os = "freebsd")` console input
        backend that maintains Shift/Ctrl/Alt state itself and emits normalized
        `KeyEvent`s, while leaving terminal emulators on the existing ANSI
        decoder path
        - implemented in `src/backend/freebsd_console.rs` plus the Unix
          session hook: on a FreeBSD console, the ANSI input session attempts
          `KDSKBMODE = K_CODE`; only if that succeeds does the backend switch
          from ANSI byte decoding to the native keycode decoder
        - the decoder tracks modifier press/release codes and normalizes
          function/navigation keys, Ctrl+PgUp/PgDn, and Alt letter hotkeys;
          `GIO_KEYMAP` is used when available, with a conservative ASCII
          fallback for common letter hotkeys
        - local macOS verification covers the shared decoder unit tests and
          the unchanged ANSI path, but the FreeBSD-only ioctl guard still needs
          a real FreeBSD compile/run pass
        - FreeBSD console glyph fallback is intentionally scoped to
          `TerminalFamily::FreeBsdConsole`, so terminal emulators on FreeBSD
          keep their normal Unicode/ACS rendering; Spleen console testing
          showed the active close glyph and scrollbar thumb needed safer
          substitutions (`◆`, ASCII arrows, and dotted track fallbacks)
        - FreeBSD console mouse support is wired as a native `/dev/sysmouse`
          external input fd, analogous to Linux GPM. It only activates for
          `TerminalFamily::FreeBsdConsole` when mouse reporting is requested,
          sets sysmouse level 1 while the session is active, restores the
          previous level on drop, and expects `moused(8)` plus the local host
          mouse configuration to be working. Terminal emulators on FreeBSD
          still use the existing ANSI/xterm mouse path.
        - The sysmouse packet parser is based on the stable/15
          `sys/sys/mouse.h`, `share/man/man4/sysmouse.4`, and
          `sys/dev/syscons/sysmouse.c` sources: first five bytes are
          MouseSystems-compatible, level-1 bytes 5/6 carry signed 7-bit wheel
          deltas, and byte 7 carries extra buttons. The kernel negates Y while
          composing the packet, so the Rust decoder inverts it back while
          maintaining a clamped virtual pointer.
      - restore console state on normal exit and panic/unwind as far as Rust can
        reasonably guarantee; a broken keyboard mode after a crash is the main
        operational risk for this backend
  - missing `TERM`, `TERM=dumb`, VT100-style names, `ansi`, `pcansi`, and
    `wyse` no longer inherit xterm-only features such as mouse reporting, focus
    reporting, bracketed paste, cursor-shape control, or autowrap control
  - unrecognized non-empty `TERM` names now also fall back to Basic ANSI unless
    they match a known xterm-compatible emulator or multiplexer family; those
    family matches require an exact name or normal terminfo separator so names
    such as `status-line` do not accidentally match `st`
  - the known xterm-compatible family list intentionally extends Pascal's old
    Unix `terminal_names` table with modern emulators/multiplexers, while also
    covering the Pascal xterm-table names (`Eterm`, `gnome`, `konsole`,
    `rxvt`, `screen`, and `xterm`)
  - `beterm` intentionally remains conservative for now because Pascal gives
    BeOS Terminal its own weaker table and the Rust capability model does not
    yet have a BeOS-like family/profile
  - unrecognized Basic-ANSI terms still use conservative compiled terminfo
    evidence when an entry exists; they only avoid xterm-private assumptions
  - terminal detection trims `TERM` for classification, matching terminfo
    lookup, while preserving the raw value in diagnostics
  - Linux console and FreeBSD console detection now start from the same
    Basic-ANSI profile, then select their family-specific glyph modes
  - `TERM=dumb` is forced to monochrome even if `COLORTERM` advertises richer
    color
  - Linux console detection covers exact/separator-delimited `linux` terms and
    local terminfo aliases such as `linux-16color`, `linux2.6`, and `linux3.0`;
    FreeBSD console detection covers `cons`, `cons` plus a numeric suffix, and
    exact/separator-delimited `freebsd` terms such as `cons25w`, `cons25-m`,
    and `freebsd-vt`; runtime tty probing can now override generic `TERM`
    values on real `/dev/ttyN`, `/dev/vc/N`, and `/dev/ttyv*` consoles
  - Linux console mouse support now has a runtime GPM path: when a Linux
    virtual console is detected and `/dev/gpmctl` is available, the built-in
    input driver polls GPM beside stdin and normalizes move, drag, button, and
    wheel events into regular FV mouse events; this is deliberately compiled
    without a libgpm/header dependency
- the public/custom backend seam now supports both split and combined driver
  integration
  - `InputDriver` and `OutputDriver` remain the low-level traits
  - `HostDriver` models a complete host integration that can split into those
    two halves for one app loop or modal helper
  - `DriverPair<I, O>` adapts any input/output pair into a combined host
  - `AnsiTerminalDriver` and `MemoryDriver` are aliases for the built-in
    combined terminal and in-memory hosts
  - `AnsiTerminalDriver::autodetect()` is the normal terminal constructor and
    synchronizes detected capabilities/options across both input and output
  - `AnsiTerminalDriver::from_detection(...)` and
    `from_detection_and_options(...)` let diagnostics or auto-host startup
    reuse an already-built `TerminalDetection` instead of reducing/recomputing
    terminal environment state before driver construction
  - the split `AnsiInputDriver` and `AnsiOutputDriver` have matching
    `from_detection(...)` / `from_detection_and_options(...)` constructors, so
    manual split-driver integrations can reuse the same detected terminal
    profile without reducing it to capabilities first
  - explicit ANSI terminal constructors are mostly for tests, diagnostics, or
    forced fallback modes; truly special platforms should provide their own
    `InputDriver`/`OutputDriver` implementation and combine it with
    `DriverPair::new(...)`
  - `AutoHostDriver::autodetect()` is the platform-neutral default used by
    `Application::run()` and `run_until_command()`, so application startup code
    does not have to branch between Unix and Windows
  - autodetection now has inspectable result values:
    `TerminalDetection` records the TERM/COLORTERM/locale inputs, the selected
    detection kind, and the resulting capabilities; `AutoHostDetection` records
    the platform-level host choice and optional terminal detection details
  - Windows host detection now has explicit native-console and virtual-terminal
    variants (`WindowsNativeConsole` and `WindowsVirtualTerminal`) so future
    Windows work can choose the right backend without changing app startup code
  - `AutoHostDetection` now has explicit constructors for ANSI terminal,
    Windows VT, native Windows console, and unsupported host decisions, so
    tests/future platform probes do not need to hand-assemble diagnostic
    structs
  - `AutoHostDetection::capabilities()` reports the selected built-in host
    capability shape when known; native Windows console gets its named
    conservative profile without pretending to have TERM-derived
    `TerminalDetection` details, and unsupported hosts report `None`
  - `AutoHostDetection::session_plan()` derives the default emitted session
    controls from those selected host capabilities, so diagnostics can cover
    native Windows/unsupported host choices without fake terminal detection
  - `Application::run_with_driver`, `run_until_command_with_driver`,
    `run_command_loop_with_driver`, and `render_with_driver` are the combined
    integration points, while the older `*_with_drivers` methods remain
    available for manual split-driver use
  - `HostDriver::try_split()` gives built-in auto-detected hosts a fallible
    startup path; `AutoHostDriver::Unsupported` now reports
    `io::ErrorKind::Unsupported` through the application entry points instead
    of panicking
- this is still intentionally a Unix/VT prototype path, not a final
  cross-platform input solution

### 3. Declarative Layer

The Pascal API is imperative. The Rust API should not be.

Target direction:

- declarative widget tree
- typed properties
- message/callback/command wiring
- diff/reconcile against runtime tree
- separate app state from rendering description

This should feel closer to Slint or other retained declarative UI systems than
to manually allocating Turbo Vision objects.

Possible forms later:

- Rust macro DSL
- builder API
- simple markup or embedded DSL

For v1, a typed builder API is likely the simplest path.

Current first slice:

- `src/declarative/mod.rs` now has semantic builder entry points:
  - `dialog(title)`
  - `input()`
  - `button(label)`
- the first supported target is a modal-style form dialog:
  - `dialog("User").form().field("~N~ame", input()).buttons([...]).build()`
  - it compiles to the existing retained `Dialog`, `Label`, `InputLine`, and
    `Button` widgets rather than introducing a second runtime
  - labels are automatically linked to fields, so `Alt+<mnemonic>` focuses the
    corresponding input
  - dialog size, label/input alignment, button row placement, default OK/Cancel
    buttons, and default/cancel command wiring are automatic
  - keyed fields return stable `FormField` handles so application code can keep
    input widget ids for reading final values from `Root`
  - `FormValues`, `FormFieldValue`, and `FormDialogResult` now model final form
    state, preserving both ordered field values and keyed lookup
  - `Application::form_dialog_with_drivers(...)` and `form_dialog(...)` execute
    semantic forms modally and return the terminating command plus current field
    values, including cancel flows
  - `FormState` is the first explicit state-binding primitive:
    - `input().bind_text("key", &state)` and
      `.bound_field("key", label, input(), &state)` preload field text from
      app-owned state
    - `FormValues::apply_to_state(...)` writes keyed values back
    - `FormDialogResult::apply_accepted_to_state(...)` provides the common
      "only commit on OK" flow
    - this is intentionally not live two-way binding or reconciliation yet
    - `FormData` adapts plain Rust app data to/from `FormState`, with fallible
      commit support for typed parsing and enum-like conversions
    - `FormDataError` is a small convenience error for hand-written adapters;
      future derive macros or parsers can generate the same trait target
    - `FormState::require*` helpers (`require_string`, `require_i64`,
      `require_usize`, `require_bool`) now reduce adapter boilerplate while
      preserving explicit missing/invalid value errors
    - `FormValues::require*` and `FormDialogResult::require_value*` provide
      the same missing/invalid value reporting for callers that handle modal
      results directly instead of using a `FormData` adapter
  - the first typed text-field helpers exist for integer values:
    - `int_input(value)` builds an integer text field on top of `InputLine`
    - `input().range(min, max)` attaches the existing range validator
    - `FormState::set_i64(...)` / `get_i64(...)` and
      `FormValues::get_i64(...)` / `FormDialogResult::value_i64(...)` provide
      typed parsing at the form boundary
  - boolean fields now use real checkbox controls:
    - `checkbox(checked)` builds a semantic boolean control on top of
      `CheckBoxes`
    - `.checkbox_field("key", label, checkbox(...))` and
      `.bound_checkbox_field(...)` add checkbox-backed rows to forms
    - `FormFieldKind` records whether a field is text or boolean, so final
      value extraction reads from the correct widget type
    - `FormState::set_bool(...)` / `get_bool(...)`,
      `FormValues::get_bool(...)`, and `FormDialogResult::value_bool(...)`
      provide typed boolean access at the form boundary
  - one-of-many fields now use real radio-button controls:
    - `choice([...])` builds a semantic choice control on top of
      `RadioButtons`
    - `.choice_field("key", label, choice(...))` and
      `.bound_choice_field(...)` add radio-backed rows to forms
    - `FormFieldKind::Choice` makes final value extraction read the selected
      radio index from the retained tree
    - `FormState::set_usize(...)` / `get_usize(...)`,
      `FormValues::get_usize(...)`, and `FormDialogResult::value_usize(...)`
      provide typed selected-index access at the form boundary
  - compact one-of-many fields now use real dropdown controls:
    - `select([...])` builds a semantic select control on top of `DropDown`
    - `.select_field("key", label, select(...))` and
      `.bound_select_field(...)` add dropdown-backed rows to forms
    - `FormFieldKind::Select` extracts the selected dropdown index, using the
      same `usize` typed accessors as radio-backed choices
  - reusable semantic form field descriptors now exist:
    - `field("key", label, input()/checkbox()/choice()/select())` builds a
      `FormFieldBuilder`
    - `FormDialogBuilder::form_field(...)` / `form_fields(...)` accept those
      descriptors, giving future macros or parsers a stable intermediate target
    - `FormFieldBuilder::bind(&state)` preloads text, boolean, radio, and select
      controls from `FormState` by key
  - reusable semantic form models now exist:
    - `form("Title").fields([...]).actions([...])` builds a `FormModel`
      descriptor from field and action descriptors
    - `FormModel::bind(&state)` preloads all fields by key before compilation
    - `FormModel::build()` still compiles through `FormDialogBuilder`, so
      method chains, future macros, and parsers share the same layout path
  - data-shaped form specifications now exist:
    - `form_spec("Title")` builds a `FormSpec` from `FormFieldSpec`,
      `FormControlSpec`, and `FormActionSpec` values
    - `FormSpec::state(...)` / `state_name()` carry an optional backing
      state/model name for future DSL compilers or adapter generation; this is
      metadata only and does not change runtime binding yet
    - `FormStateType`, `FormFieldSpec::state_type()`, and
      `FormSpec::state_fields()` expose the form's adapter-facing schema
      (`String`, `i64`, `bool`, or `usize`) without building retained widgets
    - `FormStateField` and `FormSpec::state_schema()` expose richer borrowed
      schema rows with key, label, value type, and requiredness for future DSL
      compilers and adapter/code generation
    - `FormControlSpec` exposes authored control values, constraints, option
      lists, selected indexes, and width/height hints through read accessors so
      DSL compilers do not need to destructure enum variants for normal schema
      inspection
    - `FormSpecSchema` and `FormSpec::schema()` provide a borrowed,
      zero-allocation inspection view over a complete form spec, including
      top-level hints, fields, actions, state schema, and action schema
    - `FormSpec::action_bindings()` exposes keyed semantic actions as
      `(key, label, role)` tuples for future callback/message dispatch code
      without including unkeyed plain buttons
    - `FormActionBinding` and `FormSpec::action_schema()` expose richer keyed
      action rows with key, label, role, explicit command hints, and width hints
      for future message/callback generation
    - `FormSpec::field_spec(...)` and `action_spec(...)` provide keyed
      data-layer lookup before any retained widgets are built
    - `FormSpec` also exposes parsed/authored hints (`id`, `bounds`,
      `help_ctx`, `label_width`, `input_width`) through read accessors,
      including fluent `*_hint()` aliases for optional hints
    - `FormSpec::validate()` catches ambiguous DSL/parser output such as
      duplicate field/action keys, empty choice/select lists, bad selected
      indexes, and invalid integer ranges
    - `FormSpec::validate_state(...)`, `FormSpecSchema::validate_state(...)`,
      `FormFieldSpec::validate_state_value(...)`, and
      `FormControlSpec::validate_state_value(...)` preflight `FormState`
      values against required text fields, max lengths, integer ranges, boolean
      syntax, and choice/select bounds before adapters or generated DSL code
      commit data
    - `FormSpec::bind(&state)` preloads text, integer, boolean, radio-choice,
      and select controls from `FormState` by key before validation/building
    - `FormSpec::bind_checked(&state)` and
      `FormFieldSpec::bind_checked(&state)` combine schema validation with
      binding for fail-fast generated adapters while preserving permissive
      `bind(&state)` fallback behavior for hand-written UI defaults
    - `FormSpec::initial_state()` exports the current field defaults as a
      `FormState`, using the same string boundary representation as modal
      results and data adapters
    - `FormSpec::build()` validates and then compiles through `FormModel`, so
      builder APIs, future macros, and future text parsers converge before
      runtime widget construction
  - the first Rust macro DSL now targets that same data-shaped spec layer:
    - `form_spec! { title: ..., fields: { text name: ...; ... } }` emits a
      `FormSpec`, not retained widgets
    - supported fields are `text`, `integer`, `checkbox`, `choice`, and
      `select`; supported action rows are `action`, `default`, `cancel`, and
      plain `button`
    - macro output uses ordinary `FormSpec::validate()` / `build()`, so later
      proc macros or text parsers can share the same semantic checks
    - `ui_spec! { form { title: ..., fields: { ... } } }` emits a `UiSpec`
      root and reuses the existing `form_spec!` body grammar for each nested
      form node, so Rust macro and text UI specs share the same target
  - the first text DSL parser now targets that same data-shaped spec layer:
    - `parse_form_spec(...)` and `FormSpec::from_str(...)` parse a small
      form-only syntax such as `form "Settings" { text name: "~N~ame" = "Ada"; }`
    - `load_form_spec(...)` reads that syntax from disk, returning file-system
      errors as-is and parse/validation errors as `io::ErrorKind::InvalidInput`
    - the syntax intentionally mirrors the macro for now: form hints
      (`state`, `id`, `help_ctx`, `label_width`, `input_width`), field rows,
      action rows, and comma-separated options
    - form files can use either flat rows or grouped `fields { ... }` /
      `actions { ... }` sections; grouped syntax is preferred for examples and
      larger specs
    - text, integer, and checkbox fields may omit initial values, defaulting to
      empty string, `0`, and `false`; option lists and item arrays allow
      trailing commas for easier editing
    - field/action options accept both the original text form (`max_len: 40`,
      `range: 0..120`, `width: 10`) and macro-style option arguments
      (`max_len(40)`, `range(0, 120)`, `width(10)`) so hand-authored text specs
      can converge toward the Rust macro and future Slint-like syntax
    - parsed specs run through `FormSpec::validate()` immediately, then build,
      bind, and execute through the same pipeline as builder and macro specs
  - application helpers can now execute declarative specs directly:
    - `Application::form_spec_with_drivers(...)` and `form_spec(...)` validate
      a `FormSpec`, build it through the normal declarative pipeline, and then
      reuse the existing modal form execution path
    - `Application::form_spec_with_state_and_drivers(...)` and
      `form_spec_with_state(...)` bind a `FormSpec` from `FormState`, run it,
      and write accepted results back into the same state while leaving
      cancelled forms unchanged
    - `Application::form_spec_with_data_and_drivers(...)` and
      `form_spec_with_data(...)` perform the same flow through a `FormData`
      adapter, so plain Rust structs can own the app state while `FormState`
      remains the form-boundary representation
    - `Application::form_text_with_drivers(...)` / `form_text(...)`,
      `form_text_with_state...`, and `form_text_with_data...` parse the text
      DSL and then delegate into the same spec/state/data execution paths
    - `Application::form_file_with_drivers(...)` / `form_file(...)`,
      `form_file_with_state...`, and `form_file_with_data...` load DSL files
      and delegate into those same paths
    - invalid specs fail with `io::ErrorKind::InvalidInput` before opening a
      modal dialog
    - `fvision::prelude::*` now exports the text parser and `FormData` adapter
      types, and `examples/declarative_form.rs` demonstrates text DSL plus
      plain Rust app state through memory drivers
  - a first data-shaped UI root now exists above individual forms:
    - `ui().form(form_spec)` builds a `UiSpec` containing semantic
      `UiNodeSpec` children instead of already-retained widgets
    - `UiSpec::validate()`, `build()`, and `build_into_root(...)` validate
      child specs and compile them into ordinary retained `WidgetNode`s
    - `UiSpec::bind(...)`, `bind_checked(...)`, and `validate_state(...)` apply
      the existing `FormState` binding/validation path across all contained
      form nodes, giving future file/proc-macro DSLs a non-form-only target
    - `UiSpecSchema`, `UiNodeSchema`, `UiStateField`, and `UiActionBinding`
      provide borrowed root-level inspection plus flattened state/action rows
      annotated with node index, node kind, and form title for future adapter,
      callback, and compiler generation
    - `parse_ui_spec(...)`, `load_ui_spec(...)`, and `UiSpec::from_str(...)`
      parse `ui { form "Title" { ... } }` files into that root, reusing the
      existing form grammar for nested form nodes and reporting indexed
      validation errors through `UiSpecError`
    - `Application::push_ui_spec(...)`, `push_ui_text(...)`, and
      `push_ui_file(...)` validate/parse those UI roots and append the compiled
      retained widgets to the current application root; this is an additive
      build step, not live reconciliation yet
    - `Application::push_ui_*_with_state(...)` and
      `push_ui_*_with_data(...)` pre-bind initial form values across a UI root
      before appending retained widgets; this bridges plain app state/data into
      pushed UIs, but still does not provide live/two-way reconciliation
    - `push_ui_spec_checked_with_state(...)` validates state against the full UI
      root before mutating the application tree, giving generated adapters a
      strict entry point
    - `UiWindowSpec` adds the first semantic container node above forms:
      builder, `ui_spec!`, and text DSL paths can now express
      `window "Title" { form "Child" { ... } }`; validation/build errors keep
      nested window/form indices, and root schema/action/state introspection
      recurses through window children
    - window-contained forms now build as flattened window content using the
      shared form control layout path instead of nesting dialog shells; multiple
      form bodies stack vertically inside the window content area
    - `UiTextSpec` adds passive semantic copy/heading text to UI roots and
      windows; builder, `ui_spec!`, and text DSL paths support `text "..." ;`,
      text nodes auto-place in the current semantic stack, and state/action
      introspection intentionally ignores them
    - `UiSectionSpec` adds the first semantic-only grouping container for the
      future Slint-like layer; builder, `ui_spec!`, and text DSL paths support
      `section "Title" { ... }`, sections can contain existing semantic
      forms/text/windows/sections, state/action schema flattening recurses
      through them, root sections compile to ordinary windows, and sections
      inside windows flatten as titled stacked content rather than exposing a
      raw rectangle/static-text construction model
    - `UiTabsSpec` and `UiTabPageSpec` expose the existing retained `Tab` /
      `TabPage` controls through the semantic layer; builder, `ui_spec!`, and
      text DSL paths support tabbed pages containing existing semantic
      forms/text/sections/windows/tabs, page/schema inspection preserves tab
      metadata, and state/action schema flattening recurses through active DSL
      page content without introducing a separate tab runtime
    - `UiComponentSpec` adds the first named declaration boundary above
      anonymous `UiSpec` roots; `component Name { ... }` text DSL files parse
      into named UI specs, component schema exposes the name plus the same
      state/action/node metadata as the underlying UI, and `Application`
      exposes additive `push_component_*` helpers parallel to `push_ui_*`
    - component declarations can now carry typed interface properties:
      `property string/i64/bool/usize name = ...;`; `UiPropertySpec` and
      `UiPropertySpecSchema` expose property metadata, component defaults can
      be exported as `FormState`, and duplicate properties are rejected by the
      text DSL parser
    - UI trees can now carry unresolved named component instance nodes via
      `component_instance("Name")` or text DSL `component Name { prop: value; }`;
      instances expose typed literal assignment metadata and duplicate
      assignments are rejected, while widget building returns an explicit
      unresolved-component error until registry expansion is implemented
    - `UiComponentRegistry` can register component declarations, expand
      component instance nodes into ordinary `UiSpec` trees, apply instance
      assignments over component defaults, validate assignment types and
      unknown properties, expand nested components, and reject recursive
      component references
    - full UI documents can now be parsed/loaded with top-level `component`
      declarations plus exactly one root `ui` block; `UiDocumentSpec` builds a
      component registry, expands the root UI, and can build the expanded
      ordinary widget tree
    - `Application` can now push full UI documents from specs, text, or files;
      document component expansion happens before widgets are appended, and
      invalid component references are reported as invalid input without
      mutating the root
    - `examples/declarative_document.rs` demonstrates the current Slint-like
      text flow: component declaration with typed properties, a root UI that
      instantiates it, document expansion, and rendering through `Application`
  - form buttons can now carry semantic action keys:
    - `button("~A~pply").action("apply")` records a stable action handle while
      still compiling to an ordinary command-emitting `Button`
    - `FormAction` exposes the action key, label, button id, resolved command,
      and dialog button role
    - ordinary action buttons without explicit commands get generated private
      command ids; default/cancel buttons keep `CM_OK` / `CM_CANCEL`
    - `FormDialogResult::action_key()` / `is_action(...)` report which semantic
      action ended a modal form, alongside the existing raw command id
    - `FormActionResult` preserves the terminating semantic action key plus
      runtime label/command/role metadata when a retained form is executed;
      key-only results can be resolved back through `FormSpecSchema` with
      `FormDialogResult::action_binding(...)`
  - keyed form controls and semantic action buttons now derive their fallback
    widget ids from their keys, so reordering a declarative form no longer
    changes those generated runtime handles
    - ordinary semantic action buttons also derive generated private command ids
      from their action keys instead of their button positions
- exact `Rect` bounds remain available only as an escape hatch; they are not
  the primary declarative authoring model
- this is not yet full Slint-style reconciliation. Remaining declarative work:
  full dynamic tree reconciliation, richer state binding, typed
  actions/callbacks, semantic layout primitives beyond simple forms, and
  update/reconcile support over an existing retained tree.

## Repository Layout

Current preferred direction: one public library crate, plus examples.

Reason:

- the intended user experience is "depend on one crate"
- the architectural parts are tightly coupled
- splitting too early would create artificial API boundaries
- `fvr-widgets` without runtime/backend would not be a meaningful standalone dependency

So the default plan is:

```text
git.fvision_rust/
  PORT_CONTEXT.md
  Cargo.toml
  src/
    lib.rs
    app/
    backend/
    core/
    declarative/
    widgets/
  examples/
```

Module boundaries still matter, but they should be internal modules first,
not separate crates by default.

### Internal Module Responsibilities

`core`

- geometry
- styles
- cell buffer / surface model
- runtime event types
- widget tree core
- focus and command machinery

`backend`

- backend traits
- normalized backend event types
- backend capability model
- ANSI/VT backend implementation, at least initially

`widgets`

- windows
- frames
- labels
- buttons
- input lines
- menu bar
- status line
- list widgets
- scrollbars
- dialogs
- menus
- status line

Current implemented subset:

- `Root` with retained children, focus tracking, and pointer capture
- `Window` with Unicode frame drawing, title, basic shadow, and child routing
- `Dialog` as a distinct widget type rather than "just a window style"
- `Label`
- `Button` with keyboard activation, pointer press/release state, and
  dialog-oriented roles (`Normal`, `Default`, `Cancel`)
- `InputLine` with:
  - basic text entry
  - backspace/delete editing
  - cursor movement on `Left`/`Right`/`Home`/`End`
  - keyboard selection on `Shift+Left`/`Shift+Right`/`Shift+Home`/`Shift+End`
  - mouse click-to-place cursor positioning
  - mouse drag selection
  - selection-aware replacement and deletion
  - first validation hook via function pointer plus stored validation message
  - invalid-state rendering
- `StatusLine` as a real widget concept rather than a temporary root paint
  strip:
  - developer-defined status items
  - context-switched item sets by help-context range
  - hint provider callback keyed by current help context
  - click and keyboard activation for status items
  - generic feedback currently occupies the hint area rather than replacing
    the command items
- `MenuBar` as a real widget concept:
  - reserved top row in the root layout
  - popup-menu support for top-level submenu items
  - popup menus are now stored as a stack, not a single optional popup, so
    cascading submenu chains can be rendered and closed one level at a time
  - menu items now model separator rows, disabled state, explicit hotkeys, and
    help contexts
  - click activation plus popup dismissal on outside click
  - clicking a top-level submenu item is expected to open its popup on mouse
    down, matching the Pascal/FV interaction model
  - mouse events in the menu-bar row are now routed to the menu bar before an
    already-open popup sees them; this prevents the popup from closing itself
    on mouse-up before the top-level menu click is completed
  - keyboard navigation once active (`Left`/`Right`/`Home`/`End`, `Up`/`Down`,
    `Enter`, `Escape`)
  - `Right`/`Enter` on a submenu item now open a child popup to the side,
    creating a real cascading submenu chain
  - moving the mouse over a submenu item now also opens its child popup, and
    moving back onto a plain item collapses the deeper branch again
  - cascading popups are now positioned adjacent to their parent item without
    overlap, because free-hover menu tracking becomes unstable if a child
    popup can steal mouse-move events that still belong to the parent row
  - free-hover selection is now sticky: the active menu item only changes when
    the pointer lands on another real enabled item, not when it drifts into
    popup borders, disabled rows, separators, or other dead space
  - `F10` now activates the menu bar, while `Alt+<mnemonic>` opens the
    matching top-level menu directly
  - while menu mode is active, `Escape` and `F10` are reserved menu-control
    keys: `Escape` closes the active menu level and `F10` toggles menu mode
    off instead of being allowed to fall through to status-line or program
    handlers
  - visible `~` mnemonics are now rendered underlined so top-level hotkeys are
    discoverable in the UI
  - once the menu bar or popup menu is active, ordinary keyboard input is
    consumed by menu handling rather than being forwarded to the focused
    program widget; top-level menu `Alt+<mnemonic>` keys beat conflicting
    status-line shortcuts, while non-conflicting status-line shortcuts still
    get the early preprocess-style route
  - popup routing now allows outside clicks to continue to the underlying
    widget after dismissing the menu, which matches an important FV behavior
  - status-line shortcuts remain active while a popup is open
- windows and dialogs now paint their client area explicitly instead of
  leaving the interior as whatever background happened to already be present
- mouse/hit-testing work must continue to respect future terminal-resize
  handling, because Free Vision had to solve dynamic console sizes that DOS
  Turbo Vision did not face in the same way

`declarative`

- builder or DSL layer
- tree reconciliation
- state-to-widget description mapping

`app`

- top-level app runner
- desktop shell
- modal execution support
- command loop orchestration

Current implemented app-loop detail:

- `Application::run()` keeps the previous "run until explicit exit key" model
- `Application::run_until_command()` is now the first modal-style helper and
  returns when a widget emits a `CommandId`
- the app loop now asks the backend for the current terminal size when an
  interactive session starts and resizes the root accordingly
- backend resize events are now handled before widget dispatch, so terminal
  size changes update application/root bounds immediately rather than being
  forced through widget-level event routing
- the app loop now routes events before checking global exit keys, so dialogs
  can treat `Esc` as cancel instead of losing it to the application shell
- the app loop now also tracks whether the root consumed an event even when no
  command was emitted, so UI chrome like menus can use `Esc` for local close
  behavior without accidentally triggering the global application-exit rule
- the hello-window example now uses `Dialog` plus `run_until_command()` so
  keyboard activation and mouse activation have the same visible outcome

`examples`

- demos that mirror Pascal examples where useful

If later we discover a genuinely reusable subcomponent with a stable interface,
we can still split it out. But that should be driven by real usage, not done up
front.

## Current Runtime Milestones

What currently works in the Rust prototype:

- retained widget tree rendering into `Surface`
- clipping and parent-relative child coordinates
- explicit client-area fill for window/dialog interiors
- interactive Unix raw-mode loop
- modal-style `run_until_command()` loop for dialog-like examples
- keyboard decoding for common navigation keys
- SGR mouse decoding in the Unix/VT backend
- terminal resize is now a backend-driven runtime concern rather than only a
  future requirement:
  - `Application` and `Root` bounds update from backend-reported terminal size
  - transient coordinate-sensitive state such as open popups is cleared on
    resize because it is no longer trustworthy after the terminal geometry
    changes
  - top-level views now apply different resize policies by kind:
    - `Dialog` recentres itself within the usable desktop area between the
      menu bar and status line
    - ordinary `Window` instances keep their old size/position unless they
      would drift too far off-screen, in which case they are clamped just
      enough to keep some frame reachable
- focus traversal with `Tab`, `Shift-Tab`, arrows, `Home`, `End`
- hit-tested mouse-style routing inside the widget tree
- click-to-focus and click-to-activate button behavior
- pointer-capture-based cancellation when press and release happen on different
  widgets
- mouse events now have a geometry-aware dispatch path, because controls like
  `InputLine` must translate absolute terminal coordinates into local widget
  positions instead of guessing from focus alone
- pointer-captured mouse moves are now routed to the captured widget, which is
  what makes drag selection in `InputLine` work even though the runtime still
  stores mouse positions in root terminal coordinates
- dialog-specific default/cancel semantics:
  - `Enter` activates the focused button when focus is already on a button
  - otherwise `Enter` falls back to the dialog's default button
  - `Esc` returns the cancel command
  - dialogs omit zoom/grow affordances that ordinary windows still expose
- dialog acceptance now follows Pascal/FV shape more closely:
  - non-cancel completion is gated by child validation
  - cancel bypasses validation
  - failed validation returns focus to the first invalid child instead of
    emitting the completion command
  - failed validation also emits generic application feedback rather than
    relying only on widget-local styling
- root layout now reserves the last row for an optional status line; child
  widgets render and hit-test only in the remaining content area
- root layout now also reserves the first row for an optional menu bar; child
  widgets render and hit-test only between the menu bar and status line
- labels are no longer treated as dead static text only:
  - a label can now link to a target widget id
  - clicking a linked label focuses that target
  - `Alt+<mnemonic>` on a linked label text also focuses that target
  - linked labels can brighten when their target control has focus
  - optional marker rendering is supported so FV-style focused-label markers
    can appear only in the linked-focused state
  - the hello-window example now uses a real linked `~N~ame` label next to the
    input field, so the feature is exercised interactively rather than only in
    tests
- event routing now distinguishes between:
  - ignored events, which may continue to root/container navigation
  - handled events with no command
  - handled events that emit a command
- this was needed to make focused controls like `InputLine` own arrow/home/end
  keys without fighting the root-level focus traversal fallback
- the Unix/VT backend now decodes common shifted cursor-key CSI sequences so
  keyboard selection works interactively, not only in unit tests
- the first validation API uses function pointers rather than closures with
  captured state so the widget layer can stay cloneable and simple while the
  runtime architecture is still settling
- feedback messages carry an optional source widget id, which lets the root
  clear stale feedback only when the same control becomes valid again
- help context is now an explicit concept in the widget layer, because Free
  Vision uses it to switch status-line definitions and derive hints from the
  current focused/top view
- current help-context precedence is now:
  - open popup-menu item, if a popup menu is active
  - active menu-bar item, if the menu bar is active
  - otherwise the focused widget's help context, with container fallback
- feedback is still broader than the status line: the current renderer shows
  it in the status line's hint area, but the same root-level feedback state
  should later be able to drive other app chrome such as menu/status styling
  in a more Free Vision-like way
- the menu model now follows Pascal/FV more closely:
  - popup separators are real rows and are skipped by keyboard traversal
  - disabled items can still be shown but do not execute
  - popup up/down navigation now also skips disabled items; this is based on
    observed behavior in a real FV application on FreeBSD and intentionally
    overrides an earlier source-reading assumption
  - nested submenu popups now close one level at a time on `Escape` and on
    `Left`, leaving ancestor menu levels active
  - free-hover submenu tracking is intentionally kept as a modern deviation
    from FV's more drag-oriented menu tracking, but it has to remain
    geometry-stable: parent-row hover must keep working even while a child
    popup is open, and dead-space motion must not reset selection to some
    default item
  - top-level menus can also be disabled; current menu-bar activation avoids
    landing on a disabled top-level item when using `F10` or left/right
    keyboard traversal
  - explicit menu hotkeys are matched recursively across menu items
  - `~` markers in menu text are now treated as mnemonics for display and
    matching
- FV command ids are now defined as stable constants in the core layer so the
  command surface can be matched directly without widget-local numeric literals
- editor shortcuts now emit commands (at runtime, not clipboard data yet):
  - `Ctrl+X` emits `CM_CUT`
  - `Ctrl+C` emits `CM_COPY`
  - `Ctrl+V` emits `CM_PASTE`
  - `Ctrl+Z` emits `CM_UNDO`
  - `Ctrl+Y` emits `CM_REDO`

Important limitation:

- only the common VT SGR mouse path is implemented so far
- the Unix/VT input path now reads stdin bytes directly and keeps its own
  pending-byte buffer, avoiding Rust stdio buffering conflicts while parsing
  escape sequences
- escape-prefixed keys are now matched by known-sequence prefixes in the same
  general spirit as the Pascal Unix keyboard layer, instead of relying only on
  ad-hoc timing heuristics
- release events are currently normalized conservatively for the existing
  button model rather than preserving every backend-specific detail
- Windows-specific console input remains future work
- dialogs are still an early approximation of Free Vision behavior: they have
  the key semantic split from windows now, but not yet the fuller validation,
  broadcast, and control interaction model from Pascal

## Palette And Theme Findings

Free Vision's palette system is hierarchical and index-based, not style-object
based.

- `TPalette` is literally a Pascal `String` of byte entries in
  `views.pas`
- each widget class returns a short palette mapping string from `GetPalette()`
- `TView.GetColor()` resolves a requested color index by walking up the owner
  chain and remapping through each parent's palette
- this means local widget palettes are mostly palette-index maps into larger
  owner/application palettes, not independent full themes

Built-in application palette modes:

- `app.pas` defines `apColor`, `apBlackWhite`, and `apMonochrome`
- `TProgram.GetPalette()` selects among `CAppColor`, `CAppBlackWhite`, and
  `CAppMonochrome`
- however, `TProgram.InitScreen()` on current FV ports only auto-selects
  `apColor` or `apBlackWhite`
- the source explicitly says monochrome mode cannot really be handled there
  because of current video-unit limitations, so `apMonochrome` still exists
  but is not auto-detected in normal startup

Built-in sub-palettes:

- windows choose among built-in primary/secondary/tertiary window palette families in
  `views.pas`
- dialogs choose among built-in primary/secondary/tertiary dialog palette families in
  `dialogs.pas`
- controls like buttons, labels, input lines, menus, and status lines each
  expose their own short palette maps that resolve through owner/application
  palettes

Important monochrome finding:

- FV's old-school monochrome presentation is not just a palette swap
- some of it is palette-driven (`CAppMonochrome`, per-widget palette maps)
- but some of it is structural rendering behavior:
  - shadows are controlled separately via `sfShadow`, `ShadowSize`, and
    `ShadowAttr`
  - selected/default/shortcut markers use `ShowMarkers` and `SpecialChars`
    from `views.pas`
  - button/default-button appearance uses separate drawing logic in
    `dialogs.pas`, including shadow cells and different edge treatment
  - frame/window controls are drawn from dedicated frame/control glyph logic in
    `views.pas`, not from the palette alone
- conclusion: if Rust wants a faithful monochrome mode, it should be modeled
  as a full visual mode/theme variant with behavioral/rendering switches, not
  merely as a different color palette

Custom palette support in FV:

- application programmers can override `GetPalette()` and can choose built-in
  dialog/window palette variants through palette fields
- there is also a `colorsel.pas` skeleton showing palette editing by numeric
  palette indices
- but `colorsel.pas` is clearly incomplete in current FV; it should not be
  treated as a finished theme-management API

Rust design implication:

- keep color tokens/theme roles separate from concrete terminal styles
- support multiple full theme modes, at least:
  - default color theme
  - monochrome theme
  - future dark theme
- allow custom palettes/themes from application code
- do not model monochrome as "same widgets, different RGB values only"

## Implemented Theme Architecture

The first real Rust theme system now exists in `src/core/theme.rs`.

Important structure:

- `Theme` is the top-level visual definition
- built-in presets currently exist for:
  - `Theme::color()`
  - `Theme::black_white()`
  - `Theme::monochrome()`
  - `Theme::dark()`
- `ThemeMode` is carried explicitly because some theme differences are
  structural, not just stylistic
- the theme is split into role groups:
  - `LabelTheme`
  - `InputLineTheme`
  - `ButtonTheme`
  - `FrameTheme` for `Window`/`Dialog`
  - `MenuBarTheme`
  - `MenuPopupTheme`
  - `StatusLineTheme`
- visual-mode data that is not "just color" lives there too:
  - `FrameGlyphs`
  - `MenuPopupGlyphs`
  - `ButtonChrome`
  - desktop background pattern
  - shadow enablement per frame theme

Important runtime wiring:

- `Root` now owns the current `Theme`
- `Root::set_theme()` reapplies the theme to:
  - existing top-level widgets
  - menu bar
  - status line
  - any currently open popup menus
  - the root background cell
- `Application::set_theme()` forwards to the root
- widgets created later are also themed because:
  - constructors start from `Theme::default()`
  - `Root::push_child()`, `set_menu_bar()`, and `set_status_line()` reapply
    the current root theme on insertion
  - newly created popup menus are themed from the current root theme before
    being shown
- control theming is now owner-contextual rather than purely global:
  - `Theme` carries `desktop_controls`, `window_controls`, and
    `dialog_controls`
  - `Window` propagates the window control family to its child controls
  - `Dialog` propagates the dialog control family to its child controls
  - top-level bare controls still get the desktop control family
- this was added because FV palette resolution is owner-chain based, so a
  button/input/label inside a dialog does not have the same effective palette
  as the same control type in some other container

Important override rule:

- widget styling no longer stores only a raw `Style`
- many visual fields now use a private "themed default plus optional local
  override" helper
- this is important because it lets global theme changes propagate without
  erasing explicit per-widget overrides made via builder methods like
  `with_style(...)`
- this is the current compromise between:
  - centralizing the look-and-feel
  - preserving room for local customization
  - avoiding a giant redraw-signature refactor in one step

Current built-in visual-mode behavior:

- the desktop background is now modeled after Pascal `TBackground`:
  - it uses the patterned fill character `#176`, mapped to Unicode `░`
  - it draws with the theme's background style instead of a plain blank cell
  - menu bar, status line, windows, and dialogs paint over that patterned
    desktop just like they do over Free Vision's background view
  - the default color-theme desktop was corrected to blue-on-light-gray
    rather than the earlier mistaken red/pink-on-gray interpretation

- `Theme::monochrome()` is already more than a palette swap:
  - shadows are disabled for windows/dialogs
  - default buttons use different chrome (`<OK>`)
  - popup menu glyphs switch to simpler ASCII-style characters
- `Theme::dark()` is present as an early built-in alternative palette family
- the theme layer now also owns mnemonic/highlight emphasis through a small
  modifier object (`TextEmphasis`) instead of widgets hardcoding
  `underline + bold` ad hoc
- buttons still render `~...~` mnemonics through the old theme-driven
  emphasis path for now
- labels, menu bar, popup menus, and status line no longer use underline-based
  mnemonic rendering by default in color mode
  - they now use explicit hotkey palette roles/styles instead, which is much
    closer to Pascal `MoveCStr` behavior where `~` swaps between two palette
    entries rather than toggling underline
- important `MoveCStr` detail: `~` does not mean "highlight the next
  character only"; it toggles highlighted mode on and off
- that means `~Q~uit` highlights only `Q`, but `~ESC~ Cancel` highlights the
  full `ESC` span
  - this shift was done because the underline-heavy look made the demo feel
    visibly unlike a real FV program
  - monochrome still needs to be treated as its own visual policy rather than
    assuming the color-mode hotkey presentation applies there unchanged
  - when refining menus, status line, labels, and button mnemonics further,
    do not "port the color result and recolor it"; check or infer the
    monochrome-specific glyph, marker, and emphasis rules separately
- the color theme now maps the most visible FV palette roles directly from the
  Pascal DOS attribute bytes instead of approximating them with bold text:
  - menu bar / popup / status line normal text: `0x70`
  - menu bar / popup / status line hotkey text: `0x74`
  - selected menu/status text: `0x20`
  - selected menu/status hotkey text: `0x24`
  - disabled menu/status text: `0x78`
  - selected disabled menu/status text: `0x28`
  - dialog label normal/light/hotkey text: `0x70` / `0x7F` / `0x7E`
  - dialog input normal/focused/selection: `0x70` / `0x70` / `0x2F`
  - dialog button normal/default/focused: `0x20` / `0x2B` / `0x2F`
- practical consequence:
  - active menu selection is black text on green, with red hotkeys on green
  - normal menu/status bars are black text on light gray, with red hotkeys on
    light gray
  - linked dialog labels use the FV light/yellow-on-gray relationship instead
    of bold/underline approximations
- popup menu shortcut layout now follows the Pascal `TMenuBox` sizing rule:
  - width is computed from `" " + Name + " "` plus `" - " + Param` when a
    visible shortcut/parameter exists, then FV adds 5 more cells of popup
    chrome
  - the shortcut text itself is rendered right-aligned at `Size.X - 3 - Len`
    inside the popup row
  - in practice this means popup shortcut labels share one right edge/column
    even when the left item names have very different lengths
- backend input now decodes UTF-8 text as real `char` key events instead of
  byte-by-byte pseudo-ASCII
  - plain multibyte UTF-8 input and Alt-prefixed UTF-8 input both work at the
    decoder level now
  - this matters for modern terminal use in general, not only for macOS
- important macOS/SSH implication:
  - when a Mac terminal is *not* configured to send Option as Meta, the app
    does not receive a distinct "Option modifier"; it receives the UTF-8 bytes
    for the character produced by the terminal/input method
  - this stays true over SSH: the remote side sees the same UTF-8 character
    bytes, not a magical Alt key event
  - an attempted Option-to-Alt compatibility layer was removed again, because
    it cannot work reliably when some Option combinations emit UTF-8 text,
    others emit nothing at all, and behavior varies by layout/terminal
- concrete observed macOS-layout trace from this project:
  - `Option-F` emitted no bytes at all on the user's current terminal/layout,
    so it cannot be translated in-app
  - `Option-N` is the key that produced the dash-like UTF-8 character on this
    setup
  - any Option-to-Alt compatibility only works for keys that actually emit
    bytes; keys that produce nothing are not recoverable inside the TUI
- the reliable portable fallback remains the standard terminal Meta path:
  `Esc` immediately followed by the mnemonic key, or a terminal configured
  to send Option as Meta
- in the `hello_window` demo specifically:
  - the Cancel button was changed from a dialog cancel-role button to a plain
    button command
  - the status-line `ESC Cancel` shortcut was removed
  - reason: the user wanted `Esc` to stop terminating the demo application
- runtime policy change:
  - bare `Esc` is no longer treated as a global application-exit key in
    `Application`
  - only explicit widget/menu/status handling or other configured commands
    should act on `Esc`
  - the remaining built-in global exit shortcut is plain `q` / `Q`
- backend usability tweak:
  - the `Esc`-prefix timeout for Meta/Alt fallback was widened substantially
    so `Esc` followed by a mnemonic is usable by a human, not only by a
    terminal that emits both bytes almost immediately
  - current values:
    - initial `Esc` follower timeout: `300 ms`
    - continuation timeout: `40 ms`
  - this is an intentional tradeoff now that a lone `Esc` is no longer the
    application's built-in quit key
- status-line layout was tightened to match Pascal more closely:
  - FV writes one separator glyph cell and then leaves exactly one blank cell
    before the hint text
  - so the Rust status line now uses `"│ "` rather than the older `" │ "`
    spacing
  - this affects exact cell positions for hint text and feedback rendering
- status-line items now also render `~...~` mnemonics through the shared text
  drawer instead of writing raw strings
- status-line items now have their own enabled/disabled state:
  - disabled status items render with disabled palette roles
  - disabled status items do not emit commands on click or key activation
  - there is explicit regression coverage for both disabled-key and
    disabled-mouse activation paths
  - disabled items still use the selected-disabled palette while the mouse is
    held on them, matching the Pascal `CSelDisabled` path
  - status-line shortcuts and mouse clicks stay active while a popup menu is
    open and close the popup/menu state afterward
  - the current hello-window example now only advertises `~Q~uit` on the
    status line; the earlier `ESC Cancel` example shortcut was removed
- status-line feedback now only styles the feedback text span itself:
  - the separator glyph itself stays in the normal status-line palette
  - but the blank cell after the separator and the entire remaining feedback
    area use the feedback/error background
  - this preserves a cleaner, stronger error block visually while keeping the
    separator anchored in the normal bar style
- the default status-line hint separator now uses a vertical box-drawing bar
  (`│`) instead of plain ASCII `|`
- the built-in color/dark frame family now uses a more Turbo Vision-like
  split:
  - active dialogs/windows use double-line frame glyphs
  - inactive windows still use the lighter single-line family
  - monochrome stays structurally simpler
- the Rust frame-theme model now explicitly carries three visual states:
  - active
  - inactive
  - dragging
- dragging is not interactive yet, but the code no longer assumes a frame is
  only active/inactive; this was added specifically because Pascal `TFrame`
  changes both colors and glyph family while moving
- the default dialog active frame/title foreground was corrected away from the
  old placeholder black-on-gray look so it now behaves more like the Pascal
  dialog palette family
- dialog-contained controls now also use their own contextual palette family:
  - dialog labels are dark-on-gray
  - dialog input lines use a dialog-specific field palette
  - dialog buttons use dialog-button colors instead of the previous generic
    control defaults
- palette-family selection is now a first-class concept for both windows and
  dialogs, under one neutral `PaletteFamily` enum:
  - `Primary`
  - `Secondary`
  - `Tertiary`
- windows map those families to the old FV-style primary/secondary/tertiary
  window palettes
- dialogs now map them as:
  - `Primary` = normal gray dialog family
  - `Secondary` = warning red dialog family (Rust extension)
  - `Tertiary` = original FV blue dialog family
- `Dialog::with_palette_family(...)` propagates the chosen family through the
  frame, child controls, and owner-context scrollbar theming
- button theming now has a dedicated `default_style`, because in FV the
  default-button look is not just "normal button plus bold"
- button theming now also carries:
  - `shadow_style`
  - `shadows_enabled`
- this matters because FV-style buttons are not bracketed in color mode:
  - color / black-white / dark buttons now draw as a filled raised body with
    an internal right/bottom shadow
  - monochrome buttons keep structural edge markers (`[OK]`, `<OK>`) and
    suppress the raised shadow treatment
- the raised shadow now follows Pascal `TButton.Draw` more closely:
  - the right edge uses DOS `#220`, which maps to Unicode `▄`
  - the lower edge uses DOS `#223`, which maps to Unicode `▀`
  - pressed buttons now keep the normal button palette, but the geometry must
    follow Pascal exactly rather than a naive "draw it lower-right" idea
  - in color modes, the pressed body shifts right within the button footprint:
    the leftmost top cell becomes shadow-colored, the rest of the top row is
    redrawn with the normal button palette, and the lower row becomes plain
    shadow cells
  - this matters because the pressed/released transition must repaint the same
    footprint cleanly; otherwise a stray shadow-colored cell can be left to
    the right of the button after release
  - the currently accepted visual rule for color-mode pressed buttons is:
    preserve the normal palette, keep the top row to the owner background, and
    redraw the visible body on the lower row so the button appears sunk into
    its shadow
  - important detail: the FV-like pressed path does not switch to a separate
    pressed palette; it keeps the normal/default/focused button colors and
    only changes geometry
  - this pressed geometry change happens immediately on `MouseDown`, not only
    after a long hold, so even a normal click shows a short visible press
  - important palette detail: the half-block edge is not drawn as a dark
    background fill
  - instead, the glyph foreground carries the dark edge while the background
    stays the owner surface color, which is why dialog buttons need black on
    gray rather than "dark gray background"
- monochrome press behavior now also follows the shared Pascal draw logic:
  - there is no raised half-block shadow in monochrome mode
  - instead, the pressed state reserves the leftmost cell for the monochrome
    shadow style and shifts the visible button content right while the mouse
    is held down
  - this was implemented from source rather than memory, because neither side
    was certain about the exact old Turbo Vision feel anymore
- this split was added intentionally because the user called out that FV
  monochrome buttons are structurally different, not just recolored

Current intentional limitation:

- the Pascal/FV frame drawing also changes while a window is being dragged;
  the new theme model is ready for more glyph families, but live drag-state
  rendering is not implemented yet because window dragging itself is not in
  place yet
- important Pascal finding from `views.pas`:
  - `TFrame.Draw` has three distinct visual states, not two
  - dragging: `sfDragging <> 0` uses a different frame/title palette and
    `F := 0`, which selects the lighter single-line frame family
  - inactive: `sfActive = 0` also uses `F := 0`, but with a different
    palette entry from dragging
  - active: uses `F := 9`, which selects the heavier/double-line family
  - so "dragging" must eventually be modeled as its own frame visual state,
    not merely as active/inactive plus a color tweak

Current tests now explicitly verify:

- theme changes reach existing menu/status widgets
- monochrome theme changes default-button chrome
- monochrome theme suppresses old shadow styling
- active dialogs render with the new double-line frame family in the default
  color theme
- color dialog buttons render as a raised body with an explicit shadow rather
  than the old placeholder `[]` chrome

## Pascal to Rust Mapping

This is the current mapping plan:

### Core Pascal Units

`fvcommon.pas`

- small utility types and error constants
- most of this should be folded into `core`

`fvconsts.pas`

- commands, help contexts, constants
- likely split between `core` and `widgets`

`drivers.pas`

- split across `core` and `backend`
- keep event model and draw-buffer helpers
- do not keep Pascal platform conditionals

`views.pas`

- main source for runtime design
- maps mostly to `core`, plus some widget impls in `widgets`

`menus.pas`

- maps to `widgets`

`dialogs.pas`

- maps to `widgets`

`app.pas`

- maps to `app`

### Backend/Support Sources

`rtl-console/video.*`

- informs backend rendering and terminal capability handling

`rtl-console/keyboard.*`

- informs backend keyboard normalization only

`rtl-console/mouse.*`

- informs backend mouse normalization only

`rtl-extra/objects.pp`

- do not port wholesale
- only extract useful concepts:
  - `Rect`
  - `Point`
  - maybe simple collections as idiomatic Rust replacements

## First Version Scope

Rust v1 should target a useful but small subset:

1. App shell
2. Window/dialog support
3. Label/static text
4. Button
5. Input line
6. List box
7. Scroll bars
8. Menu bar + popup menus
9. Status line
10. Message boxes

This is enough to prove:

- event loop
- focus traversal
- command dispatch
- clipping and redraw
- modal dialogs
- a usable declarative layer

## Explicit Non-Goals for V1

- Pascal stream persistence
- exact object model compatibility
- exact binary compatibility with Free Vision
- full editor port
- file dialogs and directory browser
- all platform-specific legacy console behavior
- old DOS/OS2/Amiga-specific backend tricks

## Rendering Model Notes

Free Vision draws into a text-mode cell model, not directly to the terminal.
Rust should preserve that design.

Preferred internal model:

- `Cell { grapheme, style }`
- `Surface` or `CellBuffer`
- dirty-region or diff-based flushing

Important behavior to preserve:

- clipping by parent/overlap
- z-order among siblings/windows
- draw order independent from event propagation where needed
- cursor visibility and position as part of frame state

The original code uses palette offsets and color lookup. Rust should convert
that into a clearer style system:

- logical roles
- theme palette
- resolved cell styles at draw time

## Event Model Notes

Free Vision combines:

- key events
- mouse events
- command events
- broadcast/system events

Rust should normalize this into enums rather than packed records.

Suggested shape:

```rust
enum Event {
    Key(KeyEvent),
    Mouse(MouseEvent),
    Command(CommandId),
    Broadcast(Broadcast),
    System(SystemEvent),
}
```

Commands remain important because they are central to FV's architecture and map
well to menus, buttons, shortcuts, and dialog actions.

## Declarative Design Notes

The declarative layer should describe UI, not own low-level terminal logic.

Desired model:

- app state is plain Rust data
- UI description is generated from state
- runtime reconciles tree updates
- events produce commands/actions back into app state

We should preserve FV strengths while modernizing ergonomics:

- modal dialogs are fine
- command IDs are fine
- widgets should have stable identities
- raw pointer linking is not fine
- constructing linked lists of menu items manually is not fine

## Recommended Implementation Order

1. Create workspace and core crates
2. Implement geometry, style, cell buffer, event enums
3. Define backend traits
4. Implement ANSI backend
5. Implement widget runtime and focus traversal
6. Implement shell widgets: frame, window, dialog, desktop
7. Implement controls: label, button, input line, list box, scrollbars
8. Implement menus and status line
9. Add simple declarative builder layer
10. Recreate a minimal test/demo app

## Current Working Assumptions

- We are designing a new Rust library inspired by FV, not making a strict
  source-compatible clone.
- Portability matters, but we can begin with a modern ANSI terminal backend
  instead of reproducing every legacy console backend immediately.
- The declarative API is a primary goal, not an afterthought.
- Backward-compatible Pascal stream/resource support is intentionally deferred.

Additional defaults agreed after the initial analysis:

- one single public crate
- internal modules instead of early crate splitting
- backend abstraction remains internal for now
- built-in ANSI/VT backend is the first backend target
- UTF-8 text is supported from the start
- synchronous runtime first

## Code Commenting Style

Maintainability for human developers is a first-class requirement. This codebase
is not meant to become "AI-write-only".

Working rule for comments:

- add comments and doc comments where they explain purpose, constraints,
  architectural role, or non-obvious intent
- do not add comments that merely restate the code

Good comment examples:

- why a type exists in the architecture
- why a boundary is internal rather than public
- why a value uses one coordinate model or storage strategy
- what future responsibility a placeholder module is intended to grow into

Bad comment examples:

- paraphrasing syntax line by line
- comments like "increment x" above `x += 1`

Short version:

- comment what this is used for
- comment why it is designed this way
- avoid commenting obvious mechanics

## Current Scaffold Status

The repository now contains an initial single-crate scaffold:

```text
git.fvision_rust/
  Cargo.toml
  PORT_CONTEXT.md
  src/
    lib.rs
    app/
      mod.rs
    backend/
      mod.rs
    core/
      cell.rs
      event.rs
      geometry.rs
      mod.rs
      style.rs
    declarative/
      mod.rs
    widgets/
      mod.rs
  examples/
    .gitkeep
```

What exists already:

- `Cargo.toml` with crate name `fvision`
- internal `backend` module with a placeholder ANSI backend seam
- public `core`, `app`, `widgets`, and `declarative` modules
- foundational core types:
  - `Point`, `Size`, `Rect`
  - `Color`, `Style`
  - `CommandId`
  - `Event`, `KeyEvent`, `MouseEvent`
  - `Cell`, `Surface`
- minimal placeholder high-level types:
  - `Application`
  - `Label`
  - `Button`
  - `Window`
  - declarative `Node`

The scaffold has now moved one step beyond placeholders:

- `widgets` contains a first retained tree:
  - `WidgetId`
  - `WidgetNode`
  - `Root`
  - recursive `Window` / `Label` drawing
- `widgets` now also contains a first focus and event-routing layer:
  - `Button` is the first focusable widget
  - `Root` tracks the focused widget id
  - `Tab` / `BackTab` move focus in tree order
  - arrow keys now also move focus for interactive testing
  - `Home` / `End` jump to first/last focusable widget
  - `Enter` on a focused button emits a `CommandId`
- `app` and `backend` now contain the first real terminal presentation path:
  - `Application` owns a `Root`
  - `Application::render_once()` renders the retained tree once
  - internal `AnsiBackend` flushes a `Surface` to stdout with ANSI/VT escapes
  - `Application::run()` provides a tiny blocking interactive loop
  - current exit keys are `Esc`, `q`, and `Q`
- `core::Surface` now supports:
  - clipped cell writes
  - simple text writes
  - row iteration for backend flushing
- coordinate translation is exercised explicitly:
  - widget bounds are local to parents
  - window children are positioned relative to the inner content area
- there are unit tests for:
  - drawing a window with a child label
  - clipping child text to window/root bounds
  - focus traversal
  - button command emission
  - focused rendering state
  - ANSI backend output basics
  - basic single-byte input decoding
  - application exit conditions
  - shadow drawing outside window bounds
  - common escape-sequence decoding

This scaffold is intentionally small. It establishes naming, module boundaries,
and core data types without prematurely freezing the runtime design.

Important temporary compromise:

- frame rendering has now moved past ASCII placeholders and uses Unicode
  box-drawing characters
- the frame model is now closer to Turbo Vision semantics:
  - title centered in the top border
  - controls embedded in the border
  - active/inactive frame styling
  - resize marker in the lower border
- this is still not a final reproduction of Pascal Free Vision rendering
- further refinement should continue by comparing against `views.pas`,
  especially `TFrame.Draw` and related frame character logic

Important backend caveat:

- the current ANSI backend is a first Unix/VT-style proving backend
- it is not assumed to be the final renderer for every platform
- Pascal Free Vision clearly separates platform-specific video backends, and the
  Rust port should preserve that flexibility
- Windows may eventually need a different backend strategy than Unix terminals,
  even if modern VT-capable consoles allow some overlap
- the current interactive raw-mode path uses `stty` as a pragmatic
  dependency-free prototype on unix-like systems
- that is good enough for trying out the runtime, but should likely be
  replaced later with a more direct platform-native terminal control path
- current escape-sequence decoding now handles several common ANSI keys:
  - arrows
  - `Home` / `End`
  - `PageUp` / `PageDown`
  - `Insert` / `Delete`
  - `Shift-Tab`
- this is still only a first slice of terminal input handling, not a complete
  keyboard compatibility layer

Important shadow note:

- Free Vision shadows are not part of the window interior; they alter cells
  outside the active window bounds
- the Rust port now preserves that architectural idea
- current shadow rendering is still simple, but the rendering model is prepared
  for later refinement instead of assuming shadows can be bolted on as an
  afterthought

## Next Suggested Step

Build on the current single-crate scaffold by defining the first real runtime
layer:

- `Rect`
- `Point`
- `Cell`
- `Style`
- `Event`
- `CommandId`
- internal backend integration
- first widget/runtime boundary

Concretely, the next implementation step should be:

1. improve input decoding beyond single-byte keys
2. add richer event routing beyond focused key delivery
3. keep refining frame/border rendering against the Pascal source
4. decide when to split Unix and Windows backend implementations internally

## Recent Decisions

- popup menus now draw shadows with the same geometry as dialogs/windows:
  - 2 cells to the right
  - 1 cell down
- this is an intentional divergence from the quirky historical FV popup-shadow
  feel the user disliked
- popup shadows are theme-driven through `Theme.menu_popup.shadow_style` and
  `Theme.menu_popup.shadows_enabled`, so monochrome and future custom themes
  can still change the behavior without touching widget code
- window/dialog/popup shadows now follow FV's compositor model more closely:
  - preserve the underlying character
  - replace only the cell style with the shadow attribute
  - use the FV-equivalent shadow style (`$08`: dark gray on black) instead of
    drawing solid blank cells with a dark background
- dialog close gadgets now follow the FV split-color model more closely:
  - brackets use the frame color
  - the inner square uses a separate frame-icon color
  - in the default dialog theme this makes the square green on the gray frame
- clicking the dialog close gadget now follows the dialog-cancel path instead
  of being a dead visual ornament:
  - mouse-down shows the pressed gadget state
  - mouse-up on the gadget emits the modal cancel result directly (`11`,
    matching FV `cmCancel`), instead of depending on a cancel-role button
- dialog movement now follows the FV frame rules more closely:
  - mouse move starts from the top frame row, not from arbitrary border cells
  - modal-style keyboard move starts with `Ctrl+F5`
  - during move mode the frame switches to the single-line dragging glyphs
  - the default dialog dragging palette is now source-derived from the full FV
    palette chain and resolves to `0x7A` (green on light gray)
  - keyboard move supports arrow keys, `Ctrl+Left/Right`, `Home`, `End`,
    `PgUp`, `PgDn`, `Enter` to commit, and `Esc` to restore the original
    bounds
- visual fidelity rule: do not use “looks plausible” approximations for FV
  appearance; derive visuals from Pascal source and observed FV behavior
- important drag-state bug fixed: after startup terminal resize/recentering,
  dialogs must update their cached `desktop_bounds` too
  - otherwise the first drag move clamps against stale pre-resize bounds
  - the visible symptom was the dialog snapping upward by roughly its own
    height on the first move
- dialog movement policy now differs intentionally from ordinary windows:
  - dialogs are clamped fully inside the desktop while moving
  - mouse drag and `Ctrl+F5` keyboard move both stop at all 4 desktop edges
  - reason: unlike normal resizable windows, dialogs should never become
    partly unreachable by slipping outside the visible desktop
  - ordinary windows still keep the older "at least part of the frame remains
    reachable" clamp on resize/move for now

That will turn the current analysis into a concrete, reviewable code structure.

- the hello-window example is currently switched to a normal `Window` rather than a `Dialog` so visual/behavioral work can focus on ordinary windows for a while

- added a passive `StaticText` widget modeled after FV `TStaticText` so ordinary windows can host explanatory text without borrowing dialog-style label/input controls
- the hello-window example now shows a normal `Window` with `StaticText`; the earlier dialog setup is kept as a commented block for later return
- normal-window palette/frame alignment was tightened against Pascal `views.pas`:
  - the default window theme now follows the blue-window palette chain rather
    than earlier guessed colors
  - active frame/title: `0x1F` (white on blue)
  - active icon highlight and dragging frame/title/icon: `0x1A` (green on blue)
  - inactive frame/title/icon and client area: `0x17` (light gray on blue)
  - the client area is blue now, not the earlier incorrect red/black fill
- `StaticText` no longer borrows label colors; it has its own context-driven
  style hook
  - in a blue window, plain static text now follows the FV static-text
    palette slot (`0x1E`, yellow on blue)
- important normal-window behavior fix:
  - a top-level window with only passive content still counts as focusable/
    selectable in its own right
  - otherwise it would render permanently inactive because there was no
    focused child control to make the frame active
- normal-window frame gadgets now follow FV visibility more closely:
  - inactive windows do not show close/zoom/grow gadgets
  - active or dragging windows do show them
- normal-window movement and resize now use intentionally different clamps:
  - live mouse dragging of ordinary windows is fully bounded to the desktop,
    just like dialogs, so a user cannot drag a window partly off-screen and
    make its frame ungrabbable
  - terminal-resize recovery for ordinary windows still uses the older
    permissive clamp that keeps at least part of the frame reachable after
    the desktop shrinks
- normal-window frame gadgets now behave more like Pascal `TFrame`/`TWindow`:
  - the left `[■]` gadget emits the internal close command and removes the
    owning non-modal window from the root
  - the right zoom gadget emits the internal zoom command and toggles between
    the saved bounds and the full desktop bounds
  - when zoomed, the icon switches from the FV large-arrow glyph to the FV
    restore glyph (`↕` in the current Unicode approximation)
  - unlike dialogs, these close/zoom commands are handled internally by the
    window/root runtime instead of being returned as app-level modal results
  - important palette distinction:
    - ordinary window gadgets are also split-color in the active state
    - the brackets use the active frame color
    - the inner close/zoom/restore symbol uses the highlighted green gadget
      color (`0x1A` in the current default blue-window theme)
    - this comes from Pascal `MoveCStr('[~...~]', CFrame)`, where the `~...~`
      span uses the high component of the resolved frame color word
- `TWindow` now carries more of the actual Pascal built-ins instead of leaving
  them for `TEditWindow`:
  - window numbers are now a base-window feature via `Window::with_number(...)`
  - the frame number is rendered only for `1..=9`, matching Pascal
    `wnNoNumber = 0` and the single-digit `TFrame.Draw` behavior
  - the digit uses the frame palette, not the title palette
  - with a zoom gadget present, the digit sits at the Pascal top-row slot just
    left of the right-side gadget
- ordinary windows now support the real bottom-right grow interaction instead
  of only drawing a decorative marker:
  - mouse-down in the last two cells of the bottom frame row starts a grow drag
  - while growing, the window enters the dragging frame state
  - the top-left corner stays anchored and the size changes toward the
    bottom-right, like Pascal `dmDragGrow`
  - grow clamping uses the FV minimum window size (`16x6`) and the current
    desktop extents
- `Ctrl+F5` on a normal window now enters the Pascal-style combined
  `cmResize` size/move mode:
  - plain arrows move the window
  - `Shift+Arrow` grows/shrinks it
  - `Ctrl+Left/Right` still use the larger step size
  - `Home`, `End`, `PgUp`, `PgDn` reposition the window
  - `Enter` commits, `Esc` restores the original bounds
  - this mirrors the Pascal `DragView` behavior where move and grow share one
    interaction and `Shift` selects the grow path
- the hello-window example now shows this more clearly:
  - the example normal window has built-in number `1`
  - the older dialog demo remains commented out for later return
- terminal input fix:
  - modified `F1..F4` keys on VT terminals can arrive as CSI sequences like
    `ESC [ 1 ; 5 Q` rather than the `~`-terminated family used by `F5..F12`
  - the backend now decodes `CSI 1;<mod>P/Q/R/S` as modified `F1..F4`
  - this was needed for real terminals such as Alacritty on macOS, where
    `Ctrl+F2` did not work until `CSI 1;5Q` support was added
- normal-window grow marker fidelity fix:
  - FV does not use a decorative triangle in the lower-right corner
  - Pascal `TFrame.Draw` overlays the last two cells of the active bottom
    frame row with `~#196#217~`, i.e. CP437 `0xC4 0xD9`
  - that corresponds to a green highlighted single-line `─┘` overlay
  - the marker replaces the double-line bottom-right corner while active
  - Rust now follows that exact 2-cell model instead of drawing a 1-cell
    triangle
- first `TWindow.StandardScrollBar` pass is in:
  - Rust now has `ScrollBarOrientation` and `StandardScrollBarOptions`
  - `Window::with_standard_scrollbar(...)` creates FV-style frame-edge
    standard scrollbars instead of treating them as ordinary client-area
    children
  - placement follows Pascal `TWindow.StandardScrollBar(...)` exactly:
    - horizontal: `left + 2 .. right - 2` on the bottom frame row
    - vertical: rightmost frame column, from `top + 1 .. bottom - 1`
  - the standard scrollbar state currently supports:
    - value/min/max/page-step/arrow-step params
    - drawing
    - mouse arrow/page/indicator interaction
    - optional keyboard handling (`sbHandleKeyboard`-style)
  - the default color-theme scrollbar visuals currently follow the window
    palette chain:
    - palette entries resolve to `0x31` in the default blue-window theme
    - arrows and thumb are drawn with VT-friendly glyph approximations
      (`◄ ► ▲ ▼`, `▒`, `■`, `▓`)
- architectural note:
  - standard scrollbars are window-owned frame widgets, not ordinary
    content-area child controls
  - this is important because they must intercept frame-edge mouse hits before
    title dragging / grow / close / zoom logic does
- first `TScroller`-style pass is now in:
  - Rust now has a `Scroller` widget with explicit FV-style `Delta`/`Limit`
    state instead of treating the standard scrollbars as self-sufficient
    content scrollers
  - this first implementation uses scrollable text as the concrete payload,
    but the important architectural split matches Pascal:
    - the frame-edge scrollbar owns current scrollbar value and interaction
    - the scroller owns the visible origin and total content extent
  - `Scroller` is selectable/focusable like Pascal `TScroller`
  - it can bind explicitly to the window's standard horizontal and/or vertical
    scrollbars via:
    - `with_horizontal_standard_scrollbar()`
    - `with_vertical_standard_scrollbar()`
    - `with_standard_scrollbars()`
  - when such a bound scroller is present, the window now keeps the two sides
    synchronized in the FV direction:
    - scrollbar changes update the scroller's `Delta`
    - the scroller recomputes scrollbar params from its own `Limit` and size
    - page-step is derived from the scroller viewport (`Size - 1`), following
      Pascal `TScroller.SetLimit(...)`
    - when the window itself is resized or zoomed, the bound scroller's
      viewport size is recomputed from the current client area before the
      scrollbar params are refreshed, so the usable scroller area and the
      scrollbar ranges/page-steps stay in sync
  - the current window integration intentionally binds only the first
    scrollbar-bound `Scroller` child, which matches the common FV case of one
    primary scrolling view inside a window and leaves room to generalize later
  - the root mouse dispatcher now routes wheel events to the hovered widget,
    because a scroller must be able to react to wheel motion without pointer
    capture
  - the hello-window example now uses a real bound `Scroller` instead of
    passive `StaticText`, so the frame scrollbars visibly move window content
    rather than only moving a thumb
- first `TEditWindow`-style pass is now in:
  - Rust now has an `EditWindow` widget that is structurally separate from the
    base `Window`, matching Pascal's "specialized window subclass" shape
  - the first version composes:
    - ordinary window frame/chrome/move/zoom/resize behavior
    - frame-edge standard scrollbars
    - a bottom-row indicator in the Pascal `TIndicator` position
    - an internal editor surface that owns cursor, buffer text, and
      scroll-state
  - important architectural detail:
    - the editor surface is not stored in `window.children`
    - because of that, `EditWindow` has to promote editor focus to window
      focus during drawing so the frame and indicator stay visually active
  - the indicator currently follows the Pascal structural behavior:
    - bottom frame row
    - width 14
    - `I` / `M` / `W` flags on the left
    - `line:column` text aligned from the colon
    - active frame glyph/color in normal mode, dragging glyph/color while
      moving the window
  - the internal editor surface currently supports:
    - arrow/home/end/page navigation
    - click-to-place cursor
    - terminal text cursor integration
    - character insertion
    - `Enter`, `Backspace`, `Delete`, and `Tab`
    - scrollbar synchronization via editor-owned cursor/delta/limit state
    - shift-extended cursor movement selection
    - mouse drag selection
    - selected-text highlighting in the editor viewport
    - selection-aware replacement and deletion, so typed text / backspace /
      delete operate on the selected block first
  - editor colors now use a dedicated theme role instead of reusing
    `InputLine` colors:
    - this matters because Pascal `TEditor.FormatLine(...)` swaps the selected
      range to the high byte of `GetColor($0201)`, so selection is a full
      attribute swap, not a subtle overlay
    - in the default blue-window theme that resolves to:
      - normal editor text: `0x1E`
      - selected editor text: `0x71`
    - so the Rust editor now uses a strong background-based selection
      (`blue on light gray`) that is much closer to FV and less likely to get
      lost once richer editor text styling appears later
  - current limitation:
    - this is still the first editor pass, not full Pascal `TEditor`
    - no undo, clipboard/block commands, search, or full FV editor command set
      yet
  - the hello-window example now uses `EditWindow` rather than a plain window
    with `Scroller`, so the current demo exercises the editor-specific path

## Command Editing Progress

- command dispatch is now fully wired for edit windows:
  - `Ctrl+X`, `Ctrl+C`, `Ctrl+V`, `Ctrl+Z`, and `Ctrl+Y` are emitted as command
    IDs from `Editor` and applied immediately by `EditWindow`/`Editor`.
  - those commands no longer bubble back out of the root command handler for the
    focused editor.
- the root/runtime now also owns a shared internal clipboard plus command
  routing back into the focused widget:
  - menu items, status-line items, or explicit `Event::Command(...)` input can
    now target the active editor instead of only escaping upward as app-level
    commands
  - this is the first real FV-style "command surface" path in the Rust port
  - shared clipboard behavior is now verified across multiple `EditWindow`
    instances
  - important behavior note:
    - popup/menu command activation must close the transient menu chrome even
      when the command is consumed internally by the focused widget
- terminal decoding now also normalizes raw ASCII control bytes to
  `control`-modified letter keys:
  - example: terminal byte `0x18` becomes `Ctrl+X` instead of a literal
    control character
  - this matters because real terminals often do not send printable `'x'`
    plus a control modifier for these shortcuts
- `Editor` now has internal command execution for:
  - `CM_CUT` (selection to clipboard + delete),
  - `CM_COPY` (selection to clipboard),
  - `CM_PASTE` (clipboard insertion),
  - `CM_UNDO` / `CM_REDO` using local snapshots.
- undo/redo now also cover the editor's ordinary mutating keys:
  - typed characters,
  - `Backspace`,
  - `Delete`,
  - `Enter`,
  - `Tab`.
- command availability is now runtime-aware instead of purely static:
  - status-line items and popup menu items can stay declared in the UI while
    rendering disabled when the focused control cannot currently service the
    command
  - the first pass is wired for editor commands:
    - `Cut` / `Copy` require a selection
    - `Paste` requires clipboard content
    - `Undo` / `Redo` require local history state
  - popup keyboard/mouse navigation skips runtime-disabled command items just
    like statically disabled ones
  - pressing `Enter` on a runtime-disabled popup command leaves the popup open
    and does not mutate the editor
  - status-line command hits are still allowed to land on disabled items so the
    pressed-disabled visual state can be shown consistently
- public editor-family progress:
  - the internal editor core is now exposed as public `Editor`
  - `Memo` currently exists as a public alias to `Editor`
  - the retained widget tree now has a first-class `WidgetNode::Editor`
    variant, so standalone editors can live directly in ordinary dialogs or
    windows instead of only through `EditWindow`
  - `Indicator` is now a public editor-family helper that carries cursor /
    modified / auto-indent / word-wrap state for the bottom strip used by
    `EditWindow`
  - `FileEditor` now exists as a public file-backed editor component with:
    - `from_path(...)` loading,
    - `save()` / `save_as(...)`,
    - tracked normalized file name,
    - and a first-class `WidgetNode::FileEditor` variant
  - `EditWindow` still owns the integrated window + indicator shell on top of
    the editor core, and now exposes `indicator()`
- visual fidelity note for menu/status chrome:
  - Pascal `menus.pas` uses the same six-slot palette family for `TMenuBar`,
    `TMenuBox`, and `TStatusLine`
  - the key mappings are:
    - normal: `GetColor($0301)`
    - disabled: `GetColor($0202)`
    - selected: `GetColor($0604)`
    - selected-disabled: `GetColor($0505)`
  - the Rust theme now documents this explicitly and has regression tests that
    verify runtime-disabled command items still render with the same FV
    disabled colors and without stray hotkey emphasis
- demo/example note:
  - `examples/hello_window.rs` is currently a two-window chrome-inspection
    demo rather than an editor demo
  - that is intentional for the current fidelity pass so active vs inactive
    window frames can be compared directly by eye
  - it also now contains a fake nested `File -> Samples -> Cascade -> More`
    menu chain so popup and cascading submenu geometry can be compared against
    a real FV application without switching examples
  - the current variant is back on `Theme::default()` and shows a dialog
    together with the two windows, so it can be used as the main color-palette
    inspection setup before more dialog controls are added
  - the dialog in that demo is intentionally oversized now:
    - about 1.5x the old width and 2x the old height
    - the extra space is reserved so new controls can be added without
      immediately having to redesign the demo layout again
  - the monochrome-specific findings remain relevant, but monochrome is no
    longer the active demo configuration
  - important monochrome correction:
    - FV monochrome keeps the normal window/dialog/menu box-drawing glyphs
    - only shadows, attributes, hotkey emphasis, and some button chrome change
    - the Rust monochrome theme now follows that behavior again
- current limitation:
  - edit history is still one checkpoint per editing keystroke
  - later we may want coalescing for longer typed runs, but correctness comes
    first
- driver architecture note:
  - the earlier "internal backend only for now" direction is no longer the
    right long-term fit
  - Rust v1 should treat input and output as replaceable drivers so client
    applications can run FV-style UIs on non-terminal targets too
  - concrete motivating example:
    - input is not necessarily a keyboard/mouse
    - output is not necessarily an ANSI terminal
    - an embedded target might map three hardware buttons into navigation and
      activation events, and render the retained `Surface` onto a small LCD
  - architectural consequence:
    - keep the widget/runtime event model independent from ANSI details
    - expose a real driver seam rather than a `pub(crate)` backend
    - prefer separate input/output driver traits over one monolithic terminal
      backend trait
  - the ANSI terminal implementation should become the default built-in driver
    pair, not the only runtime path
  - implemented shape in the Rust crate:
    - the crate now publicly exposes `InputDriver` and `OutputDriver`
    - built-in ANSI defaults are `AnsiInputDriver` and `AnsiOutputDriver`
    - `Application` now has:
      - `render_with_output(...)`
      - `run_with_drivers(...)`
      - `run_until_command_with_drivers(...)`
    - `run()` / `run_until_command()` are now convenience wrappers that create
      the ANSI driver pair and delegate to the generic driver-based loop
  - important detail:
    - the public driver API is split by responsibility instead of exposing one
      monolithic terminal backend trait
    - this keeps embedded or graphical hosts free to swap input and output
      independently
  - Unix ANSI driver improvement:
    - raw mode no longer shells out to `stty`
    - `RawModeGuard` now uses direct `tcgetattr` / `tcsetattr` handling via
      `libc`
    - this removes the last shell-driven part of the Unix terminal setup path
      and makes the built-in ANSI drivers a better base for further cleanup
    - Unix ANSI drivers now also validate their TTY assumptions explicitly:
      - input enter requires `stdin` to be a terminal
      - output enter requires `stdout` to be a terminal
      - terminal-size probing skips non-tty stdio fds instead of trying all of
        them blindly
    - input waiting/read code now handles poll/read edge cases more explicitly:
      - `POLLHUP`, `POLLERR`, and `POLLNVAL` map to clearer errors
      - transient `EAGAIN` / `EWOULDBLOCK` during byte reads are retried
    - session cleanup now happens at the application-loop level rather than as
      a generic output-driver exit side effect:
      - `OutputDriver` has a `finish_session()` hook
      - `Application::run*` calls it after the interactive session ends
      - the ANSI Unix output driver uses that hook to clear/reset the terminal
      - `render_once()` deliberately does not trigger session cleanup, so it
        does not erase its own output immediately
  - additional driver surface now exposed:
    - `MemoryInputDriver`
    - `MemoryOutputDriver`
    - these act as the reusable fake/in-memory driver pair for tests, demos,
      and alternate host experimentation
  - Windows skeleton added:
    - `WindowsInputDriver`
    - `WindowsOutputDriver`
    - `WindowsNativeConsoleDriver`
    - these currently return `Unsupported` for native Console API I/O and exist
      only to establish the public API shape before real Windows-host testing
  - non-terminal example:
    - `examples/memory_driver.rs` now demonstrates the public fake driver pair
    - it runs an application through `MemoryInputDriver` /
      `MemoryOutputDriver`, edits an input line through queued events, and
      prints the captured retained surface as plain text
  - Unix driver structure cleanup:
    - Unix terminal/session machinery now lives in `src/backend/unix.rs`
    - `src/backend/mod.rs` keeps the public driver API plus shared ANSI escape
      decoding and retained-surface rendering logic
    - this split is intentional so future Windows work can add its own host
      module without mixing platform-specific console code into the shared
      decoder/renderer path
    - the split is now finished, not partial:
      - Unix-only ANSI input/output runtime behavior lives in `src/backend/unix.rs`
      - `src/backend/mod.rs` no longer carries the Unix read loop or Unix
        session-lifecycle trait impls
      - non-Unix `AnsiInputDriver` / `AnsiOutputDriver` behavior in `mod.rs`
        is limited to explicit unsupported stubs until a real Windows path
        exists
  - driver onboarding polish:
    - crate-level docs in `src/lib.rs` now explain the public driver model in
      human terms and point users at the custom-driver integration path
    - `examples/custom_driver.rs` now shows the smallest useful custom host:
      one scripted input driver plus one snapshot output driver driving a real
      application loop without ANSI I/O
  - ANSI decoder polish:
    - ANSI input now enables focus reporting on Unix terminals and decodes
      `CSI I` / `CSI O` into `FocusGained` / `FocusLost`
    - SGR mouse-button release decoding now preserves the actual released
      button instead of always reporting `Left`
  - first cluster-family control landed:
    - `src/widgets/mod.rs` now has shared `TCluster`-style state/layout logic
      for multi-column item groups (`ClusterState`)
    - `RadioButtons` is the first concrete control built on top of that shared
      cluster machinery
    - keyboard navigation already skips disabled items like FV, and mnemonic
      selection works on the focused control
    - the retained tree, focus routing, hit testing, and help-context plumbing
      all know about `RadioButtons`
  - control palette expansion:
    - `src/core/theme.rs` now includes a dedicated `ClusterTheme` inside each
      `ControlThemeSet`
    - color, black/white, monochrome, and dark presets all assign cluster
      palette roles explicitly instead of hardcoding colors inside the widget
  - demo update:
    - `examples/hello_window.rs` now shows a first radio-button group inside
      the palette-inspection dialog so visual comparison can happen in the main
      interactive demo
  - dialog control palette correction:
    - rechecked FV palette resolution in `dialogs.pas` against the actual
      palette chain, instead of relying on approximate hand-picked colors
    - important resolved color-mode dialog values:
      - `TInputLine`: normal/focused `$1F`, selection `$2F`
      - `TCluster` / `TRadioButtons`: normal `$30`, selected `$3F`,
        hotkey `$3E`, disabled `$38`
    - black/white and monochrome dialog input/cluster colors were corrected in
      `src/core/theme.rs` as well, and there are now dedicated theme tests to
      lock those mappings down
  - explicit startup focus support:
    - `Root` now exposes `set_focus(WidgetId)` so demos and client
      applications can choose a specific startup control instead of relying on
      top-level insertion order
    - `examples/hello_window.rs` uses this to focus the dialog `InputLine`
      explicitly, so its cursor is visible immediately even though the screen
      also contains plain top-level windows for visual inspection
  - input-line focus behavior now follows FV more closely:
    - when an `InputLine` gains focus, it selects the whole current contents
    - the selection highlight is only painted while the field is focused
    - the terminal cursor is still positioned, but the visible FV-style focus
      cue is now the full-field selection rather than relying on terminal
      cursor appearance
  - input-line geometry correction:
    - `TInputLine` now reserves the first cell as FV-style padding / arrow
      space, so text starts one column later instead of at the left border
    - cursor placement, mouse hit mapping, and the related tests were all
      shifted to that same padded coordinate system
  - ANSI cursor handling:
    - dropped the software-painted input-line cursor idea; the surface now only
      renders FV field/selection state and leaves the actual cursor to the
      terminal
    - the Unix ANSI output session now requests a real steady block cursor via
      DECSCUSR (`CSI 2 SP q`) and restores the terminal default on exit
  - focus traversal correction:
    - removed the old root-level arrow/Home/End focus fallback that was added
      early as a temporary approximation
    - arrow keys now stay local to the focused widget again, so an
      `InputLine` no longer loses focus to the next control when `Down` is
      pressed and top-level windows/dialogs do not switch on cursor keys
    - top-level view switching is now handled explicitly with `F6` /
      `Shift+F6`, using the next/previous top-level child and then focusing
      that view's first focusable target
    - manually re-tested in the demo after the fix: cursor keys now stay local
      to the active control/view and the old cross-window jumps are gone
  - checkbox control:
    - added a first `CheckBoxes` widget as the second concrete member of the
      cluster family, reusing the same FV-style grid layout, palette family,
      navigation, and hit testing as `RadioButtons`
    - state currently follows FV's `TCheckBoxes` shape by using a `u32`
      bitmask, which keeps later data exchange and command-surface work
      straightforward
    - supported behavior so far: arrow navigation, space toggle, mnemonic
      toggle, mouse click toggle, disabled-item skipping, theme propagation,
      and demo integration
    - `examples/hello_window.rs` now shows both radio buttons and check boxes
      in the palette-inspection dialog so both cluster variants can be
      compared visually in one run
    - after adding the check boxes, the demo dialog was increased to `48x18`
      and the buttons were moved down so there is still room for the next
      control additions
  - multi-state checkbox control:
    - added a first `MultiCheckBoxes` widget as the next cluster-family member
      after plain `CheckBoxes`
    - it keeps FV's packed-state idea: one `u32` stores all item states, with
      a configurable `bits_per_item` width and a marker table string used for
      rendering each state inside the `[ ]` box
    - interaction currently mirrors the other cluster controls: arrows move the
      local selection, hotkeys and space cycle the selected item, mouse click
      cycles the pressed item, and disabled items are skipped
    - `examples/hello_window.rs` now includes a `MultiCheckBoxes` sample under
      the plain checkbox group, the dialog height is now `48x21`, the default
      example bounds are `80x22`, and the buttons were moved further down to
      keep room for future controls
  - list-box control:
    - added a first `ListBox` widget as the Rust-side equivalent of FV's
      `TListBox`, intentionally kept as a concrete one-column chooser for now
      rather than prematurely exposing a separate `TListViewer` abstraction
    - current behavior mirrors the Pascal `TListViewer` rules that matter most
      for ordinary dialogs:
      - one focused item also acts as the selected item
      - `Up`/`Down`, `PageUp`/`PageDown`, `Home`/`End`, and `Ctrl+PageUp` /
        `Ctrl+PageDown` move the local focus without involving root-level
        focus traversal
      - `TopItem` is adjusted FV-style so paging and scrolling keep the
        focused row visible
      - mouse click focuses the clicked row, drag-over updates the focus, and
        mouse wheel scrolls by one row in the dialog demo
  - palette work was added to `src/core/theme.rs` with explicit dialog
    values rechecked from FV's palette chain:
      - color dialog list viewer: normal `$30`, focused `$2F`,
        selected `$3E`, divider `$31`
      - black/white and monochrome dialog list viewer:
        normal `$07`, focused `$70`, selected `$0F`, divider `$07`
  - `examples/hello_window.rs` now uses a larger `80x24` app area and a
    `52x22` palette-inspection dialog so the new list box can be shown
    alongside the input line and cluster-family controls without crowding
  - attached list-box scrollbar:
    - `ListBox` can now opt into an FV-style neighboring vertical scrollbar
      via `with_vertical_scrollbar()`
    - this bar is intentionally outside the item rectangle but is treated as
      part of the same control for hit testing and mouse routing, so clicking
      the scrollbar keeps focus local to the list box and updates the
      selection/top-item state through the same list-view logic
    - the demo list box now uses that attached scrollbar and enough items to
      exercise it visually
  - list-box divider opt-out:
    - FV-style `ListBox` still defaults to drawing the right-edge divider
      column, matching `TListViewer.Draw`
    - for application layouts where that divider looks odd, Rust-side client
      code can now call `without_divider()` to suppress the line while keeping
      the rest of the list-view behavior unchanged
    - the demo currently uses `without_divider()` because the single standalone
      list looks cleaner that way
  - first-pass history support:
    - added a public `History` widget that links to an `InputLine` and emits
      `CM_FILE_HISTORY` when clicked or when `Down` is used on the linked
      input line
    - the history trigger now uses its own dedicated control palette instead
      of borrowing `TInputLine` colors
      - color dialog palette follows FV's `THistory.Draw` / `GetColor($0102)`
        split:
        - arrow cell: black on green (`$20`)
        - side cells: gray on green (`$27`)
      - black/white and monochrome dialog variants currently map to:
        - arrow cell: black on white (`$70`)
        - side cells: white on black (`$07`)
    - the root-managed history popup now follows FV's `THistoryWindow`
      geometry more closely
      - it is sized from the linked input field, not from the tiny history
        trigger button
      - current Rust mapping is `width = input width + 2`, `height = 8`,
        positioned one cell up and one cell left from the linked input and
        clamped to the root content area
    - the popup list now uses a dedicated history-window visual mapping instead
      of the generic dialog list-box palette
      - frame/client area use the dialog input-line normal color
      - focused/selected row uses the dialog input-line selection color
      - this matches FV's `CHistoryWindow` / `CHistoryViewer` relationship much
        better than the earlier generic dialog list styling
    - the root-managed popup now also draws a clickable close box in the top
      frame row, matching `THistoryWindow`'s `wfClose` intent more closely
    - `examples/hello_window.rs` now seeds the linked input with a long default
      value so opening history always gives one over-wide entry to inspect
      against the eventual horizontal-scroll behavior
    - `ListBox` now supports an optional horizontal scrollbar and horizontal
      text offset
      - the history popup enables that bar only when at least one entry is too
        wide for the visible text area
      - when active, the popup reserves one extra interior row for the bar so
        it appears inside the history window instead of overlapping the frame
      - the history popup explicitly suppresses the standalone list-view
        divider line, because FV's history viewer should visually match editor
        style rather than showing the generic right-edge list divider
      - when that divider is suppressed, the list text now keeps a blank cell
        on both left and right, so long entries do not butt directly against
        the scrollbar edge
      - popup mouse interaction no longer forwards focus changes from the
        internal list widget back into the root, which avoids the earlier
        weird cross-window activation when clicking the history scrollbars
    - `Root` now owns an in-memory history store keyed by history id, with
      FV-style insertion behavior for now: empty strings are ignored,
      duplicates are removed, and the newest entry moves to the front
    - opening history records the current input text first, then opens a
      root-managed transient history chooser positioned relative to the linked
      input line
    - choosing an entry with `Enter` writes it back into the linked input line,
      selects the whole restored text, and returns focus to that input line
    - the history family now has real public `HistoryViewer` and
      `HistoryWindow` types
      - `HistoryViewer` remains a thin wrapper over `ListBox`, which keeps the
        FV model visible in the public API without duplicating the already
        tested list mechanics
      - `HistoryWindow` owns the frame, close box, and embedded
        `HistoryViewer`
      - the root still owns the transient modal-like instance for now, so the
        runtime behavior remains the same while the public model is now much
        closer to FV's `THistoryViewer` / `THistoryWindow`
      - the popup now also understands the semantic `CM_OK` / `CM_CANCEL`
        accept/cancel path
      - because the current normalized mouse event model still has no explicit
        double-click flag, the history popup emulates FV's double-click accept
        as "second click on the same row accepts"
        - this keeps single click as selection only
        - it keeps the behavior local to the history chooser instead of adding
          ad-hoc mouse timing logic to the whole runtime
      - command dispatch now also has an explicit FV-style `CM_RECORD_HISTORY`
        seam
        - button command results carry a `record_history` marker so dialog
          acceptance/cancel still records linked history inputs before the
          actual command bubbles out
        - `Dialog::finalize_dialog_result` now preserves that marker instead
          of accidentally dropping it while rebuilding the command result
        - `Root` can also handle `CM_RECORD_HISTORY` directly, which keeps the
          history family aligned with Pascal `TButton.Press` /
          `THistory.HandleEvent`
    - `Root` now exposes a small public `add_history_entry(history_id, text)`
      helper so examples and client code can seed known history values without
      reaching into private runtime internals
    - `examples/hello_window.rs` now preloads several history entries for
      history id `1`, which makes selection behavior easy to inspect manually
    - built-in theme colors are now resolved through a fixed VGA RGB table in
      `src/core/theme.rs` instead of terminal-owned indexed colors
      - this keeps the FV color palette stable even when terminal emulators
        remap ANSI colors badly
      - the ANSI renderer already supported RGB output, so this was a theme
        mapping change rather than a renderer rewrite
      - a few intentionally generic `Color::Default` roles still remain for
        some desktop/default and shadow-disabled cases, but the authored FV
        window/dialog/menu/status colors are no longer tied to the terminal's
        palette
    - `InputLine` validation is no longer only a bare function-pointer hook
      - the public validator family now includes:
        - `InputValidator::Custom`
        - `InputValidator::Filter` (`FilterValidator`)
        - `InputValidator::Range` (`RangeValidator`)
        - `InputValidator::StringLookup` (`StringLookupValidator`)
      - `with_validator(fn)` still works for compatibility
      - `with_input_validator(...)` is the new path for built-in validator
        objects
      - filter/range validators can reject invalid intermediate typed input,
        while lookup validators only enforce final-value validity
    - `examples/hello_window.rs` now includes three validator-backed dialog
      inputs for manual inspection:
      - `Age` with a range validator (`18..99`)
      - `Code` with an uppercase hexadecimal filter validator
      - `Preset` with a case-insensitive string-lookup validator
    - `InputValidator` now also has a full FV-style `Picture` variant
      (`PictureValidator`)
      - supported grammar now matches the real `TPXPictureValidator` surface:
        - `#` digit
        - `?` letter
        - `&` uppercase letter
        - `!` uppercase any character
        - `@` any character
        - literal characters and `;` escapes
        - alternatives separated by `,`
        - optional groups `[...]`
        - required groups `{...}`
        - FV-style `*` repetition over the following segment, including
          numeric counts such as `*3#`
      - autofill mode can insert literal separators while typing, and the
        input line remaps its cursor through validator-produced text so
        typing continues in the correct place after those inserted literals
      - regression coverage now includes:
        - autofill plus uppercase transformation
        - invalid masked input rejection
        - incomplete masked values failing final validation
        - optional groups
        - required groups
        - alternatives
        - exact repetition
        - unbounded repetition
        - escaped special literals
    - `examples/hello_window.rs` now also includes a masked `Date` field using
      `PictureValidator::new("##/##/####", true)` so picture-validator
      behavior can be inspected manually
    - for manual comparison against real FV, `examples/hello_window.rs` now
      uses the lower dialog area as a small picture-validator playground
      instead of the earlier mixed validator showcase
      - current fields exercise:
        - classic date autofill
        - escaped literal `#`
        - alternatives with `YES,NO`
        - exact repetition with `*3#`
        - optional group behavior with `A[BC]`
    - `InputLine` now also supports a simple boolean password mode via
      `.with_password(true)`
      - this is a Rust extension, not a known dedicated FV control
      - it only changes rendering (`*` masking), not the stored text,
        cursor logic, or validator behavior
      - `examples/hello_window.rs` includes a password field in the dialog so
        the masked rendering can be inspected manually
    - added a Rust-extension `DropDown` control because FV has no stock
      dropdown widget
      - the public API now consistently uses `DropDown`; the earlier
        `ComboBox` naming was removed to avoid mixed terminology
      - visually it is a read-only closed field, not an editable `InputLine`
      - in dialogs it is intentionally styled as an all-blue field with a
        spacer plus a scrollbar-tip style down-arrow segment
      - clicking the control or pressing `Down` while it has focus opens the
        same chooser window used by `THistory`
      - unlike history, the programmer supplies a fixed item list and the
        ordering never changes
      - the root still stores the popup in `history_popup` for now, but an
        accompanying `history_popup_target` tracks whether the chooser is
        currently serving a history input or a dropdown
      - the original explicit divider line produced an optical illusion where
        the arrow looked shifted right, because the divider glyph itself is
        centered in its cell
        - the fix was to turn that divider cell into plain spacing
        - the arrow cell now borrows the scrollbar-tip color treatment
          instead, which visually reads much more like a compact dropdown end
          cap
      - `examples/hello_window.rs` now includes a `Preset` dropdown so popup
        geometry and chrome can be compared manually next to the classic FV
        controls
    - added a Rust-extension `ProgressBar` control because FV does not appear
      to ship a stock progress indicator
      - it is intentionally non-interactive and non-focusable
      - its public state is just `min`, `max`, `position` (`u32`) plus a
        boolean flag for a centered percentage label
      - current dialog palette choice is blue for the unfinished portion and
        green for the completed portion, with a white centered label when the
        label flag is enabled
      - `examples/hello_window.rs` now includes a sample progress bar so the
        color split and percentage rendering can be inspected manually
      - the demo dialog was later simplified into a small progress-bar test
        bed: one numeric `InputLine`, one `ProgressBar`, and OK/Cancel buttons
        - pressing `OK` applies the typed `0..100` value to the bar
    - after checking `packages/fv/src/statuses.pas`, FV does in fact already
      ship a real gauge/status family
      - relevant Pascal types are `TGauge`, `TPercentGauge`, `TBarGauge`,
        `TArrowGauge`, and `TSpinnerGauge`
      - the earlier Rust `ProgressBar` therefore overlaps most closely with
        FV's `TBarGauge`, even though it still remains a useful dialog-friendly
        Rust extension
    - Rust now has first-pass concrete ports of the FV gauge family:
      `Gauge`, `PercentGauge`, `BarGauge`, `ArrowGauge`, and `SpinnerGauge`
      - they are passive, non-focusable status views for now
      - `Root` now exposes `set_gauge_current(widget_id, current)` so examples
        and applications can drive them cleanly without reaching into the
        retained tree internals
      - `examples/hello_window.rs` now compares the FV gauge family directly
        against the existing Rust `ProgressBar` in one dialog
        - one `0..100` input drives all gauges from the `OK` button
        - the spinner uses a simple derived phase from the same numeric input
      - current scope is the concrete gauge widgets only; the broader FV
        status/dialog wrappers such as `TStatusDlg` are still future work
    - added a first-pass wrapper layer around the gauge family:
      `StatusText`, `StatusDialog`, and `StatusMessageDialog`
      - `StatusText` is an updateable passive status view, meant to be driven
        by application code through `Root::set_status_text(widget_id, text)`
      - `StatusDialog` and `StatusMessageDialog` are currently builder-style
        wrappers over the regular Rust `Dialog`, not separate retained-tree
        primitives
        - this keeps the implementation simple and maintainable while still
          exposing the familiar FV concepts and standard status buttons
      - FV status command constants are now present in `core/event.rs`:
        `CM_STATUS_UPDATE`, `CM_STATUS_DONE`, `CM_STATUS_PAUSE`,
        `CM_STATUS_RESUME`
      - status dialog button flags are now exposed too:
        `SD_CANCEL_BUTTON`, `SD_PAUSE_BUTTON`, `SD_RESUME_BUTTON`,
        `SD_ALL_BUTTONS`
      - the current Rust model deliberately lets the application loop handle
        pause/resume policy instead of recreating FV's old `evStatus` payload
        broadcasts immediately
        - the updated `examples/hello_window.rs` now demonstrates this by
          using a `StatusDialog` with pause/resume buttons, a live
          `StatusText`, and the gauge family driven from one numeric input
    - `TClockView` now has a first Rust port as `ClockView`
      - it is a passive, non-focusable status gadget that renders the current
        local time in `HH:MM:SS`
      - on Unix it uses `libc::time` + `localtime_r`; non-Unix builds fall
        back to a simple UTC-like time-of-day calculation so the type still
        compiles before platform-specific clock work is expanded
      - current behavior is intentionally simple: it refreshes whenever the
        application redraws, not yet through a dedicated timer/idle tick path
      - `AppStatusText` and `ClockView` are now both publicly exported
      - `examples/hello_window.rs` shows a desktop clock near the upper-right
        corner so the status-family gadgets can be inspected without a
        separate example
      - the runtime now supports periodic redraw deadlines through
        `InputDriver::read_event_timeout(Duration)`
        - the current application loop only uses that path when the retained
          tree actually contains a live clock source
        - redraw timing snaps to the next second boundary so the clock can
          tick without synthetic events or a dedicated helper thread
        - built-in ANSI input and the memory driver implement timed waits;
          the default trait implementation still blocks, so custom hosts can
          adopt timed redraws incrementally
    - `MenuBar` now supports an optional built-in clock via
      `with_show_clock(true)`
      - default remains off
      - the clock is drawn flush-right in ordinary menu-bar colors with one
        trailing blank cell at the far right
      - the demo now uses the built-in menu-bar clock instead of a separate
        desktop `ClockView`
    - standard dialog helpers now include `MessageBox` and `InputBox`
      - both are builder-style wrappers over the ordinary `Dialog` widget,
        similar in spirit to `StatusDialog`
      - `MessageBox` mirrors FV's default titles and classic `MF_*` flags
        (`MF_WARNING`, `MF_ERROR`, `MF_INFORMATION`, `MF_CONFIRMATION`,
        `MF_OK_BUTTON`, `MF_OK_CANCEL`, `MF_YES_NO_CANCEL`, etc.)
        - default size is `40x9`
        - standard buttons are created as regular command-emitting `Button`
          widgets with the expected `CM_OK`, `CM_CANCEL`, `CM_YES`, `CM_NO`
        - FV fidelity note: helper message boxes use normal button chrome for
          `Yes` / `OK`; they are centered using the Pascal `X := -2` row-width
          formula rather than treating `OK` as a default-styled button
        - FV fidelity note: helper message text now wraps inside `StaticText`
          instead of depending on explicit newlines, and the visible button row
          sits at Rust client-space `height - 4` so the full button body and
          shadow remain visible in the framed dialog
      - `InputBox` mirrors FV's quick prompt dialog with a linked `Label`,
        one `InputLine`, and standard `OK` / `Cancel` buttons
        - default size is `60x8`
        - helper exposes `input_id()` so callers can read the typed value back
          through `Root::input_line_text_value(...)`
        - FV fidelity note: the linked label does not use the extra marker cell
          in this helper, and the `OK` / `Cancel` row sits at `Size.Y - 4` so
          button shadows remain visible like Pascal `InputBoxRect`
      - modal execution support now exists at the application layer:
        - `Root` can confine focus and hit testing to one active modal child
        - `Application::execute_modal[_with_drivers]` runs such a child until
          it returns a command
        - `Application::message_box[_with_drivers]` and
          `Application::input_box[_with_drivers]` now provide Pascal-style
          synchronous helper flows on top of that
        - `examples/hello_window.rs` now exposes both helpers through the
          `File -> Message Box` / `File -> Input Box` demo commands and
          reflects their result in the status text
      - current remaining limitation:
        - this is still an application-owned modal API, not a global singleton
          helper layer like original Pascal `MessageBox(...)`
    - standard dialog helpers now also include a first-pass `FileDialog`
      - implemented as a dedicated composite widget rather than a plain
        `Dialog` wrapper because it owns coordinated state:
        `InputLine`, linked `Label`, `History` button, `ListBox`, info pane,
        and the standard file-dialog button column
      - public surface includes:
        - `FileDialog`
        - `FileInfoPane` as a real standalone passive widget for FV-style
          path/summary display
        - `FileDialog::{file_name_id,file_history_id,file_list_id,info_pane_id}`
          for reaching the composed helper pieces from application code
        - `FD_OK_BUTTON`
        - `FD_OPEN_BUTTON`
        - `FD_REPLACE_BUTTON`
        - `FD_CLEAR_BUTTON`
        - `FD_HELP_BUTTON`
        - `FD_NO_LOAD_DIR`
        - `Application::file_dialog[_with_drivers](...)`
        - `Application::save_as[_with_drivers](initial_path, history_id)`
      - current behavior:
        - reads the real filesystem
        - keeps a current directory plus wildcard mask
        - shows `..`, directories first, then matching files
        - `Enter` on a directory descends into it
        - wildcard input such as `src/*.rs` reloads the listing
        - modal completion returns the resolved selected path via
          `Root::file_dialog_selected_path_value(...)`
        - `save_as` now mirrors FV's dedicated helper flow:
          - dialog title `Save As`
          - input label `S~a~ve as...`
          - `OK` button variant instead of `Open`
          - helper help context equivalent to `hcSaveAs`
          - if the chosen path already exists, the helper follows up with the
            standard replace-confirmation message box before returning success
          - return shape is Rust-native `(bool, String)` but the boolean maps
            directly to FV's `SaveAs(...)` success result
      - demo coverage:
        - `examples/hello_window.rs` exposes it through
          `File -> File Dialog` and a matching status-line command
        - result is written back into the status text for quick inspection
      - recent FV-fidelity adjustments:
        - the control block now starts one row earlier than the first Rust
          draft
        - the file-name strip is now one cell wider and one cell further left
          than the previous draft
          - later FV comparison tightened it back by one cell, so the current
            width is `29` with the history trigger back at `x = 30`
        - the file list sits further left and the side-button column now starts
          one cell earlier, leaving a tighter Pascal-like spacer between list
          and buttons
        - `Enter` from the file-name field now behaves like pressing the
          dialog's default file action:
          wildcard or directory input reloads and hands focus to the file list,
          while a concrete file path still proceeds to the dialog command
        - opening a directory from the file list now keeps focus in the file
          list, so repeated cursor navigation continues there instead of
          bouncing back into the file-name field
        - mouse double-click on a file-list row now activates it through the
          same path as `Enter`
          - directories descend into the directory and keep list focus
          - files complete the dialog selection
        - the bottom info pane now follows FV's dedicated `CInfoPane` palette
          slot instead of generic dialog text styling
          - in color mode that means cyan on blue (`$13`), not the generic
            dialog list colors
          - the pane origin is now back at the Pascal coordinate, while the
            visible path itself still starts one cell in from the left like
            `TFileInfoPane.Draw`
    - known first-pass limitations:
        - no dedicated Help button behavior yet even though the public flag is
          reserved
        - no horizontal file list scrolling yet beyond what generic `ListBox`
          already provides
        - fidelity against FV layout and info-pane details still needs a real
          side-by-side comparison once manual testing starts
    - button hotkeys no longer rely only on bold/underline emphasis
      - FV buttons use a real shortcut color path, so the Rust button theme
        now keeps a dedicated hotkey style and only borrows the current
        button-state background
      - this especially fixed the default-button mnemonic color in dialogs,
        which looked wrong when it was rendered as emphasized default text
      - current color-mode rule:
        button mnemonics use explicit VGA yellow foreground on both normal and
        default buttons, with the active button background preserved underneath

- `StdDlg` directory-dialog family:
    - first-pass `DirListBox`, `ChDirDialog`, `EditChDirDialog`, and
      `Application::select_dir[_with_drivers]` are now in
    - structure intentionally mirrors the existing `FileDialog` path:
      modal execution happens through `Root::begin_modal` / `end_modal`, and
      `Root` exposes `ch_dir_dialog_selected_directory_value(...)` so the
      helper can recover the final directory string after the dialog closes
    - `ChDirDialog` behavior currently follows FV in the important places:
      - title is `Change Directory`
      - controls are:
        input line + history button
        directory tree list with vertical scrollbar
        `OK`, `Chdir`, and `Revert` buttons
      - `Enter` on the directory tree performs the same action as `Chdir`
      - `Enter` in the directory input resolves the typed path, reloads the
        tree to that directory when valid, and moves focus into the tree view
      - mouse double-click on a tree row also performs `Chdir`
      - `Revert` reloads from the real process current directory
      - the input field keeps a real terminal cursor and the tree keeps focus
        after a successful in-dialog directory change
      - the default button swaps between `OK` and `Chdir` depending on whether
        the tree currently has focus, matching the Pascal `SetState` behavior
    - `select_dir` intentionally restores the caller's previous current
      directory after the modal helper finishes, like Pascal `SelectDir`
      - on successful validation it temporarily `chdir`s into the chosen path
        to mirror FV's final validation behavior, captures the resulting
        absolute directory, then restores the previous working directory
      - invalid final input currently shows a standard `MessageBox("Invalid directory.")`
        and reopens the chooser with the attempted directory preserved
        instead of validating inline inside the still-open dialog
    - known first-pass limitation:
      the rendered directory tree uses a modern UTF-8 tree/prefix treatment
      rather than a byte-for-byte copy of FV's original `PathDir` /
      `FirstDir` / `MiddleDir` / `LastDir` glyph sequence; behavior is in
      place, but the exact tree glyphs may still need a later fidelity pass

2026-04-15: file/save dialog return-path contract tightened
    - `FileDialog::selected_path()` now returns a normalized full path, not
      just the visible file-name field resolved naively against the current
      dialog directory
      - existing files are canonicalized
      - non-existing save targets normalize their parent directory and then
        append the final file name, so helpers like `save_as("demo.txt")`
        return a full path as well
    - app-level regressions now cover:
      - `FileDialog` list navigation followed by `OK` returning a full path
      - `SaveAs` with a relative file name returning a full resolved path
    - macOS note:
      canonical paths may come back as `/private/var/...` rather than the
      user-facing `/var/...` temp alias; tests were updated to expect the
      stronger normalized contract

2026-04-15: first tab container pass landed
    - Added public `Tab` / `TabPage` as a real composite widget family rather
      than a painted demo stub
    - Current behavior:
      - active page hosts ordinary child widgets in the retained tree
      - page switching works by mouse click on the header
      - `Alt+<shortcut>` switches pages using the tab title mnemonic
      - `Ctrl+PgUp` / `Ctrl+PgDn` switch to the previous / next enabled page
      - disabled tabs render and are skipped by keyboard switching
    - Tabs recurse into the active page for:
      history/drop-down lookup, input-line bounds/text, status/gauge updates,
      help contexts, command routing, feedback lookup, and text cursor lookup
    - `examples/hello_window.rs` now contains a concrete tab demo inside the
      main dialog so the control can be inspected interactively
    - Tabs are now routing containers rather than focus holders:
      - `Ctrl+PgUp` / `Ctrl+PgDn` and tab mnemonics work when focus is inside
        one of the active page's children
      - the tab header itself is not part of focus traversal
      - the active tab label stays in its active colors regardless of focus
    - Visual tuning:
      - `Tab` now supports two header rendering variants:
        - `TabRenderMode::Wide` is the default and uses one blank cell of
          padding on both sides of each caption plus a one-column gap between
          neighboring tabs
        - `TabRenderMode::Compact` removes the extra caption padding and also
          removes the inter-tab gap so more tabs fit into tight horizontal
          space
      - the first tab starts flush with the tab frame's left edge instead of
        being inset by one column
    - Focus fallback tuning:
      - `TabPage::with_default_focus(...)` now only honors targets that are
        actually focusable, not merely present on the page
      - switching to a passive tab page should keep focus within the same
        top-level dialog/window on the next event instead of jumping to an
        unrelated top-level view
      - when the active page has no focusable children at all, `Tab` now acts
        as a temporary focus anchor so `Ctrl+PgUp` / `Ctrl+PgDn` and tab
        mnemonics still work on passive pages
    - Known limitation for later fidelity work:
      the current header/frame drawing is a first visual pass and not yet a
      byte-for-byte copy of FV `tabs.pas`

2026-04-16: first outline/tree viewer pass landed
    - Added public `TreeView` / `TreeViewNode` as a concrete FV-style tree view
      built on the existing retained widget model
    - Current behavior:
      - visible nodes are flattened recursively from a tree of `TreeViewNode`
      - keyboard support includes:
        - `Up` / `Down` for row navigation
        - `Left` / `Right` for previous / next visible row
        - `PgUp` / `PgDn`, `Ctrl+PgUp` / `Ctrl+PgDn`, `Home` / `End`
        - `+` to expand current node
        - `-` to collapse current node
        - `*` to expand the full subtree from the current node
      - mouse support includes:
        - row focus by click
        - expand/collapse by clicking the graph area
        - vertical wheel scrolling
      - optional attached vertical and horizontal scrollbars are supported
    - `examples/hello_window.rs` now includes a dedicated `Tree` tab page so
      the outline can be inspected interactively alongside the other tab pages
    - Current known limitations for later fidelity work:
      - this is a concrete tree widget, not yet a Pascal-shaped abstract
        `TOutlineViewer` callback model
      - graph glyphs are a practical UTF-8 first pass and may still need a
        closer FV-specific visual pass later
    - FV behavior note:
      keyboard open/close is intentionally on `+`, `-`, and `*`; arrow keys
      only move the focused row
    - Palette note:
      outline colors do not come from `TListViewer`; they resolve through
      `COutlineViewer = CScroller + #8 + #8`, so the dialog tree uses the
      scroller-derived gray/white slots rather than the dialog list-viewer
      cyan/green set

2026-04-16: tree-key behavior aligned across outline and change-dir tree
    - Added `Right` / `Left` behavior for tree-like controls:
      - `TreeView`: `Right` expands current node, `Left` collapses it
      - `DirListBox` inside `ChDirDialog`: `Right` / `+` enters the selected
        child directory, `Left` / `-` collapses back toward the parent
    - `+` / `-` behavior is now available on both tree surfaces
    - `DirListBox` still keeps its directory-browser API, but it now renders
      and routes through `TreeView` internally instead of a separate `ListBox`
      tree implementation
    - `TreeViewNode` now also supports a logical-children hint so directory
      rows in `DirListBox` can render as directory-like expandable nodes even
      when the wrapper has not materialized a full subtree under them yet

2026-04-17: hello_window repurposed into editor-family manual test bed
    - `examples/hello_window.rs` now focuses on the editor family instead of
      the earlier gauge/tree comparison layout
    - the example now includes:
      - a top-level `EditWindow` for testing the integrated indicator strip
      - a hosted `FileEditor` in a plain `Window`
      - a standalone `Editor` inside the compact-tab dialog
    - the demo writes a temporary sample file, loads it into the hosted
      `FileEditor`, exposes `CM_SAVE` on `F2`, and adds an `Inspect Saved Text`
      helper command so manual save behavior can be checked without leaving the
      app

2026-04-18: editor palette chain clarified against FV
    - FV really distinguishes `TEditor` and `TMemo` visually:
      - `TEditor` resolves via `CEditor = #6#7`
      - `TMemo` resolves via `CMemo = #26#27`
    - These entries are owner-relative palette references, not direct app
      palette indices, so the real resolved color-mode styles are:
      - window-hosted editor family (`TEditor`) via `CBlueWindow`:
        `$1E` normal and `$71` selection
      - dialog-hosted memo family (`TMemo`) via `CGrayDialog`:
        `$30` normal and `$2F` selection
    - The Rust theme now follows that split in the built-in color, black/white,
      and monochrome presets instead of treating all editors as one palette
      family
    - The earlier direct-index reading was wrong and was corrected after manual
      comparison against the editor windows in `hello_window`

2026-04-18: EditWindow bottom strip aligned more closely with FV
    - `EditWindow` no longer relies on the generic `Window` frame-edge
      scrollbar layout
    - it now owns its own editor chrome like FV does:
      - persistent indicator strip on the bottom row
      - horizontal scrollbar starting to the right of the indicator
      - vertical scrollbar on the right edge
    - the indicator is no longer shown only for the active window; it stays
      visible for inactive editor windows too
    - the `hello_window` right-hand file-backed editor demo now uses
      `EditWindow::from_path(...)` so the plain scratch editor and the
      file-backed editor are compared through the same shell/widget family
    - the embedded editor body now reserves the bottom indicator row and the
      right scrollbar column instead of painting into the full inner window
      area; this prevents editor text/background cells from leaking into the
      bottom strip and keeps both inactive and active edit windows on the same
      geometry

2026-04-18: inline editor demo height corrected inside the tab page
    - the standalone `Editor` shown inside the dialog tab in `hello_window`
      was accidentally taller than the tab body area
    - that made the visible clip and the editor's own scroll-height math
      disagree, which looked like the last document line was unreachable
    - the demo editor height was reduced to fit the actual tab body, and the
      scrolling behavior now lines up with what the widget thinks is visible

2026-04-18: standalone Editor/FileEditor gained optional embedded scrollbars
    - `Editor` now supports `.with_horizontal_scrollbar()` and
      `.with_vertical_scrollbar()` independently
    - both options default to off
    - these are embedded control-local scrollbars, not the `EditWindow`
      bottom-strip shell
    - `FileEditor` forwards the same two builder methods to the wrapped
      `Editor`
    - `hello_window` now enables both scrollbars on the standalone editor tab
      so the inline-editor path can be inspected manually

2026-04-19: modal-dialog flash traced to driver/session churn, not cell diffing
    - the ANSI renderer itself already keeps the previous `Surface` and only
      repaints changed cells
    - the visible "screen goes dark" flash came from tearing down and
      recreating terminal driver sessions around every `run_until_command()`
      turn and nested helper dialog
    - `AnsiInputSession` / `AnsiOutputSession` now keep a nesting count so
      nested modal helpers using the same drivers do not fully restore/clear
      the terminal on intermediate returns
    - `Application` now has `run_command_loop_with_drivers(...)` for one
      persistent command loop with caller-owned drivers
    - `hello_window` was switched to that persistent loop and now uses the
      `*_with_drivers` helper variants inside the command handler

2026-04-19: terminal cleanup restored for the outermost ANSI session
    - a later regression left the terminal uncleared on app exit even though
      `finish_session()` was still being called
    - the bug was in the Unix output-session nesting logic: the outermost
      `finish_session()` runs before `output.exit()`, so the live session has
      nesting `1`, not `0`
    - `AnsiOutputSession::finish_session()` now clears on the outermost live
      session (`nesting == 1`) and still skips nested modal helper sessions

2026-04-19: `ModalInputLine` added as a real helper-family control
    - added public `ModalInputLine` as a thin wrapper over `InputLine`
    - behavior follows FV `TModalInputLine`:
      - `Enter` returns `CM_OK` only when the current value validates
      - `Up` / `Down` return `CM_CANCEL`
      - mouse events outside the field cancel the modal edit
      - focus does not select-all; it preserves the cursor and clears the
        selection so the field behaves like FV's inline list-field editor
    - the widget tree now treats `ModalInputLine` as a first-class control for
      focus, text extraction/update, help contexts, and cursor placement

2026-04-19: `EditListBox` added as the first public editable-list helper
    - added public `EditListBox` as a concrete one-column Rust equivalent for
      FV `TEditListBox`
    - it reuses `ListBox` for scrolling/focus and overlays a `ModalInputLine`
      for the transient field edit instead of inventing a second list model
    - current behavior:
      - `Alt+E` opens the inline editor on the focused item
      - `CM_EDIT` also opens the editor when routed as a command
      - `Enter` commits the edited string back into the focused row
      - `Up` / `Down` cancel the edit without applying changes
      - optional validators are supported through
        `.with_validator(...)` / `.with_input_validator(...)`
    - this first pass is intentionally one-column only; FV's older
      `CurrentField` / `FieldWidth` / `StartColumn` multi-field seam is still
      deferred rather than being guessed at prematurely
    - `hello_window` now includes an `EditListBox` playground on the `Notes`
      tab for manual comparison of the inline edit flow

2026-04-19: browse helpers added as public thin wrappers
    - added public `BrowseInputLine` and `BrowseButton`
    - `BrowseInputLine` is intentionally lightweight, like Pascal:
      ordinary `InputLine` behavior plus a stored `history_id`
    - `BrowseButton` is intentionally lightweight too:
      it wraps a normal command button and exposes `linked_to()`
    - important behavior preserved:
      - browse inputs now participate in `CM_RECORD_HISTORY` even without a
        separate `History` widget beside them
      - browse buttons still benefit from the normal button-side
        `with_record_history()` path before their command bubbles out
    - intentional current limitation versus Pascal:
      - Rust still has no generic command payload equivalent to FV's
        `InfoPtr`, so `BrowseButton` cannot yet attach the linked input id to
        the emitted command event itself; the linkage exists as widget API,
        not command payload

2026-04-19: command-helper dialog wrappers added
    - added public `CommandRadioButtons`, `CommandCheckBoxes`, and
      `CommandIcon`
    - these are intentionally thin wrappers over the already-correct base
      controls:
      - `CommandRadioButtons` wraps `RadioButtons`
      - `CommandCheckBoxes` wraps `CheckBoxes`
      - `CommandIcon` wraps `StaticText`
    - current behavior:
      - the command cluster helpers emit their configured per-item
        `CommandId` only when the value actually changes
      - `CommandIcon` emits its command on mouse-down inside its bounds,
        matching the Pascal helper's immediate click behavior
    - because Rust command events still carry no generic payload pointer like
      FV `InfoPtr`, callers read the resulting state back from `Root`
    - `Root` now exposes:
      - `radio_buttons_selected_value(widget_id)`
      - `check_boxes_checked_mask_value(widget_id)`
    - `hello_window` `File` tab is now the manual helper test page for:
      - `BrowseInputLine` / `BrowseButton`
      - `CommandRadioButtons`
      - `CommandCheckBoxes`
      - `CommandIcon`

2026-04-19: `InputLong` added as the FV-style numeric field helper
    - added public `InputLong` as a specialized signed-32-bit numeric wrapper
      over `InputLine`, modeled after Pascal `TInputLong`
    - current supported behavior:
      - configurable lower and upper limits
      - optional hex input with `$` prefix
      - optional `blank = 0` behavior
      - optional hex display formatting for seeded values
      - `Tab` / `BackTab` are vetoed while the current value is outside the
        configured range, matching the Pascal field-level validation flow
      - numeric filtering is field-specific rather than a generic validator:
        digits always work, `-` only at the start when negatives are allowed,
        `A..F` only after a `$` is present, and unsupported characters are
        ignored
    - this is intentionally implemented as one more input-like wrapper in the
      retained tree, not as a separate validator bolted onto plain `InputLine`
    - `hello_window` now includes two `InputLong` playground fields on the
      `File` tab:
      - decimal range field with `blank = 0`
      - hex-enabled field seeded from a displayed hex value

2026-04-19: `ColoredText` added as the FV-style explicit-attribute text view
    - added public `ColoredText` as a passive text control modeled after
      Pascal `TColoredText`
    - behavior copied from `colortxt.pas`:
      - stores one explicit DOS color attribute byte
      - in color mode, renders with that exact DOS attribute translated
        through the VGA palette
      - in black/white and monochrome modes, falls back to the ordinary
        static-text style instead of forcing the explicit attribute
      - supports the FV centered-line marker `#3` at the start of a wrapped
        paragraph
    - implementation note:
      - `ColoredText` is intentionally a sibling of `StaticText`, not a
        separate parser layer inside `StaticText`
      - it is fully wired through `WidgetNode` as a passive non-focusable
        control just like `StaticText`
    - Rust extension added on top:
      - `ColoredText` now supports both classic FV/DOS attributes and direct
        explicit styles/colors
      - DOS-attribute mode keeps the FV behavior:
        exact VGA color mapping in color mode, fallback to static text in
        monochrome/BW
      - explicit-style / explicit-RGB mode always uses the provided colors,
        which fits naturally with the Rust port's truecolor renderer
    - `hello_window` now includes a small manual `ColoredText` sample on the
      `File` tab showing both DOS-attribute rows and one explicit RGB row

2026-04-19: timed-dialog family added
    - added public `TimedDialog` and `TimedDialogText`, modeled after
      `TTimedDialog` and `TTimedDialogText`
    - added public `TimedMessageBox` as the practical builder-style helper on
      top of `TimedDialog`
    - behavior copied from `timeddlg.pas`:
      - countdown text shows remaining whole seconds
      - timed dialogs auto-cancel with `CM_CANCEL` when the countdown reaches
        zero
      - timed message boxes place the countdown row above the button row like
        FV
    - runtime design choice:
      - no extra timer thread was added
      - timed dialogs reuse the same periodic timed-wait redraw path that the
        built-in clock uses
      - the app loop now checks for already-expired timed dialogs before
        blocking, so zero-second / expired countdowns cancel immediately
    - later visual refinement:
      - the countdown no longer consumes its own content row
      - it now replaces the close-gadget icon text while keeping the `[` `]`
        frame chrome, widening to `[12]` etc. when needed
      - a dedicated dialog frame palette slot now drives that countdown text,
        using red-on-gray in color mode so it stands out more clearly than the
        normal dialog icon color
    - public `Application` helper added:
      - `timed_message_box[_with_drivers]`
    - `hello_window` manual test hook added:
      - `File -> Samples -> Timed Msg Box`
      - matching status-line shortcut `Alt+M`
      - demo timeout currently set to `15` seconds for easier manual testing

2026-04-19: `ParamText` added as the FV-style formatted static text helper
    - added public `ParamText` as a passive sibling of `StaticText`
    - behavior is intentionally close to FV `TParamText`:
      - stores a format string plus a parameter list
      - renders formatted text dynamically at draw time
      - follows the ordinary owner-provided static-text palette
    - current supported format directives:
      - `%d` / `%i`
      - `%u`
      - `%x` / `%X`
      - `%s`
      - `%c`
      - `%%`
    - Rust surface:
      - `ParamTextArg` enum for typed parameters
      - `ParamText::with_params(...)`
      - `ParamText::set_params(...)`
      - `ParamText::formatted_text()`
      - `Root::set_param_text_args(widget_id, ...)`
    - implementation note:
      - this is a dynamic text sibling of `StaticText`, not a generic
        formatting layer inside every passive text view
      - wrapping behavior intentionally matches `StaticText`
    - `hello_window` `File` tab now includes a small visible `ParamText`
      sample under the `ColoredText` rows

2026-04-19: `ScrollArea` added as a generic scrollable child-control container
    - added public `ScrollArea` as a retained-tree container that hosts
      ordinary child widgets in content coordinates and scrolls the whole
      content area rather than only text
    - current behavior:
      - no explicit frame of its own
      - fills its viewport with the current control-context static-text style,
        which makes it read as "transparent" inside dialogs because it picks
        up the normal dialog background color
      - automatic horizontal and vertical standard scrollbars appear only when
        child content extents exceed the visible viewport
      - mouse-wheel scrolling works over the viewport
      - when focused directly, arrow keys / PgUp / PgDn / Home / End scroll
        the area
      - child hit-testing, focus, popups, and text-cursor lookup are routed
        through translated content coordinates
    - implementation note:
      - this is intentionally the generic solution for cramped tab/dialog
        pages instead of endlessly growing demo or helper dialog sizes
    - `hello_window` now uses `ScrollArea` on the `File` tab so the
      `ColoredText` and `ParamText` samples remain inspectable even when the
      page is smaller than the full content stack

2026-04-19: `ListDlg` added as a practical FV-style editable list dialog
    - added public `ListDlg` plus modal `Application::list_dialog[_with_drivers]`
    - current Rust behavior is intentionally useful rather than a dead shell:
      - built on top of `EditListBox`
      - `New` inserts a blank row and immediately opens inline edit
      - `Edit` opens inline edit on the selected row
      - `Delete` removes the selected row internally
      - `Enter` on the list accepts with `CM_OK`
      - double-click on a row accepts with `CM_OK`
      - `Cancel` and close-gadget both terminate with `CM_CANCEL`
      - while the list keeps focus, its local `Alt+E` edit shortcut still works, but dialog button mnemonics like `Alt+N` / `Alt+D` / `Alt+O` now still route to the surrounding buttons instead of being swallowed by the focused list
    - current public helper result contract:
      - returns terminating command
      - returns final item vector
      - returns current selected row index
    - current option support:
      - `LD_NEW`
      - `LD_EDIT`
      - `LD_DELETE`
      - `LD_NEW_EDIT_DELETE`
      - `LD_HELP`
      - `LD_ALL_BUTTONS`
      - `LD_NO_SCROLLBAR`
    - intentionally deferred for now:
      - FV icon-strip variants (`ldNewIcon` etc.)
      - no-frame variant
      - generic Pascal-style external `cmNew` / `cmEdit` payload callbacks
    - `hello_window` manual test hook added:
      - `File -> Samples -> List Dialog`
      - matching status-line shortcut `Alt+L`

2026-04-19: `ColorDialog` / `ColorGroupList` added as the palette-editor slice
    - added public `ColorDialog` and `ColorGroupList`
    - current Rust behavior is intentionally more useful than the skeletal FV
      `colorsel.pas`:
      - left list chooses high-level color groups
      - right list chooses concrete themed style slots
      - foreground and background RGB are edited through six `InputLong`
        fields
      - preview area updates live from the current RGB field contents
      - `Apply` updates the whole running application theme immediately and
        keeps the dialog open
      - `OK` keeps the edited theme and closes
      - `Cancel` restores the pre-dialog theme
    - current modal helper surface:
      - `Application::color_dialog[_with_drivers]` returns terminating command
        plus edited `Theme`
      - `Application::edit_colors[_with_drivers]` seeds the dialog from the
        current app theme and returns `(accepted, theme)`
      - `Root::color_dialog_theme_value(...)` exposes the current edited theme
        by dialog id
    - current design note:
      - the dialog supports both classic FV/VGA palette work and our newer
        RGB-backed palette model; this is intentional because the toolkit now
        treats FV colors as explicit RGB internally
      - `Application::edit_colors[_with_drivers]` now rejects non-`Color`
        theme modes instead of opening the palette editor under monochrome /
        black-white / dark presets
      - the editable "palette" is the `Theme` value itself; there is no hidden
        terminal-side palette state beyond rendering that theme
    - current manual test hook:
      - `hello_window`: `File -> Samples -> Colors`
      - palette/theme changes now force a full renderer cache invalidation so
        the next frame is always a complete redraw rather than an incremental
        diff

2026-04-19: ASCII chart family intentionally deferred
    - `TTable` / `TReport` / `TASCIIChart` are currently postponed
    - current direction instead:
      - keep in mind a future modern special-character picker
      - likely also an emoji picker

2026-04-19: `SpecialCharDialog` added as a modern curated Unicode picker
    - added public `SpecialCharDialog`
    - modal helper surface:
      - `Application::special_char_dialog[_with_drivers]`
      - `Application::insert_special_character[_with_drivers]`
      - `Root::special_char_dialog_selected_value(...)`
    - current first-pass scope:
      - curated single-cell Unicode characters only
      - left category list, right character list
      - preview area with glyph name and `U+XXXX`
      - `Insert` and `Cancel` buttons
      - `Enter` accepts current selection with `CM_OK`
      - `Esc` / close-gadget cancel with `CM_CANCEL`
      - `insert_special_character...` restores the pre-dialog focus and then
        injects the selected character back into the focused widget as a
        normal typed `KeyCode::Char(...)` event
    - intentionally deferred for now:
      - emoji picker
      - multi-codepoint grapheme clusters
      - recent/favorite characters
      - direct search/filter field
    - manual demo hook:
      - `hello_window`: `File -> Samples -> Special Chars`
      - matching status-line entry `Alt+A`

2026-04-20: `SpecialCharDialog` grew into a combined special-character + emoji picker
    - now uses a real shared `Tab` control with:
      - `Special characters`
      - `Emoji`
    - preview area is shared below the tab body rather than living inside a
      specific page
    - emoji catalog now comes from vendored official Unicode data:
      - `data/unicode/emoji-test-17.0.txt`
      - filtered to fully-qualified entries
      - current build skips skin-tone variants to keep the picker size sane
      - current build keeps the full official emoji coverage except for
        skin-tone variants
        - keycaps and all flag families are intentionally present again so we
          can study terminal-specific rendering differences directly
    - picker selection/insertion now works on full text sequences, not just a
      single `char`
    - terminal-wide emoji redraw is handled by row-level repaint for rows that
      contain wide glyphs, avoiding the earlier whole-screen flicker fallback
    - emoji cell highlighting now uses a dedicated `emoji_grid` palette role
      rather than the generic list-viewer focus style
      - in dialog color mode this intentionally uses a black background so the
        highlighted emoji stays readable against colorful glyphs
    - the special-character side no longer uses a hand-written table
      - it now parses vendored official Unicode data:
        - `data/unicode/UnicodeData.txt`
        - `data/unicode/Blocks.txt`
      - current block set is intentionally selective rather than "all Unicode":
        punctuation, arrows, box drawing, block elements, math, currency,
        Latin letter extensions, geometric shapes, miscellaneous symbols,
        dingbats, letterlike symbols, and technical symbols

2026-04-24: standard-dialog localization/caption API added
    - all built-in standard-dialog text is now translatable without changing
      the default English labels:
      - `MessageBoxCaptions`
      - `InputBoxCaptions`
      - `ListDialogCaptions`
      - `FileDialogCaptions`
      - `ChDirDialogCaptions`
      - `ColorDialogCaptions`
      - `SpecialCharDialogCaptions`
      - `CommandPaletteCaptions`
      - `StatusDialogCaptions`
      - app-helper flow captions: `SaveAsCaptions`, `SelectDirCaptions`
    - public API shape:
      - caption structs derive `Debug`, `Clone`, `PartialEq`, `Eq`
      - `Default` keeps existing English/FV-style text
      - fluent `with_*` builders allow partial overrides without noisy struct
        literals, e.g. `FileDialogCaptions::default().with_open("...")`
      - standard dialogs expose `.with_captions(...)`
      - `TimedMessageBox` reuses `MessageBoxCaptions`
      - `StatusMessageDialog` forwards status-dialog captions
      - `EditChDirDialog` forwards change-directory captions
    - app-helper localization:
      - `Application::save_as_with_captions(...)`
      - `Application::save_as_with_drivers_and_captions(...)`
      - `Application::select_dir_with_captions(...)`
      - `Application::select_dir_with_drivers_and_captions(...)`
      - preferred driver naming is `*_with_drivers_and_captions`
    - `Application::save_as[_with_drivers]` and
      `Application::select_dir[_with_drivers]` still use default English text
      by delegating through default caption structs
    - `FileDialog` now actually creates a Help button when `FD_HELP_BUTTON` is
      set; this fell out of the localization pass because the button label had
      no live target before
    - `hello_window` manual test:
      - the explicit FileDialog sample is translated to German through
        `FileDialogCaptions::default().with_*...`
      - the defaults in the library remain English
    - verification at the time of this note:
      - `cargo fmt`
      - `cargo test -q` -> 327 passing
      - `cargo check --example hello_window`

2026-04-24: public API usability review notes
    - overall direction still makes sense:
      - command-oriented core matches FV and is useful for menu/status/dialog
        routing
      - builder-style widgets are pleasant for incremental construction
      - caption structs with English defaults + fluent `with_*` overrides are
        the right localization shape for now
    - highest-priority API polish before docs/stabilization:
      - reduce/organize the huge crate-root flat re-export surface, likely via
        curated modules and/or a `prelude`
      - replace raw `u32` option aliases (`MessageBoxOptions`,
        `FileDialogOptions`, `ListDialogOptions`, `StatusDialogFlags`) with a
        small dependency-free typed flag wrapper or builder-style option structs
      - add ID-light convenience constructors for standard dialogs/helpers so
        application authors do not have to manually allocate child
        `WidgetId`s for common cases
      - remove compatibility aliases before the API is treated as stable when
        they only duplicate preferred names
      - consider typed modal result enums for high-level helpers instead of
        exposing raw `Option<CommandId>` everywhere
      - remove FV vocabulary aliases that only existed to aid the port; the
        Rust-facing API should use canonical Rust widget names

2026-04-24: crate-root API surface cleanup started
    - finding addressed: the crate root had become a flat export dump of
      nearly every core/runtime/widget type
    - new shape:
      - `fvision::prelude::*` is the broad convenience import for examples and
        application code that wants most common toolkit names in scope
      - the crate root now exports a curated "start here" surface:
        `Application`, common geometry/event/theme types, terminal driver
        traits and ANSI drivers, and the most basic widgets
      - specialized controls, standard dialogs, memory drivers, and option
        constants remain reachable through their real modules
        (`fvision::widgets`, `fvision::driver`, `fvision::core`) and through
        the prelude
    - intent for future ports:
      - keep module paths as the canonical API organization
      - use the prelude as an opt-in ergonomic layer rather than making the
        root namespace carry every historical/FV-compatible name

2026-04-24: standard-dialog widget ID ergonomics improved
    - finding addressed: early standard-dialog constructors leaked too much
      retained-tree child-ID plumbing into normal application code
    - `WidgetId` now has `child(offset)` for explicit, readable derived IDs
    - simplified constructors now derive child IDs from the dialog root ID:
      - `MessageBox::new(id, message, options)`
      - `MessageBox::with_bounds(id, bounds, message, options)`
      - `InputBox::new(id, title, label, limit)`
      - `InputBox::with_bounds(id, bounds, title, label, limit)`
      - `TimedMessageBox::new(id, message, options, secs)`
      - `TimedMessageBox::with_bounds(id, bounds, message, options, secs)`
      - `StatusDialog::new(id, title, bounds, flags)`
      - `StatusMessageDialog::new(id, title, bounds, flags, message)`
    - explicit ID escape hatches remain for advanced retained-tree control:
      - `MessageBox::new_with_widget_ids(...)`
      - `MessageBox::with_widget_ids(...)`
      - `InputBox::new_with_widget_ids(...)`
      - `InputBox::with_widget_ids(...)`
      - `TimedMessageBox::new_with_widget_ids(...)`
      - `TimedMessageBox::with_widget_ids(...)`
      - `StatusDialog::with_widget_ids(...)`
      - `StatusMessageDialog::with_widget_ids(...)`
    - demo and internal helper call sites were migrated to the simpler style
      so the public examples show the intended Rust-facing API

2026-04-24: standard-dialog option flags are now typed
    - finding addressed: FV-compatible `u32` option aliases allowed callers to
      accidentally pass arbitrary integers into standard-dialog constructors
    - replaced the raw aliases with small dependency-free flag newtypes:
      - `MessageBoxOptions`
      - `FileDialogOptions`
      - `ListDialogOptions`
      - `StatusDialogFlags`
    - existing FV-style constants and composition remain ergonomic:
      - `MF_INFORMATION | MF_OK_BUTTON`
      - `FD_OPEN_BUTTON | FD_CLEAR_BUTTON`
      - `LD_NEW_EDIT_DELETE`
      - `SD_ALL_BUTTONS`
    - each flag type exposes explicit raw-bit escape hatches/helpers:
      - `empty()`
      - `from_bits_retain(bits)`
      - `bits()`
      - `contains(flag)`
      - `intersects(flag)`
    - intent: keep the port familiar for FV readers while making accidental
      Rust API misuse harder

2026-04-24: temporary caption-helper aliases removed
    - finding addressed: duplicate app-helper names added noise before the API
      has stabilized
    - removed:
      - `Application::save_as_with_captions_with_drivers`
      - `Application::select_dir_with_captions_with_drivers`
    - kept the clearer preferred names:
      - `Application::save_as_with_drivers_and_captions`
      - `Application::select_dir_with_drivers_and_captions`

2026-04-24: FV compatibility type aliases removed from public API
    - finding addressed: aliases like `FileInputLine = InputLine` and
      `SortedListBox = ListBox` looked like specialized controls in docs even
      though they added no behavior
    - canonical Rust-facing names are now used internally and in the prelude:
      `InputLine`, `History`, and `ListBox`
    - removed the public aliases entirely:
      - `FileInputLine`
      - `FileHistory`
      - `FileList`
      - `SortedListBox`
    - rationale: FV vocabulary was useful during the port, but application
      developers should see a clean standalone Rust toolkit API rather than a
      compatibility layer for a library almost nobody uses directly today

2026-04-24: high-level modal helpers now return typed result enums
    - low-level modal execution remains command-oriented:
      - `Application::execute_modal[_with_drivers]` still returns
        `Option<CommandId>` for custom modal workflows
    - standard application-facing helpers now expose intent-bearing result
      types instead of raw `Option<CommandId>` tuples:
      - `MessageBoxResult`
      - `InputBoxResult`
      - `FileDialogResult`
      - `ListDialogResult` plus `ListDialogState`
      - `CommandPaletteResult`
      - `ColorDialogResult`
      - `SpecialCharDialogResult`
      - `InsertSpecialCharacterResult`
      - `ChDirDialogResult`
      - `SaveAsResult`
      - `SelectDirResult`
      - `EditColorsResult`
    - examples:
      - `FileDialogResult::Open(path)`
      - `SaveAsResult::Saved(path)`
      - `CommandPaletteResult::Selected(command)`
      - `InputBoxResult::Ok(text)`
    - helper result enums expose small convenience accessors where useful,
      e.g. `path()`, `directory()`, `text()`, `selected()`, `saved()`,
      `accepted()`, and `command()` for bridging back to command routing

2026-05-03: terminal driver parity must target FV-level versatility
    - goal is not only "works in xterm-like terminal emulators"; the Rust
      library should eventually cover the same broad scenarios as Free Vision:
      Unix terminal emulators, Linux console, FreeBSD console, and Windows
      consoles
    - current Rust backend is still an ANSI/xterm-ish Unix driver:
      raw mode, xterm mouse/focus reporting, SIGWINCH, diff rendering, cursor
      guards, and cleanup are present, but many FV driver capabilities remain
      missing
    - important FV features to port or redesign:
      - terminal capability detection / terminfo rather than hard-coded xterm
        assumptions
      - autowrap control and bottom-right-cell-safe rendering
      - broad keyboard escape-sequence tables and modifier decoding
      - Linux and FreeBSD console-specific keyboard/video/mouse behavior
      - GPM mouse support for Linux console
      - mouse move events with button/modifier state, not just coordinates
      - ACS/codepage/Unicode output policy and box-drawing fallbacks
      - color capability handling for 16-color, 256-color, truecolor, and the
        library's configurable palette
      - Windows driver support, likely with both modern VT and native Console
        API paths
    - proposed architecture:
      - capabilities layer: TERM/terminfo/probes/config into a
        `TerminalCapabilities` model
      - session layer: raw mode, alternate screen, autowrap, cursor visibility,
        mouse/focus/paste modes, and guaranteed teardown/restore
      - input layer: trie-based sequence decoder with FV-derived terminal
        tables plus platform-native event paths where available
      - output layer: capability-driven renderer with Unicode width handling,
        ACS/codepage fallback, color mapping, and direct-console alternatives
      - platform layers: POSIX terminal emulator, Linux console, FreeBSD
        console, Windows VT, and Windows native console
    - application developers must keep full host-control escape hatches:
      terminal capabilities/options are only for the built-in terminal drivers;
      custom hosts such as embedded monochrome LCDs with debounced
      microcontroller buttons should continue to implement `InputDriver` and
      `OutputDriver` directly without depending on terminal-specific concepts
    - implementation should be milestone-driven and testable:
      - first add capability/session structure and autowrap-safe rendering
      - then replace hard-coded key decoding with data-driven sequence tables
      - then expand mouse events/protocols
      - then add Linux/FreeBSD console paths
      - then add Windows VT/native drivers
      - keep pty fixtures, recorded escape-sequence tests, and a manual test
        matrix for Alacritty, macOS Terminal, xterm, Linux console, FreeBSD
        console, tmux/screen/SSH, Windows Terminal, and conhost

2026-05-03: terminal capabilities and session options introduced
    - added the first terminal-driver parity foundation:
      - `TerminalCapabilities`
      - `TerminalSessionOptions`
      - `TerminalFamily`
      - `TerminalColorMode`
      - `TerminalGlyphMode`
    - `AnsiInputDriver` and `AnsiOutputDriver` now carry capabilities/options
      while preserving the existing `InputDriver`/`OutputDriver` escape hatch
      for non-terminal hosts
    - capability detection is intentionally conservative for `TERM=linux` and
      FreeBSD-console-style terms: xterm mouse/focus/cursor-shape escapes stay
      disabled there; Linux console mouse is handled by the later GPM runtime
      path instead of by pretending those consoles are xterm-compatible
    - output sessions now have RAII guards for:
      - optional alternate screen (`?1049h`/`?1049l`), still off by default
      - FV-style autowrap control (`?7l`/`?7h`), on by default only when the
        capability model says the terminal supports it
    - `Application` cleanup ordering already matches the new guard model:
      `finish_session()` runs before output-driver `exit()`, so final clear is
      performed while the terminal is still owned and guard drops then restore
      cursor/autowrap/alternate-screen state

2026-05-03: terminal escape decoding moved toward FV-style data tables
    - ordinary keyboard/focus escape sequences are now stored in a data table
      (`TERMINAL_ESCAPE_SEQUENCES`) instead of a large hard-coded `match`
    - prefix handling is also table-driven so the reader can decide whether an
      escape sequence needs more bytes
    - exact sequences that are also prefixes of longer protocols now wait for a
      short continuation before resolving; this matters for collisions such as:
      - FreeBSD F1 `Esc [ M`
      - X10 mouse `Esc [ M ...`
      - xterm focus lost `Esc [ O`
      - rxvt-style control arrows such as `Esc [ O a`
    - added the first non-conflicting FV-derived variants:
      - Linux/konsole/xterm F1-F5: `Esc [[A` ... `Esc [[E`
      - patched Linux escape: `Esc [0~`
      - many FreeBSD/vt100/rxvt function-key variants that do not collide with
        xterm focus
      - rxvt shifted arrows and control arrows
    - intentionally postponed fully terminal-family-specific ambiguous entries:
      e.g. FreeBSD `Esc [O` as F3 conflicts with xterm focus lost, so that must
      be selected from capabilities/terminfo rather than the global table

2026-05-03: escape decoder now supports capability-specific tables
    - terminal escape decoding can now resolve exact sequences through
      `TerminalCapabilities`, not only through the global xterm-like table
    - Unix input passes the backend's current capabilities into:
      - exact sequence decoding
      - prefix detection
      - exact-sequence-vs-longer-prefix ambiguity detection
    - added a first FreeBSD console table for real FV conflicts:
      - `Esc [I` -> PageUp on FreeBSD console, but FocusGained in xterm
      - `Esc [O` -> F3 on FreeBSD console, but FocusLost in xterm
      - `Esc [G` -> PageDown on FreeBSD console
    - this is the intended model for future terminfo/console profiles:
      global table only for meanings that are safe everywhere, family/profile
      tables for terminal-specific collisions
    - additional Pascal/FV-derived rxvt-style modifier sequences are now
      decoded in the global safe table:
      - shifted F11/F12, Home, End, and Delete (`$`-terminated forms)
      - control F1-F4/F6-F12, Home, End, Insert, and Delete (`^`-terminated
        forms)
    - xterm/FreeBSD-style Alt function-key forms are now covered too:
      - exact `Esc O3P`..`Esc O3S` sequences decode as Alt+F1 through Alt+F4
      - CSI `;3` modifier forms such as `Esc [15;3~` continue to decode
        through the xterm modifier parser
    - Unix ANSI input now treats `Esc Esc <known-key-sequence>` as
      Alt+that-key, preserving the old first-Escape behavior when the second
      escape is followed by non-key terminal sequences or unknown bytes
    - double-Esc Alt coverage now includes global FV/Pascal variants such as
      Linux/konsole `Esc [[A`, VT function/edit keys, and family-specific
      FreeBSD console sequences (`Esc [I`, `Esc [O`, `Esc [G`)
    - Windows VT detection now reports a distinct
      `TerminalDetectionKind::WindowsVirtualTerminal` while keeping the same
      xterm-compatible control profile and capability shape; native Windows
      console remains a separate future backend path
    - `AutoHostDetection::windows_virtual_terminal(...)` now normalizes
      xterm-like terminal detections to the Windows VT family, while preserving
      explicitly forced conservative profiles such as VT100
    - `AutoHostDriver::try_from_detection(...)` now reports unsupported
      auto-host choices immediately with `io::ErrorKind::Unsupported`; the
      existing `from_detection(...)` API still preserves its sentinel
      `AutoHostDriver::Unsupported` behavior for compatibility
    - detection diagnostics now have small classification helpers on
      `TerminalFamily`, `TerminalDetectionKind`, `TerminalDetection`,
      `TerminalCapabilities`, `AutoHostKind`, and `AutoHostDetection` for
      platform-console, xterm-compatible, escape-sequence, native-console, and
      target-supported decisions; `examples/terminal_detection.rs` prints these
      flags so users do not have to infer them from raw enum variants
    - `TerminalSessionOptions::effective_for_capabilities(...)` now exposes the
      capability-downgraded session request in one place, preserving host-level
      raw-mode/resize/finish requests while disabling unsupported terminal
      controls and downgrading mouse tracking from all-motion to drag or
      button-only as needed; session plans and control selection use this same
      filtered view, and the terminal detection example prints it
    - `Application` convenience helpers that do not receive explicit drivers
      now open the same `AutoHostDriver` path as `run()`/`run_until_command()`
      instead of constructing split ANSI drivers directly; the `*_with_drivers`
      APIs remain the custom-I/O seam for GUI, embedded, scripted, or future
      native host integrations
    - constructed `AutoHostDriver` values now expose the same diagnostic shape
      as detection (`kind`, `is_supported`, `capabilities`, `terminal_family`,
      `control_profile`, and `session_plan`) so callers do not need cfg-gated
      enum matching just to report which built-in host was selected
    - `AutoHostDriver` construction now accepts `TerminalSessionOptions` from
      autodetect/from-detection entry points; Unix ANSI and Windows VT hosts
      preserve caller options in their split terminal drivers while native
      Windows keeps its placeholder default until the real console backend lands
    - `Application` now stores built-in host `TerminalSessionOptions` so
      `run()`, `render_once()`, `run_until_command()`, and standard modal
      helpers all open `AutoHostDriver` with the same caller-selected session
      behavior, while `*_with_driver(s)` still bypass terminal detection for
      custom GUI, scripted, embedded, or future native integrations

2026-05-03: mouse movement now preserves drag button/modifier state
    - added `MouseEvent::Drag { button, position, modifiers }` for terminal
      mouse motion reported while a button is held
    - kept `MouseEvent::Move { position }` for ordinary pointer movement so
      existing hover-style controls still have the simple event shape
    - ANSI SGR/X10 mouse decoding now maps:
      - button-held motion to `Drag`
      - all-motion/no-button reports to `Move`
      - SGR/X10 modifier bits to `Modifiers` on drag events
    - widget routing treats `Drag` like `Move` where existing controls already
      used movement for scrollbar dragging, selection dragging, menu tracking,
      button hover/press tracking, window movement/sizing, etc.
    - this is a step toward FV parity: FV tracks button state through mouse
      move events, and future native/GPM drivers can now preserve that state
      instead of flattening all movement into coordinates only

2026-05-03: terminal mouse reporting mode is explicit
    - added `TerminalMouseTrackingMode`:
      - `ButtonOnly`
      - `Drag`
      - `AllMotion`
    - `TerminalSessionOptions` now carries the requested mouse tracking mode;
      default remains all-motion to preserve the current interactive behavior
    - `TerminalCapabilities` now distinguishes:
      - basic mouse reporting
      - drag/motion-with-button reporting
      - all-motion reporting
      - SGR mouse coordinate/report encoding
    - Unix mouse setup no longer emits one hard-coded bundle; it enables:
      - one tracking level (`1000`, `1002`, or `1003`) based on
        requested mode and capability downgrade
      - SGR reporting (`1006`) independently when supported
    - teardown disables all known xterm mouse modes (`1006`, `1003`, `1002`,
      `1000`) defensively

2026-05-03: bracketed paste protocol support added
    - xterm-like capabilities now advertise bracketed paste support; Linux and
      FreeBSD console profiles keep it disabled until console-specific support
      is proven
    - `TerminalSessionOptions` now has `bracketed_paste`, enabled by default
      for interactive terminal sessions when capabilities allow it
    - Unix input sessions enable/disable bracketed paste with `?2004h` /
      `?2004l`
    - the input reader consumes `Esc [200~` ... `Esc [201~` wrappers and
      queues the pasted content as ordinary key events:
      - text chars become `KeyCode::Char`
      - newlines become `KeyCode::Enter`
      - tabs become `KeyCode::Tab`
      - backspace/delete bytes become `KeyCode::Backspace`
    - this keeps existing editors/input controls working without requiring
      every widget to learn a new high-level paste event; a dedicated `Paste`
      event can still be added later if we want widgets to distinguish typed
      text from pasted text

2026-05-03: ANSI renderer honors terminal color capability
    - output rendering now downgrades colors according to
      `TerminalCapabilities::color_mode`
    - `TrueColor` keeps RGB output (`38;2` / `48;2`)
    - `Ansi256` maps RGB colors into the xterm 256-color cube/grayscale ramp
      and preserves explicit indexed colors
    - `Ansi16` maps RGB and high indexed colors to the nearest VGA 16-color
      palette entry and emits ordinary/bright ANSI SGR (`30..37`, `90..97`,
      `40..47`, `100..107`)
    - `Monochrome` suppresses foreground/background colors to terminal defaults
      while preserving structural style attributes such as bold, underline, and
      reverse
    - this keeps the stable FV RGB theme look on truecolor terminals while
      making lower-capability terminals/consoles receive sequences they can
      reasonably interpret

2026-05-03: ANSI renderer honors terminal glyph capability
    - output rendering now resolves cell symbols through
      `TerminalCapabilities::glyph_mode`
    - `Unicode` keeps the original UTF-8 cell symbol
    - `AlternateCharacterSet` maps known box/block glyphs to VT100 ACS
      sequences (`Esc ( 0 ... Esc ( B`), e.g. `┌` -> ACS `l`,
      `─` -> ACS `q`, `│` -> ACS `x`
    - `Ascii` maps common UI glyphs to plain fallbacks (`+`, `-`, `|`, `>`,
      `<`, `^`, `v`, `#`, `?`)
    - Linux console defaults to UTF-8/Unicode glyphs; CP437 is not the modern
      console default and should only be considered later as an explicit legacy
      escape hatch with a driver/profile that controls encoding
    - this makes VT100-style terminals meaningfully closer: frame glyphs can
      use ACS and colors can downgrade, but full VT100 parity still needs
      terminfo/capability-driven cursor/control sequences rather than assuming
      every ANSI escape is available

2026-05-03: backend module split started
    - split terminal capability/session modeling out of `src/backend/mod.rs`
      into `src/backend/capabilities.rs`
    - split terminal color downgrade helpers into `src/backend/color.rs`
    - split terminal glyph downgrade helpers into `src/backend/glyph.rs`
    - kept the public driver API/re-exports unchanged; this is an internal
      maintainability refactor before continuing with terminfo/native-console
      work

2026-05-03: ANSI input decoder split out
    - moved byte decoding, UTF-8 character decoding, Alt/Esc fallback decoding,
      bracketed-paste character normalization, xterm/FreeBSD escape tables,
      modified CSI parsing, SGR/X10 mouse parsing, and escape-prefix detection
      into `src/backend/input.rs`
    - Unix terminal sessions now import those helpers from the input module;
      this keeps session/poll/raw-mode code separate from byte interpretation
    - backend tests still exercise the same decoder tables and helpers through
      parent-module-only visibility, with no public API change
    - `src/backend/mod.rs` is now closer to the intended shape:
      driver traits/types, memory and platform driver wrappers, ANSI renderer,
      tracing, and tests

2026-05-03: ANSI renderer and control sequences split out
    - moved the ANSI surface renderer into `src/backend/renderer.rs`
      while keeping `AnsiBackend` as the shared state owner
    - moved raw ANSI terminal session/control sequences into
      `src/backend/control.rs`:
      - mouse reporting modes (`1000`, `1002`, `1003`, `1006`)
      - focus reporting (`1004`)
      - bracketed paste (`2004`) and its start/end markers
      - alternate screen (`1049`)
      - autowrap control (`?7`)
    - Unix session guards now depend on the control module instead of
      associated constants on `AnsiBackend`
    - this prepares the next step: replacing hard-coded xterm sequences with a
      terminal-control abstraction backed by terminfo/native-console support

2026-05-04: terminal-control abstraction started
    - replaced direct session/renderer use of raw ANSI byte constants with
      named `TerminalControl` operations in `src/backend/control.rs`
    - added `TerminalControlProfile`; for now every detected terminal family
      maps to the current xterm-compatible profile so behavior is unchanged
    - renderer now chooses a control profile from `TerminalCapabilities` before
      writing cursor visibility, cursor-home, clear-screen, and reset-style
      controls
    - Unix session guards now write named controls for focus reporting,
      bracketed paste, cursor visibility/shape, alternate screen, autowrap,
      and mouse reporting setup/teardown
    - the current xterm byte sequences are locked by tests through the profile
      rather than by callers comparing scattered raw constants
    - next intended step: add alternate profiles/capability fallbacks where
      controls may be unavailable or should be emitted via terminfo/native APIs

2026-05-04: conservative BasicAnsi control profile added
    - added `TerminalControlProfile::BasicAnsi`
    - profile selection now maps:
      - `PosixTerminal` and `WindowsVirtualTerminal` to `Xterm`
      - Linux console, FreeBSD console, native Windows console, and unknown
        terminal families to `BasicAnsi`
    - `BasicAnsi` currently emits only core screen controls:
      - reset style
      - clear screen
      - cursor home
    - xterm-private controls now return `None` under `BasicAnsi`, including
      mouse/focus/bracketed-paste setup, cursor visibility, cursor shape,
      alternate screen, and autowrap controls
    - Unix session guards remember the profile used for setup and use the same
      profile for teardown, so a low-capability/custom terminal does not
      accidentally receive xterm-only disable sequences

2026-05-04: cursor addressing is profile-routed
    - moved cursor-position writing behind
      `write_cursor_position_with_profile`
    - renderer now passes the active `TerminalControlProfile` into all cursor
      addressing paths:
      - full repaint rows
      - wide-glyph row repaints
      - individual changed cells
      - final visible cursor placement
    - `Xterm` and `BasicAnsi` currently emit the same CSI cursor addressing
      (`Esc[row;colH`), but terminfo/native profiles can now override cursor
      addressing without touching renderer code

2026-05-04: SGR style output is profile-routed
    - moved renderer style emission into `write_style_with_profile`
    - renderer now passes the active `TerminalControlProfile` and
      `TerminalCapabilities` when writing a cell style
    - foreground/background color SGR selection still uses the existing
      capability-based color downgrade path:
      - truecolor
      - xterm 256-color
      - ANSI 16-color
      - monochrome/default
    - `Xterm` and `BasicAnsi` currently emit the same SGR style format, but the
      style writer is now centralized for future terminfo/native/monochrome
      profile decisions

2026-05-04: glyph output is profile-routed
    - moved glyph emission behind `write_glyph_with_profile`
    - renderer now passes the active `TerminalControlProfile` when writing
      surface cell symbols
    - Unicode and ASCII glyph paths are unchanged
    - VT100 alternate character set output is now profile-aware:
      - `Xterm` currently emits `Esc ( 0`, the ACS byte, and `Esc ( B`
      - `BasicAnsi` does not emit ACS sequences and falls back to ASCII for
        known line-drawing glyphs
    - this avoids sending ACS control bytes to conservative/custom profiles
      while preserving the existing ACS renderer behavior for xterm-like
      terminals

2026-05-04: renderer instrumentation added
    - added internal `RenderMetrics` counters on `AnsiBackend`
    - metrics are collected per render and accumulated across renders:
      - bytes written
      - full repaints
      - row repaints
      - sparse cell updates
      - cursor moves
      - style writes
      - glyph writes
    - byte counting is done via a lightweight `RenderWriter` wrapper so bytes
      written through control/style/glyph profile layers are included
    - metrics accessors are currently test-only; this keeps instrumentation
      useful for future benchmarks without turning it into public API yet
    - no rendering optimization or batching strategy has been changed

2026-05-04: renderer metric regression scenarios expanded
    - added tests that lock current metrics for important renderer paths:
      - multiple sparse cell updates across rows
      - wide-glyph row repaint after a changed cell
      - full repaint after a surface size change
      - cursor-only render where the retained surface did not change
    - these are intentionally pre-optimization guardrails: they document
      today's behavior and give future render batching work a way to prove
      that visible semantics stayed stable

2026-05-04: terminal backend conformance fixture added
    - added a small renderer fixture that emits one retained-surface cell using
      caller-supplied `TerminalCapabilities`
    - added conformance tests for profile-level behavior:
      - xterm-like profiles emit private cursor visibility controls
      - BasicAnsi profiles omit xterm-private cursor controls but still clear
        and address the screen
      - xterm-like profiles can emit VT alternate-character-set line glyphs
      - BasicAnsi falls back from ACS line glyphs to plain ASCII
      - color downgrade remains capability-driven and shared by both profiles
    - this gives BasicAnsi a direct testable output surface before future
      terminfo/native-console work and before any renderer hot-path changes

2026-05-04: terminal session control planning extracted
    - added pure control-plan helpers for terminal session setup/teardown:
      - input enter controls
      - input exit controls
      - output enter controls
      - output exit controls
    - added a shared profile emission filter so diagnostics and runtime setup
      can distinguish requested controls from controls that the selected
      terminal profile can actually emit
    - Unix input/output session enter paths now consult the shared planners and
      profile emission filter before constructing the feature guards
    - Unix mouse setup now uses the shared compound mouse-control planner
      instead of rebuilding the tracking/SGR control list locally
    - tests now lock down:
      - full xterm-like input setup/teardown controls
      - full xterm-like output setup/teardown controls
      - conservative Linux-console capability planning
      - BasicAnsi filtering of xterm-private session controls
    - this prepares custom/embedded/native backends to intercept session
      intent as operations instead of reverse-engineering terminal bytes

2026-05-04: terminal control transcript helper added
    - added a test-only helper that writes emitted `TerminalControl` operations
      into an in-memory byte transcript for a selected `TerminalControlProfile`
    - transcript tests now lock down:
      - xterm-like input session enter/exit bytes
      - xterm-like output session enter/exit bytes
      - BasicAnsi filtering of private xterm controls
      - BasicAnsi retention of core screen controls
    - this gives future terminal profiles and native/embedded backends a cheap
      conformance fixture without touching live stdout

2026-05-07: renderer hot-path review started
    - first performance changes intentionally stayed small and covered by the
      existing renderer metrics:
      - row repaint now positions the cursor once at the start of the row and
        streams styled glyphs left-to-right instead of moving the cursor before
        every visible cell
      - sparse diff now iterates zipped row/cell slices directly instead of
        repeatedly looking rows up with `nth()` and cells up with `get()`
      - incremental render no longer clones the previous retained surface just
        to diff it; it temporarily takes the cache, diffs by reference, and
        restores the old cache if writing fails
    - added a failing-writer regression test so write errors during incremental
      rendering do not corrupt the retained previous-frame cache
    - observed metric impact:
      - one-row initial repaint cursor moves changed from 2 to 1
      - one-row wide-glyph repaint cursor moves changed from 3 to 1
      - one-row size-change full repaint cursor moves changed from 3 to 1

2026-05-07: fixed false resize recentering during modal helpers
    - opening modal helpers such as message boxes/input boxes probes the output
      size before entering the nested loop
    - `Application::set_display_size` now returns early when the probed size is
      unchanged, so this no longer triggers `Root::set_bounds`
    - this preserves manually moved top-level dialogs when opening nested
      modal dialogs on the same terminal size
    - real resize events still update application/root bounds and retain the
      existing root resize behavior
    - added regression tests for:
      - same-size display probes not recentering an existing dialog
      - `execute_modal_with_drivers` preserving an existing dialog position
        when the output size is unchanged

2026-05-07: sparse renderer updates now batch contiguous runs
    - non-wide sparse diff rows now scan contiguous changed cells as runs
      instead of emitting one cursor-position escape per changed cell
    - each run positions the cursor once, then streams the changed glyphs
      left-to-right while preserving style transitions inside the run
    - this should help drag/move scenarios where large rectangular areas
      produce many adjacent changed cells
    - added a regression test proving three adjacent sparse updates emit as
      one cursor move and a contiguous `ABC` byte sequence

2026-05-07: ANSI terminal rendering is stdout-buffered
    - `AnsiOutputDriver::render` now wraps the locked stdout handle in
      `io::BufWriter` before calling the ANSI backend renderer
    - this preserves renderer semantics but coalesces the many small
      control/style/glyph writes into a buffered frame flush
    - the same buffering is used in both Unix and non-Unix ANSI render shims
    - this should address a large practical performance cost on real
      terminals where direct unbuffered stdout writes behave like a syscall
      storm during dialog moves and repaints

2026-05-07: unchanged ANSI frames now emit zero bytes
    - `AnsiBackend` now remembers the last rendered text cursor position along
      with the retained surface cache
    - if both the surface and cursor position match the previous successful
      render, the backend returns without writing any terminal bytes
    - if only the cursor position changes, the backend emits only the minimal
      cursor move/show or hide sequence instead of running the full render
      setup/reset path
    - added tests for unchanged hidden-cursor frames, unchanged visible-cursor
      frames, and cursor-only hide transitions omitting style reset bytes

2026-05-08: sparse renderer skips unchanged rows early
    - sparse diff now compares each current/previous row first and skips equal
      rows before doing wide-glyph detection or per-cell scanning
    - this reduces CPU work for typical dialog/window updates where only a
      subset of rows changed
    - changed hidden-cursor frames now also avoid re-emitting `HideCursor`
      when the previous successful render already left the terminal cursor
      hidden
    - added a regression test proving a hidden-cursor sparse repaint omits the
      redundant hide-cursor control sequence

2026-05-08: synthetic dialog-move renderer baseline added
    - added a backend-level synthetic move test:
      - render an 80x25 surface containing a 20x6 ASCII dialog-like block
      - move that block one cell to the right
      - record the sparse renderer metrics for the second frame
    - original baseline for that move:
      - 290 bytes written
      - 24 sparse cell updates
      - 12 cursor moves
      - 12 style writes
      - 24 glyph writes
    - this gives future dialog-drag optimizations a repeatable target and
      highlights style churn as a likely remaining byte-volume issue

2026-05-08: sparse renderer groups runs by style across a frame
    - normal sparse rows now collect changed runs across the whole frame and
      render all runs sharing the same style together
    - this trades some additional cursor moves for far fewer SGR style writes
      when an update alternates between background-clearing and foreground
      drawing, which is common while moving dialogs/windows
    - synthetic one-cell dialog move now measures:
      - 189 bytes written
      - 24 sparse cell updates
      - 18 cursor moves
      - 2 style writes
      - 24 glyph writes
    - this is a measured byte-volume win over the 290-byte baseline despite
      the higher cursor-move count

2026-05-08: ANSI renderer now shortens cursor movement like FV
    - added a transient renderer output-cursor tracker separate from the
      application/requested text cursor
    - the ANSI backend now emits shorter movement where possible:
      - no movement when already at the target cell
      - carriage return for same-row moves to column 0
      - CR/LF for next-row moves to column 0
      - relative CSI moves for same-row or same-column movement
      - absolute row/column positioning as the safe fallback
    - full repaints now use the initial cursor-home state instead of emitting
      a redundant row-start absolute move for the first row
    - synthetic one-cell dialog move now measures:
      - 172 bytes written
      - 24 sparse cell updates
      - 18 cursor moves
      - 2 style writes
      - 24 glyph writes
    - note on buffering: the ANSI backend already has terminal-output
      double-buffering through retained previous surfaces; a future dirty
      region/composition pass would be a higher-level optimization that
      avoids rebuilding unchanged regions and benefits every output driver

2026-05-08: root now retains the composed logical surface
    - added a `Root`-level composed-surface cache so repeated renders of an
      unchanged retained tree can hand the previous logical `Surface` to the
      output driver instead of clearing and redrawing every widget
    - `Application::render_with_output` now uses the cached root surface path
      before calling the selected output driver
    - root mutations conservatively dirty the cache:
      - theme/command/focus/status/menu/child/modal changes
      - public status/progress/gauge/editor-tab updates
      - dispatched input events
      - periodic updates only when the tree actually contains live
        clock/timer-style widgets
    - terminal resize fully drops the cached surface because dimensions and
      root-relative layout assumptions change
    - this is not yet fine-grained dirty rectangles; it is the first
      higher-level optimization seam above the backend diff renderer
    - added regression tests for theme invalidation and resize cache dropping

2026-05-08: root render cache now supports damage-region patching
    - added conservative `Root` damage tracking on top of the composed-surface
      cache
    - routed keyboard, mouse, and command delivery records the affected
      top-level widget bounds before and after handling, expands them for
      shadows, clips to the root, and redraws only those regions into the
      retained composed surface
    - focus changes also damage the old/new focused widget and the status line
      so focus markers and help text repaint without forcing a full root
      redraw
    - structural paths still use full invalidation:
      - terminal resize drops the cached surface completely
      - theme/command/menu/popup/modal/child/status changes keep the safe
        whole-root path for now
    - `Root::render_into` now delegates to a clipped render-region helper, so
      the same drawing order is used by full redraws and damaged patches
    - added a regression test that moves a window by keyboard command, applies
      only cached damage patches, and compares the result against a fresh full
      render

2026-05-08: cached root damage is coalesced before redraw
    - damage rectangles are now sorted and merged before patching the retained
      composed surface
    - overlapping regions and side-touching regions are redrawn once instead
      of replaying multiple clipped widget passes over the same cells
    - diagonal corner-only contact is intentionally not merged, because that
      can create avoidable redraw area between unrelated damages
    - added a regression test for overlapping plus side-touching damage
      coalescing while preserving a separate distant rectangle

2026-05-08: root render-cache tests can observe rebuild/damage behavior
    - added a private test-only observer path around the cached root render
      helper so tests can assert whether a frame:
      - rebuilt the whole composed surface
      - reused the cached surface unchanged
      - patched coalesced damage regions
    - normal `render_cached_with` uses a const-generic false observer path, so
      metric collection does not add work to production rendering
    - added a regression test covering:
      - initial full rebuild
      - unchanged cached reuse
      - keyboard window move producing one coalesced 13x5 damage region after
        shadow expansion

2026-05-11: emoji terminal-cell width is centralized
    - Alacritty exposed a real regression after the renderer performance work:
      emoji rows could shatter horizontally when the renderer advanced by
      `unicode-width` width 1 for a sequence that the terminal painted as a
      two-cell glyph
    - added `core::terminal_cell_width` as the shared width rule for:
      - `Surface::write_text`
      - input/editor grapheme-cell layout
      - ANSI renderer cursor advancement and wide-row detection
    - the rule still uses `unicode-width` as the baseline, but treats common
      terminal-wide emoji sequences as width 2:
      - ZWJ emoji such as face-in-clouds
      - regional-indicator flags
      - keycap sequences
      - variation-selector/tag/skin-tone emoji sequences
    - added tests for country flags, rainbow flag, keycaps, ZWJ emoji,
      `write_text` advancement, and ANSI wide-row repaint handling for emoji
      sequences
    - follow-up correction: emoji-like graphemes now force width 2 before
      consulting `unicode-width`, because terminals still reserve an emoji
      slot even when the active font lacks the actual glyph and displays a
      fallback placeholder
    - keycap sequences are explicitly classified as emoji-width rather than
      relying on `unicode-width` to infer them
    - screenshot follow-up: logical width 2 is not sufficient when a terminal
      renders a missing-font emoji fallback but advances its real cursor by 1
    - ANSI row rendering now keeps the fast streamed path for plain
      single-width rows, but wide/emoji rows use absolute cursor positioning
      before each drawn cell and then mark the output cursor unknown
    - this makes emoji rows robust against terminal/font cursor-advance
      disagreement at the cost of extra cursor moves only on those rows

2026-05-11: edit-window command state no longer disables globals
    - focused file-backed `EditWindow` now reports command state only for
      editor/file/window commands it owns
    - unrelated global commands fall back to the root command set instead of
      receiving an explicit `false` from the edit-window body
    - this matches FV's command-set model, where editors enable their own
      commands such as save/cut/copy/paste without disabling app-level commands
      like quit
    - added a regression test that focuses a file-backed edit window and
      verifies both `CM_SAVE` and an unrelated global command remain enabled
    - audited standard composite dialogs after this fix:
      - list dialog
      - color dialog
      - special-character/emoji dialog
      - file dialog
      - change-directory dialog
      - command palette
    - these already return no command opinion for unrelated globals; added a
      broad regression test that focuses each one and verifies global quit plus
      an unrelated global command remain enabled
  - wired FV-style `CM_NEXT` / `CM_PREV` window cycling:
    - the default command set no longer hard-disables those commands
    - window-shell command checks now include next/previous alongside
      close/zoom/resize
    - command execution reuses the existing F6 top-level focus traversal
    - modal views consume next/previous as no-ops so the command cannot escape
      the modal subtree
    - added regressions for command-driven cycling, non-window focus disabling,
      and modal confinement
  - matched FV's `ofTopSelect` window activation behavior:
    - top-level activation now brings the selected view to the front of the
      z-order stack
    - mouse activation and `Root::set_focus` both float the activated view
    - F6 / `CM_NEXT` / `CM_PREV` keep traversal order separate from visual
      z-order so Shift-F6 continues through all top-level views instead of
      toggling between the two most recently activated views
    - added regressions for mouse activation, programmatic focus activation,
      and the existing F6/command traversal expectations
  - exposed window cycling in the `hello_window` demo:
    - added a `Window` menu with `Next` / `Previous` entries wired to
      `CM_NEXT` / `CM_PREV`
    - added compact status-line entries for the same commands so their enabled
      state can be checked visually while manually testing
    - kept F6 / Shift-F6 as the displayed shortcuts for those demo commands
    - expanded the same demo menu/status coverage to `CM_CLOSE`, `CM_ZOOM`,
      and `CM_RESIZE` using FV's standard Alt+F3, F5, and Ctrl+F5 shortcuts
    - fixed status-line close for dialog shells to mirror FV: `CM_CLOSE` on a
      dialog-like top-level view now produces `CM_CANCEL`, matching the dialog
      frame close icon
    - added regressions showing status-line F5 zooms the focused window and
      status-line Ctrl+F5 enters keyboard size/move mode
    - terminal input now also accepts rxvt-style Ctrl+F5 as `Esc [15^`; if
      physical F5 still does not trigger zoom, the next diagnostic step is
      `FVISION_TRACE_INPUT=1` to capture the actual bytes the terminal emits
    - follow-up trace showed plain F5 already arrived correctly as
      `Esc [15~` / `KeyCode::Function(5)` after clicking the blue edit window,
      so the remaining problem was command routing rather than decoding
    - `Root` now handles FV's standard window keys directly:
      - Alt+F3 => `CM_CLOSE`
      - F5 => `CM_ZOOM`
      - Ctrl+F5 => `CM_RESIZE`
    - these key routes still go through `handle_command_output`, so the normal
      command-enabled/window-focus checks are preserved; they no longer depend
      on the current demo status line or menu definition
    - Root-level standard key handling is intentionally scoped to focused
      `Window`/`EditWindow` shells, except Alt+F3 is also allowed for dialog
      shells so it can become `CM_CANCEL`; this avoids stealing Ctrl+F5 from
      dialog keyboard-move handling
    - status-line command dispatch now preserves "consumed" separately from
      "command bubbled out", so internal commands such as F5 zoom do not fall
      through and execute a second time via the Root-level standard-key route
    - `reset_menu_state` no longer invalidates the whole render cache when no
      menu popup/bar is active; this keeps cached-damage movement tests on the
      fast path for direct window commands
    - added regressions for bare F5 zoom and bare Ctrl+F5 keyboard resize on a
      focused window without any status-line or menu hotkey installed
    - temporary diagnostic hooks for Ctrl+F2/F2 were removed again after manual
      testing showed macOS intercepts Ctrl+F2 globally and plain F2 reaches the
      app normally outside editor-owned focus

2026-05-14: FV-style tile/cascade window commands
    - `Root` now consumes `CM_TILE` and `CM_CASCADE` as internal window
      management commands, matching FV's application/desktop command split
    - tile/cascade apply only to ordinary top-level `Window` and `EditWindow`
      shells; dialog-family views are intentionally left in place
    - `Window::locate` and `EditWindow::locate` clear zoom/drag state and
      resync hosted scrollbars after layout changes
    - tile uses the FV `MostEqualDivisors`/divider-style integer layout, with
      a columns-first default for the Rust demo/runtime
    - cascade lays out tileable windows from the desktop origin with one-cell
      diagonal offsets and skips the operation if the desktop is too small for
      the minimum window size
    - the `hello_window` demo's Window menu now exposes `Tile` and `Cascade`
    - added regressions for:
      - tile rearranging only top-level windows
      - cascade rearranging only top-level windows
      - tiled `EditWindow` resizing its hosted editor body/scrollbars

2026-05-14: FV-style close-all window command
    - `Root` now consumes `CM_CLOSE_ALL` as an internal window-management
      command when no modal child is active
    - close-all removes only ordinary top-level `Window` and `EditWindow`
      shells; dialog-family views are preserved
    - focus, pointer capture, and the stable top-level focus order are cleaned
      up after removed windows
    - while a modal child is active, close-all is consumed as a no-op so it
      cannot remove background windows during modal interaction
    - the `hello_window` demo's Window menu now matches FV's standard ordering:
      Tile, Cascade, Close all, separator, Size/Move/Zoom/Next/Previous/Close
    - added regressions for close-all preserving dialogs and for modal no-op
      behavior

2026-05-16: FV-style window list helper
    - added `WindowListEntry`, `WindowListCaptions`, and `WindowListResult`
      for a typed Rust API around FV's `CM_WINDOW_LIST`
    - `Root::top_level_window_entries` returns ordinary top-level
      `Window`/`EditWindow` shells in stable traversal order and excludes
      dialog-family views
    - `Root::activate_top_level_window` focuses and raises a top-level
      window/edit-window by id
    - `Application::window_list_with_drivers` opens a modal `ListDlg`, maps
      the selected row back to a window id, and activates the chosen window
    - `Application::window_list_with_drivers_and_captions` and
      `window_list_with_captions` allow applications to translate the dialog
      title/label consistently with other standard dialogs
    - the `hello_window` demo's Window menu now includes `Window List`, wired
      to `CM_WINDOW_LIST`
    - added regressions for:
      - Root window-list entries excluding dialogs and preserving stable order
      - activating a listed top-level window
      - modal Window List selecting and activating a window
      - no-window result without opening a modal dialog

2026-05-16: FV-style hide window command
    - ordinary top-level `Window` and `EditWindow` shells now have a hidden
      state, exposed through `Window::hide`, `Window::show`, and
      `Window::is_hidden`
    - `Root` consumes `CM_HIDE` for the focused ordinary top-level window,
      removes it from rendering, hit testing, focus traversal, command routing,
      tile/cascade layout, and pointer capture, then moves focus to the
      topmost remaining visible view
    - hidden windows are intentionally kept in the retained tree and still
      appear in `Root::top_level_window_entries`, so the Window List helper can
      reactivate and show them again
    - close-all still removes hidden ordinary windows, matching the idea that
      hidden windows are present but not visible
    - the `hello_window` demo's Window menu now includes `Hide`
    - added regressions for:
      - hiding the active window and moving focus
      - tile skipping hidden windows
      - F6-style top-level traversal skipping hidden windows
      - Window List activation restoring a hidden window

2026-05-16: Modal rendering after hidden-window support
    - fixed a regression where modal dialogs such as Window List and
      MessageBox visually hid all other top-level views
    - rendering now draws all non-hidden children, while focus, hit testing,
      and command routing still use the modal-confined active-child iterator
    - added a regression proving a modal child does not erase a background
      window during rendering

2026-05-16: Keyboard size/move polish
    - keyboard size/move now records the original zoom state as well as the
      original bounds, so `Esc` truly cancels back to the pre-drag state
    - cancelling keyboard size/move resyncs standard-scrollbar bindings after
      restoring bounds
    - dialogs still use Ctrl+F5 as keyboard move mode, but Shift+arrow no
      longer resizes them because dialog frames have no grow control
    - Ctrl+Up/Ctrl+Down now match Ctrl+Left/Ctrl+Right by moving eight cells;
      Ctrl+Shift+Up/Down resize vertically by eight cells for sizeable windows
    - added regressions for:
      - dialog keyboard move ignoring resize gestures
      - Ctrl+arrow movement in both axes
      - Ctrl+Shift+arrow resizing in both axes
      - `Esc` restoring zoom state after keyboard resize/move

2026-05-16: Numbered window activation
    - added `Window::number`, `EditWindow::number`, and
      `Root::activate_top_level_window_number` around the existing
      `Window::with_number(1..9)` drawing metadata
    - `Alt+1` through `Alt+9` now activate and raise the visible ordinary
      top-level window/edit-window with that number
    - hidden numbered windows are intentionally not restored by `Alt+digit`;
      Window List remains the explicit restore path for hidden windows
    - modal dialogs continue to block numbered-window activation, matching the
      rest of the modal command model
    - added regressions for:
      - activating a numbered window through the public root helper
      - `Alt+digit` activation and raise behavior
      - hidden numbered windows staying hidden on `Alt+digit`
      - modal dialogs ignoring `Alt+digit`

2026-05-16: Window command enabled-state polish
    - root-level command availability now knows about modal state and ordinary
      top-level window counts instead of defaulting desktop/window-manager
      commands to enabled
    - `Tile` and `Cascade` require at least one visible ordinary
      `Window`/`EditWindow`
    - `Close all` and `Window List` require at least one retained ordinary
      window, so hidden windows still keep restore/cleanup commands available
    - `Hide` requires focus inside a visible ordinary window/edit-window; it is
      disabled for dialogs and hidden windows
    - modal dialogs disable desktop/window-manager commands behind them,
      including tile/cascade/close-all/window-list/close/hide/zoom/resize/F6
    - nonmodal dialogs still allow desktop layout commands, and `Close`
      remains enabled so the existing dialog-close-to-cancel path keeps working
    - added regressions for:
      - no-window command disabling
      - hidden-only window state
      - focused nonmodal dialog command state
      - modal command blocking

2026-05-16: Hidden marker in Window List
    - `WindowListEntry` now carries a `hidden` flag so applications can tell
      whether the selected/restored window was hidden before activation
    - `WindowListCaptions` gained `hidden_marker`, defaulting to ` [hidden]`,
      plus `with_hidden_marker` for localization/custom wording
    - `Application::window_list_with_drivers_and_captions` appends the marker
      only to hidden window labels while keeping the returned entry title
      unchanged
    - selecting a hidden entry still restores it through
      `Root::activate_top_level_window`
    - added regressions for hidden entry metadata, rendered marker text, and
      selecting/restoring a hidden window from Window List

2026-05-16: Window command UI disabled-state coverage
    - added menu/status rendering regressions proving the visible command
      surfaces use the same runtime availability checks as command dispatch
    - Window menu rows now have coverage for disabled desktop commands when no
      ordinary windows exist
    - Window menu rows now have mixed-state coverage where nonmodal dialog
      focus disables `Hide` but leaves desktop layout commands enabled
    - status-line window command items now have mixed-state coverage for the
      same dialog-focus scenario

2026-05-16: Command palette window-command polish
    - the demo command palette now includes the ordinary Window-menu actions
      for tile, cascade, close all, window list, hide, close, zoom, and
      size/move
    - selected root window commands from the demo palette now dispatch through
      `Root::handle_event(Event::Command(...))` instead of being swallowed by
      the demo-only command handler
    - `Window List` still uses the modal helper path so hidden windows can be
      restored with the same captions/result behavior as the menu/status item
    - added an application-level regression proving the command palette filters
      FV window-manager commands from the pre-modal root state, e.g. hidden-only
      windows keep `Window List` visible while filtering out `Tile`

2026-05-16: Command palette entries from command surfaces
    - added `Root::command_palette_entries` and
      `Application::command_palette_entries` to derive palette entries from the
      installed menu bar plus the active status-line definition
    - added `Application::command_palette_from_surfaces` as a convenience
      builder for the standard modal command palette flow
    - menu-derived labels now include their menu path, e.g. `Window / Tile`, so
      filtering by a menu name remains deterministic without broadening keyword
      matching globally
    - static disabled menu/status items are skipped during extraction; dynamic
      command availability is still applied by
      `Application::command_palette_with_drivers` before the modal opens
    - added `CommandPalette::with_entries` so applications can append custom
      commands that do not live in menu/status chrome
    - switched `hello_window` to derive its palette from the real command
      surfaces and filter out only the palette command itself to avoid recursive
      self-launching

2026-05-16: Command palette short/full path display
    - `CommandPaletteEntry` now keeps a short label plus an optional full label
      for menu-derived paths
    - menu/status extraction now uses short command captions by default while
      still storing the full menu path for filtering and optional display
    - the command palette dialog gained a `Full command path` checkbox, off by
      default, which switches the list between short captions and full menu
      paths without changing the selected command
    - added `CommandPalette::with_full_command_path(bool)` for callers that
      want to open the palette with full-path display preselected
    - command filtering now checks both short and full labels so queries like
      `window` still find all Window-menu commands even when the compact display
      mode is active
    - command palette default height is now taller so the display-options label
      and related checkboxes sit below the command list with breathing room

2026-05-16: Command palette extraction options
    - added `CommandPaletteOptions` with builder-style switches for menu
      inclusion, status-line inclusion, static-disabled entry inclusion, and
      initial full-path display
    - `Root::command_palette_entries` and `Application::command_palette_entries`
      remain default wrappers for the current menu+status, skip-static-disabled,
      short-label behavior
    - added `command_palette_entries_with_options` on both `Root` and
      `Application`
    - added `Application::command_palette_from_surfaces_with_options`, which
      also applies the requested initial full-path checkbox state
    - exported `CommandPaletteOptions` through the prelude for application code

2026-05-17: Command palette hotkey display option
    - `CommandPaletteEntry` now carries an optional hotkey label in addition to
      short and full command labels
    - menu-derived entries use the menu item's advertised shortcut label, while
      status-line-derived entries format their `KeyEvent` into labels such as
      `F2`, `Alt+B`, or `Ctrl+O`
    - hotkeys remain searchable keywords regardless of whether they are visible
      in the list
    - added `CommandPaletteOptions::with_hotkeys(bool)` and
      `CommandPalette::with_hotkeys(bool)` so generated palettes can display
      rows like `Message Box    Alt+B` or
      `File / Samples / Message Box    Alt+B`
    - command-surface extraction now merges metadata for duplicate commands, so
      a menu-derived entry can pick up a status-line hotkey instead of losing it
      during deduplication
    - command palette display options now include two checkboxes:
      `Full command path` and `Show hotkeys`; both default to unchecked
    - the display-options section label was renamed to `Display options`
    - `hello_window` keeps hotkey metadata available but opens with `Show
      hotkeys` unchecked, so hotkey visibility can be toggled manually in the
      demo

2026-05-17: Command palette dispatch helpers
    - added `CommandPaletteDispatchResult` to distinguish selected commands
      that were consumed by the retained root from commands that bubbled back
      to application code
    - added `Application::dispatch_command_palette_with_drivers` and
      `Application::dispatch_command_palette` for apps that want the standard
      "open palette, select command, route through normal command handling"
      flow in one call
    - added surface-derived dispatch helpers so applications can derive the
      palette from menu/status command surfaces and dispatch the result without
      manual result plumbing
    - selected root/window-manager commands are dispatched through
      `Root::handle_event(Event::Command(...))`; app-specific commands return
      `Bubbled(command)` so callers can handle them with their existing command
      switch
    - the demo command palette now uses the dispatch helper, keeping root
      commands automatic while forwarding bubbled demo commands to
      `handle_demo_command`
    - added regression tests for consumed root commands, bubbled custom
      commands, and bubbled menu-derived surface commands

2026-05-17: Command action registry started
    - added `CommandAction` as Rust-native command metadata:
      command id, short label, optional full path/full label, optional hotkey
      key+label, optional status hint, help context, keywords, and static
      enabled state
    - added `ActionRegistry` as a small ordered command metadata collection
      with duplicate-command metadata merging
    - action registries can now produce command-palette entries directly,
      respecting `CommandPaletteOptions::include_static_disabled`
    - `Root::command_palette_entries_with_actions` builds entries from the
      installed menu/status surfaces and then supplements them from an action
      registry; surface labels keep precedence, registry metadata fills missing
      full labels, hotkeys, and keywords, and registry-only commands are
      appended
    - `Application` gained helpers for building and dispatching command
      palettes from actions alone or from menu/status surfaces plus actions
    - the demo command palette now supplements its existing menu/status-derived
      entries with a small action registry for extra command metadata, without
      replacing the visible menu/status definitions yet
    - added regressions for direct registry palette generation, disabled action
      filtering, surface+registry merging, and action-backed dispatch

2026-05-17: Action registry status-line generation
    - `CommandAction` now has an optional compact status label separate from
      its command-palette/menu label
    - `CommandAction::status_item` converts actions with real hotkeys into
      `StatusItem`s; actions without a `KeyEvent` intentionally produce no
      status item
    - action-derived status items preserve static disabled state, so disabled
      actions remain visible/disabled when placed on the status line and do
      not dispatch
    - `ActionRegistry::status_items` and `ActionRegistry::status_def` build
      ordered status-line entries from selected command ids
    - `StatusDef::from_actions` supports direct construction from action
      references, and `StatusItem` / `StatusDef` now expose read-only accessors
      for application/testing code
    - the demo status line now derives the Message Box and Special Chars
      entries from the action registry while leaving the rest of the manual
      status-line API unchanged
    - added regressions for status item generation, no-hotkey behavior,
      selected-command ordering, and disabled action shortcut suppression

2026-05-17: Action registry menu generation
    - added `MenuPathItem` so command actions can describe where they belong
      in generated menu trees while preserving submenu help contexts
    - `CommandAction` now carries optional menu path metadata and can produce
      a `MenuItem` with command id, help context, static enabled state, and
      advertised hotkey metadata
    - `ActionRegistry::menu_items` folds selected actions into nested
      `MenuItem` trees, reusing existing submenu nodes when multiple actions
      share a path
    - `ActionRegistry::menu_bar` wraps generated menu items in a `MenuBar`
      for applications that want a fully action-derived menu surface
    - `MenuItem` now exposes read-only accessors for text, help context,
      enabled state, hotkey label, command id, and submenu children so
      generated surfaces can be tested and inspected without reaching into
      private fields
    - the demo's File/Samples menu now uses action-generated menu items for
      Message Box, Special Chars, and Inspect Saved Text while keeping the rest
      of the mixed manual menu tree intact
    - added regressions for action-to-menu-item metadata, nested action menu
      generation, and command-palette full labels seeded from menu paths

2026-05-17: Action registry status hints
    - `ActionRegistry::hint_for_context` now returns a command action's
      `status_hint` by matching its help context
    - `ActionRegistry::hint_for_context_or_else` provides the composable
      action-first/fallback-second lookup shape applications need while keeping
      fallback providers simple
    - `StatusLine` can now carry optional action hints with
      `with_action_hints`; feedback still has highest priority, action hints
      are checked next, and the existing `StatusHintProvider` remains the
      fallback for non-action widget contexts
    - the demo status line now uses the action registry for the Message Box,
      Special Chars, and Inspect Saved Text help-context hints; those entries
      were removed from the manual `hint_for_context` match
    - added regressions for registry hint lookup, fallback lookup, action hints
      taking precedence over the fallback provider, and feedback taking
      precedence over action hints

2026-05-17: Demo File/Samples actions consolidated
    - expanded `demo_actions()` so the real File/Samples demo commands are
      described as command actions instead of split across menu items,
      command-palette metadata, status hints, and status-line snippets
    - added a small `sample_action` helper to keep common File/Samples path
      metadata readable
    - added `sample_menu_items`, which generates the real sample commands from
      the action registry and then appends the intentionally manual FV cascade
      visual-test submenu/items
    - File/Samples menu entries for Input Box, File Dialog, Save As, Change
      Dir, Timed Msg Box, List Dialog, Colors, Command Palette, and Save File
      Editor are now action-derived alongside the earlier Message Box, Special
      Chars, and Inspect Saved Text entries
    - the action registry now supplies the status hints for the whole real
      File/Samples command group; those help contexts were removed from the
      demo's fallback `hint_for_context` match
    - this migration exercises the action API as a realistic command group
      while keeping the intentionally odd/manual FV comparison menu items out
      of the action registry
    - follow-up correction: because the demo still wraps the generated command
      items in a manual `File / Samples` submenu, `sample_menu_items` now emits
      action-generated leaf `MenuItem`s directly instead of asking the registry
      to generate a nested `Samples` submenu, avoiding `File / Samples /
      Samples`

2026-05-17: Action API naming cleanup
    - renamed the ambiguous `CommandAction::with_path` builder to
      `with_full_label_path` so command-palette display paths are not confused
      with menu placement paths
    - added `ActionRegistry::menu_leaf_items` for callers that already own the
      submenu/container and only need action-generated command rows
    - kept `ActionRegistry::menu_items` as the nested tree builder that honors
      each action's `menu_path`
    - the demo's `sample_menu_items` now uses `menu_leaf_items`, making the
      intended mixed manual/generated menu shape explicit

2026-05-17: Action command-palette helper defaults
    - aligned action-backed `Application` command-palette helpers with the
      existing surfaces helper naming pattern
    - short action helper names now use `CommandPaletteOptions::default()`
      instead of forcing every caller to pass options:
      `command_palette_entries_from_actions`,
      `command_palette_entries_with_actions`,
      `command_palette_from_actions`,
      `command_palette_from_surfaces_and_actions`, and the matching dispatch
      helpers
    - explicit configuration variants now carry `with_options` in the name,
      including `command_palette_from_actions_with_options` and
      `command_palette_from_surfaces_and_actions_with_options`
    - helper variants that also accept caller-provided drivers use the more
      explicit `with_options_and_drivers` suffix when both knobs are present
    - surface dispatch helpers were brought into the same shape:
      `dispatch_command_palette_from_surfaces` now uses default options, while
      `dispatch_command_palette_from_surfaces_with_options` exposes the
      configurable built-in-driver form

2026-05-17: Demo action-registry regression coverage
    - added example-local tests for the `hello_window` action-backed Samples
      menu shape
    - locked that the real File/Samples action items are emitted as leaf
      commands inside the existing manual Samples submenu, preventing another
      accidental `File / Samples / Samples` nesting regression
    - locked that action metadata still carries command-palette full labels
      such as `File / Samples / Message Box`
    - locked that migrated sample command hints now come from `demo_actions`
      instead of the fallback `hint_for_context` match

2026-05-17: Widgets action module extracted
    - split the command action registry, command-palette action options, and
      menu-path metadata out of the giant `src/widgets/mod.rs` into
      `src/widgets/actions.rs`
    - kept `widgets/mod.rs` as the public facade by re-exporting
      `ActionRegistry`, `CommandAction`, `CommandPaletteOptions`, and
      `MenuPathItem`, so existing application imports keep working
    - left command-palette merge helpers internal to the `widgets` module tree
      with `pub(super)` visibility; this keeps the current retained-root
      aggregation path working without widening the public API
    - this is intended as a purely mechanical readability refactor with no
      behavior change

2026-05-17: Widgets menu module extracted
    - split the retained menu bar, menu item model, popup menu stack, popup
      dispatch enums, and menu sizing/navigation helpers out of
      `src/widgets/mod.rs` into `src/widgets/menu.rs`
    - kept `MenuBar` and `MenuItem` re-exported from `widgets` so application
      code still imports them exactly as before
    - kept popup/menu dispatch internals restricted to the `widgets` module
      tree with `pub(super)` visibility; no new public API was added for the
      extraction
    - left shared marked-text helpers such as `draw_menu_text`,
      `marked_text_width`, and `text_mnemonic` in `widgets/mod.rs` for now
      because they are used by many non-menu controls

2026-05-17: Widgets status-line module extracted
    - split `StatusItem`, `StatusDef`, `StatusHintProvider`, and `StatusLine`
      out of `src/widgets/mod.rs` into `src/widgets/status.rs`
    - kept the status-line public types re-exported from `widgets`, preserving
      the existing application-facing import path
    - kept rendering, dispatch, palette aggregation, and hint lookup helpers
      restricted to the `widgets` module tree with `pub(super)` visibility
    - left the shared marked-text drawing helper in `widgets/mod.rs` because
      it is still used by status lines, menus, buttons, labels, and other
      controls

2026-05-17: Widgets scrollbar module extracted
    - split standard scrollbar orientation/options plus the internal
      `StandardScrollBar` implementation out of `src/widgets/mod.rs` into
      `src/widgets/scrollbar.rs`
    - kept `ScrollBarOrientation` and `StandardScrollBarOptions` re-exported
      from `widgets`, preserving the current application-facing API
    - kept the scrollbar implementation private to the `widgets` module tree
      with `pub(super)` access for existing window, list, editor, scroll-area,
      and test code
    - this remains a mechanical extraction; direct internal reads of scrollbar
      value/context/drag state were preserved rather than redesigned in this
      slice

2026-05-17: Widgets event/feedback module extracted
    - split internal `EventResult`, public `Feedback`/`FeedbackLevel`, and
      internal `FeedbackUpdate` out of `src/widgets/mod.rs` into
      `src/widgets/events.rs`
    - kept `Feedback` and `FeedbackLevel` re-exported from `widgets`, so the
      application-facing API remains unchanged
    - kept `EventResult` and `FeedbackUpdate` internal to the `widgets` module
      tree; status-line dispatch and widget routing still use the same result
      model without exposing it as public API
    - this extraction intentionally leaves `WidgetId`, help contexts,
      validators, and history popup data in `widgets/mod.rs` for later,
      smaller slices

2026-05-17: Widgets identity/context module extracted
    - split `WidgetId`, `ButtonRole`, `HelpContext`, `HistoryId`, and
      `HC_NO_CONTEXT` out of `src/widgets/mod.rs` into
      `src/widgets/identity.rs`
    - kept all of these types/constants re-exported from `widgets`, preserving
      the current application-facing import path
    - the already-extracted action, menu, status, and event modules continue
      to consume these names through the `widgets` facade
    - validators, history popup data, and concrete controls remain in
      `widgets/mod.rs` for later slices

2026-05-17: Widgets validator module extracted
    - split `ValidationResult`, the built-in `InputValidator` family, and the
      internal picture-validation engine out of `src/widgets/mod.rs` into
      `src/widgets/validators.rs`
    - kept the public validator API re-exported from `widgets`, preserving the
      current application-facing import path
    - kept the parser/engine and validation/apply helpers restricted to the
      `widgets` module tree with `pub(super)` visibility; no new public API
      was added for this extraction
    - this is intended as a mechanical readability refactor with no behavior
      change

2026-05-17: Widgets history popup module extracted
    - split `HistorySpec`, `DropDownPopupData`, `PopupTarget`,
      `HistoryViewer`, and `HistoryWindow` out of `src/widgets/mod.rs` into
      `src/widgets/history.rs`
    - kept `HistoryViewer` and `HistoryWindow` re-exported from `widgets`,
      preserving the current application-facing import path
    - kept popup routing data and history-window interaction state restricted
      to the `widgets` module tree with `pub(super)` visibility, matching the
      old `Root` integration without adding public API
    - this is intended as a mechanical readability refactor with no behavior
      change

2026-05-17: Widgets color-field module extracted
    - split the color-dialog palette field metadata, theme-style accessors,
      and small RGB/style helpers out of `src/widgets/mod.rs` into
      `src/widgets/color_fields.rs`
    - kept all of these helpers private to the `widgets` module tree because
      they are implementation details of the current palette editor rather
      than application-facing API
    - left `ColorDialog` itself in `widgets/mod.rs`; this slice only moves
      the dense field table and helper methods so the dialog can be extracted
      later with less noise
    - this is intended as a mechanical readability refactor with no behavior
      change

2026-05-17: Widgets command-state module extracted
    - split sparse command-set helpers and command classification predicates
      out of `src/widgets/mod.rs` into `src/widgets/commands.rs`
    - kept the helpers private to the `widgets` module tree with `pub(super)`
      visibility because they are internal plumbing for command enablement and
      widget routing, not application-facing API
    - this keeps the post-u32 command-id machinery in one focused place and
      makes later command/accelerator cleanup easier
    - this is intended as a mechanical readability refactor with no behavior
      change

2026-05-17: Widgets visual helper module extracted
    - split shared visual plumbing out of `src/widgets/mod.rs` into
      `src/widgets/visuals.rs`: `Themed`, frame visual state, drag
      interaction state, shadow overlay drawing, and top-level origin clamping
    - kept the module private to the `widgets` tree with `pub(super)`
      visibility because these are implementation details used by many
      controls and shells, not application-facing API
    - left concrete window/dialog/control implementations in `widgets/mod.rs`;
      this slice only moves common support machinery
    - this is intended as a mechanical readability refactor with no behavior
      change

2026-05-17: Widgets text helper module extracted
    - split marked/hotkey text rendering helpers and DOS `ColoredText`
      attribute-to-style mapping out of `src/widgets/mod.rs` into
      `src/widgets/text.rs`
    - kept these helpers private to the `widgets` module tree because they are
      shared rendering utilities used by menus, status lines, labels, tabs,
      buttons, and `ColoredText`
    - preserved the existing child-module access path by importing the helpers
      into the `widgets` facade; no application-facing API was added
    - this is intended as a mechanical readability refactor with no behavior
      change

2026-05-17: Widgets progress bar module extracted
    - split the Rust-extension `ProgressBar` control out of
      `src/widgets/mod.rs` into `src/widgets/progress.rs`
    - kept `ProgressBar` re-exported from `widgets`, preserving the current
      application-facing import path
    - kept its render/theme/hit-test/update hooks restricted to the `widgets`
      module tree with `pub(super)` visibility so `WidgetNode` and `Root`
      continue to route it exactly as before
    - left the FV-style gauge family in `widgets/mod.rs`; it shares a separate
      `GaugeState` and will be a cleaner follow-up slice
    - this is intended as a mechanical readability refactor with no behavior
      change

2026-05-17: Widgets gauge module extracted
    - split `GaugeState`, `Gauge`, `PercentGauge`, `BarGauge`, `ArrowGauge`,
      and `SpinnerGauge` out of `src/widgets/mod.rs` into
      `src/widgets/gauges.rs`
    - kept the public gauge controls re-exported from `widgets`, preserving
      the current application-facing import path
    - replaced the old `WidgetNode` direct access to `gauge.state` with
      `pub(super)` `set_current` hooks on each gauge type, keeping mutable
      gauge state encapsulated inside the gauge module
    - this is intended as a mechanical readability refactor with no behavior
      change

2026-05-17: Widgets display text module extracted
    - split `StaticText`, `ParamTextArg`, `ParamText`, and `ColoredText` out of
      `src/widgets/mod.rs` into `src/widgets/display_text.rs`
    - kept the public text controls re-exported from `widgets`, preserving the
      current application-facing import path
    - moved static text wrapping and `ColoredText` DOS/RGB style selection with
      the controls, while leaving shared grapheme/editor helpers in
      `src/widgets/mod.rs` for now
    - kept draw/theme hooks restricted to the `widgets` module tree with
      `pub(super)` visibility so `WidgetNode` dispatch remains unchanged
    - this is intended as a mechanical readability refactor with no behavior
      change

2026-05-17: Widgets status view module extracted
    - split `StatusText`, `AppStatusText`, `ClockView`, and the shared local
      time formatting helper out of `src/widgets/mod.rs` into
      `src/widgets/status_views.rs`
    - kept the public status/clock view controls re-exported from `widgets`,
      preserving the current application-facing import path
    - kept the clock helper private to the `widgets` module tree and re-used it
      from the menu bar clock path, avoiding duplicate time formatting logic
    - kept draw/theme/update hooks restricted to the `widgets` module tree with
      `pub(super)` visibility so `WidgetNode` dispatch remains unchanged
    - this is intended as a mechanical readability refactor with no behavior
      change

2026-05-17: Widgets label module extracted
    - split the linked/mnemonic `Label` control out of `src/widgets/mod.rs`
      into `src/widgets/label.rs`
    - kept `Label` re-exported from `widgets`, preserving the current
      application-facing import path
    - replaced the remaining internal direct label-bounds mutations with a
      narrow `pub(super)` `set_width` hook used by localized standard-dialog
      caption updates
    - kept draw/theme/hit-test/mnemonic/mouse hooks restricted to the `widgets`
      module tree with `pub(super)` visibility so `WidgetNode` dispatch remains
      unchanged
    - this is intended as a mechanical readability refactor with no behavior
      change

2026-05-17: Widgets editor indicator module extracted
    - split the editor `Indicator` status gadget out of `src/widgets/mod.rs`
      into `src/widgets/indicator.rs`
    - kept `Indicator` re-exported from `widgets`, preserving the current
      application-facing import path used by `EditWindow::indicator`
    - kept the rendering hook restricted to the `widgets` module tree with
      `pub(super)` visibility so `EditWindow` owns placement and styling
    - this is intended as a mechanical readability refactor with no behavior
      change

2026-05-17: Widgets history trigger module extracted
    - split the linked `History` trigger control out of `src/widgets/mod.rs`
      into `src/widgets/history_trigger.rs`
    - kept `History` re-exported from `widgets`, preserving the current
      application-facing import path used by file/directory dialogs and tests
    - replaced direct pressed-state resets in standard dialogs with a narrow
      `pub(super)` `cancel_pointer_interaction` hook, matching other pressable
      controls
    - kept draw/theme/event/mouse/hit-test/focus hooks restricted to the
      `widgets` module tree with `pub(super)` visibility so `WidgetNode`
      dispatch and popup discovery remain unchanged
    - this is intended as a mechanical readability refactor with no behavior
      change

2026-05-17: Widgets dropdown module extracted
    - split the read-only `DropDown` chooser control out of
      `src/widgets/mod.rs` into `src/widgets/drop_down.rs`
    - kept `DropDown` re-exported from `widgets`, preserving the current
      application-facing import path
    - kept popup-coordination hooks such as `set_selected`,
      `set_text_selection`, and `cancel_pointer_interaction` restricted to the
      `widgets` module tree with `pub(super)` visibility
    - kept draw/theme/event/mouse/hit-test/focus hooks inside the dropdown
      module while leaving popup creation/selection orchestration in
      `WidgetNode`/`Root`
    - this is intended as a mechanical readability refactor with no behavior
      change

2026-05-17: Widgets button module extracted
    - split the core command `Button`, `BrowseButton`, and standard-dialog
      `set_button_label` helper out of `src/widgets/mod.rs` into
      `src/widgets/buttons.rs`
    - kept `Button` and `BrowseButton` re-exported from `widgets`, preserving
      the current application-facing import paths
    - kept button draw/theme/event/mouse/hit-test/mnemonic/disable hooks
      restricted to the `widgets` module tree with `pub(super)` visibility so
      `WidgetNode` and standard dialogs can continue coordinating them
    - retained restricted `label` and `role` field access for existing
      standard-dialog caption and focus-role updates; this keeps the move
      mechanical and leaves a cleaner setter-based API pass for later
    - this is intended as a mechanical readability refactor with no behavior
      change

2026-05-17: Widgets command-control module extracted
    - split `CommandRadioButtons`, `CommandCheckBoxes`, and `CommandIcon` out
      of `src/widgets/mod.rs` into `src/widgets/command_controls.rs`
    - kept the public command controls re-exported from `widgets`, preserving
      the current application-facing import paths
    - kept command wrapper draw/theme/event/mouse/hit-test/focus hooks
      restricted to the `widgets` module tree with `pub(super)` visibility so
      `WidgetNode` dispatch remains unchanged
    - widened the ordinary `RadioButtons`/`CheckBoxes` internal hooks used by
      the command wrappers to `pub(super)`, preserving encapsulation outside
      the `widgets` tree while allowing the new sibling module to delegate
    - this is intended as a mechanical readability refactor with no behavior
      change

2026-05-17: Widgets cluster module extracted
    - split shared `ClusterState`/`ClusterItem` plus `RadioButtons`,
      `CheckBoxes`, and `MultiCheckBoxes` out of `src/widgets/mod.rs` into
      `src/widgets/clusters.rs`
    - kept the public cluster controls re-exported from `widgets`, preserving
      the current application-facing import paths
    - kept draw/theme/event/mouse/hit-test/focus hooks restricted to the
      `widgets` module tree with `pub(super)` visibility so `WidgetNode` and
      command-control wrappers can continue delegating without exposing the
      mechanics outside the crate module
    - kept `CheckBoxes::set_checked` as a restricted hook for the command
      palette display-options control, matching the existing internal update
      path
    - this is intended as a mechanical readability refactor with no behavior
      change

2026-05-17: Widgets file dialog support module extracted
    - split `FileDialogEntry`, `FileInfoPane`, and the pane-specific path/entry
      summary formatting helpers out of `src/widgets/mod.rs` into
      `src/widgets/file_dialog_support.rs`
    - kept `FileInfoPane` re-exported from `widgets`, preserving the current
      application-facing import path
    - kept `FileDialogEntry` and file-info update/render hooks restricted to
      the `widgets` module tree with `pub(super)` visibility because they are
      file-dialog implementation plumbing
    - this is intended as a mechanical readability refactor with no behavior
      change

2026-05-17: Widgets scroll area module extracted
    - split `ScrollArea` and the text `Scroller` control out of
      `src/widgets/mod.rs` into `src/widgets/scroll_area.rs`
    - kept both controls re-exported from `widgets`, preserving the current
      application-facing import paths
    - kept scroll/event/draw/focus hooks restricted to the `widgets` module
      tree with `pub(super)` visibility so `WidgetNode` and root traversal
      dispatch remain unchanged
    - retained restricted child-list access for existing root helper traversal;
      a later dispatch-cleanup pass can replace those direct walks with a
      narrower iterator/hook API
    - this is intended as a mechanical readability refactor with no behavior
      change

2026-05-17: Widgets tab module extracted
    - split `TabPage`, `TabRenderMode`, and the `Tab` container out of
      `src/widgets/mod.rs` into `src/widgets/tab.rs`
    - kept the tab types re-exported from `widgets`, preserving the current
      application-facing import paths
    - kept tab draw/theme/event/focus/command hooks restricted to the
      `widgets` module tree with `pub(super)` visibility so `WidgetNode`
      dispatch remains unchanged
    - retained restricted access to tab bounds, pages, and page children for
      existing root helper traversal and special-character dialog setup; a
      later traversal/API cleanup can replace those direct reads with narrower
      hooks
    - this is intended as a mechanical readability refactor with no behavior
      change

2026-05-17: Widgets Unicode text helper module cleanup
    - moved shared character-index, grapheme-cell, and display-column helpers
      out of `src/widgets/mod.rs` into the existing `src/widgets/text.rs`
      helper module
    - kept the helpers restricted to the `widgets` module tree with
      `pub(super)` visibility because they are implementation support for the
      editor and input-line controls, not public API
    - this prepares the next input-control extraction by giving both the full
      editor and single-line input controls a shared home for terminal-width
      aware Unicode logic
    - this is intended as a mechanical readability refactor with no behavior
      change

2026-05-17: Widgets input module extracted
    - split `InputLine`, `ModalInputLine`, `BrowseInputLine`, `FilterInput`,
      and `InputLong` out of `src/widgets/mod.rs` into
      `src/widgets/input.rs`
    - kept all input controls re-exported from `widgets`, preserving the
      current application-facing import paths
    - kept draw/theme/event/mouse/focus/validation hooks restricted to the
      `widgets` module tree with `pub(super)` visibility so `WidgetNode`,
      standard dialogs, the command palette, and `EditListBox` keep their
      existing behavior
    - retained restricted access to the wrapped `InputLine` internals where
      sibling controls and tests already inspect cursor, selection, style, and
      validation state; a later API cleanup can replace those with narrower
      test/debug hooks
    - this is intended as a mechanical readability refactor with no behavior
      change

2026-05-17: Widgets list module extracted
    - split `ListBox` and `EditListBox` out of `src/widgets/mod.rs` into
      `src/widgets/list.rs`
    - kept both list controls re-exported from `widgets`, preserving the
      current application-facing import paths
    - kept draw/theme/event/mouse/focus/editing hooks restricted to the
      `widgets` module tree with `pub(super)` visibility so `WidgetNode`,
      standard dialogs, popups, color/file dialogs, and tests keep their
      existing behavior
    - retained restricted access to list contents, focus/top-item state,
      scroll offsets, styles, and inline editor state because several standard
      dialogs currently coordinate list state directly; a later cleanup can
      replace those direct field writes with focused setters
    - this is intended as a mechanical readability refactor with no behavior
      change

2026-05-17: Widgets tree module extracted
    - split `TreeViewNode`, `OutlineVisibleEntry`, and `TreeView` out of
      `src/widgets/mod.rs` into `src/widgets/tree.rs`
    - kept `TreeView` and `TreeViewNode` re-exported from `widgets`,
      preserving the current application-facing import paths
    - kept tree draw/theme/event/mouse/focus/scroll hooks restricted to the
      `widgets` module tree with `pub(super)` visibility so `WidgetNode`,
      directory dialogs, and tests keep their existing behavior
    - retained restricted access to tree node fields, visible-entry metadata,
      focus/top-item state, and scroll offsets because directory-tree helpers
      currently coordinate outline contents directly
    - this is intended as a mechanical readability refactor with no behavior
      change

2026-05-17: Widgets message/input dialog module extracted
    - split `MessageBoxCaptions`, `MessageBox`, `InputBoxCaptions`,
      `InputBox`, and shared message-button layout helpers out of
      `src/widgets/mod.rs` into `src/widgets/message_dialogs.rs`
    - kept the public dialog wrappers and captions re-exported from
      `widgets`, preserving current application-facing import paths
    - left `MessageBoxOptions` and `MF_*` flags in `mod.rs` for now because
      the timed-message-box implementation still shares those option
      definitions
    - kept `message_box_buttons`, `centered_button_row_start`, and
      `MessageBoxCaptions::title_for` restricted to the `widgets` module tree
      so the timed dialog cluster can continue using them until it is
      extracted
    - this is intended as a mechanical readability refactor with no behavior
      change

2026-05-17: Widgets list dialog module extracted
    - split `ListDialogCaptions`, `ListDlg`, its private help-context
      constant, and the standard list-dialog button layout helper out of
      `src/widgets/mod.rs` into `src/widgets/list_dialogs.rs`
    - kept `ListDlg` and `ListDialogCaptions` re-exported from `widgets`,
      preserving current application-facing import paths
    - left `ListDialogOptions` and `LD_*` flags in `mod.rs` for now because
      application helpers, examples, and tests still reference those option
      definitions directly
    - kept list-dialog draw/event/focus/command hooks and the button vector
      restricted to the `widgets` module tree so the existing `WidgetNode`
      dispatch and command-state synchronization logic remains unchanged
    - this is intended as a mechanical readability refactor with no behavior
      change

2026-05-17: Widgets color dialog module extracted
    - split `ColorGroupList`, `ColorDialogCaptions`, `ColorDialog`, the
      internal color-apply command, and the color-dialog button layout helper
      out of `src/widgets/mod.rs` into `src/widgets/color_dialogs.rs`
    - kept `ColorDialog`, `ColorDialogCaptions`, and `ColorGroupList`
      re-exported from `widgets`, preserving current application-facing import
      paths
    - kept the color-field table and RGB/style helper logic in
      `src/widgets/color_fields.rs`, imported only by the color-dialog module
      after this slice
    - kept color-dialog draw/event/focus/command hooks and the fields still
      inspected by `WidgetNode` dispatch/tests restricted to the `widgets`
      module tree
    - this is intended as a mechanical readability refactor with no behavior
      change

2026-05-17: Widgets special-character dialog module extracted
    - split the official Unicode special-character parser, official emoji
      parser, `EmojiGrid`, `SpecialCharDialogCaptions`, `SpecialCharDialog`,
      and the picker button layout helper out of `src/widgets/mod.rs` into
      `src/widgets/special_chars.rs`
    - kept `SpecialCharDialog` and `SpecialCharDialogCaptions` re-exported
      from `widgets`, preserving current application-facing import paths
    - moved the emoji-grid cell-width constants into the special-character
      module because they are implementation details of `EmojiGrid`
    - kept the Unicode/emoji parsed data model and picker draw/event/focus
      hooks restricted to the `widgets` module tree so existing `WidgetNode`
      dispatch and regression tests can continue to inspect them
    - this is intended as a mechanical readability refactor with no behavior
      change

2026-05-17: Widgets file dialog module extracted
    - split `FileDialogCaptions`, `FileDialog`, the file-dialog side-button
      builder, wildcard parsing/matching, directory-entry loading, and file
      path normalization helpers out of `src/widgets/mod.rs` into
      `src/widgets/file_dialogs.rs`
    - kept `FileDialog` and `FileDialogCaptions` re-exported from `widgets`,
      preserving current application-facing import paths
    - left `FileDialogOptions` and `FD_*` flags in `mod.rs` for now because
      application helpers, examples, and tests still reference those option
      definitions directly
    - kept path normalization and filename comparison restricted to the
      `widgets` module tree because the file-backed editor and directory tree
      still share those helpers
    - kept file-dialog draw/event/focus/command hooks and the fields still
      inspected by `WidgetNode` dispatch/tests restricted to the `widgets`
      module tree
    - this is intended as a mechanical readability refactor with no behavior
      change

2026-05-17: Widgets change-directory dialog module extracted
    - split `ChDirDialogCaptions`, `DirListBox`, `ChDirDialog`,
      `EditChDirDialog`, the change-directory button builder, and directory
      outline/path helpers out of `src/widgets/mod.rs` into
      `src/widgets/chdir_dialogs.rs`
    - kept `ChDirDialog`, `ChDirDialogCaptions`, `DirListBox`, and
      `EditChDirDialog` re-exported from `widgets`, preserving current
      application-facing import paths
    - kept directory-string helpers and directory-list internals restricted to
      the `widgets` module tree because existing regression tests inspect the
      selected/current directory state directly
    - kept change-directory draw/event/focus/command hooks and the fields
      still inspected by `WidgetNode` dispatch restricted to the `widgets`
      module tree
    - this is intended as a mechanical readability refactor with no behavior
      change

2026-05-17: Widgets command palette module extracted
    - split `CommandPaletteEntry`, `CommandPaletteCaptions`,
      `CommandPalette`, its live-filtering logic, display-option toggles, and
      side-button layout helper out of `src/widgets/mod.rs` into
      `src/widgets/command_palette.rs`
    - kept `CommandPalette`, `CommandPaletteCaptions`, and
      `CommandPaletteEntry` re-exported from `widgets`, preserving current
      application-facing import paths
    - kept command-palette draw/event/focus/command hooks and the fields still
      inspected by `WidgetNode` dispatch/tests restricted to the `widgets`
      module tree
    - changed action de-duplication to use `CommandPaletteEntry::command()`
      instead of direct field access now that command-palette entry internals
      live in their own module
    - this is intended as a mechanical readability refactor with no behavior
      change

2026-05-17: Widgets status dialog module extracted
    - split `StatusDialogCaptions`, `StatusDialog`, and
      `StatusMessageDialog` out of `src/widgets/mod.rs` into
      `src/widgets/status_dialogs.rs`
    - kept `StatusDialog`, `StatusDialogCaptions`, and
      `StatusMessageDialog` re-exported from `widgets`, preserving current
      application-facing import paths
    - left `StatusDialogFlags` and `SD_*` constants in `mod.rs` for now,
      matching the current pattern for the other standard-dialog option flag
      groups
    - kept the wrapped dialog fields restricted to the `widgets` module tree
      because existing regression tests inspect the generated button row and
      help context directly
    - this is intended as a mechanical readability refactor with no behavior
      change

2026-05-17: Widgets dialog/timed-dialog module extracted
    - split `Dialog`, `TimedDialogText`, `TimedDialog`, `TimedMessageBox`,
      and the countdown deadline helpers out of `src/widgets/mod.rs` into
      `src/widgets/dialogs.rs`
    - kept `Dialog`, `TimedDialog`, `TimedDialogText`, and `TimedMessageBox`
      re-exported from `widgets`, preserving current application-facing
      import paths
    - kept dialog/timed-dialog draw/event/focus/command hooks and wrapped
      window fields restricted to the `widgets` module tree because
      `WidgetNode` dispatch and regression tests still inspect these internals
    - moved the timed-message-box button construction to consume the existing
      message-dialog helper functions from the new dialog module instead of
      through `widgets/mod.rs`
    - this is intended as a mechanical readability refactor with no behavior
      change

2026-05-17: Widgets window module extracted
    - split the top-level `Window` shell, frame drawing, window drag/resize
      handling, standard scrollbar binding, and child routing helpers out of
      `src/widgets/mod.rs` into `src/widgets/window.rs`
    - kept `Window` re-exported from `widgets`, preserving the current
      application-facing import path
    - kept window fields and shell hooks restricted to the `widgets` module
      tree with `pub(super)` visibility because dialogs, editor windows,
      standard dialogs, and `WidgetNode` dispatch intentionally share the FV
      window chrome implementation
    - left `WindowListEntry` and root-level window-list/cascade/tile logic in
      `mod.rs` for now because those are desktop/root responsibilities rather
      than frame-shell responsibilities
    - this is intended as a mechanical readability refactor with no behavior
      change

2026-05-17: Widgets editor family module extracted
    - split `Editor`, `FileEditor`, `EditWindow`, `EditorTabInput`,
      `EditorSnapshot`, `EditWindowBody`, the `Memo` alias, and editor document
      point comparison out of `src/widgets/mod.rs` into `src/widgets/editor.rs`
    - kept `Editor`, `FileEditor`, `EditWindow`, `EditorTabInput`, and `Memo`
      re-exported from `widgets`, preserving current application-facing import
      paths
    - kept editor draw/event/focus/command hooks, editor-window shell fields,
      and test debug helpers restricted to the `widgets` module tree with
      `pub(super)` visibility so `WidgetNode` and root dispatch remain
      behaviorally unchanged
    - moved file-backed editor path normalization and save/load handling to use
      the existing file-dialog helper directly from the editor module
    - this is intended as a mechanical readability refactor with no behavior
      change

2026-05-17: Widgets standard option flags module extracted
    - split the dependency-free typed option flag wrappers and the standard
      dialog/list/file flag constants (`SD_*`, `MF_*`, `LD_*`, `FD_*`) out of
      `src/widgets/mod.rs` into `src/widgets/options.rs`
    - kept `StatusDialogFlags`, `MessageBoxOptions`, `ListDialogOptions`,
      `FileDialogOptions`, and all existing flag constants re-exported from
      `widgets`, preserving current application-facing import paths
    - left all call sites unchanged; standard dialogs and examples continue to
      consume the same public names through `widgets`
    - this is intended as a mechanical readability refactor with no behavior
      change

2026-05-17: Widgets regression tests module extracted
    - split the large `#[cfg(test)] mod tests` block out of
      `src/widgets/mod.rs` into `src/widgets/tests.rs`
    - kept the module private and test-only through `#[cfg(test)] mod tests;`
      so production exports and runtime behavior are unchanged
    - preserved the existing `use super::*` test access pattern, keeping the
      move mechanical while reducing production-source noise substantially
    - this is intended as a mechanical readability refactor with no behavior
      change

2026-05-17: Widgets root module extracted
    - split `WindowListEntry`, `Root`, root render-cache metrics, desktop
      command routing, modal/menu/status/history popup orchestration, top-level
      focus management, and cached rendering out of `src/widgets/mod.rs` into
      `src/widgets/root.rs`
    - kept `Root` and `WindowListEntry` re-exported from `widgets`, preserving
      current application-facing import paths
    - kept root internals and test-only render-cache metrics restricted to the
      `widgets` module tree with `pub(super)` visibility so existing regression
      tests can continue probing desktop state without widening public API
    - left `WidgetNode` dispatch in `mod.rs` for now; it remains the shared
      retained-tree enum used by the root and the already extracted controls
    - this is intended as a mechanical readability refactor with no behavior
      change

2026-05-17: Widgets retained-node module extracted
    - split `WidgetNode`, its draw/event/focus/command routing helpers, nested
      child traversal, widget-specific getter/setter forwarding, and all
      `From<T> for WidgetNode` conversions out of `src/widgets/mod.rs` into
      `src/widgets/widget_node.rs`
    - kept `WidgetNode` re-exported from `widgets`, preserving current
      application-facing import paths and existing `.into()` conversions
    - kept dispatcher helpers restricted to the `widgets` module tree with
      `pub(super)` visibility so the extracted `root` module can continue to
      orchestrate the retained tree without widening public API
    - this is intended as a mechanical readability refactor with no behavior
      change

2026-05-17: Widgets test imports localized
    - moved the test-only imports that remained in `src/widgets/mod.rs` after
      extracting the regression suite into `src/widgets/tests.rs`
    - kept tests using private sibling modules directly where needed, rather
      than retaining test scaffolding in the production-facing module shell
    - this leaves `src/widgets/mod.rs` focused on module declarations,
      application-facing re-exports, shared internal helper imports, constants,
      and the test module hook
    - this is intended as a mechanical readability refactor with no behavior
      change

2026-05-17: Clippy cleanup pass
    - ran `cargo clippy --fix --all-targets` and applied the machine-applicable
      cleanup suggestions across backend, app, core, and widget modules
    - manually resolved the remaining simple lints: redundant branches,
      optional `?` conversions, default-initializer cleanup, `Indicator`
      `Default`, leftover spacing, and a mutable test option binding
    - kept architecture-affecting lints intentionally non-invasive by adding
      targeted allows for retained-tree/declarative enum size and internal
      drawing helper argument counts, rather than boxing public enum variants
      or reshaping draw APIs during a cleanup pass
    - `cargo clippy --all-targets` now completes without warnings

2026-06-13: Windows console backend first implementation
    - added a Windows-only backend module using `windows-sys`
    - `AutoHostDetection::autodetect()` remains platform-neutral, but the
      Windows branch now probes whether both console output and input accept
      virtual-terminal mode; when they do, autodetect selects
      `WindowsVirtualTerminal`, otherwise it falls back to
      `WindowsNativeConsole`
    - the Windows VT host still uses the existing ANSI renderer/output profile,
      but now has Windows console-mode setup/restore and a console-event input
      reader so key modifiers, mouse events, focus, and resize records are not
      lost behind a byte-only stdin path
    - the native Windows console host is no longer an unsupported placeholder:
      it saves/restores console input/output modes, reads `ReadConsoleInputW`
      records, maps key/mouse/focus/resize records into normalized runtime
      events, queries the visible console window size, and renders `Surface`
      cells with `WriteConsoleOutputW`
    - Windows key mapping now covers printable Alt mnemonics, Shift/Ctrl/Alt
      modifiers exposed in console records, navigation keys, Insert/Delete,
      PgUp/PgDn, Ctrl+PgUp/PgDn through the regular modifier model, and
      F1..F12
    - native mouse mapping covers button press/release, move, drag with
      modifiers, and vertical wheel events when the console provides them
    - `TerminalSessionOptions` are preserved through the native Windows auto
      host: mouse and resize options control console input mode flags, and
      `clear_on_finish` controls native screen clearing
    - Windows test builds no longer compile the Linux GPM module, and the
      Unix tty-path probe test is gated to Unix targets
    - validation on Windows:
      - `cargo check` succeeds; it still reports unrelated existing warnings in
        `src/widgets/chdir_dialogs.rs`
      - `cargo clippy --all-targets` succeeds after escalation for Cargo's
        build-lock access; remaining warnings are unrelated existing widget
        warnings in `chdir_dialogs.rs` and `tab.rs`
      - focused backend tests pass:
        - `cargo test driver::windows::tests --lib`
        - `cargo test driver::tests::auto_host --lib`
        - `cargo test driver::tests::terminal_session --lib`
      - `cargo check --example hello_window` succeeds, but the interactive
        Windows Terminal/classic conhost manual key/mouse pass was not possible
        through the non-interactive tool session
      - `cargo run --example terminal_detection` succeeds after escalation for
        Cargo's build-lock access; in this tool session it reports
        `WindowsNativeConsole`, which is expected for a non-VT-capable runner
      - full `cargo test` now builds and runs on Windows, but five existing
        directory/file-dialog widget tests fail on Windows path/wildcard
        behavior (`*.*` vs `*` and directory visibility); those were left alone
        because this handoff is scoped to backend work, not widget cleanup

2026-06-13: Windows VT input-mode correction after manual hello_window test
    - manual testing showed SGR mouse packets such as `ESC [ < ... M` being
      inserted into the dialog edit widget and printed on exit
    - root cause: the Windows VT host enabled `ENABLE_VIRTUAL_TERMINAL_INPUT`
      while the input driver was still reading `ReadConsoleInputW` records; in
      that mode Windows Terminal can deliver VT input bytes as ordinary key
      records, so the ANSI mouse packets became literal text instead of
      normalized mouse events
    - correction: Windows VT currently means VT output rendering plus native
      Windows console input records; `ENABLE_VIRTUAL_TERMINAL_INPUT` is kept
      disabled unless/until a real Windows byte-stream VT input reader is added
    - autodetect now only requires VT output support to select
      `WindowsVirtualTerminal`; input remains the shared console-record path
      for both Windows VT and native-console hosts
    - added focused Windows tests for:
      - keeping VT input disabled in the console-record reader
      - preserving mouse/resize option flags in console input mode
      - recovering Alt mnemonics from printable virtual keys when
        `UnicodeChar` is empty
    - validation:
      - `cargo test driver::windows::tests --lib` passes
      - `cargo check --example hello_window` passes
      - `cargo clippy --all-targets` passes after escalation for Cargo's
        build-lock access; remaining warnings are unrelated widget warnings

2026-06-13: Windows terminal palette correction
    - manual screenshot review showed the secondary FV cyan window rendering as
      Windows Terminal's ANSI cyan/light blue rather than FV's VGA cyan
    - root cause: the named `WindowsVirtualTerminal` capability profile is
      truecolor, but the generic environment capability code later downgraded
      it to ANSI16 when `COLORTERM=truecolor` / `TERM=*256color` were absent
    - correction: Windows VT detection now keeps
      `TerminalCapabilities::windows_virtual_terminal()` intact, so FV's
      RGB-backed palette is emitted as truecolor on modern Windows consoles
    - the native Windows console output session now sets the console's 16-entry
      color table to the FV/VGA RGB palette on enter and restores the saved
      table on exit
      - restore only rewrites the saved color table into the current screen
        buffer info, avoiding stale buffer/window dimensions after resize
      - the table is in Win32 attribute order, where slot 1 is blue and slot 4
        is red
    - this keeps Windows Terminal/VT on explicit RGB while giving classic
      conhost the closest possible FV palette through native console APIs
    - validation:
      - `cargo test driver::windows::tests --lib` passes
      - `cargo test terminal_detection_keeps_windows_vt_truecolor_without_colorterm --lib` passes
      - `cargo test driver::tests::auto_host --lib` passes
      - `cargo test driver::tests::terminal_session --lib` passes
      - `cargo check --example hello_window` passes
      - `cargo clippy --all-targets` passes after escalation for Cargo's
        build-lock access; remaining warnings are unrelated widget warnings
      - full `cargo test` still fails the same five Windows directory/file
        dialog tests that are out of scope for this backend handoff

2026-06-13: `hello_window` now exercises Windows auto-host detection
    - follow-up manual testing reported no visible palette change after the
      Windows VT truecolor fix
    - root cause: `examples/hello_window.rs` was manually constructing
      `AnsiInputDriver::new()` / `AnsiOutputDriver::new()` instead of going
      through the platform auto host
      - on Windows Command Prompt / Windows Terminal this bypassed
        `AutoHostDriver::autodetect()` and could leave the output driver on
        generic environment detection, where an empty `TERM` means ANSI16
      - the Windows backend palette work was therefore not exercised by the
        main manual test app
    - correction: the example now constructs `AutoHostDriver::autodetect()`,
      splits it, and keeps using the existing command-loop-with-drivers API
      so Unix remains on ANSI while Windows selects VT or native console as
      appropriate
    - added a renderer regression proving the Windows VT capability profile
      emits truecolor SGR for the FV cyan style (`48;2;0;170;170`) rather than
      ANSI16 cyan (`46`)
    - validation:
      - `cargo check --example hello_window` passes
      - `cargo test ansi_renderer_emits_truecolor_for_windows_virtual_terminal --lib` passes
      - `cargo test terminal_detection_keeps_windows_vt_truecolor_without_colorterm --lib` passes
      - `cargo test driver::windows::tests --lib` passes
      - `cargo test driver::tests::auto_host --lib` passes
      - `cargo clippy --all-targets` passes after escalation for Cargo's
        build-lock access; remaining warnings are unrelated widget warnings

2026-06-13: experimental smaller active close-gadget glyph
    - Windows Terminal rendered the active window close glyph `■` as a large
      square, while the original Turbo Vision/FV close gadget looks more like
      a small centered block in the cell
    - experiment: `FrameGlyphs::WINDOW_ACTIVE.close` now uses Unicode `▪`
      (`U+25AA BLACK SMALL SQUARE`) instead of `■`
      - this affects active color window/dialog close gadgets such as `[▪]`
      - monochrome active glyphs and scrollbar thumbs still use `■`
    - easy rollback if Unix/Linux/FreeBSD or other terminal fonts look worse:
      change `FrameGlyphs::WINDOW_ACTIVE.close` in `src/core/theme.rs` back
      from `▪` to `■` and restore the matching close-gadget test expectations

2026-06-13: Windows test status after wildcard normalization fix
    - `file_dialog_double_click_on_directory_activates_it_like_enter` now uses
      `all_files_pattern()` instead of hard-coding Unix `*`
      - this makes the expectation `*` on Unix and `*.*` on Windows, matching
        the production `FileDialog` behavior
    - full `cargo test` on Windows now reports 759 passed / 4 failed
      - remaining failures are all `DirListBox` / `ChDirDialog` tree tests
      - root cause remains the non-Unix fallback in
        `build_directory_tree_outline`, which only creates the current
        directory root until real Windows directory-tree support is added

2026-06-13: platform-neutral change-directory tree support
    - `build_directory_tree_outline` now derives its root and parent path chain
      from `Path::components()` instead of using a Unix-only implementation
      plus a non-Unix current-directory fallback
    - this keeps Unix rooted at `/` while allowing Windows drive/prefix roots
      such as `C:\` to build the same expanded outline path to the selected
      directory
    - child directory discovery and `has_children_hint` are now shared helper
      paths for all platforms and keep the existing FV-style filename ordering
    - validation on Windows:
      - the previously failing `DirListBox` / `ChDirDialog` tree tests now pass
      - full `cargo test` passes with 763 library tests and 2 doctests

2026-06-13: stabilization pass before final library polish
    - `cargo fmt --check` is now clean after normalizing the lingering GPM test
      assertion wrapping
    - the crate root and `fvision::prelude::*` were trimmed so ordinary app
      code sees the main application, core, widget, declarative, and custom
      host-driver entry points rather than every backend diagnostic enum
    - low-level terminal diagnostics and explicit built-in terminal driver
      types remain public under `fvision::driver`, e.g.
      `TerminalDetection`, `AutoHostDetection`, `TerminalSessionPlan`,
      `AnsiTerminalDriver`, and the detailed capability/source/profile types
    - `examples/terminal_detection.rs` now imports those diagnostics directly
      from `fvision::driver`, making it the explicit inspection tool rather
      than relying on the application prelude
    - rustdoc was tightened enough to catch broken declarative macro links;
      those links now target the exported macro/data paths explicitly
    - validation on macOS after this pass:
      - `cargo fmt --check` passes
      - `cargo test` passes with 790 library tests and 2 doctests
      - `cargo clippy --all-targets -- -D warnings` passes
      - `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps` passes

2026-06-15: pre-port API and complexity stabilization pass
    - public API cleanup before treating Rust as the reference for other
      language ports:
      - removed the early `declarative::Node` enum from the public surface; it
        was an unused scaffold from before the current `UiSpec` / `UiNodeSpec`
        declarative model
      - removed the `Memo = Editor` public alias so future ports do not need to
        preserve a duplicate FV vocabulary name for the same control
      - narrowed `fvision::prelude` so normal application code gets the
        declarative builders/specs/runtime result types, while schema and
        introspection view types remain public through `fvision::declarative`
        instead of being imported by every prelude user
    - retained the current canonical declarative path:
      - semantic builders and DSL parse into `FormSpec`, `UiSpec`,
        `UiNodeSpec`, component specs, and schema/introspection views
      - exact `Rect` bounds remain an escape hatch, not the primary authoring
        model
    - once API and structure are stable, run a dedicated comment pass:
      add module/function/block comments where they explain architectural role,
      constraints, or non-obvious behavior; do not scatter syntax-paraphrase
      comments while the code is still moving
    - complexity/performance scan notes:
      - the largest production files are mostly dispatch/compatibility
        modules (`backend/mod.rs`, `app/mod.rs`, `widget_node.rs`, `root.rs`)
        rather than obvious accidental algorithmic hotspots
      - `backend/mod.rs` and `app/mod.rs` no longer carry their large inline
        test suites; those moved to sibling `tests.rs` modules so the runtime
        facade files are easier to read while tests still have child-module
        access to private internals
      - Linux GPM packet field decoding now uses small native-endian helpers
        instead of slice conversions with `expect`, keeping the live mouse path
        simpler to audit and easier to port
      - root rendering is cached and damage-based; ANSI output also caches the
        previous `Surface` and emits sparse diffs
      - output drivers intentionally clone surfaces for cache snapshots; Linux
        console software mouse cursor currently clones the surface before
        overlaying the pointer cell, which is simple and correct but worth
        profiling if very large console mouse-motion workloads ever matter
      - `cargo clippy --all-targets --all-features -- -W clippy::perf -D warnings`
        reports no performance-lint findings, and `cargo test --release --quiet`
        passes
      - render-cache coverage remains explicit: backend tests assert initial
        full repaint, sparse changed-cell updates, cursor-only frames, batched
        sparse runs, and full repaint after surface-size changes; root tests
        cover cached render reuse/invalidation

2026-06-20: current pre-port stabilization/refactor plan
    - item 1: usability, non-breaking first
      - make `push_child` / `with_child` accept `impl Into<WidgetNode>`
        everywhere
      - add a tiny first-read example separate from the large `hello_window`
        palette/regression playground
      - add aliases/conveniences such as `ListDialog`, `help_context`,
        `KeyEvent::alt('x')`, `KeyEvent::f(3)`
      - split or document import paths: tiny root exports, `prelude::widgets`,
        `prelude::declarative`, maybe `prelude::all`
      - status: mostly done in commit `db66a48`
    - item 2: reduce API matrix noise
      - the large `Application` method matrix should later grow
        request-object based alternatives, while keeping current methods for
        compatibility for now
      - examples:
        - `app.push_ui(UiSource::Text(...)).with_state(...)`
        - `app.command_palette(CommandPaletteRequest::from_actions(...))`
    - item 3: internal low-risk simplification
      - add a borrowed `CommandContext` to stop cloning/scattering command
        availability state
      - extract common dialog/button-state sync logic out of
        `src/widgets/widget_node.rs`
      - add route helpers that avoid `contains_id` plus a second child traversal
      - make `sync_button_disabled_states` conditional instead of running after
        every handled event
    - item 4: render/event hot path later
      - better exact damage for focus changes
      - damage threshold for many tiny rects
      - eventually pass dirty regions toward the backend, but not as a first
        refactor because it touches driver contracts
    - postponed bigger architecture:
      - `WidgetId` to path index
      - splitting/generating `WidgetNode` dispatch
      - shared composite/container abstraction
      - typed widget handles / optional auto IDs

2026-06-30: OpenSpec workflow and editor syntax highlighting slice
    - OpenSpec is now project-local planning state under `openspec/` plus
      project-local Codex skill files under `.codex/skills/`; this is intended
      to travel with the repo so future Codex sessions/hosts can understand
      the same change/spec workflow.
    - Completed active change before archive:
      `add-editor-syntax-highlighting`.
      - proposal/design/spec deltas/tasks are complete and validate with
        `openspec validate add-editor-syntax-highlighting --strict`
      - implementation validation passed with `cargo fmt --all --check` and
        `cargo test --quiet`
    - Syntax highlighting implementation status:
      - new public syntax model lives in `src/core/syntax.rs`
      - public concepts include `SyntaxHighlighter`, `SyntaxState`,
        `SyntaxLineTokens`, `SyntaxTokenSpan`, `SyntaxScope`,
        `SyntaxRole`, `SyntaxAccent`, `SyntaxColorHint`,
        `SyntaxScopeStyle`, and `SyntaxScopeStyleRule`
      - `Editor`, `FileEditor`, and `EditWindow` can attach, replace, clear,
        and scope-style a highlighter through builder and runtime methods
      - `Editor` caches per-line token state and retokenizes from changed
        lines until downstream lexer state stabilizes
      - rendering applies syntax foreground/emphasis before selection styling;
        syntax highlighting must not replace the normal editor or selection
        background
      - invalid/out-of-order/overlapping token spans are normalized before
        rendering so highlighters cannot destabilize the editor
    - Theme/palette status for syntax highlighting:
      - `EditorTheme` now owns a `SyntaxTheme`
      - classic color, dark mode, black-white, and monochrome themes map
        standard syntax roles and portable accents to foreground-only styles
      - custom scope styles resolve by exact scope, then parent scope, then
        role/accent/editor-normal fallback
      - important monochrome rule after manual testing: syntax foreground in
        monochrome must never resolve to black; all syntax role/accent/custom
        color requests degrade to gray or white so tokens remain readable in
        black editor/list wells
    - Built-in demo highlighter:
      - `RustLikeSyntaxHighlighter` is dependency-free and intentionally small
      - it demonstrates stateful block comments, line comments, strings,
        keywords, numbers, delimiters/operators, and type-name-ish identifiers
      - it is a reference/demo highlighter, not a full Rust parser
      - `examples/hello_window.rs` uses it in the stand-alone editor sample so
        palette/manual testing can inspect highlighted text immediately
    - Regression coverage added around:
      - keywords inside comments/strings not being recolored independently
      - block-comment state edits retokenizing following lines
      - dark-mode accent mapping
      - monochrome syntax degradation and no-black foreground rule
      - scope parent fallback before role/accent fallback
      - selection precedence over syntax styling
      - grapheme/cell-width rendering with highlighted cells
      - highlighter replacement/clearing invalidating cached syntax state
      - `FileEditor` and `EditWindow` delegating syntax highlighting correctly
    - Workflow note:
      - when apply reveals an underspecified or wrong requirement, refine the
        OpenSpec spec and apply again; this was used for the monochrome syntax
        foreground rule and should be the expected loop for future features

2026-07-03: OpenSpec deep quality audit
    - Archived change: `openspec/changes/archive/2026-07-05-deep-quality-audit`.
    - Purpose: expert-level quality review before treating the Rust crate as
      the reference implementation for Python, MISRA-C++, and Ada ports.
    - Scope covered:
      - dangerous constructs and unsafe/FFI boundaries
      - production panic/unwrap/expect classification
      - runtime correctness around focus, modal/modeless lifetime, command
        routing, mouse capture, editor/input behavior, and syntax cache state
      - render/cache/backend hot paths and performance hypotheses
      - Linux/FreeBSD/macOS/Windows/custom-host portability assumptions
      - public API shape, largest modules, tests, and examples
    - Concrete fixes applied:
      - `src/backend/input.rs`: removed an invariant-only `expect` from ASCII
        control-byte decoding
      - `src/backend/sysmouse.rs`: removed an invariant-only `expect` from the
        FreeBSD sysmouse packet parser
      - `src/widgets/root.rs`: top-level close now marks the removed shell's
        old cached-render area dirty and clears stale focus, pointer capture,
        and modal ids
      - `src/widgets/tests.rs`: added a regression comparing cached vs full
        rendering after closing a window
      - `src/widgets/editor.rs`: editor drawing now carries grapheme display
        columns instead of rescanning the visible line prefix for each cell
      - `src/widgets/tests.rs`: adjusted one test helper for Rust 1.96/clippy
    - Findings/follow-ups recorded in
      `openspec/changes/deep-quality-audit/audit-report.md`:
      - add local `SAFETY:` comments around unsafe/FFI wrappers in a focused
        future pass
      - define and validate Windows native-console fallback behavior for
        non-BMP cell symbols
      - document request-object/semantic-builder APIs as the primary public
        path while retaining Rust compatibility helpers
      - consider WidgetNode dispatch/shared container/path-index architecture
        only when a later feature or measurement justifies it
      - keep declarative layout/alignment semantic-control-first rather than
        rectangle-first
    - Manual validation still needed on real targets:
      - Windows Terminal/native console after the next Windows-side backend
        pass, especially palettes, keyboard/mouse, and non-BMP glyph fallback
      - Linux console plus GPM with a working host mouse daemon
      - FreeBSD console plus sysmouse with a working host mouse configuration
      - macOS terminal modifier oddities should remain documented as terminal
        environment behavior unless a direct decoder regression is captured
    - Validation gates passed:
      - targeted close-cache/sysmouse/decode-byte checks
      - `cargo fmt --all --check`
      - `cargo test --quiet`
      - `cargo test --release --quiet`
      - `cargo clippy --all-targets --all-features -- -D warnings`
      - `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps`
      - `openspec validate deep-quality-audit --strict`
      - `openspec validate --all --strict`

2026-07-05: Unsafe-boundary documentation pass
    - Archived OpenSpec change:
      `openspec/changes/archive/2026-07-05-document-unsafe-boundaries`.
    - Production unsafe/FFI boundaries now have local `SAFETY:` comments in the
      expected host-boundary modules:
      - Unix terminal/session code
      - Windows console code
      - Linux and FreeBSD console ioctl/keymap helpers
      - GPM, FreeBSD sysmouse, and tty capability probing
      - local-time formatting helpers in file-dialog/status widgets
    - The comments document the relevant invariant at the boundary: pointer or
      buffer validity, initialized memory, Win32 union tag access, signal
      safety, descriptor ownership, ioctl value shape, C string termination,
      or best-effort restoration behavior.
    - This pass was intentionally behavior-preserving and found no follow-up
      behavior issue. The remaining uncommented unsafe hits in the reviewed
      files are test-only FreeBSD keymap fixtures and were outside the
      production scope of the change.
    - Validation gates passed:
      - `cargo fmt --all --check`
      - `cargo test --quiet`
      - `cargo clippy --all-targets --all-features -- -D warnings`
      - `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps`
      - `openspec validate document-unsafe-boundaries --strict`
      - `openspec validate --all --strict`

2026-07-05: Windows native Unicode output policy
    - Archived OpenSpec change:
      `openspec/changes/archive/2026-07-05-define-windows-native-unicode-output-policy`.
    - The native Windows console renderer now converts the full `Cell.symbol`
      string through a one-code-unit fallback helper before filling
      `CHAR_INFO.UnicodeChar`; it no longer casts the first Unicode scalar to
      `u16`.
    - Policy:
      - empty symbols render as a space
      - single BMP symbols render directly
      - composed symbols with known ASCII/UI fallbacks use that fallback
      - non-BMP and unmapped multi-scalar graphemes render as `?`
      - cell style attributes remain unchanged for fallback cells
    - Windows VT/ANSI output remains the full Unicode path and continues to
      stream UTF-8 text; native `CHAR_INFO` output is intentionally documented
      as a one-code-unit fallback host, not a full emoji renderer.
    - Local validation on macOS passed the pure fallback-policy tests, ANSI
      emoji renderer tests, and the normal project gates. The local Rust
      toolchain did not have a Windows target installed, so the added
      Windows-only `CHAR_INFO` conversion tests and a native-console visual
      smoke test still need to run on the Windows machine before final Windows
      platform sign-off.
    - Validation gates passed locally:
      - `cargo fmt --all --check`
      - `cargo test --quiet`
      - `cargo clippy --all-targets --all-features -- -D warnings`
      - `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps`
      - `openspec validate define-windows-native-unicode-output-policy --strict`
      - `openspec validate --all --strict`

2026-07-05: Primary public API path for docs and ports
    - OpenSpec change:
      `openspec/changes/codify-primary-public-api-path`.
    - Decision: semantic builders, request objects, and stable facade/prelude
      imports are the canonical first-read public API shape.
    - Rust keeps its existing convenience/helper compatibility matrix where it
      is useful, but that broad facade is secondary guidance, not the shape that
      future Python, MISRA-C++, or Ada ports should copy first.
    - Future docs/manual examples should introduce the semantic-builder and
      request-object path before showing compatibility shortcuts.

2026-07-05: Declarative semantic layout containers
    - OpenSpec change: `openspec/changes/add-semantic-layout-alignment`.
    - Added semantic `column` and `row` layout nodes to the declarative UI
      layer. These are not new low-level controls; they arrange existing
      semantic controls, sections, tabs, windows, text nodes, and component
      instances.
    - Supported layout knobs:
      - direction: column or row
      - gap in terminal cells
      - per-side padding
      - cross-axis alignment: start, center, end, or stretch
    - Builder API, text DSL, macro DSL, schemas, state/action traversal, and
      component expansion all understand layout nodes. Exact widget bounds
      remain available through existing low-level widgets and bounds hints.
    - The lowering intentionally reuses the retained widget pipeline. Column
      layout generalizes the previous semantic vertical stack; row layout
      divides the available width deterministically after padding and gaps.

2026-07-06: Tracked declarative runtime bindings
    - OpenSpec change:
      `openspec/changes/add-declarative-ui-runtime-bindings`.
    - Added an additive tracked mounting path for declarative UI. The existing
      `push_ui` path stays behavior-compatible; `push_tracked_ui` returns a
      `MountedUi` snapshot with semantic fields and actions for the retained
      widgets that were pushed.
    - `MountedUi` resolves emitted commands back to declarative action keys and
      reads current field values back into `FormState` on demand. Checked
      readback reports missing widgets or schema-invalid values; best-effort
      readback skips missing fields.
    - Important command-policy split:
      - existing modal declarative form flows keep classic `CM_OK` /
        `CM_CANCEL` behavior for default/cancel actions
      - tracked modeless declarative UI gives keyed actions, including
        default/cancel actions, distinct semantic commands unless an explicit
        command was supplied
    - This remains a retained-widget snapshot, not live reconciliation or
      automatic two-way binding.

2026-07-06: Mounted declarative action results
    - OpenSpec change:
      `openspec/changes/add-mounted-ui-action-results`.
    - Added the next ergonomic layer over tracked declarative runtime bindings:
      `MountedUiActionResult` combines semantic action metadata with an
      explicit current `FormState` snapshot for a command emitted by a mounted
      declarative UI.
    - `MountedUi` now provides best-effort and checked action-result helpers.
      Unknown commands return no result without attempting readback; known
      commands use the same missing/invalid-field behavior as the existing
      mounted state readback path.
    - Application data updates remain explicit. Default, cancel, and custom
      action roles are exposed as metadata, but the application decides whether
      to commit, ignore, close, or remount.

2026-07-06: Mounted action data adapters
    - OpenSpec change:
      `openspec/changes/add-mounted-action-data-adapters`.
    - `MountedUiActionResult` now has explicit adapter helpers for the common
      modeless declarative update path:
      - copy the captured result state into another `FormState`
      - update an application data object through `FormData`
    - These helpers use only the state snapshot already stored in the action
      result. They do not reread retained widgets, validate again, close views,
      dispatch commands, or trigger any kind of live reconciliation.
    - Application command policy remains explicit: examples still match action
      keys such as `save` or `ok` before applying data.

2026-07-06: Declarative component binding scopes
    - Archived OpenSpec change:
      `openspec/changes/archive/2026-07-06-add-component-binding-scopes`.
    - Component instances now support optional semantic binding scopes through
      the builder API (`component_instance("Name").key("profile")`) and text
      DSL (`component profile: "Name" { ... }`).
    - During component expansion, local component property binding still uses
      unscoped property/field names first. After expansion, mounted fields and
      actions inside the scoped component are exposed with dot-separated full
      semantic keys such as `profile.name` and `profile.save`.
    - Nested scopes compose (`settings.auth.user`), while unscoped nested
      components inherit any ancestor scope without adding a segment.
    - Unscoped component instances outside a scoped ancestor remain
      source-compatible and keep the previous flat mounted keys.
    - Tracked mounting now rejects ambiguous scoped mounted field/action keys
      with explicit mounted UI errors.
    - Validation gates passed before archive:
      - `cargo test declarative::tests`
      - `cargo test app::tests`
      - `cargo test`
      - `openspec validate add-component-binding-scopes --strict`
      - `openspec validate declarative-ui --strict`

2026-07-09: Restart point after audit follow-ups and declarative sidetrack
    - The deep quality audit itself is complete, archived, and committed. It
      applied four local fixes during the audit: two invariant-only `expect`
      removals, the top-level close/render-cache cleanup, and the editor draw
      hot-path improvement.
    - Three audit follow-ups are also complete and archived:
      - unsafe/FFI boundary `SAFETY:` documentation
      - Windows native-console non-BMP fallback policy and implementation
      - the primary public API direction for documentation and future ports
    - The `WidgetNode` dispatch-hub finding remains intentionally deferred;
      the audit found no measured performance problem and recommends revisiting
      it only when a concrete feature or profile justifies the churn.
    - Real-host validation remains open rather than an implementation finding:
      - Windows Terminal and native console, including the Windows-only
        `CHAR_INFO` fallback tests and visual Unicode/palette/input smoke tests
      - Linux console plus GPM on a host with a working mouse daemon
      - FreeBSD console plus sysmouse on a host with working mouse setup
    - Work then took a productive declarative-UI sidetrack, all archived and
      committed: semantic row/column layout, tracked mounted UI bindings,
      mounted action results, action data adapters, and component binding
      scopes.
    - Current repository/OpenSpec state at this restart point is clean with no
      active OpenSpec change. The recommended next decision is either to define
      a final platform-validation/port-readiness checklist or to continue the
      declarative layer; there is no unprocessed audit code-fix queue.

2026-07-09: Declarative component child projection
    - Archived OpenSpec change:
      `openspec/changes/archive/2026-07-09-add-component-child-projection`.
    - Declarative components can now act as container/wrapper components with
      one explicit default child slot:
      - text DSL component templates place the slot with Slint-like
        `@children` syntax
      - builder code uses `children_slot()` / `UiNodeSpec::children_slot()`
      - component instances accept ordered caller content through `node` and
        `nodes`; text DSL instances accept normal semantic child statements
        alongside `name: value;` property assignments
    - Projection is resolved during component expansion by splicing supplied
      semantic nodes into the slot. No slot object reaches retained widget
      construction, mounting, event routing, drawing, or a backend.
    - Empty projected content removes the slot without creating a phantom
      layout item or extra gap. Supplying content to a component without a
      slot is an explicit expansion error, and multiple slots in one template
      are rejected.
    - Binding ownership is deliberate:
      - component-local property binding applies to template-owned nodes before
        projection
      - caller-supplied nodes are not captured by component properties with the
        same key
      - normal application state binding still applies after expansion
      - the enclosing component instance scope does apply across the projection
        boundary, so projected mounted keys remain namespaced and nested scopes
        compose normally
    - Projection can be nested inside layouts, sections, tab pages, windows,
      and child content forwarded through another component instance.
    - Recursion validation now follows component-definition dependencies. This
      keeps direct/indirect definition cycles invalid while allowing a finite
      caller-authored instance of a wrapper inside another instance of the same
      wrapper.
    - Named slots, implicit child placement, fallback slot content, macro DSL
      component declarations, and live reconciliation remain out of scope.
    - Validation passed after implementation:
      - 144 targeted declarative tests
      - full `cargo test`: 919 unit tests plus 2 doctests
      - `cargo fmt --all --check`
      - `cargo clippy --all-targets --all-features -- -D warnings`
      - `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps`
      - `openspec validate add-component-child-projection --strict`
      - `openspec validate --all --strict`: 12 items passed

2026-07-11: Retained constraint layout apply in progress
    - Active OpenSpec change:
      `openspec/changes/add-retained-constraint-layout`.
    - Completed so far:
      - portable min/preferred/max constraints, stretch weights, visibility,
        responsive axis targets, viewport margins, and deterministic weighted
        allocation
      - retained row, column, and grid containers implemented by the
        borderless `BorderBox` layout mode, including grid spans, fixed and
        weighted spacers, clipping, focus/input filtering, and recursive
        measure/arrange
      - layout-aware border boxes, tabs/headless notebooks, windows, and
        dialogs; responsive shells resolve on initial root mount and terminal
        resize, and preserve user-requested size separately from temporary
        viewport clamping
      - semantic widget stretch defaults and axis-specific public constraint
        overrides that compose with intrinsic measurement
      - declarative builder, macro, and text DSL support for grids, spacers,
        child constraints, hidden/collapsed state, grid placement/spans,
        responsive form/window policies, and viewport margins
      - component expansion, `@children` projection, schema inspection, and
        form lowering preserve retained layout metadata
      - forms now build retained rows/columns; old coordinate form lowering
        was deleted
      - declarative tab bounds and window origins were removed; fixed window
        dimensions are expressed as cell targets
      - runtime static-text/button mutations refresh intrinsic measurement and
        rearrange retained ancestors without adding live tree reconciliation
    - The full library suite was green at 939 tests immediately before the
      latest mutation-invalidation test was added; targeted new tests pass.
    - Remaining active apply work is the repository-wide migration boundary:
      standard utility dialogs, `hello_window`/examples, removal of remaining
      public coordinate constructors, API comments, and final correctness,
      performance, lint, and platform-size verification. Do not archive or
      commit this change yet.

2026-07-11: Retained constraint layout automated apply complete
    - Active OpenSpec change remains
      `openspec/changes/add-retained-constraint-layout`; do not archive or
      commit until the manual terminal-size matrix is accepted.
    - The library now has one public layout model:
      - retained row, column, and grid containers own their children and run
        recursive measure/arrange
      - fixed and weighted spacers, padding, spacing, alignment, grid spans,
        min/preferred/max constraints, hidden/collapsed state, and clipping
        are portable core behavior
      - dialogs, ordinary windows, and `EditWindow` use content/cell/percent/
        fill policies, min/max limits, and viewport margins
      - user-requested resize state is kept separately from temporary terminal
        clamping and can be reset
    - Public widget constructors no longer accept exact child rectangles.
      Controls are born unplaced and receive local bounds from retained layout.
      Exact `with_bounds` constructors are crate-internal for renderer tests,
      popup geometry, and composite implementation. `Root`/`Application` still
      accept a rectangle because it describes the physical host surface.
    - Declarative builder, macro, and text DSL paths preserve the same retained
      layout metadata through components, `@children`, binding, schema
      inspection, tracked mounting, tabs, windows, and forms. There is no
      declarative bounds/origin escape hatch.
    - All standard utility dialogs were migrated. File, directory, color,
      special-character, command-palette, and list dialogs use responsive
      shells with deterministic resize-time control arrangement; message,
      input, status, and timed dialogs use retained semantic content layouts.
    - Every example was migrated. `hello_window` now exercises responsive
      galleries, nested grids/rows/columns, a retained border demo, a headless
      wizard notebook, responsive editor tabs, and responsive ordinary/editor
      windows. Small custom/memory-driver examples now demonstrate the public
      coordinate-free widget API.
    - Runtime text reflow damages the union of the old/new affected top-level
      subtree instead of forcing a full-screen cache rebuild. Rendering does
      not measure during ordinary visual-only redraws; layout work is triggered
      by mount, resize, or an explicit layout-affecting mutation.
    - Automated validation passed:
      - `cargo fmt --all --check`
      - `cargo clippy --all-targets --all-features -- -D warnings`
      - `cargo test --all-targets`: 941 library tests and 9 `hello_window`
        example tests, all green
      - `cargo test --release --lib`: 941 optimized tests, all green
      - `cargo llvm-cov --all-targets --summary-only`: 81.45% line,
        80.88% function, and 79.68% region coverage overall; `core/layout.rs`
        is at 93.46% line coverage
      - strict OpenSpec validation for `add-retained-constraint-layout`
    - The sole remaining apply task is manual visual/input validation of
      responsive dialogs at narrow, classic 80-column, wide, and dynamically
      resized terminal dimensions on available terminal/console backends.
    - Manual responsive-layout validation was accepted on 2026-07-11. Minor
      visual details remain intentionally deferred to a separate OpenSpec
      changeset; the retained constraint-layout change is ready to archive.

2026-07-11: Terminal resize rendering stabilization in progress
    - Archived OpenSpec change:
      `openspec/changes/archive/2026-07-11-optimize-terminal-resize-rendering`.
    - The initial 25 ms trailing debounce plus 30 ms continuous-frame design
      failed manual testing in Alacritty and macOS Terminal. Slow-motion video
      showed the terminal reflowing the old primary-screen framebuffer while
      dimensions changed: duplicated status lines, staircase borders, and
      horizontally wrapped slices of dialog/editor content were visible.
      Immediate repaint reduced but did not eliminate the host-generated
      intermediate states.
    - The active design was therefore revised without terminal-specific modes:
      - ANSI and native Windows outputs blank immediately when resizing starts
      - ANSI blanking explicitly selects black foreground/background, hides
        and homes the cursor, clears, flushes, and invalidates retained output
      - each further resize keeps the target blank and resets a 100 ms quiet
        deadline
      - no retained relayout or content frame is produced while dimensions are
        unstable; after 100 ms of silence, the latest size is laid out and
        painted once
      - keyboard, mouse, focus, close, and command events remain preserved and
        interrupt suspension only after the latest geometry is restored
      - modal and ordinary loops share the behavior
    - The capability boundary remains additive and portable:
      - `InputDriver::supports_event_timeout()` defaults to `false`
      - `OutputDriver::blank_for_resize(...)` defaults to unsupported
      - suspension is used only when both timed input and real output blanking
        exist; existing custom/LCD/embedded hosts otherwise render immediately
      - built-in ANSI, native Windows, and memory/test outputs implement the
        blanking hook without detecting a specific terminal product
    - Focused resize tests currently pass for the 100 ms timeout, repeated
      blank counts, mixed dimensions, event preservation, modal execution,
      black ANSI controls/cache invalidation, and input/output fallback paths.
    - Manual testing in Alacritty and macOS Terminal accepted the revised
      behavior: normal human-speed resizing stays black, pausing for at least
      100 ms reveals the newly laid-out frame, and the earlier reflowed dialog,
      staircase-border, and horizontal-line artifacts are no longer exposed.
      The deliberate blank interval is the portable correctness tradeoff.
    - Final automated validation passed:
      - `cargo fmt --all --check`
      - `cargo test --all-targets --quiet`: 952 library tests and 9
        `hello_window` tests, all green
      - `cargo test --release --lib --quiet`: 952 optimized tests, all green
      - `cargo clippy --all-targets --all-features -- -D warnings`
      - `RUSTDOCFLAGS='-D warnings' cargo doc --no-deps`
      - strict validation of `optimize-terminal-resize-rendering`
    - The local Rust installation has only the macOS target, so the additive
      Windows paths remain covered by `cfg(windows)` tests for the next
      Windows-host validation rather than a local cross-target build.

2026-07-11: Host-default resize blank accepted
    - Archived OpenSpec change:
      `openspec/changes/archive/2026-07-11-use-host-default-resize-blank`.
    - Resize suspension no longer imposes indexed black:
      - ANSI output emits hide-cursor where supported, reset-style, home, and
        clear, with no explicit foreground or background color
      - terminals therefore expose their configured default background,
        including non-black colors and transparency where supported
      - native Windows blank cells use the active console buffer's current
        attributes rather than FVision `Style::default()` conversion
      - custom `OutputDriver::blank_for_resize` implementations remain
        host-owned and should expose their natural empty surface without stale
        application geometry
    - The 100 ms quiet period, event ordering, cache invalidation, final full
      repaint, and immediate fallback for unsupported custom hosts are
      unchanged.
    - Automated validation passed:
      - `cargo fmt --all --check`
      - `cargo test --all-targets --quiet`: 952 library tests and 9
        `hello_window` tests, all green
      - `cargo test --release --lib --quiet`: 952 optimized tests, all green
      - `cargo clippy --all-targets --all-features -- -D warnings`
      - `RUSTDOCFLAGS='-D warnings' cargo doc --no-deps`
      - focused ANSI default-rendition and resize regressions
    - Manual validation passed in a terminal configured with a non-black
      background: resize suspension exposes the host background and the final
      application frame repaints correctly after the quiet period.

2026-07-13: OpenSpec tooling updated
    - The repository's OpenSpec skills were updated to OpenSpec 1.6.0.
    - Before the next OpenSpec operation, reload the current skill instructions
      from disk in full; do not rely on workflow details retained from the
      earlier OpenSpec version.

2026-07-13: Portable `.fvui` DSL exploration
    - The canonical text DSL is intended to be shared unchanged by the Rust,
      Python, MISRA-C++, and Ada ports. Language-specific compile-time macros,
      generators, and builder APIs may differ while consuming the same source
      language and semantic model.
    - The first DSL-completion scope uses typed host actions as its only
      imperative escape: controls emit portable, typed semantic actions and
      host-language code owns state mutation and business logic.
    - Small local assignment handlers such as
      `clicked => page = page + 1` are deliberately deferred to a later change.
      They remain a desirable missing feature to explore after the portable
      typed-property, binding, action, control, and conformance foundation is
      complete; do not let them expand the current change scope.

2026-07-13: Portable `.fvui` 1.0 apply in progress
    - Active OpenSpec change:
      `openspec/changes/complete-portable-fvui-language`.
    - `.fvui` is now the sole portable text grammar. The old headerless parser,
      its parse/load APIs, string-backed `UiSource` variants, obsolete tests,
      and in-tree source examples were removed. Runtime text/file helpers now
      require `fvui 1;` and mount atomically through the canonical frontend.
    - Rust `FormSpec`, `UiSpec`, components, builders, and macros remain
      explicitly language-specific native helpers. Tracked native fields can
      be read as portable typed `UiValue` values; they do not define or parse a
      second cross-port language.
    - The canonical frontend/runtime now includes source resolution and spans,
      recoverable diagnostics, portable types and checked expressions,
      normalized schemas, components and `@children`, retained typed
      properties and actions, dependency-indexed transactions, retained
      conditionals, and incremental keyed list/tree models.
    - Shared fixtures under `data/fvui` cover valid/invalid syntax,
      normalization, diagnostic spans, control-catalog coverage, and runtime
      property/action/conditional/model transitions for future Rust, Python,
      MISRA-C++, and Ada implementations.
    - Performance regressions verify that unchanged writes schedule no update,
      one changed property among 128 independent bindings updates one retained
      target, and a row change in a 4096-row model emits one local
      notification.
    - Still deliberately deferred to later OpenSpec changes: small local
      assignment handlers, compile-time Rust `.fvui` macros and generated typed
      wrappers, generators/packaging for other ports, general visual
      repeaters/reconciliation, and named/fallback slots.
    - Do not archive or commit yet. Remaining work is final automated quality
      validation plus manual runtime-loaded `.fvui` checks on available hosts;
      unavailable Linux/FreeBSD/Windows checks must be recorded for their
      native machines.
    - Final automated validation passed:
      - `cargo fmt --all --check`
      - `cargo test --all-targets --quiet`: 939 library tests and 10
        `hello_window` tests
      - `cargo test --release --lib --quiet`: 939 optimized tests
      - `cargo clippy --all-targets --all-features -- -D warnings`
      - `RUSTDOCFLAGS=-Dwarnings cargo doc --no-deps`
      - `git diff --check`
      - strict validation of `complete-portable-fvui-language`
      - `cargo llvm-cov --all-targets --summary-only`: 81.05% line,
        80.14% function, and 79.97% region coverage overall; the new `.fvui`
        frontend/runtime modules were reviewed individually. One live
        countdown test remains active normally but is ignored under coverage
        because instrumentation can consume a full second before its first
        frame.
    - Only OpenSpec task 9.4 remains: manual runtime-loaded `.fvui` validation
      in an available terminal, followed by native Linux, FreeBSD, and Windows
      console checks on their respective machines. The current macOS host has
      no native Linux/FreeBSD/Windows console, so those follow-ups cannot be
      completed locally.
    - A final implementation/spec comparison caught an actual false-completion
      before handoff: common layout declarations were present in schemas but
      several did not reach retained layout metadata. The apply now includes
      the built-in nominal enums `Visibility`, `Alignment`, `BorderStyle`, and
      `SizeTarget`; per-axis min/preferred/max/stretch constraints; typed
      content/cell/percent/fill shell targets; viewport margins; resizable
      policy; grid placement/spans; border/alignment lowering; and retained
      one-way updates for child constraints and visibility. The shared
      `responsive-layout` normalized fixture plus a memory-render test verify
      75%-with-min/max sizing, fill height, grid placement, and a collapsed
      child becoming visible without remounting.
    - Property schemas now distinguish reactive one-way properties from
      genuinely editable two-way properties. A `<=>` binding on display-only
      text, layout metadata, or another non-editable target is rejected instead
      of being accepted without a UI-to-state path.
    - OpenSpec reports 48/49 tasks complete. To finish task 9.4 on macOS, run
      `hello_window`, open `File -> Samples -> .fvui 1.0`, and exercise focus,
      typing, terminal resize, all three palettes, the conditional detail
      state, list/tree model actions, and typed action dispatch. Record Linux,
      FreeBSD, and Windows console validation as native-machine follow-ups when
      unavailable; archive and commit only after the available-terminal check
      passes.
    - The first manual inspection exposed a weak demo rather than a language
      failure: it opened at an undersized content measurement, lacked useful
      padding/action alignment, discarded `MountedFvui`, and therefore offered
      no visible way to exercise host action dispatch or retained mutation.
      The inspection path now retains its mounted state for the command loop,
      opens as a bounded responsive/resizable dialog, and provides three live
      probes: `Details` toggles a retained conditional through an `in-out`
      property, `Add row` incrementally mutates the observable list model, and
      `OK` delivers a typed string action to the host and updates the bound
      caption. A focused `hello_window` test covers all three transitions.
      Manual task 9.4 remains open until this revised probe is checked in the
      available terminal.
    - Manual task 9.4 subsequently passed in the available macOS terminal:
      all three palettes render correctly; responsive resizing works; the
      declared minimum dimensions prevent destructive over-shrinking;
      `Details` mounts/unmounts the conditional description; `Add row`
      incrementally appends to the retained model; and `OK` sends the typed
      caption action to the Rust host, which writes the result back into the
      first bound line. List selection intentionally does not affect `OK`,
      because this probe verifies the caption action rather than a selection
      binding. Native Linux, FreeBSD, and Windows console checks remain
      recorded follow-ups for their respective hosts and are not blockers for
      completing this apply. OpenSpec now has all 49 tasks complete and is
      ready to archive; do not commit before archiving.
    - The completed change was archived and its delta specs were synced into
      the curated main specs as
      `openspec/changes/archive/2026-07-13-complete-portable-fvui-language`.
      OpenSpec applied 21 added requirements and 4 modified requirements, with
      no removals or renames. Before archive, two existing scenario names had
      to be preserved in the strengthened modified requirements
      (`Declarative form` and `Program state changes`), along with the existing
      builder/text/macro layout scenario identities; this prevented the sync
      from accidentally dropping established contract coverage. The portable
      `.fvui` 1.0 implementation change is now complete and archived.

2026-07-14: Portable `.fvui` local-assignment proposal
    - Active OpenSpec change:
      `openspec/changes/add-fvui-local-assignments`.
    - The agreed feature boundary is one event handler containing exactly one
      existing typed host action call or one assignment of a pure expression
      to `self.property`:
      `on activated: self.page = self.page + 1;`.
    - Local assignment targets are limited to lexical-component `private`,
      `out`, and `in-out` properties. Host-owned `in` properties, control
      properties, model fields, imported/child state, and generalized l-values
      remain invalid. The existing expression type/evaluation rules apply to
      the right-hand side.
    - Assignment dispatch will use the existing dependency-directed retained
      transaction and report an explicit mounted outcome distinct from both an
      unhandled command and a typed host action. Component action forwarding
      may be consumed by a parent-local assignment with `self` resolved in the
      lexical parent component.
    - Explicit non-goals for this change: statement blocks, multiple or
      compound assignments, local variables, control flow, arbitrary
      functions/scripting, concise-form assignment rows, model mutation
      statements, and Rust compile-time `.fvui` integration. Compile-time Rust
      translation remains the next separate exploration after this change.

2026-07-14: Portable `.fvui` local assignments implemented
    - The completed OpenSpec change was archived as
      `openspec/changes/archive/2026-07-14-add-fvui-local-assignments`.
      Its deltas were synced into the curated `fvui-language` and
      `declarative-ui` main specs before archiving.
    - Event bindings now normalize to one language-neutral tagged handler:
      either the existing typed action call or one assignment to exactly one
      lexical `self.property`. `private`, `out`, and `in-out` are writable;
      host-owned `in` properties are rejected. The right side remains a pure,
      type-checked portable expression and is evaluated from current instance
      state before any write occurs.
    - Control events and component action forwarding share the handler model.
      A child action may be consumed by an assignment in its lexical parent;
      action forwarding and host callbacks retain their previous behavior.
      Concise form rows remain action-call-only.
    - Mounted dispatch now takes `&mut Root` and returns
      `FvuiDispatchOutcome::{Unhandled, LocalMutation { changed }, Action}`.
      Local writes enter the existing dependency transaction, so bindings,
      conditionals, two-way equivalences, and layout targets update without a
      remount. Rich control events use the same outcome contract.
    - `command_for_control_event(widget, event)` provides a stable test/host
      lookup for command-producing events without exposing authored command
      IDs. The `hello_window` inspector's Details button now toggles its
      visible conditional with `self.details = !self.details`, with no host
      action round trip.
    - The shared corpus promotes `local-assignment.fvui` to valid normalized
      and runtime coverage. It verifies repeated current-state evaluation,
      unchanged writes, rich-event dispatch, reactive updates, evaluation
      failure before write, instance isolation, parent consumption of a child
      action, explicit outcomes, and unhandled commands. New invalid fixtures
      cover read-only `in`, malformed target, type mismatch, and statement
      block diagnostics.
    - Final validation passed:
      - `cargo fmt --all -- --check`
      - `cargo test --all-targets --all-features`: 945 library tests and all
        examples, including 10 `hello_window` tests
      - `cargo test --release --lib --all-features`: 945 optimized tests
      - `cargo clippy --all-targets --all-features -- -D warnings`
      - `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --all-features`
      - `cargo llvm-cov --all-targets --summary-only`: 81.42% line, 80.48%
        function, and 80.32% region coverage overall; changed modules report
        94.09% line for normalized, 85.40% parser, 82.47% retained, and 80.76%
        semantic coverage
      - `git diff --check`
      - strict OpenSpec validation of the active change and, after syncing,
        all 14 main-spec/archive items
    - Still deferred to separate changes: statement blocks/multiple or
      compound statements, local variables and general scripting, generalized
      l-values/model mutation, and Rust compile-time `.fvui` translation plus
      generated wrappers.

2026-07-15: Rust build-time `.fvui` translation apply
    - Active OpenSpec change:
      `openspec/changes/compile-fvui-to-rust`.
    - The repository is now a Cargo workspace retaining the root `fvision`
      package and adding the optional `fvision-build` helper, a generated-code
      fixture crate, and a concise runnable build-generated example package.
    - `build.rs` can compile one or several external portable `.fvui` entries,
      including transitive imports and optional custom control schemas. It
      emits deterministic Rust constructors for the canonical
      `NormalizedDocument` beneath `OUT_DIR`, publishes one aggregate path,
      and applications include its entry modules with
      `fvision::include_fvui!()`.
    - Generated entry modules expose `prepare`, `prepare_with`, `mount`, and
      `mount_with`. They enter the existing retained lowerer through the
      versioned private `fvui_codegen_v1` boundary, so source is not reparsed
      at startup and incompatible helper/runtime versions fail at Rust compile
      time. Runtime text/file loading remains available and may coexist with
      generated entries.
    - `CompiledFvuiRequest` supplies initial semantic-path properties,
      observable models, and runtime native factories. Portable custom schemas
      are validated by the build helper; native factory closures remain a host
      runtime concern. Generated typed property/action wrappers are explicitly
      deferred rather than implied by this change.
    - Exact parity tests compare generated reconstruction with canonical
      runtime normalization, including identities and source spans. Retained
      parity replays host property writes, local assignments, richer control
      events, typed actions, conditionals, model insertion, layout rendering,
      custom controls, and unhandled commands against memory surfaces.
    - Build-helper regressions cover Unicode/string escaping, every normalized
      leaf variant, deterministic naming/output, invalid source, missing and
      subsequently created imports, collisions, absent schemas/factories,
      incompatible support ABI, atomic publication, stale-output prevention,
      and Cargo tracking for entries and transitive imports.
    - Final automated validation passed:
      - `cargo fmt --all -- --check`
      - `cargo test --workspace --all-targets --all-features`: 945 root
        library tests, 10 `hello_window` tests, 12 build-helper tests, 5
        generated/runtime parity fixture tests, and all examples/packages
      - `cargo test --release --workspace --lib --all-features`: the same 945
        optimized root tests plus build-helper and parity fixture libraries
      - `cargo clippy --workspace --all-targets --all-features -- -D warnings`
      - `RUSTDOCFLAGS='-D warnings' cargo doc --workspace --no-deps --all-features`
      - `cargo llvm-cov --workspace --all-targets --all-features
        --summary-only`: 81.50% workspace line coverage; 86.50% for the new
        emitter, 81.49% for the build helper, and 82.55% for retained `.fvui`
      - `git diff --check`
      - strict OpenSpec validation of `compile-fvui-to-rust`
    - All 21 OpenSpec tasks are complete. The change was archived as
      `openspec/changes/archive/2026-07-15-compile-fvui-to-rust`; archive-time
      synchronization added seven requirements and modified one requirement
      in the canonical specs.

2026-07-15: Typed Rust `.fvui` binding proposal
    - Active OpenSpec change:
      `openspec/changes/generate-typed-rust-fvui-bindings`.
    - The change will complete the Rust build-generated host boundary without
      changing portable `.fvui` 1.0: each entry gains an owning typed `Ui`, a
      mount builder, typed direct-root views, native enum/record/optional
      values, typed observable models, action callbacks, and typed dispatch
      outcomes. Raw `MountedFvui` operations remain explicit escape hatches.
    - Direct root keys become stable accessors; unkeyed roots receive
      deterministic source-order fallback names. Generated names handle Rust
      keywords and fail at build time on final-name collisions instead of
      silently adding unstable suffixes.
    - Property directions shape the generated API: all non-private properties
      are readable, `in` and `in-out` are settable and builder-initializable,
      `out` is read-only to the host, and `private` is absent.
    - The design keeps one retained state machine. Generated calls cache root
      instance IDs once and use emitted property/action/type IDs thereafter;
      updates, models, local assignments, callbacks, and dispatch continue
      through `MountedFvui` rather than a second generated runtime.
    - The proposal also corrects an existing low-level mismatch: unqualified
      initial properties currently affect every matching root despite the
      documented semantic-path contract. Generated builders will use
      structured root targets; unqualified values remain valid only when one
      root match is unambiguous.
    - New generated output targets a versioned `fvui_codegen_v2` support
      boundary. Primary prepare/mount operations return typed wrappers;
      explicitly named raw operations preserve generic prepared/mounted
      handles. Generated callbacks are synchronous and non-reentrant, while
      typed dispatch outcomes provide the natural command-loop integration.
    - Proposal, design, two capability deltas, and the 28-task implementation
      checklist are complete. Strict OpenSpec validation passes; the change is
      ready for `/opsx:apply` and is not yet implemented.

2026-07-15: Typed Rust `.fvui` bindings implemented
    - The completed OpenSpec change was archived as
      `openspec/changes/archive/2026-07-15-generate-typed-rust-fvui-bindings`.
      Archive-time synchronization created the canonical
      `rust-fvui-bindings` capability and updated `rust-fvui-build` with typed
      mounting, root-scoped initialization, and v2 runtime compatibility.
    - `fvision-build` now emits a typed host API for every compiled entry:
      `UiBuilder`, `PreparedUi`, owning `Ui`, direct-root views, typed property
      accessors, action callbacks, typed dispatch outcomes, and explicit raw
      retained-runtime escape hatches. Generated roots cache their retained
      instance IDs after mount and generated operations use semantic IDs rather
      than repeating reflective string lookup.
    - Portable enums and records become deterministic native Rust types, with
      recursive support for primitive, optional, enum, record, and model
      boundaries. Property direction controls the generated surface: readable
      non-private values get getters, `in`/`in-out` values get setters and
      builder initialization, `out` remains host-read-only, and `private`
      properties are omitted.
    - Typed observable-model bindings provide copyable model identities,
      concise root initialization, shared registration, list/tree mutation,
      record-field updates, keys, hierarchy, and expansion state while keeping
      the existing retained transaction and notification machinery as the one
      runtime implementation.
    - Name planning is deterministic and covers Rust keywords, case mapping,
      unkeyed roots, generated prefixes/suffixes, and combined action names.
      Final-name collisions fail the build with both source spans. Generated
      code now targets the versioned `fvui_codegen_v2` support boundary while
      retaining v1 for previously generated modules.
    - Initial-property handling now supports structured root-path/property
      targets and rejects missing, non-writable, mistyped, or ambiguous values
      atomically. Unqualified initialization remains a convenience only when
      exactly one direct root matches.
    - The generated fixture exercises all portable boundary types, property
      directions, multiple roots, imports, custom controls, typed actions and
      dispatch, local assignments, shared list/tree models, and model mutation.
      Build-helper failures cover direct and generated-name collisions, ABI
      mismatch, ambiguous initialization, stale output, and partial publication.
      The runnable build-generated example and helper documentation now lead
      with the typed API and show raw escape hatches explicitly.
    - Final automated validation passed:
      - `cargo fmt --all -- --check`
      - `cargo test --workspace --all-targets --all-features`: 948 root
        library tests, 10 `hello_window` tests, 17 build-helper tests, 7 typed
        generated fixture tests, and all examples/packages
      - `cargo test --release --workspace --lib --all-features`: the same 948
        optimized root tests plus build-helper and generated fixture libraries
      - `cargo clippy --workspace --all-targets --all-features -- -D warnings`
      - `RUSTDOCFLAGS='-D warnings' cargo doc --workspace --no-deps --all-features`
      - `cargo run -p fvision-fvui-build-example`
      - `cargo llvm-cov --workspace --all-targets --all-features
        --summary-only`: 81.74% workspace line coverage; 89.53% for the new
        binding generator, 93.91% for normalized-document code generation,
        81.98% for the build helper, and 83.91% for retained `.fvui`
      - `git diff --check`
      - strict OpenSpec validation of the active change and all 15 curated
        spec/change items
    - No new rendering or event-loop path was introduced: typed bindings are
      build-time code generation plus thin calls into the existing retained
      runtime. Runtime file/string loading remains available and portable
      `.fvui` 1.0 is unchanged.

2026-07-16: Rust reference-implementation audit proposal
    - Active OpenSpec change:
      `openspec/changes/audit-rust-reference-implementation`.
    - This is a second-generation audit using the archived July 5 deep audit as
      a baseline. Since that audit, the implementation gained retained
      constraint layout, resize stabilization, component child projection, a
      complete portable `.fvui` frontend/runtime, local assignments, Cargo
      build-time translation, and typed generated Rust bindings.
    - The audit is deliberately report-only. Its apply phase may run existing
      gates and disposable measurement probes, but it must not edit production
      code, tests, manifests, dependencies, canonical behavior specs, or
      permanent benchmark infrastructure. Even trivial defects become findings
      for later separately reviewed remediation changes.
    - Planned review tracks cover:
      - reconciliation of findings F-001 through F-006 and their follow-ups
      - baseline gates, dependencies, dangerous constructs, unsafe/FFI, panic
        and externally influenced failure boundaries
      - runtime state, focus/capture/commands, retained transactions,
        components, local assignments, actions, and observable models
      - constraint layout, rendering/damage, resize, cursors, and backends
      - the `.fvui` lexer/parser/resolver/semantic/normalization/lowering chain
      - Cargo build translation, generated Rust safety/determinism, typed APIs,
        and v1/v2 compatibility
      - scenario-based runtime/compiler performance and scaling measurements
      - public API consistency, style, comments, complexity, tests, OpenSpec
        alignment, portability, and real-host validation needs
    - Every finding will carry severity, confidence, evidence, impact,
      recommendation, remediation class, disposition, and cross-language
      relevance. The report must distinguish portable behavior from Rust-only
      implementation concerns and must describe Python, MISRA-C++, and Ada as
      independent implementations, never bindings to the Rust crate.
    - The apply deliverable will be
      `openspec/changes/audit-rust-reference-implementation/audit-report.md`,
      followed by dependency-ordered proposals for fixes/refactors,
      measurements, and platform validation in later sessions.

2026-07-16: Rust reference-implementation audit apply completed
    - The report-only OpenSpec apply is complete. The durable report is:
      `openspec/changes/audit-rust-reference-implementation/audit-report.md`.
    - The audited implementation commit is
      `b18287f55f977d22e23cb18d9c9e54a9ccb0471e`. Production code, tests,
      manifests, dependencies, examples, canonical behavior specs, and
      permanent benchmark infrastructure were not edited during the audit.
      Disposable probes remained outside the repository under `/tmp`.
    - Normal gates are healthy:
      - workspace formatting, debug/all-target tests, optimized library tests,
        strict Clippy, warning-denied rustdoc, generated-example execution, and
        `git diff --check` passed
      - workspace coverage is 81.74% line, 80.48% function, and 80.74% region;
        branch coverage is unavailable
      - the coverage-only ignored live-countdown test remains active in normal
        debug/release runs
    - The audit found no P0 issue. Rust remains a strong reference candidate,
      but should not yet be frozen as the behavioral reference for the
      independent Python, MISRA-C++, and Ada implementations.
    - Confirmed findings:
      - P1: a failed retained dependency evaluation can leave the initiating
        property committed, violating atomic host/generated/local/two-way
        transaction behavior
      - P2: `FileSourceResolver` can escape its configured root through a
        symlink
      - P2: deeply valid nested UI/component/import inputs can abort with stack
        overflow instead of returning a bounded diagnostic
      - P2: iterating rows of a zero-width public `Surface` panics
      - P2: `wasm32-unknown-unknown` custom-host compilation fails because
        FreeBSD C-layout aliases are compiled unconditionally
      - P2: component default preparation is quadratic; a 2,000-property
        release probe took roughly 0.36-0.37 seconds in both runtime-loaded and
        generated paths
      - P3: Cargo license/publication/MSRV/repository metadata is not aligned
        with the intended GPLv3/commercial release plan
    - Explicit no-action decisions remain for the broad additive `Application`
      compatibility facade, the large `WidgetNode` enum dispatch hub,
      invariant-only/generated-ABI panics, coverage percentage by itself, and
      currently linear generated-source growth.
    - Recommended remediation order:
      1. transaction failure atomicity
      2. resolver containment, bounded nesting/imports, empty-axis surfaces,
         and no-built-in-host compilation
      3. dependency-ordered component default evaluation
      4. release policy/metadata before public release
      5. the recorded Windows, Linux console/GPM, FreeBSD console/sysmouse,
         terminal-emulator, and custom-host validation matrix after code
         stabilization
    - All 72 apply tasks are complete. The active change is ready for
      `/opsx:archive`; archive before committing.

2026-07-16: Rust reference-implementation audit archived
    - Archived as:
      `openspec/changes/archive/2026-07-16-audit-rust-reference-implementation`.
    - The six audit-process requirements were synchronized into
      `openspec/specs/quality-portability/spec.md`.
    - Strict validation passed for all 15 canonical specifications and
      `git diff --check` is clean.
    - The next OpenSpec work should explore remediation of the report findings,
      starting with F-101 retained transaction failure atomicity.

2026-07-16: F-101 retained `.fvui` transactions made atomic
    - Archived OpenSpec change:
      `openspec/changes/archive/2026-07-16-make-fvui-transactions-atomic`.
    - `MountedFvui::transact` now has a sparse prepare/commit architecture.
      Preparation evaluates the full dependency closure against staged
      property and binding overlays, coalesces repeated target writes, converts
      and validates typed retained mutations, prepares model projections and
      layout options, and performs no mutation of mounted state or `Root`.
      Commit begins only after every recoverable operation succeeds.
    - Failed host setters, generated setters, local assignments, forwarded
      assignments, editable two-way synchronization, custom-control
      validation, invalid conversions, late dependent failures, and the
      evaluation limit now preserve component properties, binding caches,
      controls, model-target registration, focus, render damage, and rendered
      output.
    - Successful work remains dependency-directed. Transactions use sparse
      maps/vectors and do not clone or remount the complete retained tree.
      Repeated property, binding, and retained-target updates commit only their
      final deterministic values.
    - Built-in retained updates now have read-only target/value probes before
      commit. This also corrected reactive text updates for `BrowseButton` and
      `CommandIcon`, whose schemas already advertised the property but whose
      recursive setter previously handled only ordinary `Button`.
    - Breaking custom-factory migration:
      - `CustomControlFactory::update(&mut Root, ...) -> Result<bool, String>`
        was removed.
      - Reactive factories keep `supports_update`, implement
        `validate_update(&Root, ..., &UiValue, ...) -> Result<(), String>`, and
        then implement infallible `apply_update(&mut Root, ..., UiValue, ...)`.
      - Validation must be side-effect free. Application must not reject or
        panic after successful validation.
    - Atomicity regressions cover valid-early/failing-late bindings, exact
      property/control/focus/damage/render preservation, generated setters,
      unchanged writes, evaluation-limit exhaustion, custom rejection,
      local/forwarded assignment failure, and two-way downstream failure.
    - Final validation passed:
      - `cargo fmt -- --check`
      - `cargo test --workspace --all-targets --all-features`: 952 root tests,
        10 `hello_window` tests, 17 build-helper tests, 7 generated-fixture
        tests, and all examples/packages
      - `cargo test --release --workspace --lib --all-features`: the same 952
        optimized root tests plus build-helper and generated-fixture libraries
      - `cargo clippy --workspace --all-targets --all-features -- -D warnings`
      - `RUSTDOCFLAGS='-D warnings' cargo doc --workspace --no-deps
        --all-features`
      - `cargo run --manifest-path examples/fvui_build/Cargo.toml --quiet`
      - `git diff --check`
      - strict validation of the active change and all 15 canonical OpenSpec
        specifications
    - Next audit remediation finding: F-102 filesystem resolver containment
      through symlinks.

2026-07-16: F-102 filesystem-backed `.fvui` imports contained
    - Archived OpenSpec change:
      `openspec/changes/archive/2026-07-16-contain-fvui-filesystem-resolver`.
    - `FileSourceResolver` now retains the lexical relative-path checks and
      additionally canonicalizes both its configured root and every existing
      import target before reading source text.
    - A target whose canonical path is outside the canonical root is rejected
      with `PermissionDenied`, including direct file aliases, aliased
      intermediate directories, and chained aliases. A configured root that is
      itself an alias works normally.
    - Filesystem aliases whose target remains inside the root are accepted.
      The returned logical source name is the canonical root-relative path, so
      every alias of one source shares compiler duplicate/cycle identity.
      Imports from an aliased source consequently resolve relative to the
      source's canonical location.
    - Missing targets preserve `NotFound`; unreadable targets preserve their
      filesystem error; absolute and explicit-parent imports remain rejected
      before filesystem access.
    - The portable language contract describes observable containment and
      stable identity without requiring Rust's canonicalization API. The
      implementation is a stable-filesystem containment boundary, not a
      platform-specific race-proof sandbox against concurrent malicious
      filesystem mutation.
    - Regressions cover nested resolution, missing targets, direct/nested/
      chained escapes, in-root aliases, aliased roots, and compiler source
      identity. Alias creation tests are Unix-gated because unprivileged
      Windows test environments cannot reliably create symlinks.
    - Final validation passed:
      - `cargo fmt --all -- --check`
      - `cargo test --workspace --all-targets --all-features`: 957 root tests,
        10 `hello_window` tests, 17 build-helper tests, 7 generated-fixture
        tests, and all examples/packages
      - `cargo test --workspace --lib --all-features --release`: the same 957
        optimized root tests plus build-helper and generated-fixture libraries
      - `cargo clippy --workspace --all-targets --all-features -- -D warnings`
      - `RUSTDOCFLAGS='-D warnings' cargo doc --workspace --all-features
        --no-deps`
      - `cargo run -p fvision-fvui-build-example`
      - `git diff --check`
      - strict validation of the active change and all 15 canonical OpenSpec
        specifications
    - Next audit remediation finding: F-103 bounded failure for deeply nested
      controls, component expansion, and import graphs.

2026-07-16: F-103 excessive `.fvui` complexity now fails recoverably
    - Archived OpenSpec change:
      `openspec/changes/archive/2026-07-16-bound-fvui-input-complexity`.
    - The change defines inclusive portable `.fvui` 1.0 maxima:
      - 128 active syntax-nesting constructs
      - 32 expanded retained structural steps on one root-to-leaf path
      - 16 active component instances on one expansion path
      - 256 active imported sources in one chain, including the root
      - 4,096 distinct logical sources in one compilation, including the root
    - Stable diagnostic categories are `syntax-nesting-limit`,
      `control-depth-limit`, `component-expansion-limit`,
      `import-depth-limit`, and `source-count-limit`. The primary span is the
      first excessive construct or import edge. Runtime and build translation
      reject without constructing or publishing partial output.
    - The parser preflights delimiter nesting and guards recursive unary/type
      forms. Import traversal checks active depth and logical source count
      before insertion/descent while preserving alias, duplicate, cycle,
      missing-import, and deterministic source-order behavior.
    - Semantic analysis validates expanded controls, conditionals, component
      instances, and projected `@children` before retained lowering. Component
      and property dependency cycle traversal is iterative, including long
      shallow declaration graphs.
    - Retained lowering was also simplified to keep recursive dispatch frames
      small and box only transient `WidgetNode` return values. The public
      retained tree remains unboxed. Boundary preparation passes for nested
      rows/columns, generic border containers, tabs/notebooks, and component
      chains. The audit's former depth-80 abort shape now returns
      `control-depth-limit`.
    - Final validation passed:
      - `cargo fmt --all -- --check`
      - `cargo test --workspace --all-targets --all-features`: 966 root tests,
        10 `hello_window` tests, 18 build-helper tests, 7 generated-fixture
        tests, and all examples/packages
      - `cargo test --release --workspace --lib --all-features`: the same 966
        optimized root tests plus build-helper and generated-fixture libraries
      - `cargo clippy --workspace --all-targets --all-features -- -D warnings`
      - `RUSTDOCFLAGS='-D warnings' cargo doc --workspace --no-deps
        --all-features`
      - `cargo run -p fvision-fvui-build-example --quiet`
      - `git diff --check`
      - strict validation of the active change and all 15 canonical OpenSpec
        specifications
    - Next audit remediation finding: F-104 zero-width/empty-axis `Surface`
      row iteration and custom-output semantics, followed by F-105 custom-host
      compilation.

2026-07-16: F-104 empty-axis surfaces and transient empty host sizes defined
    - Archived OpenSpec change:
      `openspec/changes/archive/2026-07-16-define-empty-surface-semantics`.
    - `Surface::rows()` now uses a dedicated exact-size, fused iterator rather
      than `slice::chunks`, whose zero-width precondition made `0xN` surfaces
      unusable.
    - Portable row semantics are explicit:
      - `0xN` yields exactly `N` empty rows
      - `Nx0` and `0x0` yield no rows
      - empty surfaces remain valid values for clone, equality, clear, and
        bounds-checked access
    - An empty initial host size preserves the application's authored bounds.
      Standalone empty resize observations are ignored before output blanking,
      retained relayout, and mouse-position reset.
    - During a timed resize burst, an empty observation extends the quiet
      period but does not replace or blank the latest valid size.
    - Regressions cover all empty-axis combinations through a row-oriented
      custom output driver, initial sizing, immediate resize delivery, and
      timed resize coalescing.
    - Final validation passed:
      - `cargo fmt --all -- --check`
      - `cargo test --workspace --all-targets --all-features`: 972 root tests,
        10 `hello_window` tests, 18 build-helper tests, 7 generated-fixture
        tests, and all examples/packages
      - `cargo test --release --workspace --lib --all-features`: the same 972
        optimized root tests plus build-helper and generated-fixture libraries
      - `cargo clippy --workspace --all-targets --all-features -- -D warnings`
      - `RUSTDOCFLAGS='-D warnings' cargo doc --workspace --no-deps
        --all-features`
      - `cargo run -p fvision-fvui-build-example --quiet`
      - `git diff --check`
      - strict validation of the active change and all 15 canonical OpenSpec
        specifications
    - Next audit remediation finding: F-105 custom-host compilation on targets
      without a built-in terminal backend.

2026-07-16: F-105 custom-host targets compile without built-in terminal APIs
    - Archived OpenSpec change:
      `openspec/changes/archive/2026-07-16-compile-custom-host-targets`.
    - The shared FreeBSD keymap C layout now uses
      `core::ffi::{c_uchar, c_uint, c_ushort}`. These are standard C aliases
      available on no-OS targets and preserve the exact native field contract.
    - Callable FreeBSD ioctls, descriptors, requests, and error handling remain
      under `target_os = "freebsd"` and continue to use the platform `libc`
      contract.
    - Backends explicitly allow dormant built-in-terminal internals on targets
      with neither Unix nor Windows support. Warning-denied cross-compilation
      is therefore clean without pretending that `AutoHostDriver` is usable.
    - `AutoHostDriver` remains `Unsupported` on such targets, while explicit
      `InputDriver`/`OutputDriver`, `DriverPair`, application, widget, event,
      and surface APIs compile normally.
    - Final validation passed:
      - `RUSTFLAGS='-D warnings' cargo check --workspace --all-features
        --target wasm32-unknown-unknown`
      - `RUSTFLAGS='-D warnings' cargo check --target
        wasm32-unknown-unknown --example custom_driver --all-features`
      - focused FreeBSD decoder/capability tests: 13 passed
      - focused automatic-host policy tests: 15 passed
      - `cargo fmt --all -- --check`
      - `cargo test --workspace --all-targets --all-features`: 972 root tests,
        10 `hello_window` tests, 18 build-helper tests, 7 generated-fixture
        tests, and all examples/packages
      - `cargo test --release --workspace --lib --all-features`: the same 972
        optimized root tests plus build-helper and generated-fixture libraries
      - `cargo clippy --workspace --all-targets --all-features -- -D warnings`
      - `RUSTDOCFLAGS='-D warnings' cargo doc --workspace --no-deps
        --all-features`
      - `cargo run -p fvision-fvui-build-example --quiet`
      - `git diff --check`
      - strict validation of the active change and all 15 canonical OpenSpec
        specifications
    - Next audit remediation finding: F-106 quadratic retained `.fvui`
      component-default preparation.

2026-07-16: F-106 component defaults prepare in dependency order
    - Archived OpenSpec change:
      `openspec/changes/archive/2026-07-16-linearize-component-default-preparation`.
    - The retained lowerer derives and caches one deterministic topological
      default order per normalized component. Dependencies constrain the order;
      otherwise source order is preserved.
    - Every component instance starts with portable type-default values.
      Authored defaults then evaluate exactly once in dependency order, before
      instance assignments and host/root initial overrides.
    - Defaults remain construction-time initializers rather than reactive
      bindings. A default that reads a property without an authored default
      therefore sees that property's portable type value, even when the
      instance later overrides it.
    - Default-expression failures now abort preparation instead of silently
      leaving a type default in place. A malformed generated normalized
      document whose defaults contain a cycle is rejected with a recoverable
      lowering error.
    - Runtime-loaded and build-generated `.fvui` documents share the same
      lowerer and have focused parity coverage for ordering, overrides, and
      failures.
    - Disposable release measurements repeated the audit's increasing-property
      shape:

      | Properties | Runtime before | Runtime after | Generated before | Generated after |
      | ---: | ---: | ---: | ---: | ---: |
      | 10 | 0.212 ms | 0.203 ms | 0.072 ms | 0.012 ms |
      | 100 | 1.803 ms | 0.356 ms | 1.257 ms | 0.030 ms |
      | 200 | 5.678 ms | 0.472 ms | 4.357 ms | 0.045 ms |
      | 300 | 10.648 ms | 0.580 ms | 9.206 ms | 0.067 ms |
      | 500 | 26.998 ms | 0.901 ms | 24.222 ms | 0.110 ms |
      | 1,000 | 96.196 ms | 1.682 ms | 90.185 ms | 0.254 ms |
      | 2,000 | 371.260 ms | 3.342 ms | 358.629 ms | 0.494 ms |

      The post-change curve is linear rather than the previous repeated-pass
      quadratic growth. The disposable probe was removed after recording the
      result.
    - Final validation passed:
      - `cargo fmt --all -- --check`
      - `cargo test --workspace --all-targets --all-features`: 976 root tests,
        10 `hello_window` tests, 18 build-helper tests, 8 generated-fixture
        tests, and all examples/packages
      - `cargo test --release --workspace --lib --all-features`: the same 976
        optimized root tests plus build-helper and generated-fixture libraries
      - `cargo clippy --workspace --all-targets --all-features -- -D warnings`
      - `RUSTDOCFLAGS='-D warnings' cargo doc --workspace --no-deps
        --all-features`
      - `cargo run -p fvision-fvui-build-example --quiet`
      - `RUSTFLAGS='-D warnings' cargo check --workspace --all-features
        --target wasm32-unknown-unknown`
      - `RUSTFLAGS='-D warnings' cargo check --target
        wasm32-unknown-unknown --example custom_driver --all-features`
      - `git diff --check`
      - strict validation of the active change and all 15 canonical OpenSpec
        specifications
    - Next audit remediation finding: F-107 release metadata and licensing
      alignment. This likely requires product-policy input before changes are
      proposed.

2026-07-16: F-107 release policy and Rust metadata aligned
    - Archived OpenSpec change:
      `openspec/changes/archive/2026-07-16-align-release-policy-metadata`.
    - Product licensing decisions supplied by the copyright holder:
      - the Rust implementation is GPL version 3 only
      - the planned Python implementation will use the same GPL-3.0-only
        source license
      - both may also be offered under separately negotiated commercial
        licenses
      - planned MISRA-C++ and Ada implementations are independent
        commercial-only products
    - Copyright holder: AMEBA Technologies GmbH & Co. KG.
    - The repository now contains the unmodified GNU GPL version 3 text in
      `LICENSE` and a separate `COMMERCIAL-LICENSE.md` availability notice.
      The notice is not itself a commercial license and grants no rights beyond
      the GPL; actual commercial rights require a separate written agreement.
    - The `fvision` and `fvision-build` Cargo packages now declare:
      - `license = "GPL-3.0-only"`
      - `rust-version = "1.96"`
      - `authors = ["AMEBA Technologies GmbH & Co. KG"]`
      - `publish = false`
    - Repository, homepage, hosted-documentation, and package-readme metadata
      remain unset rather than using placeholders. Publication and the full
      commercial agreement are later release/business changes.
    - Focused package tests assert the SPDX license, MSRV, author, canonical
      GPL heading/version, company notice, and separate-agreement wording.
      `cargo metadata --no-deps --format-version 1` confirms the same values
      and empty publication lists for both library packages.
    - `cargo package --list --allow-dirty` was inspected without publishing.
      The root package includes both license notices. The nested helper remains
      unpublished; its standalone package-content curation, including any
      duplicated legal text, is intentionally deferred to the publication
      change so this repository keeps one canonical GPL text now.
    - This resolves the final code-independent audit finding. The remaining
      audit follow-up is the real-host validation matrix after code
      stabilization.
    - Final validation passed:
      - focused root/helper release-metadata tests
      - `cargo metadata --no-deps --format-version 1`
      - `cargo package --list --allow-dirty` for `fvision` and
        `fvision-build` without publishing
      - `cargo fmt --all -- --check`
      - `cargo test --workspace --all-targets --all-features`: 977 root tests,
        10 `hello_window` tests, 19 build-helper tests, 8 generated-fixture
        tests, and all examples/packages
      - `cargo test --release --workspace --lib --all-features`: the same 977
        optimized root tests plus build-helper and generated-fixture libraries
      - `cargo clippy --workspace --all-targets --all-features -- -D warnings`
      - `RUSTDOCFLAGS='-D warnings' cargo doc --workspace --no-deps
        --all-features`
      - `cargo run -p fvision-fvui-build-example --quiet`
      - warning-denied workspace and custom-driver wasm checks
      - `git diff --check`
      - strict validation of the active change and all 15 canonical OpenSpec
        specifications

2026-07-17: Alpine Linux-console/GPM host validation
    - On Alpine Linux running under UTM's Apple Virtualization backend, runtime
      detection reports `LinuxConsole` and GPM input reaches the application.
    - The software mouse cursor is visible and clicking/dragging works, but its
      motion is slower than the simultaneously visible macOS host cursor.
    - The same motion mismatch occurs with GPM on the plain Linux console while
      FVision is not running. UTM's input-capture control does not change it.
      This isolates the behavior below FVision, in the Apple Virtualization,
      Linux input, or GPM motion-scaling path; the FVision GPM backend must not
      compensate for it.
    - Follow-up host diagnosis should inspect the GPM command line and Linux
      input-device type, then tune GPM responsiveness if needed. This does not
      currently block the Linux-console driver validation.

2026-07-17: programmable-console palette stabilization (OpenSpec apply)
    - Active OpenSpec change:
      `openspec/changes/stabilize-programmable-console-palettes`.
    - `ColorTable16` is always logical ANSI order: black, red, green,
      yellow, blue, magenta, cyan, white, then the eight bright slots.
      Linux palette controls use that order directly. Only the Windows native
      adapter converts to VGA attribute-bit order.
    - The incorrect Linux ANSI/VGA `GIO_CMAP`/`PIO_CMAP` byte permutation was
      removed. `GIO_CMAP` remains an optional read-only source for the
      configured default logical table.
    - Linux no longer calls `PIO_CMAP`, which changes kernel defaults and all
      allocated virtual consoles. A Linux-console output session now writes
      one buffered set of console-local `OSC P n rrggbb` controls when a
      custom table becomes active and `OSC R` when returning to a normal theme
      or tearing down. Repeated requests are no-ops; failed activation attempts
      a reset and makes quantization fall back to the discovered/default table.
    - The dark 16-color gamut now dedicates exact physical slots to dark field,
      dialog gray, muted/comment gray, normal/bright text, selection/accent,
      keyword purple, type cyan, warm string, number green, warning red,
      function yellow, and blue. Comments no longer quantize to the warm
      string color.
    - Follow-up Alpine testing showed that major frame families also need exact
      constrained-color representatives. The normal-red slot now carries the
      dark alarm-dialog surface, the bright-red slot carries the warm string
      and warning family, and the bright-blue slot carries the dark secondary
      window. Ordinary windows remain on the dark field slot and primary
      dialogs on the dialog-gray slot; active and dragging states keep the same
      family background.
    - Normal dark button faces also collapsed into the primary dialog gray.
      The constrained gamut now gives button/border gray its own slot, moves
      muted/comment gray to another slot, and uses one blended gold entry for
      the visually close hotkey and syntax-function roles. This keeps ordinary
      buttons visibly distinct without sacrificing muted-text readability or
      any major frame-family surface.
    - Linux `SGR 1` and Windows foreground intensity can silently change slot
      `n` into slot `n+8`. While a programmable custom table is active, both
      constrained renderers therefore preserve the quantized logical slot
      instead of allowing bold emphasis to select an unrelated semantic color.
    - The Linux virtual console also implements SGR underline through a legacy
      attribute color, commonly replacing an explicitly selected foreground
      with cyan. The Linux-console profile now omits underline decoration so
      colored button mnemonics retain their dark/classic hotkey foreground;
      terminal-emulator profiles continue to emit underline normally.
    - Windows native output now captures the exact original native color
      table, converts logical theme tables only at the Win32 boundary,
      quantizes RGB against the table actually installed, invalidates retained
      output after transitions, and restores the captured native table exactly.
      Windows VT output remains on the ordinary ANSI/truecolor path.
    - Automatic ANSI terminals, the FreeBSD console, wasm/custom drivers, and
      embedded/LCD outputs may continue to ignore the optional surface table
      hint; no terminal API leaked into their contract.
    - Automated validation passed:
      - `cargo fmt --all -- --check`
      - `cargo test --workspace --all-targets --all-features` (987 root tests
        plus workspace/example tests)
      - `cargo clippy --workspace --all-targets --all-features -- -D warnings`
      - `RUSTDOCFLAGS='-D warnings' cargo doc --workspace --no-deps
        --all-features`
      - `cargo run -p fvision-fvui-build-example --quiet`
      - `cargo check --workspace --all-targets --target
        x86_64-unknown-linux-musl` (only the pre-existing `libc::time_t`
        deprecation warning)
      - `cargo check --workspace --all-targets --target
        x86_64-pc-windows-gnu` (successful; dormant cross-target warnings only)
      - warning-denied wasm workspace and custom-driver checks
      - `git diff --check`
    - Real Alpine testing confirmed the Linux-console mnemonic correction and
      the final constrained gamut: classic, monochrome, and dark transitions
      remain coherent; the alarm dialog is dark red; the secondary window is
      blue; ordinary dark buttons remain distinct from the dialog surface; and
      console colors restore after leaving the application. Remaining visual
      findings are generic widget/theme issues rather than programmable-console
      palette defects and belong in separate changes.

2026-07-18: modal-interrupt application shortcuts (OpenSpec apply)
    - OpenSpec change archived after manual keyboard and status-pointer
      confirmation at
      `openspec/changes/archive/2026-07-18-modal-interrupt-shortcuts`.
    - `CommandAction` now carries a public `ModalShortcutPolicy`. Its default is
      `Blocked`; `interrupts_modal()` or the explicit policy builder opts one
      registered shortcut into `Interrupt`. Duplicate action metadata retains
      the stronger interrupt policy, while static and dynamic command
      enablement remain authoritative.
    - `Application` can install an `ActionRegistry` as a runtime shortcut source
      through setter/builder accessors. Outside a modal, retained root routing
      still runs first so menu mnemonics and widget shortcuts keep precedence.
      During a modal, only an enabled interrupt action is checked first; all
      ordinary menu, status, window, and action shortcuts remain confined.
    - An interrupt ends the nested modal loop and returns its exact command. The
      modal child is removed and pre-modal focus is restored before outer
      application handling resumes; no application callback is run re-entrantly
      inside the modal loop.
    - The complete specialized-helper audit found command loss in Window List,
      Save As, Select Directory, and Edit Colors. Their typed/layered results now
      preserve unrelated commands. Select Directory restores the previous
      working directory and Edit Colors restores the original theme before
      bubbling an interrupt. Character selection and insertion already preserve
      commands and now have explicit regression coverage.
    - `hello_window` installs one canonical `CM_QUIT` action with `Alt+Q` marked
      as modal-interrupting. Its status item is derived from the same action,
      and every modal demo result rebubbles application commands through the
      ordinary handler. `Alt+F`, `Alt+Y`, and `Alt+W` remain blocked while a
      modal is active.
    - Visible status items for enabled interrupt actions also receive a filtered
      pointer press/drag/release sequence during a modal, so clicking Quit has
      the same unwind behavior as its key binding. Ordinary and disabled status
      items remain inert behind the modal. This filtered modal hit test is
      separate from ordinary status handling, which intentionally retains
      pressed visual feedback even for a disabled item without firing it.
    - Automated validation passed:
      - `cargo fmt --all -- --check`
      - `cargo test --workspace --all-targets --all-features` (1001 root tests,
        10 `hello_window` tests, and all workspace/example targets)
      - `cargo clippy --workspace --all-targets --all-features -- -D warnings`
      - `RUSTDOCFLAGS='-D warnings' cargo doc --workspace --no-deps
        --all-features`
      - strict validation of `modal-interrupt-shortcuts`
      - `git diff --check`

2026-07-18: FreeBSD-console fixed-palette dark adaptation (OpenSpec apply)
    - Active OpenSpec change:
      `openspec/changes/adapt-freebsd-console-dark-colors`.
    - Real FreeBSD `vt(4)` is intentionally treated as a fixed-palette host,
      not a programmable console. Stable/15 source evidence:
      - `sys/dev/vt/colors/vt_termcolors.c` initializes the 16 console colors
        and exposes only boot-time `kern.vt.color.N.rgb` tunables.
      - `sys/dev/vt/vt_core.c` does not forward a safe palette-replacement
        contract through the active console tty.
      - `sys/dev/vt/hw/fb/vt_fb.c` owns an internal framebuffer color map but
        does not provide an application-local runtime lifecycle suitable for
        theme switching.
      - `vt_determine_colors()` implements bold by selecting the bright
        counterpart of the foreground slot rather than independent font
        weight.
      Official source references:
      `https://github.com/freebsd/freebsd-src/blob/stable/15/sys/dev/vt/colors/vt_termcolors.c`,
      `https://github.com/freebsd/freebsd-src/blob/stable/15/sys/dev/vt/vt_core.c`,
      and
      `https://github.com/freebsd/freebsd-src/blob/stable/15/sys/dev/vt/hw/fb/vt_fb.c`.
    - The ANSI renderer now has an internal fixed-host color policy. It is
      enabled only for ANSI16 `TerminalFamily::FreeBsdConsole` output whose
      retained surface carries the exact built-in dark logical table.
      Alacritty and other terminal emulators on FreeBSD remain ordinary POSIX
      terminal output and keep ANSI256/truecolor behavior.
    - Dark RGB colors are first classified against the logical dark table,
      then mapped through one documented 16-entry FreeBSD-console map. This
      preserves black fields, dark-gray neutral surfaces, dark-red alarms,
      dark-blue selections/secondary windows, yellow hotkeys, colored syntax,
      readable gray/white text, and distinct muted comments instead of using
      raw nearest-RGB distance against the canonical VGA table.
    - Explicit ANSI indexes `0..15` remain native caller choices and bypass
      semantic remapping. No OSC palette install/reset, framebuffer ioctl,
      loader setting, kernel default, or unrelated console state is changed.
    - While the adapter is active, bold is omitted so FreeBSD `vt(4)` cannot
      silently replace a curated foreground with its bright counterpart.
      Linux-console underline handling and terminal-emulator attributes remain
      unchanged.
    - Entering or leaving the adapter invalidates retained terminal output and
      forces one full repaint. Dark-to-classic and dark-to-monochrome switches
      resume the ordinary ANSI16 policy without emitting a palette reset.
    - Automated tests cover all 16 logical slots, representative theme roles,
      explicit indexes, SGR output, attribute preservation, runtime
      transitions, absence of palette controls, and isolation from POSIX
      terminal and Linux-console paths.
    - Automated validation passed:
      - `cargo fmt --all -- --check`
      - `cargo test --workspace --all-targets --all-features` (1009 root
        tests, 10 `hello_window` tests, 19 build-helper tests, 8 generated
        fixture tests, and all remaining workspace/example targets)
      - `cargo clippy --workspace --all-targets --all-features -- -D warnings`
      - `RUSTDOCFLAGS='-D warnings' cargo doc --workspace --no-deps
        --all-features`
      - strict validation of the active change and all 15 canonical OpenSpec
        specifications
      - `git diff --check`
    - Manual validation still required before archive:
      1. On a real FreeBSD console, compare classic, monochrome, and dark mode;
         inspect desktop/dialog/editor hierarchy, normal and focused buttons,
         hotkeys, disabled states, alarm dialog, secondary window, scrollbars,
         and syntax keyword/type/string/number/comment colors.
      2. Switch dark -> classic -> monochrome -> dark and verify no stale
         indexes or palette changes remain in the shell.
      3. Run the same binary in Alacritty on FreeBSD and confirm its existing
         truecolor dark rendering is unchanged.
      4. If tuning is needed, adjust only the small
         `FREEBSD_DARK_ANSI16_MAP`; do not add palette programming.
    - First real-console dark-mode screenshot received on 2026-07-18 confirmed
      the adapter is active and visually coherent: the desktop remains black,
      the dialog keeps a dark neutral surface, ordinary text and frames remain
      readable, hotkeys are yellow, active accents are blue, and editor syntax
      simultaneously preserves magenta keywords, red strings, green numbers,
      cyan/type accents, blue comments, and gray ordinary text.
    - The same screenshot exposed the fixed palette's missing second dark
      neutral: normal button bodies merged with the dialog and disabled gray
      was misclassified as the muted/comment blue. The follow-up tuning now
      maps dark-theme RGB backgrounds classified as the button/border slot to
      FreeBSD dark blue while keeping the same slot dark gray as a foreground.
      Dark buttons retain that face when disabled and use black text; disabled
      controls on black fields use dark-gray text instead so they remain
      visible. Explicit indexed colors still bypass this target-aware mapping,
      and terminal emulators and Linux remain on their existing paths.
      Focused tests assert FreeBSD SGR `30;44` for disabled buttons and `90;40`
      for disabled controls on black fields; the full validation suite above
      was rerun successfully after this tuning.
    - The user accepted the tuned real-FreeBSD-console rendering on 2026-07-18.
      Together with the preceding classic/monochrome and FreeBSD-Alacritty
      checks and the automated transition/isolation coverage, this completes
      manual task 4.3. The change is ready to archive and merge into the
      canonical OpenSpec specifications.
    - Archived on 2026-07-18 as
      `openspec/changes/archive/2026-07-18-adapt-freebsd-console-dark-colors`.
      Its `backend-hosts`, `rendering-model`, and `theme-palettes` deltas were
      synced into the canonical specifications before archiving.

2026-07-18: Green dark-mode move/resize frames (OpenSpec apply)
    - Active OpenSpec change:
      `openspec/changes/green-dark-drag-frames`.
    - Dark-mode windows and dialogs now render every border cell in the
      existing `DARK_GREEN` role while pointer or keyboard move/resize is
      active. This applies to primary windows, secondary windows, primary
      dialogs, and alert/secondary dialogs.
    - The interaction frame remains single-line. Its family-specific
      background, title, icon, content, and shadow roles are unchanged, and
      releasing or committing the interaction restores the appropriate
      active/inactive frame.
    - No terminal-driver branch was added. Pointer movement, pointer resize,
      and keyboard move/resize already converge on `Window`'s shared dragging
      visual state, so changing the four dark `FrameTheme` foreground roles
      covers rich terminals, Linux console, FreeBSD console, Windows, and
      custom outputs consistently. Classic and monochrome themes are
      unchanged.
    - Theme tests cover the green foreground and single-line glyph family for
      all four dark frame families. Rendering tests cover pointer entry/exit
      on a dialog and keyboard entry/commit on a window, including green
      corner/edge cells, preserved backgrounds, and restored double-line
      active frames.
    - Automated validation passed:
      - `cargo fmt --all -- --check`
      - `cargo test --workspace --all-targets --all-features` (1009 root
        tests, 10 `hello_window` tests, 19 build-helper tests, 8 generated
        fixture tests, and all remaining workspace/example targets)
      - `cargo clippy --workspace --all-targets --all-features -- -D warnings`
      - `RUSTDOCFLAGS='-D warnings' cargo doc --workspace --no-deps
        --all-features`
      - strict validation of the active change and all canonical OpenSpec
        specifications
      - `git diff --check`
    - Manual validation in the local rich terminal passed on 2026-07-18: the
      dark move/resize frame is green and restores normally after the
      interaction.
    - Post-archive platform validation remains: repeat on the real FreeBSD
      console. Its inactive border may remain blue according to the
      fixed-palette adaptation, but move/resize must be visibly green and must
      not change frame/content backgrounds. Any host-specific defect found
      there should be handled as a focused follow-up change.
    - Archived on 2026-07-18 as
      `openspec/changes/archive/2026-07-18-green-dark-drag-frames` after
      syncing its dark move/resize scenario into the canonical
      `theme-palettes` specification.
    - Post-archive validation on real FreeBSD hardware passed: Ctrl+F5 enters
      move/resize mode and the dark interaction border is green. In a FreeBSD
      guest under UTM, bare F5, F6, and Shift+F6 work but Ctrl+F5 does not;
      Linux guests under the same hypervisor accept Ctrl+F5. Because the same
      FreeBSD build works on real hardware and the feature changed no input
      code, treat this as a UTM/FreeBSD keyboard-translation limitation rather
      than an FVision regression unless future raw-keycode evidence shows
      otherwise.
    - A post-archive rendering check found that `EditWindow` redraws its
      bottom-frame indicator (including the line/column text) after the window
      frame. Dark mode still gave that dedicated `indicator_drag_style` a
      white foreground, leaving a white island in the otherwise green drag
      border. Primary and secondary dark editor-window indicator drag roles
      now use `DARK_GREEN` on their unchanged family backgrounds, matching the
      established classic-palette behavior. Classic and monochrome roles are
      unchanged. A rendering regression verifies every indicator-owned cell
      is green during keyboard move/resize and restores afterward. The full
      workspace suite (1010 root tests) and clippy with warnings denied pass.
    - Follow-up monochrome validation found the same dedicated editor drag
      indicator was gray while the surrounding TP6-style interaction frame was
      bright. `Theme::monochrome()` now gives both window and dialog editor
      drag indicators the bright white-on-black role (`0x0F`), matching its
      normal indicator without changing the separate legacy black/white theme.
      A rendering regression covers the indicator-owned cells and single-line
      glyph. The full workspace suite (1011 root tests and all workspace
      targets) passes, and clippy remains warning-free.

2026-07-18: Legacy black/white theme removal (OpenSpec archived)
    - Archived OpenSpec change:
      `openspec/changes/archive/2026-07-18-remove-black-white-theme`.
    - The supported built-in theme set is now exactly classic Turbo Vision
      color, TP6-style structural monochrome, and dark mode. The unreleased
      `Theme::black_white()`, `SyntaxTheme::black_white()`, and
      `ThemeMode::BlackWhite` API surface has been removed rather than carried
      into future standalone language ports.
    - `Theme::monochrome()` now constructs its complete final policy directly
      from the ordinary theme initialization. The old assignment order was
      merged mechanically so current TP6 colors, glyphs, shadows, controls,
      syntax degradation, and scrollbar behavior remain unchanged.
    - Custom one-bit-oriented themes should start from `Theme::monochrome()`
      and override public role fields as needed. Historical journal entries and
      archived OpenSpec changes mentioning Free Vision's `apBlackWhite` remain
      intact as provenance, not current API guidance.
    - Validation covers an exhaustive three-variant mode match,
      monochrome palette-chain roles, owner-context scrollbars, achromatic
      roles, TP6 menu behavior, syntax foreground safety, and representative
      classic and dark theme construction. Automated validation passed:
      - `cargo fmt --all -- --check`
      - `cargo test --workspace --all-targets --all-features` (1011 root
        tests, 10 `hello_window` tests, 19 build-helper tests, 8 generated
        fixture tests, and all remaining workspace/example targets)
      - `cargo clippy --workspace --all-targets --all-features -- -D warnings`
      - `RUSTDOCFLAGS='-D warnings' cargo doc --workspace --no-deps
        --all-features`
      - strict validation of the active change and all canonical OpenSpec
        specifications
      - `git diff --check`
    - A live PTY smoke run opened the Display menu and confirmed that its only
      built-in choices are Turbo Vision, Monochrome, and Dark Mode. Selecting
      each choice through `Esc+Y` plus `M`, `D`, and `T` produced a complete
      repaint, and `Esc+Q` exited cleanly.
    - Archived on 2026-07-18 after syncing the supported built-in theme API
      requirement into the canonical `public-api` specification and tightening
      the canonical `theme-palettes` specification to exactly the three
      supported built-in modes.

2026-07-18: Project identity and public API modernization (OpenSpec archived)
    - Archived OpenSpec change:
      `openspec/changes/archive/2026-07-18-modernize-project-identity-and-api`.
      All 17 tasks and planning artifacts were complete. The delta
      requirements were already synchronized into the canonical
      `project-foundation`, `public-api`, and `theme-palettes` specifications
      before the archive was created.
    - The canonical classic theme API is now `ThemeMode::Classic` and
      `Theme::classic()`. The retained control names are now `ListDialog`,
      `IntegerInput`, `EditableListBox`, `ChangeDirectoryDialog`,
      `ChangeDirectoryDialogCaptions`, `EditableChangeDirectoryDialog`,
      `ChangeDirectoryDialogResult`, and `DirectoryListBox`. The private
      change-directory module and its complete dispatch/build paths were
      renamed consistently, with no compatibility aliases retained.
    - Built-in commands are namespaced as `CommandId::*`; message-box,
      file-dialog, list-dialog, and status-dialog flags are associated
      constants on their option types. `NO_HELP_CONTEXT` replaces the old
      prefixed no-context constant. Exhaustive tests pin every retained
      numeric command identifier and option bit value.
    - Current package metadata, crate documentation, examples, source
      comments, OpenSpec project material, and canonical specifications now
      describe FVision as an independent portable text UI toolkit. The one
      approved public origin statement says that FVision is inspired by the
      Turbo Vision library distributed with Turbo Pascal 6 and the later Free
      Pascal implementation, while explicitly stating that no Pascal source
      was copied. Archived changes, this journal, and Git history remain
      untouched as internal engineering history.
    - `flo_notes.txt` was removed because it was a stale implementation
      inventory. Current requirements and facts are represented by canonical
      specs, project metadata, and this journal. `BUILD_WEEK_SUBMISSION.md`
      now carries the approved public wording and the current submission
      preparation status.
    - A semantic diff review confirmed that palette/RGB/DOS-style values were
      not changed, `.fvui` behavior remains covered by runtime/generated
      parity tests, and command/option values remain stable. During review, a
      mechanically emptied File demo menu was found and restored before the
      final test run; its full command list and mnemonic uniqueness are now
      covered. The Classic palette menu mnemonic was changed to `l` to avoid a
      real collision with Edit Colors.
    - Automated validation passed:
      - `cargo fmt --all --check`
      - `cargo check --workspace --all-targets`
      - `cargo test --workspace --all-targets --all-features` (1014 root
        tests, 10 `hello_window` tests, 19 build-helper tests, 8 generated
        fixture tests, and all remaining workspace/example targets)
      - `cargo clippy --workspace --all-targets --all-features -- -D warnings`
      - `RUSTDOCFLAGS='-D warnings' cargo doc --workspace --no-deps
        --all-features`
      - strict validation of `modernize-project-identity-and-api`
      - scoped legacy API and terminology scans
      - `git diff --check`
    - The strict rustdoc pass exposed and fixed one unresolved intra-doc link
      from `StaticText` to `crate::widgets::Label`.

2026-07-18: Build Week evaluation package apply in progress
    - Active OpenSpec change: `prepare-build-week-submission`. The first
      implementation tranche stops at the owner-review checkpoint before
      README, submission copy, and artifact packaging work.
    - Added workspace package `examples/fvui_showcase`. Its portable
      `ui/showcase.fvui` is compiled by `fvision-build`, included as generated
      Rust, mounted through generated typed bindings, and run through the
      ordinary platform-driver command loop.
    - The responsive workbench demonstrates a two-way request input, selected
      observable activity model, declarative Details assignment, typed host
      Run/theme/quit actions, a host-driven status/model update, all three
      runtime themes, resizing, and clean exit. Its documented minimum terminal
      size is 78x25.
    - Six focused tests cover generated action routing, host updates, local
      assignment, all runtime theme modes, minimum-size rendering in every
      theme, and unique interactive mnemonics. The full workspace suite passed
      with 1014 root tests plus all workspace/example targets; showcase clippy,
      formatting, and `git diff --check` are clean.
    - A live 80x24 PTY run activated the typed Run action, observed the model
      and status update, switched Classic -> Monochrome -> Dark through focused
      generated buttons, and exited through Quit.
    - Owner layout review is still pending. Review notes live in
      `openspec/changes/prepare-build-week-submission/showcase-review.md`.
      One non-blocking follow-up candidate was recorded: a responsive
      `TextInput` currently needs an explicit one-cell height inside a `Row` to
      avoid a zero-height allocation. Shared widget behavior was not changed in
      this submission-focused tranche.

2026-07-19: Window button rendering fix (OpenSpec archived)
    - Archived OpenSpec change:
      `openspec/changes/archive/2026-07-19-fix-window-button-rendering`.
      The normal-window showcase was checked in a real terminal before archive.
    - Root causes were shared-library behavior rather than showcase styling:
      Classic primary windows still supplied the old blue/plain button roles,
      and bounds-free retained buttons always measured one row although raised
      color buttons render a second shadow row. Theme application also happened
      after initial arrangement, and runtime theme changes did not remeasure
      retained geometry.
    - Classic primary-window buttons now reuse the complete dialog-button role
      set, with only the half-cell shadow background adapted to the blue window.
      Bounds-free raised buttons measure two rows; Monochrome structural buttons
      remain one row; explicitly authored nonzero heights remain authoritative.
      Initial mounting applies the theme before arrangement, and runtime theme
      replacement refreshes retained layout before the next visible frame.
    - The showcase intentionally remains a normal `Window` for this visual
      regression check. Its three raised button bands require a 78x25 minimum,
      so the shell constraint, visible footer text, and minimum-size test now
      agree on that value.
    - Focused cell and retained-layout tests cover Classic window face/hotkey/
      shadow roles, color versus Monochrome intrinsic geometry, fixed-height
      preservation, and geometry changes across runtime theme switches.
    - Automated validation passed:
      - `cargo test --workspace --all-targets --all-features` (1017 root tests
        plus every workspace, build-helper, fixture, and example target)
      - `cargo clippy --workspace --all-targets --all-features -- -D warnings`
      - `cargo fmt --all -- --check`
      - strict validation of `fix-window-button-rendering`
      - `git diff --check`
    - Manual verification with `cargo run -p fvision-fvui-showcase` confirmed
      that Classic buttons in the blue window have the same raised green
      treatment as dialog buttons and that Dark buttons show their complete
      bottom shadows. The separate showcase review can now convert its shell to
      a dialog without hiding the original shared-widget regression.

2026-07-19: Monochrome window button mnemonic follow-up ready for verification
    - Active focused OpenSpec change:
      `fix-monochrome-window-button-mnemonics`. The prior window-button change
      had already been archived when live Monochrome review exposed this
      additional state.
    - Button mnemonic rendering intentionally keeps the active button body's
      background. Monochrome desktop/window controls still supplied a black
      mnemonic foreground, so normal black-background buttons lost the marked
      character entirely. Focused inverse buttons also produced an incoherent
      mnemonic cell.
    - Desktop and ordinary-window Monochrome button mnemonic roles now use the
      bright white foreground already used by dialog buttons. Structural
      brackets, focus inversion, markers, disabled rendering, one-row geometry,
      and the no-bold policy remain unchanged.
    - Live review then exposed two related problems with the historical
      outboard focus/default arrows: cached focus damage could leave stale
      markers behind, and edge-aligned retained buttons had no room in which to
      draw them. Monochrome state markers are now in-band chrome: normal buttons
      use `[ label ]`, effective defaults use `→ label ←`, and focused buttons
      use `» label «`. The state pair replaces the brackets instead of consuming
      neighboring layout cells.
    - Widget layout lookup remains unchanged. A separate visual-damage lookup
      covers the temporary one-cell rightward offset of a pressed Monochrome
      button; ordinary focus changes repaint only the button's authored cells.
    - Live comparison also showed that switching to Monochrome grew stretched
      content and shifted every later row. The list itself was not changing its
      preference: bounds-free buttons measured two rows in raised Classic/Dark
      themes but only one in Monochrome, so flex layout redistributed the freed
      rows. Bounds-free standard buttons now reserve a stable two-row band in
      every theme. Monochrome draws its one-row chrome on the first row and
      leaves the second as parent background; explicit heights still win.
    - Cell-level tests verify the complete mnemonic cell in normal and focused
      ordinary-window states and exercise the cached partial-render path across
      a button focus change. Automated validation passed:
      - `cargo test --workspace --all-targets --all-features` (1019 root tests
        plus every workspace/example target)
      - `cargo clippy --workspace --all-targets --all-features -- -D warnings`
      - `cargo fmt --all -- --check`
      - strict validation of `fix-monochrome-window-button-mnemonics`
      - `git diff --check`
    - Keep the showcase as a `Window` until live Monochrome verification shows
      the `R`, `D`, `C`, `M`, `k`, and `Q` mnemonic characters, confirms focus
      markers replace brackets without clipping at either edge, and confirms
      the old button returns to normal brackets when focus moves. Then archive
      this follow-up and convert the showcase shell to a responsive `Dialog` as
      part of `prepare-build-week-submission`.

2026-07-19: Build Week showcase switched to a dialog shell
    - Live verification confirmed stable geometry and in-band Monochrome button
      markers across Classic, Monochrome, and Dark. The focused button change
      was archived and committed as `fa1544f`.
    - The showcase root now uses the DSL's responsive `Dialog` control instead
      of a `Window`. Width/height policies, viewport margin, resizing, layout,
      generated bindings, and host actions remain unchanged; only the shell's
      semantic control and theme context changed.
    - A generated-document regression test verifies that `showcase.shell`
      lowers and mounts as a `Dialog`, preventing a later visual-only imitation
      from silently replacing the actual dialog shell.
    - Dialog review exposed one leftover from the former outboard Monochrome
      markers: in-band focus/default arrows still used `pressed_style`, which
      gave them the dialog-background attribute and made a focused button look
      narrower. In-band state chrome now uses the same resolved body style as
      its focused or effective-default button state. Focused and default dialog
      marker styles have direct cell-level regression coverage.

2026-07-19: Build Week submission candidate locally completed to host handoff
    - Active OpenSpec change remains `prepare-build-week-submission`; do not
      start another proposal or archive this change until the remaining owner
      and native-host checks below are resolved.
    - The focused build-compiled example is now a responsive `Dialog` titled
      `FVision .fvui Inspector`. Its portable `showcase.fvui` explains the
      workflow on screen and presents editable `.fvui` source beside an
      observable validation-results model. The typed `validate()` action runs
      FVision's real parser and semantic analyzer in Rust, returning either a
      normalized-document summary or diagnostics with source location,
      category, and message. Typed sample-loading actions provide a valid and a
      deliberately broken document. Details remains a local declarative
      assignment. All three runtime themes, resizing, keyboard/mouse access,
      and clean exit remain visible in one workflow.
    - This supersedes two rejected prototypes. A release-check version used
      checkbox-like result rows that looked user-editable, and a subsequent
      message/activity-log version exposed an abstract "host" boundary without
      giving an evaluator a meaningful job. Owner review correctly identified
      both interaction models as unclear. The inspector instead demonstrates
      the actual developer toolchain and names the consequence of every action.
    - Tests cover the real valid and invalid frontend paths, diagnostic source
      formatting, generated binding/action routing, typed sample replacement,
      local assignment, theme switching, shell type, minimum-size visibility,
      and mnemonic uniqueness. The showcase has 10 passing tests.
    - Added the durable repository `README.md`, reproducible baseline evidence,
      English Devpost draft, 2:40 narrated video script, evaluator instructions,
      packaging guide, human handoff checklist, and host-validation record under
      `docs/build-week/`. Official requirements were checked against
      `https://openai.devpost.com/` and its linked rules. Owner-controlled
      placeholders remain for the repository URL, public YouTube URL, and
      `/feedback` Codex session ID.
    - Added POSIX and PowerShell package scripts. Every archive records the
      exact source commit, dirty state, target, Rust version, build command,
      host, smoke-test declaration, eligible Git range, per-file SHA-256 hashes,
      and archive hash. `dist/` is ignored. The package includes GPL and
      commercial notices plus `THIRD-PARTY-NOTICES.md`.
    - Direct dependency review found only `libc 0.2.186`,
      `unicode-segmentation 1.13.3`, and `unicode-width 0.2.2`; Windows adds
      `windows-sys 0.59.0`, `windows-targets 0.52.6`, and its selected target
      support crate. Their published manifests declare `MIT OR Apache-2.0`;
      evaluator packages carry the MIT notices. Company authority, contest
      eligibility, and final legal review remain owner decisions.
    - Narrow target-warning cleanup:
      - file timestamps now let `localtime_r` infer the platform `time_t`,
        removing the musl deprecated-alias warning without behavior change;
      - FreeBSD keyboard decoder state is compiled into Unix production builds
        and all test builds, but no longer into an unused Windows backend;
      - the filesystem resolver test import is Unix-gated.
      Both `x86_64-unknown-linux-musl` and `x86_64-pc-windows-gnu` complete
      workspace/all-target/all-feature compile checks without warnings.
    - The prior message-flow PTY smoke is superseded by the inspector redesign;
      a fresh inspector PTY and owner visual review are required before task
      1.4 can close. A dirty-tree macOS package rehearsal passed archive and all
      per-file hashes and contained exactly the documented files, including an
      executable binary and third-party notices. It is process evidence only,
      not publishable. The clean package must be regenerated after the candidate
      is committed.
    - Linux release linking was intentionally attempted on the Apple host and
      stopped at the expected platform-linker boundary: Apple's linker rejects
      GNU ELF flags. The Rust target compile is clean; the static binary must be
      linked, packaged, and smoke-tested on the owner's x86-64 Linux host.
      PowerShell is not installed here, so the prepared Windows package script
      requires the dedicated Windows host as planned.
    - Strict local verification passed:
      - `cargo fmt --all -- --check`
      - `cargo test --workspace --all-targets --all-features` (1020 root tests,
        every example/workspace target, generated-binding fixtures, and the
        then-current showcase tests)
      - `cargo clippy --workspace --all-targets --all-features -- -D warnings`
      - strict warning-denied rustdoc
      - warning-clean Windows GNU and Linux musl target compile checks
      - POSIX script syntax, evidence generation, `git diff --check`, and strict
        OpenSpec validation
    - Remaining completion boundary:
      - owner visually reviews the final `.fvui` inspector workflow in all
        themes, mouse/keyboard paths, and representative sizes (task 1.4);
      - after archive/commit, generate the clean macOS package from that exact
        revision and replace the dirty rehearsal artifact;
      - build/package/smoke the same revision on real x86-64 Linux and the
        dedicated x86-64 Windows host, filling `HOST_VALIDATION.md`;
      - verify the final three packages and recalculate evidence from the fixed
        candidate revision;
      - owner creates/pushes the GitHub repository later, supplies publication
        URLs and `/feedback`, records/uploads the video, reviews legal claims,
        and submits the form.
    - Follow-up candidates remain intentionally outside this change: decide
      whether editor-like controls should provide an intrinsic one-row cross
      axis minimum, and address any standard-dialog/message-box layout polish
      only through separate focused OpenSpec changes.

2026-07-19: Build Week showcase redesigned as a real `.fvui` inspector
    - Owner review rejected the intermediate message/activity-log workflow:
      although it demonstrated generated callbacks, "send to host" did not give
      an evaluator a meaningful task. The active OpenSpec change remains
      `prepare-build-week-submission`; this redesign stays inside that change.
    - The responsive build-compiled `Dialog` is now titled
      `FVision .fvui Inspector`. Concise visible copy explains that the source
      editor is on the left and that Validate runs FVision's real parser and
      type checker, with results on the right.
    - Typed generated actions now validate the live editor contents, load a
      valid example, load a deliberately broken example, switch themes, and
      quit. Validation uses `fvui::compile`, `fvui::analyze`, and the standard
      control registry rather than a simulated result. Valid source produces a
      normalized-document component/control/property/action summary. Invalid
      source produces three readable model rows per diagnostic: source
      location, severity/category, and message.
    - Details remains a local declarative assignment. The inspector therefore
      demonstrates build-time `.fvui` generation, generated typed bindings,
      runtime `.fvui` analysis, host-driven property/model updates, local state,
      responsive layout, all three themes, and keyboard/mouse interaction in
      one understandable developer workflow.
    - The evaluator README, package instructions, host-validation form,
      Devpost draft, video script, handoff checklist, OpenSpec design/spec, and
      package build-info headings now describe the inspector workflow. Stale
      release-check and message/activity wording remains only in earlier
      journal entries as superseded engineering history.
    - A native PTY smoke loaded the broken sample through `Esc+B`, validated it
      through `Esc+V`, observed one real `unknown-control` diagnostic at
      `inspector.fvui:8:9`, and exited through `Esc+Q`.
    - Verification after the redesign passed:
      - 10 focused showcase tests;
      - `cargo test --workspace --all-targets --all-features` (1020 root tests
        plus every workspace/example target);
      - `cargo clippy --workspace --all-targets --all-features -- -D warnings`;
      - strict warning-denied workspace rustdoc;
      - warning-clean workspace/all-target/all-feature compile checks for
        `x86_64-unknown-linux-musl` and `x86_64-pc-windows-gnu`;
      - `cargo fmt --all -- --check` and `git diff --check`;
      - strict OpenSpec validation of `prepare-build-week-submission`.
    - Still pending before archive/commit: owner visual review of the inspector
      in all themes and representative sizes (task 1.4). Clean macOS packaging,
      native Linux/Windows packaging and smoke tests, final evidence, repository
      publication, video, `/feedback`, legal review, and submission remain at
      the previously recorded handoff boundary.

2026-07-19: Build Week inspector gained a dedicated live `.fvui` editor
    - The owner requested that the example source be editable in a separate
      editor window with syntax highlighting. This was refined and applied
      inside the still-active `prepare-build-week-submission` OpenSpec change;
      it is not a separate untracked feature change.
    - The generated inspector now exposes `Edit File`. It opens one responsive
      `EditWindow`, raises the existing window on repeated activation, and
      installs a showcase-local FVUI highlighter layered on the existing
      stateful Rust-like lexer. FVUI declarations, primitive types, controls,
      strings, comments, and numbers are visibly distinguished without adding
      a new public library API solely for the demo.
    - The editor title and inspector copy identify F6 as the return path. Sample
      loading updates the embedded and detached buffers. While the detached
      editor exists, Validate reads that live buffer, so an evaluator can edit
      actual source, return with F6, and run the real parser/type checker.
    - The retained-tree text helper contract was made consistent for
      `EditWindow`: generic root lookup and update helpers now traverse its
      embedded editor by either shell or editor ID, matching standalone Editor
      and FileEditor behavior. A focused regression test covers this path.
    - A native PTY smoke opened the editor through `Esc+F`, confirmed FVUI
      syntax colors, inserted an invalid leading character, returned through
      the F6 escape sequence, and validated the edited buffer. The inspector
      reported the expected real `missing-version` and unexpected-top-level
      diagnostics, then exited cleanly through `Esc+Q`.
    - Verification after the editor addition passed:
      - 11 focused showcase tests, including editor reuse, live validation,
        sample synchronization, action routing, mnemonics, and minimum size;
      - the new root/EditWindow text-helper regression test;
      - `cargo test --workspace --all-targets --all-features` (1021 root tests
        plus every workspace/example target);
      - `cargo clippy --workspace --all-targets --all-features -- -D warnings`;
      - strict warning-denied workspace rustdoc;
      - warning-clean workspace/all-target/all-feature compile checks for
        `x86_64-unknown-linux-musl` and `x86_64-pc-windows-gnu`.
    - Owner visual review remains the next boundary. Archive and commit only
      after that review; clean package generation and native host validation
      remain pending as already recorded above.

2026-07-19: Automatic button width and row spacing made theme-independent
    - Owner review found that automatic Monochrome buttons used their complete
      measured width while Classic/Dark spent the final width cell on the
      shadow. The colored face was therefore one cell narrower and lost one of
      the intended two side cells around its label.
    - Button bounds now describe the complete face. Color themes paint the
      right shadow as one cell of visual overflow; damage tracking includes
      that overflow. Pressed color buttons shift the complete face into the
      lower-right position rather than shifting the formerly shortened face.
    - Linear row layout now reserves one trailing cell after every Button and
      BrowseButton in every theme. Combined with the ordinary one-cell row gap,
      neighboring faces always consume two cells between them: color uses the
      first for its shadow, while Monochrome leaves both empty. This mirrors the
      existing theme-independent two-row automatic button slot, where
      Monochrome paints only the first row.
    - The Build Week inspector's Theme selector is left-aligned with the source
      panel. Its action and theme rows keep a one-cell explicit gap on top of
      the automatic reserve. The `Broken sample` button was shortened to
      `Broken` so the complete developer workflow remains visible at the
      documented 78x25 minimum without compromising standard button padding.
    - Regression coverage verifies complete colored face padding, right-shadow
      overflow and damage, pressed rendering, stable row reservations in
      Classic and Monochrome, the showcase minimum in all three themes, and the
      Theme/source-label left edge.
    - Verification passed:
      - focused button tests (60) and showcase tests (11);
      - `cargo test --workspace --all-targets --all-features` (1023 root tests
        plus all workspace/example targets);
      - `cargo clippy --workspace --all-targets --all-features -- -D warnings`;
      - warning-clean workspace/all-target/all-feature compile checks for
        `x86_64-unknown-linux-musl` and `x86_64-pc-windows-gnu`.
    - This remains part of active OpenSpec change
      `prepare-build-week-submission`. Owner visual approval is still required
      before archive and commit.

2026-07-19: Build Week inspector owner review completed
    - The owner approved the final inspector appearance after reviewing the
      responsive dialog, all three palettes, stable automatic-button face
      widths, two-cell inter-button spacing, and the left-aligned Theme row.
      OpenSpec task 1.4 is therefore complete.
    - The `prepare-build-week-submission` delta requirements were synchronized
      into the durable `evaluation-package` and `quality-portability` specs.
    - The change is ready to archive as
      `openspec/changes/archive/2026-07-19-prepare-build-week-submission` and
      commit as one Build Week preparation changeset.
    - Native macOS, Linux x86-64, and Windows x86-64 package generation and
      smoke tests, package checksum reconciliation, final Git evidence,
      repository publication, video recording, `/feedback`, legal review, and
      form submission intentionally remain explicit host/human handoff work.

2026-07-19: Details-checkbox change proposed
    - The owner identified that the inspector's `Details` behavior is a
      persistent toggle rather than a command and should therefore use a
      checkbox instead of a button.
    - OpenSpec change `use-details-checkbox` is fully proposed and strictly
      valid. The design uses a one-item `CheckGroup`; its retained selected bit
      is the single declarative source of truth for both the visible check mark
      and the conditional details summary. Details remain initially enabled,
      and the existing `Alt+D` mnemonic is preserved.
    - The change is intentionally showcase-local: no new widget, public API,
      host action, palette behavior, or general checkbox redesign is included.
      Implementation has not started; the change is ready for `/opsx:apply`.

2026-07-19: Details checkbox implemented
    - The Build Week FVUI inspector now presents `Details` as a one-item
      `CheckGroup`. Its two-way selected bit mask is the sole source of truth
      for both the visible check mark and the conditional summary; no host
      action or generated host callback is involved. Details remain enabled on
      first launch and retain the `Alt+D` mnemonic.
    - Applying the change exposed two existing direct-control gaps. The FVUI
      schema now accepts static string arrays for DropDown, RadioGroup,
      CheckGroup, and MultiCheckGroup, matching the retained lowerer and form
      shorthand. CheckGroup and MultiCheckGroup initialization now uses their
      value APIs rather than incorrectly treating the bit mask as a cursor row.
    - Radio and checkbox clusters now report content-based intrinsic dimensions
      to automatic layout. This makes directly authored finite-choice controls
      visible without constructor bounds and keeps the Details checkbox in the
      action row at the documented 78x25 minimum.
    - Owner-directed showcase layout refinement removes the empty row between
      the `FVUI source` / `Validation results` headers and their controls. The
      outer row between those controls and the action row remains intact.
      `Details` now occupies a full-width checkbox row directly below the
      validation-results list; the list gives up one minimum row to keep the
      overall results panel height stable.
    - Focused coverage verifies direct static arrays, initial selected values,
      checkbox-driven conditional visibility, absence of host-action dispatch,
      mnemonic uniqueness, and minimum-size rendering in Classic, Monochrome,
      and Dark.
    - Verification passed:
      - 11 focused showcase tests and the direct finite-choice regression;
      - `cargo test --workspace --all-targets --all-features` (1024 root tests
        plus every workspace/example target);
      - `cargo clippy --workspace --all-targets --all-features -- -D warnings`;
      - `cargo fmt --all -- --check`, `git diff --check`, and strict OpenSpec
        validation for `use-details-checkbox`.
      - the 11 focused showcase tests were rerun after the final layout
        refinement.
    - The active change is ready for owner visual review. Archive and commit
      only after that approval.

2026-07-19: Details checkbox interaction bridge corrected
    - Owner testing found that the Details checkbox rendered correctly but did
      not affect the conditional summary. The original focused test had called
      `sync_widget_value` directly and therefore missed the real routed-input
      path: ordinary CheckBoxes update widget-local state without emitting a
      command, while retained FVUI only synchronized after dispatched commands.
    - Two-way-bound CheckGroup controls now lower to CommandCheckBoxes carrying
      an FVUI-private synchronization command. MountedFvui consumes that
      command internally, pulls the new checked mask into retained state, and
      reports a local mutation; it is never exposed as a public command or host
      action. One-way/static CheckGroup controls remain ordinary CheckBoxes.
    - WidgetNode retained mutation support now reads and writes cluster values
      for CommandCheckBoxes as well as CheckBoxes.
    - Regression tests now exercise genuine interaction instead of manually
      invoking synchronization: the showcase test routes Space through the
      application, and the retained FVUI test routes a mouse down/up sequence.
      Both verify that the private command updates the retained property and
      hides the conditional details summary.
    - Verification passed after the correction:
      - the focused showcase keyboard and retained-FVUI mouse tests;
      - all 11 `fvision-fvui-showcase` tests;
      - `cargo test --workspace --all-targets --all-features` (1024 root tests
        plus every workspace/example target);
      - `cargo clippy --workspace --all-targets --all-features -- -D warnings`;
      - `cargo fmt --all -- --check`, `git diff --check`, and strict OpenSpec
        validation for `use-details-checkbox`.
    - Manual owner confirmation is still required before archive and commit.

2026-07-19: Details checkbox approved and archived
    - The owner manually confirmed that clicking the Details checkbox now
      updates the retained property and toggles the conditional summary.
    - OpenSpec change `use-details-checkbox` was archived as
      `openspec/changes/archive/2026-07-19-use-details-checkbox`.
    - Its requirements were merged into the durable `evaluation-package` and
      `fvui-language` specifications. The complete implementation, regression
      coverage, specification history, and journal update are ready to commit
      together.

2026-07-20: Build Week feedback ID recorded
    - The owner ran `/feedback` in the representative Codex task before final
      packaging, supplied the requested written feedback and `Good result`
      rating, and received feedback ID
      `019e6429-efa7-7f43-ad0d-3e6b1e5e3296`.
      The Codex UI calls this a feedback ID; Devpost calls the same required
      `/feedback` value a Codex Session ID.
    - The ID is recorded in the Devpost draft, evidence narrative, and human
      handoff checklist. Repository and public video URLs remain intentionally
      unfilled until those artifacts are published.

2026-07-20: Build Week submission candidate freeze prepared
    - Active evaluator-facing text now consistently describes the accepted
      `.fvui` Inspector and its stateful Details checkbox. The obsolete
      release-console wording was removed. Repository and public YouTube URLs
      remain explicitly owner-controlled placeholders; platform, origin,
      licensing, baseline, and feedback-ID claims were reviewed and agree.
    - OpenSpec change `freeze-build-week-candidate` defines the final freeze
      contract. The commit produced when that change is archived is the one
      authoritative tracked candidate. Tracked documentation deliberately does
      not embed its own commit hash.
    - Any tracked change after that commit invalidates the candidate. The full
      freeze gate must then be repeated and every affected native package must
      be rebuilt. macOS ARM64, Linux x86-64 musl, and Windows x86-64 packages
      must all come from clean checkouts of the exact same candidate revision.
    - Package scripts generate `BUILD-INFO.txt`, Build Week Git evidence,
      per-file hashes, and archive hashes after the candidate exists. Host
      observations, publication URLs, video production, legal attestations,
      and Devpost completion remain generated or authorized-human evidence and
      do not create a second tracked candidate.
    - The ignored `dist/` tree still contains the earlier `fa1544f4` macOS
      rehearsal. It is process evidence only and must be excluded from the
      publication set; a clean candidate package replaces it after archive.
    - Final local verification passed:
      - `cargo fmt --all -- --check`;
      - debug and optimized `cargo test --workspace --all-targets
        --all-features`: 1024 root tests, 10 `hello_window` tests, 19 build
        helper tests, 8 generated-fixture tests, 11 Inspector tests, and every
        remaining workspace/example target;
      - `cargo clippy --workspace --all-targets --all-features -- -D warnings`;
      - warning-denied rustdoc for the complete workspace;
      - generated build-time `.fvui` example execution;
      - warning-denied wasm workspace and public custom-driver checks;
      - warning-denied Linux musl and Windows GNU workspace/all-target checks;
      - POSIX evidence/package script syntax, all 17 OpenSpec items under
        strict validation, and `git diff --check`;
      - package-input credential scan (the sole lexical match was ordinary GPL
        license prose mentioning a password, not a credential).
    - Before the candidate commit, `evidence.sh` and direct Git inspection
      agreed on HEAD `8b429b48`, 33 post-baseline commits, and a range summary
      of 320 files changed, 41,420 insertions, and 7,100 deletions. Final
      packages regenerate these values from the later archive commit rather
      than copying this pre-freeze checkpoint.
    - OpenSpec change `freeze-build-week-candidate` was archived as
      `openspec/changes/archive/2026-07-20-freeze-build-week-candidate`, with
      its freeze requirement synced into the durable `evaluation-package`
      specification. The archive commit is ready to serve as the authoritative
      candidate revision.
