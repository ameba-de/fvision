## ADDED Requirements

### Requirement: Syntax Theme Resolution
Themes SHALL resolve syntax token scopes, standard roles, and accent hints into
readable editor foreground styles for the active theme.

#### Scenario: Standard role
- **WHEN** a token has a standard role such as keyword, string, comment, number,
  or delimiter
- **THEN** the active theme resolves that role to a readable editor foreground
  style

#### Scenario: Accent hint
- **WHEN** a token has an accent hint such as red, yellow, cyan, purple, or gray
- **THEN** the active theme resolves that hint to a readable color appropriate
  for the current palette

#### Scenario: Dark mode red accent
- **WHEN** a token requests a red accent in dark mode
- **THEN** the dark theme can choose a softer readable red-family color rather
  than classic bright terminal red

### Requirement: Syntax Scope Overrides
Themes and applications SHALL be able to provide custom syntax scope style
overrides while preserving standard fallback behavior.

#### Scenario: Exact custom scope
- **WHEN** a token scope has an exact custom style mapping
- **THEN** that mapping is used before fallback role or accent resolution

#### Scenario: Parent custom scope
- **WHEN** a token scope has no exact mapping but a parent scope has a mapping
- **THEN** the parent mapping can be used before fallback role or accent
  resolution

### Requirement: Syntax Background Policy
Syntax highlighting SHALL NOT replace the normal editor background or selection
background in the standard rendering path.

#### Scenario: Normal highlighted token
- **WHEN** a token is highlighted outside a selection
- **THEN** its background remains the editor background

#### Scenario: Selected highlighted token
- **WHEN** a highlighted token is selected
- **THEN** its background remains the selection background
- **AND** the selected text remains readable

### Requirement: Monochrome Syntax Degradation
Monochrome themes SHALL degrade syntax colors to black, gray, or white according
to readability and one-bit display policy.

#### Scenario: Monochrome token
- **WHEN** a highlighted token is rendered in monochrome mode
- **THEN** syntax color differences do not rely on hue
- **AND** the token remains readable against the editor or selection background

#### Scenario: Monochrome syntax foreground
- **WHEN** a highlighted token requests any syntax role, accent, or custom color
  in monochrome mode
- **THEN** the resolved syntax foreground is gray or white
- **AND** the resolved syntax foreground is never black
