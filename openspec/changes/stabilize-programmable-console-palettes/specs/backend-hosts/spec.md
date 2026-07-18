## MODIFIED Requirements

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

## ADDED Requirements

### Requirement: Programmable Console Palette Isolation

A built-in programmable-console backend SHALL keep palette changes within the narrowest host scope available and SHALL restore host state according to that host's supported lifecycle contract.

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
