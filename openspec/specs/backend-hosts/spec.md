# Backend And Host Specification

## Purpose

This capability defines the host boundary between the retained runtime and
terminal, console, GUI, memory, or embedded I/O integrations.
## Requirements
### Requirement: Internal Backend Boundary

The implementation SHALL keep terminal and host-specific behavior below a
backend boundary that normalizes input events, output surfaces, terminal size,
cursor state, and lifecycle setup/teardown.

#### Scenario: Built-in terminal startup
- **WHEN** an application starts on a built-in terminal or console host
- **THEN** the backend enters the needed raw/session mode
- **AND** it restores terminal or console state on teardown

#### Scenario: Custom embedded host
- **WHEN** an application provides its own I/O handling, such as an LCD display or custom keypad
- **THEN** the runtime can be driven through input/output host abstractions without depending on ANSI terminal byte streams

### Requirement: Host Detection

The built-in startup path SHALL detect or select an appropriate host profile for
Unix ANSI/VT terminals, Linux console, FreeBSD console, Windows virtual
terminal, Windows native console, unsupported hosts, and forced diagnostic
profiles.

#### Scenario: Forced diagnostic profile
- **WHEN** a supported diagnostic profile override is configured
- **THEN** input, output, session setup, and diagnostics use the matching conservative or rich terminal profile consistently

#### Scenario: Unsupported host
- **WHEN** the built-in startup path cannot support the current host
- **THEN** it reports an unsupported-host error instead of pretending to be a partially working terminal

### Requirement: Terminal Capability Planning

The backend SHALL plan emitted control sequences from a capability profile
rather than assuming every terminal is xterm-like.

#### Scenario: Conservative console profile
- **WHEN** the host is Linux console, FreeBSD console, VT100/basic ANSI, dumb, or another conservative profile
- **THEN** xterm-private controls such as focus reporting, bracketed paste, cursor-shape control, and xterm mouse tracking are disabled unless explicitly supported

### Requirement: Linux Console Support

The Linux console backend SHALL support UTF-8 rendering, console-specific key decoding, function-key modifier recovery where available, GPM mouse input when configured and available, and console-local programmable palette activation where supported.

#### Scenario: GPM available
- **WHEN** the detected host is Linux console and GPM is available
- **THEN** the backend polls GPM alongside keyboard input
- **AND** mouse move, drag, button, and wheel events are normalized into runtime mouse events

#### Scenario: Activate dark Linux-console palette
- **WHEN** dark mode requests a custom sixteen-color table on a Linux virtual console that supports palette control
- **THEN** the backend applies that table only to the active virtual console
- **AND** it does not rewrite the kernel default palette or palettes of unrelated virtual consoles

#### Scenario: Leave custom Linux-console palette
- **WHEN** the application switches to a theme without a custom table or the output session ends normally or by unwinding
- **THEN** the backend resets the active virtual console to its configured kernel-default palette
- **AND** subsequent classic or shell output is not interpreted through the dark table

#### Scenario: Linux-console palette control unavailable
- **WHEN** console-local palette activation is unsupported or fails
- **THEN** the application continues rendering with a conservative host/default ANSI16 table
- **AND** quantization does not assume that the requested custom table became active

### Requirement: FreeBSD Console Support

The FreeBSD console backend SHALL use FreeBSD-console-specific capability,
glyph, keyboard, `/dev/sysmouse`, fixed-palette color-adaptation, and
text-attribute behavior only for real FreeBSD console hosts, not terminal
emulators running on FreeBSD.

#### Scenario: FreeBSD terminal emulator
- **WHEN** the program runs in Alacritty or another terminal emulator on FreeBSD
- **THEN** the backend uses ordinary POSIX terminal capabilities
- **AND** FreeBSD console glyph fallbacks, fixed-palette adaptation, attribute restrictions, and sysmouse handling do not apply

#### Scenario: FreeBSD console dark mode
- **WHEN** the built-in dark theme is rendered on a detected real FreeBSD console
- **THEN** the backend maps dark logical color roles onto a curated set of the console's fixed ANSI slots
- **AND** it preserves readable distinctions among critical surfaces, states, hotkeys, and syntax roles without installing a physical palette

#### Scenario: Explicit indexed color on FreeBSD console
- **WHEN** an application supplies an explicit ANSI color index while the FreeBSD dark adapter is active
- **THEN** the backend preserves that explicit native index
- **AND** it does not reinterpret the index as a dark-theme RGB role

#### Scenario: FreeBSD console color-changing attribute
- **WHEN** a style requests an attribute that would make `vt(4)` select a different foreground slot while the dark adapter is active
- **THEN** the backend preserves the curated foreground slot
- **AND** it omits that unsupported color-changing decoration

### Requirement: Windows Console Support

The Windows backend SHALL support both Windows virtual-terminal output and native console operation while preserving normalized keyboard, mouse, resize, palette, runtime theme switching, and Unicode output behavior.

#### Scenario: Windows virtual terminal
- **WHEN** Windows terminal output supports virtual-terminal sequences
- **THEN** the backend may use ANSI/VT output rendering
- **AND** it may still use native console input records unless a true VT byte-stream input path is deliberately specified
- **AND** Unicode cell text, including non-BMP emoji where the terminal can render them, is emitted through the VT text path rather than the native `CHAR_INFO` cell buffer

#### Scenario: Native Windows console palette
- **WHEN** the backend uses the native Windows console
- **THEN** it configures the console color table to approximate the active FVision theme
- **AND** it converts logical ANSI slots into Windows native attribute order only at the backend boundary
- **AND** it restores the exact previous native table on teardown

#### Scenario: Native Windows runtime theme switch
- **WHEN** a native Windows console switches between a custom-table theme and a theme without one
- **THEN** the physical table and RGB quantization table change together before repainting
- **AND** cells are not left encoded for the preceding table

#### Scenario: Native Windows console non-BMP fallback
- **WHEN** the backend uses native Windows console output for a cell symbol that cannot be represented as one UTF-16 code unit
- **THEN** it emits a defined visible fallback glyph
- **AND** it does not truncate the symbol into an unrelated UTF-16 code unit
- **AND** it preserves the cell style attributes for the fallback cell

### Requirement: Reliable Timed Event Polling
Input hosts SHALL explicitly report whether they can wait for an event for a bounded duration without blocking beyond that duration, and hosts that do not report this capability SHALL remain usable without resize coalescing.

#### Scenario: Built-in timed host
- **WHEN** a built-in Unix or Windows input host implements bounded event waits
- **THEN** it advertises reliable timed polling
- **AND** the shared runtime may use those waits to schedule resize presentation

#### Scenario: Existing custom host
- **WHEN** a custom or embedded input host does not implement or advertise reliable timed polling
- **THEN** it remains source-compatible
- **AND** the runtime does not invoke its blocking event read as a resize timer

#### Scenario: Timed wait expires
- **WHEN** a reliable timed input wait reaches its deadline without an event
- **THEN** it returns control to the runtime so pending resize or periodic presentation can proceed

### Requirement: Resize-Safe Output Blanking
Output hosts SHALL explicitly report whether they can replace their visible content with a host-default blank resize-safe frame, and custom hosts without this capability SHALL remain usable with immediate resize rendering.

#### Scenario: ANSI terminal blanking
- **WHEN** an ANSI terminal host begins or continues a resize burst
- **THEN** it resets rendition to the terminal default, homes the cursor, clears the visible screen, and flushes the operation promptly
- **AND** it emits no explicit foreground or background color for the blank frame
- **AND** it invalidates retained output state so the stable frame is repainted completely

#### Scenario: Native console blanking
- **WHEN** a native console host supports direct screen clearing
- **THEN** it clears through its native output API using the console's current/default attributes
- **AND** it invalidates retained output state

#### Scenario: Custom output with blanking
- **WHEN** a custom LCD, GUI, translucent, or other output implements resize-safe blanking
- **THEN** it exposes that host's natural empty surface without stale application geometry

#### Scenario: Custom output without blanking
- **WHEN** a custom LCD, GUI, memory, or other output does not implement resize-safe blanking
- **THEN** it remains source-compatible
- **AND** the runtime keeps immediate resize rendering for that host

### Requirement: Usable Host Size Boundary

Host sizes SHALL be normalized at the shared application boundary so built-in
and custom output presentation receives retained frames only for usable
non-empty viewports.

#### Scenario: Custom host reports zero axis
- **WHEN** a custom input or output host reports a size with zero width or height
- **THEN** the host remains source-compatible and no error type is required
- **AND** the application ignores that measurement until a non-empty size is available

#### Scenario: Host later reports usable size
- **WHEN** a non-empty size follows one or more empty measurements
- **THEN** normal retained relayout, resize blanking, and presentation resume for that size

### Requirement: Custom Host Compilation Independence

A host implementation that supplies explicit input and output drivers SHALL be
able to compile the portable runtime without providing APIs from unrelated
built-in terminal or console platforms.

#### Scenario: Target has no built-in terminal backend
- **WHEN** a maintained target provides neither Unix nor Windows terminal APIs
- **THEN** the portable runtime and explicit custom-host integration compile
- **AND** platform-specific console declarations do not impose unavailable foreign-interface types

#### Scenario: Automatic host requested on unsupported target
- **WHEN** an application requests automatic built-in host selection on that target
- **THEN** the host remains explicitly unsupported
- **AND** the runtime does not silently substitute a partial terminal implementation

#### Scenario: Explicit custom drivers are supplied
- **WHEN** an application supplies normalized input and retained-surface output drivers
- **THEN** it can use the ordinary application driver entry points
- **AND** no built-in terminal detection or session setup is required

### Requirement: Programmable Console Palette Isolation

A built-in programmable-console backend SHALL keep palette changes within the narrowest host scope available and SHALL restore host state according to that host's supported lifecycle contract. A fixed-palette backend MAY adapt logical colors to existing host slots without becoming a programmable-console backend.

#### Scenario: Host has console-local palette control
- **WHEN** a host can program only the active console without changing global defaults
- **THEN** the backend uses the console-local mechanism
- **AND** does not choose a global palette API merely because it can later attempt restoration

#### Scenario: Backend owns exact native table state
- **WHEN** a host API exposes the current native table and permits exact replacement
- **THEN** the backend captures that table before modification
- **AND** restores it exactly on theme reset or teardown

#### Scenario: Non-programmable host
- **WHEN** an ANSI terminal emulator, FreeBSD console, or custom output does not implement the programmable-console contract
- **THEN** it is not required to install a theme-provided table
- **AND** its existing output lifecycle remains source-compatible

#### Scenario: Fixed-palette host adapts dark roles
- **WHEN** a non-programmable FreeBSD console renders the built-in dark theme through its fixed ANSI palette
- **THEN** it may map logical dark roles to existing native slots
- **AND** it does not emit palette installation or restoration operations
- **AND** it does not modify loader settings, kernel defaults, framebuffer-global state, or unrelated consoles
