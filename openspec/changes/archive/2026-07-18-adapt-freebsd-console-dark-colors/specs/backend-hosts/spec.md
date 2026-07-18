## MODIFIED Requirements

### Requirement: FreeBSD Console Support

The FreeBSD console backend SHALL use FreeBSD-console-specific capability,
glyph, keyboard, `/dev/sysmouse`, fixed-palette color-adaptation, and text-attribute behavior only for real FreeBSD console hosts, not terminal emulators running on FreeBSD.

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
