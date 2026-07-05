use std::io;

use crate::core::{KeyCode, KeyEvent, Modifiers};

use super::TerminalEvent;

const KDGKBMODE: libc::Ioctl = 0x4b44;
const KDSKBMODE: libc::Ioctl = 0x4b45;
const KDGKBENT: libc::Ioctl = 0x4b46;
const KDGKBSENT: libc::Ioctl = 0x4b48;

const K_MEDIUMRAW: libc::c_int = 0x02;

const KT_FN: libc::c_ushort = 1;
const KT_LATIN: libc::c_ushort = 0;
const KT_LETTER: libc::c_ushort = 11;

const LINUX_CONSOLE_FUNCTION_STRING_LEN: usize = 512;

#[repr(C)]
#[derive(Clone, Copy)]
struct LinuxConsoleKbEntry {
    kb_table: libc::c_uchar,
    kb_index: libc::c_uchar,
    kb_value: libc::c_ushort,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct LinuxConsoleKbStringEntry {
    kb_func: libc::c_uchar,
    kb_string: [libc::c_uchar; LINUX_CONSOLE_FUNCTION_STRING_LEN],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct LinuxConsoleFunctionKeyMap {
    entries: Vec<LinuxConsoleFunctionKeyEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct LinuxConsoleKeyMap {
    entries: Vec<LinuxConsoleKeyMapEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct LinuxConsoleFunctionKeyEntry {
    bytes: Vec<u8>,
    modifiers: Modifiers,
    code: KeyCode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct LinuxConsoleKeyMapEntry {
    table: u8,
    key_index: u8,
    value: libc::c_ushort,
}

#[derive(Debug, Default, Clone)]
pub(super) struct LinuxConsoleInputState {
    modifiers: Modifiers,
    extended: Option<LinuxConsoleExtendedKeyCode>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct LinuxConsoleExtendedKeyCode {
    release: bool,
    high_bits: Option<u16>,
}

impl LinuxConsoleFunctionKeyMap {
    pub(super) fn load(fd: libc::c_int) -> io::Result<Self> {
        let mut entries = Vec::new();

        for (key_index, function) in LINUX_CONSOLE_FUNCTION_KEYS.iter().copied() {
            for (table, modifiers) in LINUX_CONSOLE_MODIFIER_TABLES.iter().copied() {
                let Some(function_index) = get_function_index(fd, table, key_index)? else {
                    continue;
                };
                let bytes = get_function_string(fd, function_index)?;
                if bytes.is_empty() {
                    continue;
                }

                entries.push(LinuxConsoleFunctionKeyEntry {
                    bytes,
                    modifiers,
                    code: KeyCode::Function(function),
                });
            }
        }

        Ok(Self { entries })
    }

    pub(super) fn resolve(
        &self,
        bytes: &[u8],
        modifiers: Modifiers,
        fallback: KeyEvent,
    ) -> KeyEvent {
        self.entries
            .iter()
            .find(|entry| entry.bytes == bytes && entry.modifiers == modifiers)
            .map_or(fallback, |entry| KeyEvent {
                code: entry.code,
                modifiers,
            })
    }

    #[cfg(test)]
    fn from_entries(entries: impl Into<Vec<LinuxConsoleFunctionKeyEntry>>) -> Self {
        Self {
            entries: entries.into(),
        }
    }
}

impl LinuxConsoleKeyMap {
    pub(super) fn load(fd: libc::c_int) -> io::Result<Self> {
        let mut entries = Vec::new();

        for table in 0..=13 {
            for key_index in 1..=127 {
                if let Some(value) = get_key_value(fd, table, key_index)? {
                    entries.push(LinuxConsoleKeyMapEntry {
                        table,
                        key_index,
                        value,
                    });
                }
            }
        }

        Ok(Self { entries })
    }

    fn key_value(&self, table: u8, key_index: u8) -> Option<libc::c_ushort> {
        self.entries
            .iter()
            .find(|entry| entry.table == table && entry.key_index == key_index)
            .map(|entry| entry.value)
    }

    fn char_for(&self, key_index: u16, modifiers: Modifiers) -> Option<char> {
        let key_index = u8::try_from(key_index).ok()?;
        let state = linux_console_state_index(modifiers);
        let base_state = u8::from(modifiers.shift);
        let mut fallback_state = state & !8;
        if modifiers.control {
            fallback_state &= !4;
        }

        let candidate_states = if modifiers.alt {
            [base_state, 0, fallback_state, state & !4, state]
        } else {
            [state, fallback_state, state & !4, base_state, 0]
        };

        for candidate_state in candidate_states {
            if let Some(ch) = self.char_for_state(key_index, candidate_state) {
                return Some(ch);
            }
        }

        fallback_ascii_char(key_index, modifiers)
    }

    fn char_for_state(&self, key_index: u8, state: u8) -> Option<char> {
        let value = self.key_value(state, key_index)?;
        let key_type = value >> 8;
        let key_value = value & 0xff;
        match key_type {
            KT_LATIN | KT_LETTER => char::from_u32(u32::from(key_value)),
            _ if value < 0xf000 => char::from_u32(u32::from(value)),
            _ => None,
        }
        .filter(|ch| !ch.is_control())
    }
}

impl LinuxConsoleInputState {
    pub(super) fn reset(&mut self) {
        self.modifiers = Modifiers::default();
        self.extended = None;
    }

    pub(super) fn decode_byte(
        &mut self,
        byte: u8,
        keymap: Option<&LinuxConsoleKeyMap>,
    ) -> Option<TerminalEvent> {
        if let Some(code) = self.decode_medium_raw_keycode(byte) {
            return self
                .key_event_for_code(code.release, code.keycode, keymap)
                .map(TerminalEvent::Key);
        }

        None
    }

    fn decode_medium_raw_keycode(&mut self, byte: u8) -> Option<LinuxConsoleKeyCode> {
        if let Some(mut extended) = self.extended.take() {
            if let Some(high_bits) = extended.high_bits {
                return Some(LinuxConsoleKeyCode {
                    release: extended.release,
                    keycode: high_bits | u16::from(byte & 0x7f),
                });
            }

            extended.high_bits = Some(u16::from(byte & 0x7f) << 7);
            self.extended = Some(extended);
            return None;
        }

        let release = byte & 0x80 != 0;
        let keycode = byte & 0x7f;
        if keycode == 0 {
            self.extended = Some(LinuxConsoleExtendedKeyCode {
                release,
                high_bits: None,
            });
            return None;
        }

        Some(LinuxConsoleKeyCode {
            release,
            keycode: u16::from(keycode),
        })
    }

    fn key_event_for_code(
        &mut self,
        release: bool,
        keycode: u16,
        keymap: Option<&LinuxConsoleKeyMap>,
    ) -> Option<KeyEvent> {
        if self.update_modifier(keycode, release) || release {
            return None;
        }

        let key_code = match keycode {
            1 => KeyCode::Escape,
            14 => KeyCode::Backspace,
            15 if self.modifiers.shift => KeyCode::BackTab,
            15 => KeyCode::Tab,
            28 | 96 => KeyCode::Enter,
            59..=68 => KeyCode::Function((keycode - 58) as u8),
            87 => KeyCode::Function(11),
            88 => KeyCode::Function(12),
            102 => KeyCode::Home,
            103 => KeyCode::Up,
            104 => KeyCode::PageUp,
            105 => KeyCode::Left,
            106 => KeyCode::Right,
            107 => KeyCode::End,
            108 => KeyCode::Down,
            109 => KeyCode::PageDown,
            110 => KeyCode::Insert,
            111 => KeyCode::Delete,
            _ => KeyCode::Char(
                keymap
                    .and_then(|map| map.char_for(keycode, self.modifiers))
                    .or_else(|| fallback_ascii_char(keycode as u8, self.modifiers))?,
            ),
        };

        Some(KeyEvent {
            code: key_code,
            modifiers: self.modifiers,
        })
    }

    fn update_modifier(&mut self, keycode: u16, release: bool) -> bool {
        let pressed = !release;
        match keycode {
            42 | 54 => self.modifiers.shift = pressed,
            29 | 97 => self.modifiers.control = pressed,
            56 | 100 => self.modifiers.alt = pressed,
            _ => return false,
        }
        true
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct LinuxConsoleKeyCode {
    release: bool,
    keycode: u16,
}

const LINUX_CONSOLE_FUNCTION_KEYS: &[(u8, u8)] = &[
    (59, 1),
    (60, 2),
    (61, 3),
    (62, 4),
    (63, 5),
    (64, 6),
    (65, 7),
    (66, 8),
    (67, 9),
    (68, 10),
    (87, 11),
    (88, 12),
];

const LINUX_CONSOLE_MODIFIER_TABLES: &[(u8, Modifiers)] = &[
    (
        0,
        Modifiers {
            shift: false,
            control: false,
            alt: false,
        },
    ),
    (
        1,
        Modifiers {
            shift: true,
            control: false,
            alt: false,
        },
    ),
    (
        4,
        Modifiers {
            shift: false,
            control: true,
            alt: false,
        },
    ),
    (
        5,
        Modifiers {
            shift: true,
            control: true,
            alt: false,
        },
    ),
    (
        8,
        Modifiers {
            shift: false,
            control: false,
            alt: true,
        },
    ),
    (
        9,
        Modifiers {
            shift: true,
            control: false,
            alt: true,
        },
    ),
    (
        12,
        Modifiers {
            shift: false,
            control: true,
            alt: true,
        },
    ),
    (
        13,
        Modifiers {
            shift: true,
            control: true,
            alt: true,
        },
    ),
];

fn linux_console_state_index(modifiers: Modifiers) -> u8 {
    u8::from(modifiers.shift) | (u8::from(modifiers.control) << 2) | (u8::from(modifiers.alt) << 3)
}

fn get_function_index(
    fd: libc::c_int,
    table: u8,
    key_index: u8,
) -> io::Result<Option<libc::c_uchar>> {
    let Some(value) = get_key_value(fd, table, key_index)? else {
        return Ok(None);
    };

    if value >> 8 != KT_FN {
        return Ok(None);
    }

    Ok(Some((value & 0xff) as libc::c_uchar))
}

fn get_key_value(fd: libc::c_int, table: u8, key_index: u8) -> io::Result<Option<libc::c_ushort>> {
    let mut entry = LinuxConsoleKbEntry {
        kb_table: table,
        kb_index: key_index,
        kb_value: 0,
    };
    ioctl_ptr(fd, KDGKBENT, &mut entry)?;

    if entry.kb_value == 0xf200 || entry.kb_value == 0xf27f {
        return Ok(None);
    }

    Ok(Some(entry.kb_value))
}

fn get_function_string(fd: libc::c_int, function_index: libc::c_uchar) -> io::Result<Vec<u8>> {
    let mut entry = LinuxConsoleKbStringEntry {
        kb_func: function_index,
        kb_string: [0; LINUX_CONSOLE_FUNCTION_STRING_LEN],
    };
    ioctl_ptr(fd, KDGKBSENT, &mut entry)?;

    Ok(entry
        .kb_string
        .iter()
        .copied()
        .take_while(|byte| *byte != 0)
        .collect())
}

fn ioctl_ptr<T>(fd: libc::c_int, request: libc::Ioctl, value: &mut T) -> io::Result<()> {
    // SAFETY: callers pass the request-specific C layout as writable storage
    // for Linux console ioctls; kernel errors are returned as `io::Error`.
    if unsafe { libc::ioctl(fd, request, value as *mut T) } < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

fn ioctl_int(fd: libc::c_int, request: libc::Ioctl, value: libc::c_int) -> io::Result<()> {
    // SAFETY: these Linux console requests take the integer value by value; the
    // fd remains caller-owned and ioctl errors are propagated.
    if unsafe { libc::ioctl(fd, request, value) } < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

#[derive(Debug)]
pub(crate) struct LinuxConsoleKeyboardGuard {
    fd: libc::c_int,
    original_mode: libc::c_int,
    keymap: Option<LinuxConsoleKeyMap>,
}

impl LinuxConsoleKeyboardGuard {
    pub(crate) fn enter(fd: libc::c_int) -> io::Result<Self> {
        let mut original_mode = 0;
        ioctl_ptr(fd, KDGKBMODE, &mut original_mode)?;
        let keymap = LinuxConsoleKeyMap::load(fd).ok();
        ioctl_int(fd, KDSKBMODE, K_MEDIUMRAW)?;
        Ok(Self {
            fd,
            original_mode,
            keymap,
        })
    }

    pub(crate) const fn keymap(&self) -> Option<&LinuxConsoleKeyMap> {
        self.keymap.as_ref()
    }
}

impl Drop for LinuxConsoleKeyboardGuard {
    fn drop(&mut self) {
        // SAFETY: `fd` is the console fd used to enter mediumraw mode; the
        // original mode was captured before switching and restoration is
        // best-effort during drop.
        unsafe {
            libc::ioctl(self.fd, KDSKBMODE, self.original_mode);
        }
    }
}

fn fallback_ascii_char(code: u8, modifiers: Modifiers) -> Option<char> {
    let base = match code {
        2 => '1',
        3 => '2',
        4 => '3',
        5 => '4',
        6 => '5',
        7 => '6',
        8 => '7',
        9 => '8',
        10 => '9',
        11 => '0',
        12 => '-',
        13 => '=',
        16 => 'q',
        17 => 'w',
        18 => 'e',
        19 => 'r',
        20 => 't',
        21 => 'y',
        22 => 'u',
        23 => 'i',
        24 => 'o',
        25 => 'p',
        26 => '[',
        27 => ']',
        30 => 'a',
        31 => 's',
        32 => 'd',
        33 => 'f',
        34 => 'g',
        35 => 'h',
        36 => 'j',
        37 => 'k',
        38 => 'l',
        39 => ';',
        40 => '\'',
        41 => '`',
        43 => '\\',
        44 => 'z',
        45 => 'x',
        46 => 'c',
        47 => 'v',
        48 => 'b',
        49 => 'n',
        50 => 'm',
        51 => ',',
        52 => '.',
        53 => '/',
        57 => ' ',
        _ => return None,
    };

    if modifiers.control {
        return Some(base.to_ascii_lowercase());
    }

    if modifiers.shift {
        Some(match base {
            'a'..='z' => base.to_ascii_uppercase(),
            '1' => '!',
            '2' => '@',
            '3' => '#',
            '4' => '$',
            '5' => '%',
            '6' => '^',
            '7' => '&',
            '8' => '*',
            '9' => '(',
            '0' => ')',
            '-' => '_',
            '=' => '+',
            '[' => '{',
            ']' => '}',
            ';' => ':',
            '\'' => '"',
            '`' => '~',
            '\\' => '|',
            ',' => '<',
            '.' => '>',
            '/' => '?',
            other => other,
        })
    } else {
        Some(base)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_active_keymap_function_strings_before_generic_fallback() {
        let modifiers = Modifiers {
            shift: true,
            control: false,
            alt: false,
        };
        let keymap = LinuxConsoleFunctionKeyMap::from_entries([LinuxConsoleFunctionKeyEntry {
            bytes: b"\x1b[32~".to_vec(),
            modifiers,
            code: KeyCode::Function(6),
        }]);
        let fallback = KeyEvent {
            code: KeyCode::Function(8),
            modifiers,
        };

        assert_eq!(
            keymap.resolve(b"\x1b[32~", modifiers, fallback),
            KeyEvent {
                code: KeyCode::Function(6),
                modifiers,
            }
        );
    }

    #[test]
    fn keeps_fallback_when_modifiers_do_not_match() {
        let keymap = LinuxConsoleFunctionKeyMap::from_entries([LinuxConsoleFunctionKeyEntry {
            bytes: b"\x1b[32~".to_vec(),
            modifiers: Modifiers {
                shift: true,
                control: false,
                alt: false,
            },
            code: KeyCode::Function(6),
        }]);
        let fallback = KeyEvent {
            code: KeyCode::Function(8),
            modifiers: Modifiers::default(),
        };

        assert_eq!(
            keymap.resolve(b"\x1b[32~", Modifiers::default(), fallback),
            fallback
        );
    }
}
