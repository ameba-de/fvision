## ADDED Requirements

### Requirement: Visible Monochrome Button Mnemonics

The built-in Monochrome theme SHALL keep enabled button mnemonic characters visible in desktop, window, and dialog control contexts.

#### Scenario: Normal button in a Monochrome window
- **WHEN** a mnemonic-bearing standard button is rendered normally in an ordinary Monochrome window
- **THEN** the mnemonic character has a bright foreground on the black button background
- **AND** the character remains readable

#### Scenario: Focused button in a Monochrome window
- **WHEN** a mnemonic-bearing standard button has focus in an ordinary Monochrome window
- **THEN** the focused body and mnemonic cell remain mutually distinguishable
- **AND** the mnemonic character is not lost against its background

#### Scenario: Focus leaves a Monochrome button
- **WHEN** focus moves from one Monochrome button to another control during cached partial rendering
- **THEN** the previously focused button restores its normal in-band brackets
- **AND** no stale focus or default markers remain visible

#### Scenario: Monochrome state markers fit authored bounds
- **WHEN** a Monochrome button is focused or acts as the effective default
- **THEN** its focus or default markers replace the normal left and right brackets
- **AND** no persistent marker cell is drawn outside the button's authored width

#### Scenario: Runtime theme switch preserves button layout
- **WHEN** a retained responsive interface switches among Classic, Monochrome, and Dark themes
- **THEN** bounds-free standard buttons retain the same allocated height
- **AND** stretched siblings do not gain or lose rows solely because button chrome changed
- **AND** explicitly authored button heights remain authoritative
