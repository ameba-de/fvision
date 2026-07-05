use std::io::{self, Write};

use super::control::TerminalControlProfile;
use super::{TerminalCapabilities, TerminalFamily, TerminalGlyphMode};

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

pub(super) fn terminal_output_glyph_for_capabilities(
    capabilities: TerminalCapabilities,
    symbol: &str,
) -> TerminalOutputGlyph<'_> {
    if capabilities.family == TerminalFamily::FreeBsdConsole
        && let Some(replacement) = freebsd_console_glyph(symbol)
    {
        return TerminalOutputGlyph::Text(replacement);
    }

    terminal_output_glyph(capabilities.glyph_mode, symbol)
}

pub(super) fn write_glyph_with_profile<W: Write>(
    writer: &mut W,
    profile: TerminalControlProfile,
    capabilities: TerminalCapabilities,
    symbol: &str,
) -> io::Result<()> {
    match terminal_output_glyph_for_capabilities(capabilities, symbol) {
        TerminalOutputGlyph::Text(text) => writer.write_all(text.as_bytes()),
        TerminalOutputGlyph::Ascii(ch) => write!(writer, "{ch}"),
        TerminalOutputGlyph::Acs(ch) if profile.supports_alternate_character_set() => {
            writer.write_all(b"\x1b(0")?;
            writer.write_all(&[ch])?;
            writer.write_all(b"\x1b(B")
        }
        TerminalOutputGlyph::Acs(_) => {
            if let Some(ch) = terminal_ascii_glyph(symbol) {
                write!(writer, "{ch}")
            } else {
                writer.write_all(symbol.as_bytes())
            }
        }
    }
}

#[cfg_attr(not(windows), allow(dead_code))]
pub(super) fn one_code_unit_cell_glyph(symbol: &str) -> char {
    let mut chars = symbol.chars();
    let Some(first) = chars.next() else {
        return ' ';
    };

    if chars.next().is_none() {
        if first as u32 <= 0xFFFF {
            return first;
        }
        return terminal_ascii_glyph_for_char(first).unwrap_or('?');
    }

    terminal_ascii_glyph_for_char(first).unwrap_or('?')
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
        '▒' | '░' | '▓' => b'a',
        '■' => b'a',
        _ => return None,
    })
}

fn terminal_ascii_glyph(symbol: &str) -> Option<char> {
    let ch = single_char(symbol)?;
    terminal_ascii_glyph_for_char(ch)
}

fn terminal_ascii_glyph_for_char(ch: char) -> Option<char> {
    Some(match ch {
        '┌' | '┐' | '└' | '┘' | '╔' | '╗' | '╚' | '╝' | '┼' | '╬' => '+',
        '├' | '┤' | '┬' | '┴' | '╠' | '╣' | '╦' | '╩' => '+',
        '─' | '═' => '-',
        '│' | '║' => '|',
        '▶' | '►' | '→' => '>',
        '◀' | '◄' | '←' => '<',
        '▲' | '↑' => '^',
        '▼' | '↓' => 'v',
        '■' | '□' | '▒' | '░' | '▓' => '#',
        '·' => '.',
        '…' => '.',
        '✓' => 'x',
        '✗' => 'x',
        _ if ch.is_ascii() => ch,
        _ => return None,
    })
}

fn freebsd_console_glyph(symbol: &str) -> Option<&'static str> {
    let ch = single_char(symbol)?;
    Some(match ch {
        '▪' | '■' | '□' => "◆",
        '◄' | '←' | '▌' => "<",
        '►' | '→' | '▐' => ">",
        '▲' | '↑' => "^",
        '▼' | '↓' | '▾' => "v",
        '▶' | '▸' => ">",
        '↕' => "◆",
        _ => return None,
    })
}

fn single_char(symbol: &str) -> Option<char> {
    let mut chars = symbol.chars();
    let ch = chars.next()?;
    chars.next().is_none().then_some(ch)
}
