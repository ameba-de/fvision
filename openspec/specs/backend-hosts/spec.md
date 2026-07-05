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

The Linux console backend SHALL support UTF-8 rendering, console-specific key
decoding, function-key modifier recovery where available, and GPM mouse input
when configured and available.

#### Scenario: GPM available
- **WHEN** the detected host is Linux console and GPM is available
- **THEN** the backend polls GPM alongside keyboard input
- **AND** mouse move, drag, button, and wheel events are normalized into runtime mouse events

### Requirement: FreeBSD Console Support

The FreeBSD console backend SHALL use FreeBSD-console-specific capability,
glyph, keyboard, and `/dev/sysmouse` behavior only for real FreeBSD console
hosts, not terminal emulators running on FreeBSD.

#### Scenario: FreeBSD terminal emulator
- **WHEN** the program runs in Alacritty or another terminal emulator on FreeBSD
- **THEN** it uses the normal terminal-emulator path
- **AND** FreeBSD console glyph fallbacks and sysmouse handling do not apply

### Requirement: Windows Console Support

The Windows backend SHALL support both Windows virtual-terminal output and
native console operation while preserving normalized keyboard, mouse, resize,
palette, and Unicode output behavior.

#### Scenario: Windows virtual terminal
- **WHEN** Windows terminal output supports virtual-terminal sequences
- **THEN** the backend may use ANSI/VT output rendering
- **AND** it may still use native console input records unless a true VT byte-stream input path is deliberately specified
- **AND** Unicode cell text, including non-BMP emoji where the terminal can render them, is emitted through the VT text path rather than the native `CHAR_INFO` cell buffer

#### Scenario: Native Windows console palette
- **WHEN** the backend uses the native Windows console
- **THEN** it configures the console color table to approximate the FVision palette
- **AND** restores the previous table on teardown

#### Scenario: Native Windows console non-BMP fallback
- **WHEN** the backend uses native Windows console output for a cell symbol that cannot be represented as one UTF-16 code unit
- **THEN** it emits a defined visible fallback glyph
- **AND** it does not truncate the symbol into an unrelated UTF-16 code unit
- **AND** it preserves the cell style attributes for the fallback cell
