use crate::core::{KeyCode, KeyEvent, Modifiers, MouseButton, MouseEvent, Point};

use super::{TerminalCapabilities, TerminalEvent, TerminalFamily};

fn decode_ascii_control_key(byte: u8) -> Option<KeyEvent> {
    // Most terminals send Ctrl+A..Ctrl+Z as raw ASCII control bytes rather than
    // as printable characters with an explicit modifier flag.
    let letter = match byte {
        0x01..=0x1a => (b'a' + (byte - 0x01)) as char,
        _ => return None,
    };

    Some(KeyEvent {
        code: KeyCode::Char(letter),
        modifiers: Modifiers {
            shift: false,
            control: true,
            alt: false,
        },
    })
}

pub(super) fn decode_byte(byte: u8) -> TerminalEvent {
    match byte {
        0x08 | 0x7f => TerminalEvent::Key(KeyEvent {
            code: KeyCode::Backspace,
            modifiers: Modifiers::default(),
        }),
        b'\t' => TerminalEvent::Key(KeyEvent {
            code: KeyCode::Tab,
            modifiers: Modifiers::default(),
        }),
        b'\r' | b'\n' => TerminalEvent::Key(KeyEvent {
            code: KeyCode::Enter,
            modifiers: Modifiers::default(),
        }),
        b' ' => TerminalEvent::Key(KeyEvent {
            code: KeyCode::Char(' '),
            modifiers: Modifiers::default(),
        }),
        0x1b => TerminalEvent::Key(KeyEvent {
            code: KeyCode::Escape,
            modifiers: Modifiers::default(),
        }),
        value => {
            if let Some(key) = decode_ascii_control_key(value) {
                TerminalEvent::Key(key)
            } else {
                TerminalEvent::Key(KeyEvent {
                    code: KeyCode::Char(value as char),
                    modifiers: Modifiers::default(),
                })
            }
        }
    }
}

pub(super) fn utf8_sequence_len(first_byte: u8) -> Option<usize> {
    match first_byte {
        0x00..=0x7f => None,
        0xc2..=0xdf => Some(2),
        0xe0..=0xef => Some(3),
        0xf0..=0xf4 => Some(4),
        _ => None,
    }
}

pub(super) fn decode_text_bytes(bytes: &[u8]) -> Option<TerminalEvent> {
    if bytes.len() == 1 && bytes[0] < 0x80 {
        return Some(decode_byte(bytes[0]));
    }

    let decoded = std::str::from_utf8(bytes).ok()?;
    let mut chars = decoded.chars();
    let ch = chars.next()?;
    if chars.next().is_some() {
        return None;
    }

    Some(TerminalEvent::Key(KeyEvent {
        code: KeyCode::Char(ch),
        modifiers: Modifiers::default(),
    }))
}

#[cfg(test)]
pub(super) fn decode_escape_sequence(bytes: &[u8]) -> TerminalEvent {
    decode_known_escape_sequence(bytes).unwrap_or(TerminalEvent::Key(KeyEvent {
        code: KeyCode::Escape,
        modifiers: Modifiers::default(),
    }))
}

#[cfg(test)]
pub(super) fn decode_alt_byte(byte: u8) -> Option<TerminalEvent> {
    decode_alt_bytes(&[byte])
}

pub(super) fn decode_meta_byte(byte: u8) -> Option<TerminalEvent> {
    if byte < 0x80 {
        return None;
    }

    let TerminalEvent::Key(mut key) = decode_byte(byte & 0x7f) else {
        return None;
    };

    match key.code {
        KeyCode::Char(_) | KeyCode::Enter | KeyCode::Tab | KeyCode::Backspace => {
            key.modifiers.alt = true;
            Some(TerminalEvent::Key(key))
        }
        _ => None,
    }
}

pub(super) fn decode_alt_bytes(bytes: &[u8]) -> Option<TerminalEvent> {
    let TerminalEvent::Key(mut key) = decode_text_bytes(bytes)? else {
        return None;
    };

    match key.code {
        KeyCode::Char(_) | KeyCode::Enter | KeyCode::Tab | KeyCode::Backspace => {
            key.modifiers.alt = true;
            Some(TerminalEvent::Key(key))
        }
        _ => None,
    }
}

pub(super) fn decode_alt_escape_sequence_with_capabilities(
    capabilities: TerminalCapabilities,
    bytes: &[u8],
) -> Option<TerminalEvent> {
    let TerminalEvent::Key(mut key) =
        decode_known_escape_sequence_with_capabilities(capabilities, bytes)?
    else {
        return None;
    };

    key.modifiers.alt = true;
    Some(TerminalEvent::Key(key))
}

pub(super) fn bracketed_paste_char_event(ch: char) -> TerminalEvent {
    let code = match ch {
        '\n' => KeyCode::Enter,
        '\t' => KeyCode::Tab,
        '\u{8}' | '\u{7f}' => KeyCode::Backspace,
        ch => KeyCode::Char(ch),
    };

    TerminalEvent::Key(KeyEvent {
        code,
        modifiers: Modifiers::default(),
    })
}

#[cfg(test)]
pub(super) fn decode_known_escape_sequence(bytes: &[u8]) -> Option<TerminalEvent> {
    decode_known_escape_sequence_with_capabilities(TerminalCapabilities::default(), bytes)
}

pub(super) fn decode_known_escape_sequence_with_capabilities(
    capabilities: TerminalCapabilities,
    bytes: &[u8],
) -> Option<TerminalEvent> {
    if bytes.is_empty() {
        return None;
    }

    if capabilities.mouse_reporting
        && let Some(mouse) = decode_x10_mouse_sequence(bytes)
    {
        return Some(TerminalEvent::Mouse(mouse));
    }

    if capabilities.mouse_reporting
        && capabilities.sgr_mouse
        && let Some(mouse) = decode_sgr_mouse_sequence(bytes)
    {
        return Some(TerminalEvent::Mouse(mouse));
    }

    if let Some(key) = decode_modified_csi_key(bytes) {
        return Some(TerminalEvent::Key(key));
    }

    terminal_escape_sequence_action(capabilities, bytes).map(TerminalEscapeAction::into_event)
}

fn decode_modified_csi_key(bytes: &[u8]) -> Option<KeyEvent> {
    let [b'[', rest @ ..] = bytes else {
        return None;
    };
    let terminator = *rest.last()?;
    let payload = std::str::from_utf8(&rest[..rest.len() - 1]).ok()?;
    let mut parts = payload.split(';');
    let first: u16 = parts.next()?.parse().ok()?;
    let modifier: u16 = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }

    let modifiers = decode_xterm_modifiers(modifier)?;
    let code = match (first, terminator) {
        (1, b'A') => KeyCode::Up,
        (1, b'B') => KeyCode::Down,
        (1, b'C') => KeyCode::Right,
        (1, b'D') => KeyCode::Left,
        (1, b'H') => KeyCode::Home,
        (1, b'F') => KeyCode::End,
        (1, b'P') => KeyCode::Function(1),
        (1, b'Q') => KeyCode::Function(2),
        (1, b'R') => KeyCode::Function(3),
        (1, b'S') => KeyCode::Function(4),
        (11, b'~') => KeyCode::Function(1),
        (12, b'~') => KeyCode::Function(2),
        (13, b'~') => KeyCode::Function(3),
        (14, b'~') => KeyCode::Function(4),
        (15, b'~') => KeyCode::Function(5),
        (17, b'~') => KeyCode::Function(6),
        (18, b'~') => KeyCode::Function(7),
        (19, b'~') => KeyCode::Function(8),
        (20, b'~') => KeyCode::Function(9),
        (21, b'~') => KeyCode::Function(10),
        (23, b'~') => KeyCode::Function(11),
        (24, b'~') => KeyCode::Function(12),
        (2, b'~') => KeyCode::Insert,
        (3, b'~') => KeyCode::Delete,
        (5, b'~') => KeyCode::PageUp,
        (6, b'~') => KeyCode::PageDown,
        _ => return None,
    };

    Some(KeyEvent { code, modifiers })
}

fn decode_xterm_modifiers(modifier: u16) -> Option<Modifiers> {
    let encoded = modifier.checked_sub(1)?;
    if encoded > 7 {
        return None;
    }

    Some(Modifiers {
        shift: encoded & 0b001 != 0,
        alt: encoded & 0b010 != 0,
        control: encoded & 0b100 != 0,
    })
}

fn decode_sgr_mouse_sequence(bytes: &[u8]) -> Option<MouseEvent> {
    let [b'[', b'<', rest @ ..] = bytes else {
        return None;
    };
    if rest.is_empty() {
        return None;
    }

    let terminator = *rest.last()?;
    if terminator != b'M' && terminator != b'm' {
        return None;
    }

    let payload = std::str::from_utf8(&rest[..rest.len() - 1]).ok()?;
    let mut parts = payload.split(';');
    let button_code: u16 = parts.next()?.parse().ok()?;
    let column: i32 = parts.next()?.parse().ok()?;
    let row: i32 = parts.next()?.parse().ok()?;

    if parts.next().is_some() {
        return None;
    }

    let position = Point::new(column - 1, row - 1);
    if button_code & 64 != 0 {
        return Some(decode_wheel_event(button_code, position));
    }

    if terminator == b'm' {
        return Some(MouseEvent::Up {
            button: decode_mouse_button(button_code)?,
            position,
        });
    }

    if button_code & 32 != 0 {
        return Some(decode_mouse_move_event(button_code, position));
    }

    Some(MouseEvent::Down {
        button: decode_mouse_button(button_code)?,
        position,
    })
}

fn decode_x10_mouse_sequence(bytes: &[u8]) -> Option<MouseEvent> {
    let [b'[', b'M', button, column, row] = *bytes else {
        return None;
    };

    let button_code = u16::from(button.checked_sub(32)?);
    let position = Point::new(
        i32::from(column.checked_sub(33)?),
        i32::from(row.checked_sub(33)?),
    );

    if button_code & 64 != 0 {
        return Some(decode_wheel_event(button_code, position));
    }

    if button_code & 32 != 0 {
        return Some(decode_mouse_move_event(button_code, position));
    }

    match button_code & 0b11 {
        0..=2 => Some(MouseEvent::Down {
            button: decode_mouse_button(button_code)?,
            position,
        }),
        3 => Some(MouseEvent::Up {
            button: MouseButton::Left,
            position,
        }),
        _ => None,
    }
}

// `Esc`-prefixed Meta/Alt fallback is meant to be usable by humans typing
// `Esc` followed by a mnemonic, not only by terminals emitting both bytes
// nearly back-to-back. A more generous first-byte timeout makes that portable
// fallback practical on Unix/macOS terminals at the cost of delaying a lone
// `Esc` slightly, which is acceptable now that `Esc` is no longer a global
// application-exit key.
pub(super) const ESCAPE_SEQUENCE_INITIAL_TIMEOUT_MS: i32 = 300;
pub(super) const ESCAPE_SEQUENCE_CONTINUATION_TIMEOUT_MS: i32 = 40;
pub(super) const ESCAPE_SEQUENCE_MAX_BYTES: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TerminalEscapeAction {
    Key(KeyCode),
    ModifiedKey(KeyCode, Modifiers),
    FocusGained,
    FocusLost,
}

impl TerminalEscapeAction {
    const fn into_event(self) -> TerminalEvent {
        match self {
            Self::Key(code) => TerminalEvent::Key(KeyEvent {
                code,
                modifiers: Modifiers {
                    shift: false,
                    control: false,
                    alt: false,
                },
            }),
            Self::ModifiedKey(code, modifiers) => TerminalEvent::Key(KeyEvent { code, modifiers }),
            Self::FocusGained => TerminalEvent::FocusGained,
            Self::FocusLost => TerminalEvent::FocusLost,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct TerminalEscapeSequence {
    pub(super) bytes: &'static [u8],
    pub(super) action: TerminalEscapeAction,
}

pub(super) const SHIFT_MODIFIERS: Modifiers = Modifiers {
    shift: true,
    control: false,
    alt: false,
};
pub(super) const CONTROL_MODIFIERS: Modifiers = Modifiers {
    shift: false,
    control: true,
    alt: false,
};
pub(super) const ALT_MODIFIERS: Modifiers = Modifiers {
    shift: false,
    control: false,
    alt: true,
};

pub(super) const TERMINAL_ESCAPE_SEQUENCES: &[TerminalEscapeSequence] = &[
    TerminalEscapeSequence {
        bytes: b"[[A",
        action: TerminalEscapeAction::Key(KeyCode::Function(1)),
    },
    TerminalEscapeSequence {
        bytes: b"[[B",
        action: TerminalEscapeAction::Key(KeyCode::Function(2)),
    },
    TerminalEscapeSequence {
        bytes: b"[[C",
        action: TerminalEscapeAction::Key(KeyCode::Function(3)),
    },
    TerminalEscapeSequence {
        bytes: b"[[D",
        action: TerminalEscapeAction::Key(KeyCode::Function(4)),
    },
    TerminalEscapeSequence {
        bytes: b"[[E",
        action: TerminalEscapeAction::Key(KeyCode::Function(5)),
    },
    TerminalEscapeSequence {
        bytes: b"OP",
        action: TerminalEscapeAction::Key(KeyCode::Function(1)),
    },
    TerminalEscapeSequence {
        bytes: b"OQ",
        action: TerminalEscapeAction::Key(KeyCode::Function(2)),
    },
    TerminalEscapeSequence {
        bytes: b"OR",
        action: TerminalEscapeAction::Key(KeyCode::Function(3)),
    },
    TerminalEscapeSequence {
        bytes: b"OS",
        action: TerminalEscapeAction::Key(KeyCode::Function(4)),
    },
    TerminalEscapeSequence {
        bytes: b"[A",
        action: TerminalEscapeAction::Key(KeyCode::Up),
    },
    TerminalEscapeSequence {
        bytes: b"OA",
        action: TerminalEscapeAction::Key(KeyCode::Up),
    },
    TerminalEscapeSequence {
        bytes: b"[B",
        action: TerminalEscapeAction::Key(KeyCode::Down),
    },
    TerminalEscapeSequence {
        bytes: b"OB",
        action: TerminalEscapeAction::Key(KeyCode::Down),
    },
    TerminalEscapeSequence {
        bytes: b"[C",
        action: TerminalEscapeAction::Key(KeyCode::Right),
    },
    TerminalEscapeSequence {
        bytes: b"OC",
        action: TerminalEscapeAction::Key(KeyCode::Right),
    },
    TerminalEscapeSequence {
        bytes: b"[D",
        action: TerminalEscapeAction::Key(KeyCode::Left),
    },
    TerminalEscapeSequence {
        bytes: b"OD",
        action: TerminalEscapeAction::Key(KeyCode::Left),
    },
    TerminalEscapeSequence {
        bytes: b"[H",
        action: TerminalEscapeAction::Key(KeyCode::Home),
    },
    TerminalEscapeSequence {
        bytes: b"OH",
        action: TerminalEscapeAction::Key(KeyCode::Home),
    },
    TerminalEscapeSequence {
        bytes: b"[F",
        action: TerminalEscapeAction::Key(KeyCode::End),
    },
    TerminalEscapeSequence {
        bytes: b"OF",
        action: TerminalEscapeAction::Key(KeyCode::End),
    },
    TerminalEscapeSequence {
        bytes: b"[Z",
        action: TerminalEscapeAction::Key(KeyCode::BackTab),
    },
    TerminalEscapeSequence {
        bytes: b"[0~",
        action: TerminalEscapeAction::Key(KeyCode::Escape),
    },
    TerminalEscapeSequence {
        bytes: b"[11~",
        action: TerminalEscapeAction::Key(KeyCode::Function(1)),
    },
    TerminalEscapeSequence {
        bytes: b"[12~",
        action: TerminalEscapeAction::Key(KeyCode::Function(2)),
    },
    TerminalEscapeSequence {
        bytes: b"[13~",
        action: TerminalEscapeAction::Key(KeyCode::Function(3)),
    },
    TerminalEscapeSequence {
        bytes: b"[14~",
        action: TerminalEscapeAction::Key(KeyCode::Function(4)),
    },
    TerminalEscapeSequence {
        bytes: b"[15~",
        action: TerminalEscapeAction::Key(KeyCode::Function(5)),
    },
    TerminalEscapeSequence {
        bytes: b"[17~",
        action: TerminalEscapeAction::Key(KeyCode::Function(6)),
    },
    TerminalEscapeSequence {
        bytes: b"[18~",
        action: TerminalEscapeAction::Key(KeyCode::Function(7)),
    },
    TerminalEscapeSequence {
        bytes: b"[19~",
        action: TerminalEscapeAction::Key(KeyCode::Function(8)),
    },
    TerminalEscapeSequence {
        bytes: b"[20~",
        action: TerminalEscapeAction::Key(KeyCode::Function(9)),
    },
    TerminalEscapeSequence {
        bytes: b"[21~",
        action: TerminalEscapeAction::Key(KeyCode::Function(10)),
    },
    TerminalEscapeSequence {
        bytes: b"[23~",
        action: TerminalEscapeAction::Key(KeyCode::Function(11)),
    },
    TerminalEscapeSequence {
        bytes: b"[24~",
        action: TerminalEscapeAction::Key(KeyCode::Function(12)),
    },
    TerminalEscapeSequence {
        bytes: b"[2~",
        action: TerminalEscapeAction::Key(KeyCode::Insert),
    },
    TerminalEscapeSequence {
        bytes: b"[3~",
        action: TerminalEscapeAction::Key(KeyCode::Delete),
    },
    TerminalEscapeSequence {
        bytes: b"[5~",
        action: TerminalEscapeAction::Key(KeyCode::PageUp),
    },
    TerminalEscapeSequence {
        bytes: b"[6~",
        action: TerminalEscapeAction::Key(KeyCode::PageDown),
    },
    TerminalEscapeSequence {
        bytes: b"[1~",
        action: TerminalEscapeAction::Key(KeyCode::Home),
    },
    TerminalEscapeSequence {
        bytes: b"[7~",
        action: TerminalEscapeAction::Key(KeyCode::Home),
    },
    TerminalEscapeSequence {
        bytes: b"[4~",
        action: TerminalEscapeAction::Key(KeyCode::End),
    },
    TerminalEscapeSequence {
        bytes: b"[8~",
        action: TerminalEscapeAction::Key(KeyCode::End),
    },
    TerminalEscapeSequence {
        bytes: b"[M",
        action: TerminalEscapeAction::Key(KeyCode::Function(1)),
    },
    TerminalEscapeSequence {
        bytes: b"[N",
        action: TerminalEscapeAction::Key(KeyCode::Function(2)),
    },
    TerminalEscapeSequence {
        bytes: b"[P",
        action: TerminalEscapeAction::Key(KeyCode::Function(4)),
    },
    TerminalEscapeSequence {
        bytes: b"[Q",
        action: TerminalEscapeAction::Key(KeyCode::Function(5)),
    },
    TerminalEscapeSequence {
        bytes: b"[R",
        action: TerminalEscapeAction::Key(KeyCode::Function(6)),
    },
    TerminalEscapeSequence {
        bytes: b"[S",
        action: TerminalEscapeAction::Key(KeyCode::Function(7)),
    },
    TerminalEscapeSequence {
        bytes: b"[T",
        action: TerminalEscapeAction::Key(KeyCode::Function(8)),
    },
    TerminalEscapeSequence {
        bytes: b"[U",
        action: TerminalEscapeAction::Key(KeyCode::Function(9)),
    },
    TerminalEscapeSequence {
        bytes: b"[V",
        action: TerminalEscapeAction::Key(KeyCode::Function(10)),
    },
    TerminalEscapeSequence {
        bytes: b"[W",
        action: TerminalEscapeAction::Key(KeyCode::Function(11)),
    },
    TerminalEscapeSequence {
        bytes: b"[X",
        action: TerminalEscapeAction::Key(KeyCode::Function(12)),
    },
    TerminalEscapeSequence {
        bytes: b"Ot",
        action: TerminalEscapeAction::Key(KeyCode::Function(5)),
    },
    TerminalEscapeSequence {
        bytes: b"Ou",
        action: TerminalEscapeAction::Key(KeyCode::Function(6)),
    },
    TerminalEscapeSequence {
        bytes: b"Ov",
        action: TerminalEscapeAction::Key(KeyCode::Function(7)),
    },
    TerminalEscapeSequence {
        bytes: b"Ol",
        action: TerminalEscapeAction::Key(KeyCode::Function(8)),
    },
    TerminalEscapeSequence {
        bytes: b"Ow",
        action: TerminalEscapeAction::Key(KeyCode::Function(9)),
    },
    TerminalEscapeSequence {
        bytes: b"Ox",
        action: TerminalEscapeAction::Key(KeyCode::Function(10)),
    },
    TerminalEscapeSequence {
        bytes: b"Oy",
        action: TerminalEscapeAction::Key(KeyCode::Function(11)),
    },
    TerminalEscapeSequence {
        bytes: b"Oz",
        action: TerminalEscapeAction::Key(KeyCode::Function(12)),
    },
    TerminalEscapeSequence {
        bytes: b"O3P",
        action: TerminalEscapeAction::ModifiedKey(KeyCode::Function(1), ALT_MODIFIERS),
    },
    TerminalEscapeSequence {
        bytes: b"O3Q",
        action: TerminalEscapeAction::ModifiedKey(KeyCode::Function(2), ALT_MODIFIERS),
    },
    TerminalEscapeSequence {
        bytes: b"O3R",
        action: TerminalEscapeAction::ModifiedKey(KeyCode::Function(3), ALT_MODIFIERS),
    },
    TerminalEscapeSequence {
        bytes: b"O3S",
        action: TerminalEscapeAction::ModifiedKey(KeyCode::Function(4), ALT_MODIFIERS),
    },
    TerminalEscapeSequence {
        bytes: b"[25~",
        action: TerminalEscapeAction::ModifiedKey(KeyCode::Function(3), SHIFT_MODIFIERS),
    },
    TerminalEscapeSequence {
        bytes: b"[26~",
        action: TerminalEscapeAction::ModifiedKey(KeyCode::Function(4), SHIFT_MODIFIERS),
    },
    TerminalEscapeSequence {
        bytes: b"[28~",
        action: TerminalEscapeAction::ModifiedKey(KeyCode::Function(5), SHIFT_MODIFIERS),
    },
    TerminalEscapeSequence {
        bytes: b"[15^",
        action: TerminalEscapeAction::ModifiedKey(KeyCode::Function(5), CONTROL_MODIFIERS),
    },
    TerminalEscapeSequence {
        bytes: b"[29~",
        action: TerminalEscapeAction::ModifiedKey(KeyCode::Function(6), SHIFT_MODIFIERS),
    },
    TerminalEscapeSequence {
        bytes: b"[31~",
        action: TerminalEscapeAction::ModifiedKey(KeyCode::Function(7), SHIFT_MODIFIERS),
    },
    TerminalEscapeSequence {
        bytes: b"[32~",
        action: TerminalEscapeAction::ModifiedKey(KeyCode::Function(8), SHIFT_MODIFIERS),
    },
    TerminalEscapeSequence {
        bytes: b"[33~",
        action: TerminalEscapeAction::ModifiedKey(KeyCode::Function(9), SHIFT_MODIFIERS),
    },
    TerminalEscapeSequence {
        bytes: b"[34~",
        action: TerminalEscapeAction::ModifiedKey(KeyCode::Function(10), SHIFT_MODIFIERS),
    },
    TerminalEscapeSequence {
        bytes: b"[23$",
        action: TerminalEscapeAction::ModifiedKey(KeyCode::Function(11), SHIFT_MODIFIERS),
    },
    TerminalEscapeSequence {
        bytes: b"[24$",
        action: TerminalEscapeAction::ModifiedKey(KeyCode::Function(12), SHIFT_MODIFIERS),
    },
    TerminalEscapeSequence {
        bytes: b"[11^",
        action: TerminalEscapeAction::ModifiedKey(KeyCode::Function(1), CONTROL_MODIFIERS),
    },
    TerminalEscapeSequence {
        bytes: b"[12^",
        action: TerminalEscapeAction::ModifiedKey(KeyCode::Function(2), CONTROL_MODIFIERS),
    },
    TerminalEscapeSequence {
        bytes: b"[13^",
        action: TerminalEscapeAction::ModifiedKey(KeyCode::Function(3), CONTROL_MODIFIERS),
    },
    TerminalEscapeSequence {
        bytes: b"[14^",
        action: TerminalEscapeAction::ModifiedKey(KeyCode::Function(4), CONTROL_MODIFIERS),
    },
    TerminalEscapeSequence {
        bytes: b"[a",
        action: TerminalEscapeAction::ModifiedKey(KeyCode::Up, SHIFT_MODIFIERS),
    },
    TerminalEscapeSequence {
        bytes: b"[b",
        action: TerminalEscapeAction::ModifiedKey(KeyCode::Down, SHIFT_MODIFIERS),
    },
    TerminalEscapeSequence {
        bytes: b"[c",
        action: TerminalEscapeAction::ModifiedKey(KeyCode::Right, SHIFT_MODIFIERS),
    },
    TerminalEscapeSequence {
        bytes: b"[d",
        action: TerminalEscapeAction::ModifiedKey(KeyCode::Left, SHIFT_MODIFIERS),
    },
    TerminalEscapeSequence {
        bytes: b"[7$",
        action: TerminalEscapeAction::ModifiedKey(KeyCode::Home, SHIFT_MODIFIERS),
    },
    TerminalEscapeSequence {
        bytes: b"[8$",
        action: TerminalEscapeAction::ModifiedKey(KeyCode::End, SHIFT_MODIFIERS),
    },
    TerminalEscapeSequence {
        bytes: b"[Oa",
        action: TerminalEscapeAction::ModifiedKey(KeyCode::Up, CONTROL_MODIFIERS),
    },
    TerminalEscapeSequence {
        bytes: b"[Ob",
        action: TerminalEscapeAction::ModifiedKey(KeyCode::Down, CONTROL_MODIFIERS),
    },
    TerminalEscapeSequence {
        bytes: b"[Oc",
        action: TerminalEscapeAction::ModifiedKey(KeyCode::Right, CONTROL_MODIFIERS),
    },
    TerminalEscapeSequence {
        bytes: b"[Od",
        action: TerminalEscapeAction::ModifiedKey(KeyCode::Left, CONTROL_MODIFIERS),
    },
    TerminalEscapeSequence {
        bytes: b"[7^",
        action: TerminalEscapeAction::ModifiedKey(KeyCode::Home, CONTROL_MODIFIERS),
    },
    TerminalEscapeSequence {
        bytes: b"[8^",
        action: TerminalEscapeAction::ModifiedKey(KeyCode::End, CONTROL_MODIFIERS),
    },
    TerminalEscapeSequence {
        bytes: b"[17^",
        action: TerminalEscapeAction::ModifiedKey(KeyCode::Function(6), CONTROL_MODIFIERS),
    },
    TerminalEscapeSequence {
        bytes: b"[18^",
        action: TerminalEscapeAction::ModifiedKey(KeyCode::Function(7), CONTROL_MODIFIERS),
    },
    TerminalEscapeSequence {
        bytes: b"[19^",
        action: TerminalEscapeAction::ModifiedKey(KeyCode::Function(8), CONTROL_MODIFIERS),
    },
    TerminalEscapeSequence {
        bytes: b"[20^",
        action: TerminalEscapeAction::ModifiedKey(KeyCode::Function(9), CONTROL_MODIFIERS),
    },
    TerminalEscapeSequence {
        bytes: b"[21^",
        action: TerminalEscapeAction::ModifiedKey(KeyCode::Function(10), CONTROL_MODIFIERS),
    },
    TerminalEscapeSequence {
        bytes: b"[23^",
        action: TerminalEscapeAction::ModifiedKey(KeyCode::Function(11), CONTROL_MODIFIERS),
    },
    TerminalEscapeSequence {
        bytes: b"[24^",
        action: TerminalEscapeAction::ModifiedKey(KeyCode::Function(12), CONTROL_MODIFIERS),
    },
    TerminalEscapeSequence {
        bytes: b"[3$",
        action: TerminalEscapeAction::ModifiedKey(KeyCode::Delete, SHIFT_MODIFIERS),
    },
    TerminalEscapeSequence {
        bytes: b"[2^",
        action: TerminalEscapeAction::ModifiedKey(KeyCode::Insert, CONTROL_MODIFIERS),
    },
    TerminalEscapeSequence {
        bytes: b"[3^",
        action: TerminalEscapeAction::ModifiedKey(KeyCode::Delete, CONTROL_MODIFIERS),
    },
];

const XTERM_PRIVATE_ESCAPE_SEQUENCES: &[TerminalEscapeSequence] = &[
    TerminalEscapeSequence {
        bytes: b"[I",
        action: TerminalEscapeAction::FocusGained,
    },
    TerminalEscapeSequence {
        bytes: b"[O",
        action: TerminalEscapeAction::FocusLost,
    },
];

const FREEBSD_CONSOLE_ESCAPE_SEQUENCES: &[TerminalEscapeSequence] = &[
    TerminalEscapeSequence {
        bytes: b"[M",
        action: TerminalEscapeAction::Key(KeyCode::Function(1)),
    },
    TerminalEscapeSequence {
        bytes: b"[N",
        action: TerminalEscapeAction::Key(KeyCode::Function(2)),
    },
    TerminalEscapeSequence {
        bytes: b"[O",
        action: TerminalEscapeAction::Key(KeyCode::Function(3)),
    },
    TerminalEscapeSequence {
        bytes: b"[P",
        action: TerminalEscapeAction::Key(KeyCode::Function(4)),
    },
    TerminalEscapeSequence {
        bytes: b"[Q",
        action: TerminalEscapeAction::Key(KeyCode::Function(5)),
    },
    TerminalEscapeSequence {
        bytes: b"[R",
        action: TerminalEscapeAction::Key(KeyCode::Function(6)),
    },
    TerminalEscapeSequence {
        bytes: b"[S",
        action: TerminalEscapeAction::Key(KeyCode::Function(7)),
    },
    TerminalEscapeSequence {
        bytes: b"[T",
        action: TerminalEscapeAction::Key(KeyCode::Function(8)),
    },
    TerminalEscapeSequence {
        bytes: b"[U",
        action: TerminalEscapeAction::Key(KeyCode::Function(9)),
    },
    TerminalEscapeSequence {
        bytes: b"[V",
        action: TerminalEscapeAction::Key(KeyCode::Function(10)),
    },
    TerminalEscapeSequence {
        bytes: b"[W",
        action: TerminalEscapeAction::Key(KeyCode::Function(11)),
    },
    TerminalEscapeSequence {
        bytes: b"[X",
        action: TerminalEscapeAction::Key(KeyCode::Function(12)),
    },
    TerminalEscapeSequence {
        bytes: b"[I",
        action: TerminalEscapeAction::Key(KeyCode::PageUp),
    },
    TerminalEscapeSequence {
        bytes: b"[G",
        action: TerminalEscapeAction::Key(KeyCode::PageDown),
    },
];

fn terminal_escape_sequences_for_family(
    family: TerminalFamily,
) -> &'static [TerminalEscapeSequence] {
    match family {
        TerminalFamily::FreeBsdConsole => FREEBSD_CONSOLE_ESCAPE_SEQUENCES,
        TerminalFamily::PosixTerminal
        | TerminalFamily::LinuxConsole
        | TerminalFamily::WindowsVirtualTerminal
        | TerminalFamily::WindowsNativeConsole
        | TerminalFamily::Unknown => &[],
    }
}

pub(super) fn terminal_escape_sequence_action(
    capabilities: TerminalCapabilities,
    bytes: &[u8],
) -> Option<TerminalEscapeAction> {
    terminal_escape_sequences_for_family(capabilities.family)
        .iter()
        .chain(TERMINAL_ESCAPE_SEQUENCES)
        .find(|sequence| sequence.bytes == bytes)
        .map(|sequence| sequence.action)
        .or_else(|| {
            capabilities.focus_reporting.then(|| {
                XTERM_PRIVATE_ESCAPE_SEQUENCES
                    .iter()
                    .find(|sequence| sequence.bytes == bytes)
                    .map(|sequence| sequence.action)
            })?
        })
}

fn terminal_escape_sequence_is_prefix(capabilities: TerminalCapabilities, bytes: &[u8]) -> bool {
    terminal_escape_sequences_for_family(capabilities.family)
        .iter()
        .chain(TERMINAL_ESCAPE_SEQUENCES)
        .any(|sequence| sequence.bytes.starts_with(bytes))
        || (capabilities.focus_reporting
            && XTERM_PRIVATE_ESCAPE_SEQUENCES
                .iter()
                .any(|sequence| sequence.bytes.starts_with(bytes)))
}

fn terminal_escape_sequence_is_prefix_of_longer(
    capabilities: TerminalCapabilities,
    bytes: &[u8],
) -> bool {
    terminal_escape_sequences_for_family(capabilities.family)
        .iter()
        .chain(TERMINAL_ESCAPE_SEQUENCES)
        .any(|sequence| sequence.bytes.len() > bytes.len() && sequence.bytes.starts_with(bytes))
        || (capabilities.focus_reporting
            && XTERM_PRIVATE_ESCAPE_SEQUENCES.iter().any(|sequence| {
                sequence.bytes.len() > bytes.len() && sequence.bytes.starts_with(bytes)
            }))
}

fn decode_mouse_button(button_code: u16) -> Option<MouseButton> {
    match button_code & 0b11 {
        0 => Some(MouseButton::Left),
        1 => Some(MouseButton::Middle),
        2 => Some(MouseButton::Right),
        3 => None,
        _ => None,
    }
}

fn decode_mouse_modifiers(button_code: u16) -> Modifiers {
    Modifiers {
        shift: button_code & 4 != 0,
        alt: button_code & 8 != 0,
        control: button_code & 16 != 0,
    }
}

fn decode_mouse_move_event(button_code: u16, position: Point) -> MouseEvent {
    if let Some(button) = decode_mouse_button(button_code) {
        MouseEvent::Drag {
            button,
            position,
            modifiers: decode_mouse_modifiers(button_code),
        }
    } else {
        MouseEvent::Move { position }
    }
}

fn decode_wheel_event(button_code: u16, position: Point) -> MouseEvent {
    if button_code & 0b1 == 0 {
        MouseEvent::ScrollUp { position }
    } else {
        MouseEvent::ScrollDown { position }
    }
}

#[cfg(test)]
pub(super) fn is_known_escape_prefix(bytes: &[u8]) -> bool {
    is_known_escape_prefix_with_capabilities(TerminalCapabilities::default(), bytes)
}

pub(super) fn is_known_escape_prefix_with_capabilities(
    capabilities: TerminalCapabilities,
    bytes: &[u8],
) -> bool {
    if bytes.is_empty() {
        return false;
    }

    terminal_escape_sequence_is_prefix(capabilities, bytes)
        || (capabilities.mouse_reporting && is_x10_mouse_prefix(bytes))
        || (capabilities.mouse_reporting && capabilities.sgr_mouse && is_sgr_mouse_prefix(bytes))
        || is_modified_csi_prefix(bytes)
}

#[cfg(test)]
pub(super) fn is_known_escape_prefix_of_longer(bytes: &[u8]) -> bool {
    is_known_escape_prefix_of_longer_with_capabilities(TerminalCapabilities::default(), bytes)
}

pub(super) fn is_known_escape_prefix_of_longer_with_capabilities(
    capabilities: TerminalCapabilities,
    bytes: &[u8],
) -> bool {
    if bytes.is_empty() {
        return false;
    }

    terminal_escape_sequence_is_prefix_of_longer(capabilities, bytes)
        || (capabilities.mouse_reporting && is_x10_mouse_prefix_of_longer(bytes))
}

fn is_x10_mouse_prefix(bytes: &[u8]) -> bool {
    match bytes {
        [b'['] | [b'[', b'M'] => true,
        [b'[', b'M', ..] => bytes.len() <= 5,
        _ => false,
    }
}

fn is_x10_mouse_prefix_of_longer(bytes: &[u8]) -> bool {
    matches!(bytes, [b'['] | [b'[', b'M']) || matches!(bytes, [b'[', b'M', ..] if bytes.len() < 5)
}

fn is_sgr_mouse_prefix(bytes: &[u8]) -> bool {
    match bytes {
        [b'[', b'<'] => true,
        [b'[', b'<', rest @ ..] => {
            let terminator_count = rest
                .iter()
                .filter(|byte| **byte == b'M' || **byte == b'm')
                .count();
            if terminator_count > 1 {
                return false;
            }

            rest.iter().all(|byte| {
                byte.is_ascii_digit() || *byte == b';' || *byte == b'M' || *byte == b'm'
            })
        }
        _ => false,
    }
}

fn is_modified_csi_prefix(bytes: &[u8]) -> bool {
    let [b'[', rest @ ..] = bytes else {
        return false;
    };
    if rest.is_empty() {
        return false;
    }

    rest.iter().all(|byte| {
        byte.is_ascii_digit()
            || *byte == b';'
            || matches!(*byte, b'A'..=b'D' | b'F'..=b'H' | b'P'..=b'S' | b'~' | b'^')
    })
}
