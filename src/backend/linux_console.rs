use std::io;

use crate::core::{KeyCode, KeyEvent, Modifiers};

const KDGKBENT: libc::Ioctl = 0x4b46;
const KDGKBSENT: libc::Ioctl = 0x4b48;

const KT_FN: libc::c_ushort = 1;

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
struct LinuxConsoleFunctionKeyEntry {
    bytes: Vec<u8>,
    modifiers: Modifiers,
    code: KeyCode,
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

fn get_function_index(
    fd: libc::c_int,
    table: u8,
    key_index: u8,
) -> io::Result<Option<libc::c_uchar>> {
    let mut entry = LinuxConsoleKbEntry {
        kb_table: table,
        kb_index: key_index,
        kb_value: 0,
    };
    ioctl_ptr(fd, KDGKBENT, &mut entry)?;

    if entry.kb_value >> 8 != KT_FN {
        return Ok(None);
    }

    Ok(Some((entry.kb_value & 0xff) as libc::c_uchar))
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
    if unsafe { libc::ioctl(fd, request, value as *mut T) } < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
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
