## MODIFIED Requirements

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
