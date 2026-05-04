use super::TerminalGlyphMode;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TerminalOutputGlyph<'a> {
    Text(&'a str),
    Ascii(char),
    Acs(u8),
}

pub(super) fn terminal_output_glyph(
    mode: TerminalGlyphMode,
    symbol: &str,
) -> TerminalOutputGlyph<'_> {
    match mode {
        TerminalGlyphMode::Unicode => TerminalOutputGlyph::Text(symbol),
        TerminalGlyphMode::AlternateCharacterSet => terminal_acs_glyph(symbol)
            .map(TerminalOutputGlyph::Acs)
            .or_else(|| terminal_ascii_glyph(symbol).map(TerminalOutputGlyph::Ascii))
            .unwrap_or(TerminalOutputGlyph::Text(symbol)),
        TerminalGlyphMode::CodePage437 => terminal_ascii_glyph(symbol)
            .map(TerminalOutputGlyph::Ascii)
            .unwrap_or(TerminalOutputGlyph::Text(symbol)),
        TerminalGlyphMode::Ascii => terminal_ascii_glyph(symbol)
            .map(TerminalOutputGlyph::Ascii)
            .unwrap_or_else(|| {
                if symbol.is_ascii() {
                    TerminalOutputGlyph::Text(symbol)
                } else {
                    TerminalOutputGlyph::Ascii('?')
                }
            }),
    }
}

fn terminal_acs_glyph(symbol: &str) -> Option<u8> {
    let ch = single_char(symbol)?;
    Some(match ch {
        '┌' | '╔' => b'l',
        '┐' | '╗' => b'k',
        '└' | '╚' => b'm',
        '┘' | '╝' => b'j',
        '─' | '═' => b'q',
        '│' | '║' => b'x',
        '├' | '╠' => b't',
        '┤' | '╣' => b'u',
        '┬' | '╦' => b'w',
        '┴' | '╩' => b'v',
        '┼' | '╬' => b'n',
        '▒' | '░' => b'a',
        '■' => b'a',
        _ => return None,
    })
}

fn terminal_ascii_glyph(symbol: &str) -> Option<char> {
    let ch = single_char(symbol)?;
    Some(match ch {
        '┌' | '┐' | '└' | '┘' | '╔' | '╗' | '╚' | '╝' | '┼' | '╬' => '+',
        '├' | '┤' | '┬' | '┴' | '╠' | '╣' | '╦' | '╩' => '+',
        '─' | '═' => '-',
        '│' | '║' => '|',
        '▶' | '→' => '>',
        '◀' | '←' => '<',
        '▲' | '↑' => '^',
        '▼' | '↓' => 'v',
        '■' | '□' | '▒' | '░' => '#',
        '·' => '.',
        '…' => '.',
        '✓' => 'x',
        '✗' => 'x',
        _ if ch.is_ascii() => ch,
        _ => return None,
    })
}

fn single_char(symbol: &str) -> Option<char> {
    let mut chars = symbol.chars();
    let ch = chars.next()?;
    chars.next().is_none().then_some(ch)
}
