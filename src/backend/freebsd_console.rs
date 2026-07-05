use crate::core::{KeyCode, KeyEvent, Modifiers};

use super::TerminalEvent;

const NUM_KEYS: usize = 256;
const NUM_STATES: usize = 8;

const SCAN_RELEASE: u8 = 0x80;

const LEFT_SHIFT: u8 = 0x2a;
const RIGHT_SHIFT: u8 = 0x36;
const LEFT_CONTROL: u8 = 0x1d;
const RIGHT_CONTROL: u8 = 0x5a;
const LEFT_ALT: u8 = 0x38;
const RIGHT_ALT: u8 = 0x5d;

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub(super) struct FreeBsdConsoleKeyEntry {
    map: [libc::c_uint; NUM_STATES],
    spcl: libc::c_uchar,
    flgs: libc::c_uchar,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub(super) struct FreeBsdConsoleKeyMap {
    n_keys: libc::c_ushort,
    key: [FreeBsdConsoleKeyEntry; NUM_KEYS],
}

#[derive(Debug, Default, Clone, Copy)]
pub(super) struct FreeBsdConsoleInputState {
    modifiers: Modifiers,
}

impl FreeBsdConsoleKeyMap {
    pub(super) fn char_for(&self, code: u8, modifiers: Modifiers) -> Option<char> {
        let state = state_index(modifiers);
        let base_state = usize::from(modifiers.shift);
        let mut fallback_state = state & !4;
        if modifiers.control {
            fallback_state &= !2;
        }

        let candidate_states = if modifiers.alt {
            [base_state, 0, fallback_state, state & !2, state]
        } else {
            [state, fallback_state, state & !2, base_state, 0]
        };

        for candidate_state in candidate_states {
            if let Some(ch) = self.char_for_state(code, candidate_state) {
                return Some(ch);
            }
        }

        fallback_ascii_char(code, modifiers)
    }

    fn char_for_state(&self, code: u8, state: usize) -> Option<char> {
        let entry = self.key.get(code as usize)?;
        if entry.spcl & (0x80 >> state) != 0 {
            return None;
        }
        char::from_u32(entry.map[state]).filter(|ch| !ch.is_control())
    }
}

impl FreeBsdConsoleInputState {
    pub(super) fn reset(&mut self) {
        self.modifiers = Modifiers::default();
    }

    pub(super) fn decode_byte(
        &mut self,
        byte: u8,
        keymap: Option<&FreeBsdConsoleKeyMap>,
    ) -> Option<TerminalEvent> {
        let release = byte & SCAN_RELEASE != 0;
        let code = byte & !SCAN_RELEASE;

        if self.update_modifier(code, release) || release {
            return None;
        }

        self.key_event_for_code(code, keymap)
            .map(TerminalEvent::Key)
    }

    fn update_modifier(&mut self, code: u8, release: bool) -> bool {
        let pressed = !release;
        match code {
            LEFT_SHIFT | RIGHT_SHIFT => self.modifiers.shift = pressed,
            LEFT_CONTROL | RIGHT_CONTROL => self.modifiers.control = pressed,
            LEFT_ALT | RIGHT_ALT => self.modifiers.alt = pressed,
            _ => return false,
        }
        true
    }

    fn key_event_for_code(
        &self,
        code: u8,
        keymap: Option<&FreeBsdConsoleKeyMap>,
    ) -> Option<KeyEvent> {
        let key_code = match code {
            0x01 => KeyCode::Escape,
            0x0e => KeyCode::Backspace,
            0x0f if self.modifiers.shift => KeyCode::BackTab,
            0x0f => KeyCode::Tab,
            0x1c => KeyCode::Enter,
            0x3b => KeyCode::Function(1),
            0x3c => KeyCode::Function(2),
            0x3d => KeyCode::Function(3),
            0x3e => KeyCode::Function(4),
            0x3f => KeyCode::Function(5),
            0x40 => KeyCode::Function(6),
            0x41 => KeyCode::Function(7),
            0x42 => KeyCode::Function(8),
            0x43 => KeyCode::Function(9),
            0x44 => KeyCode::Function(10),
            0x57 => KeyCode::Function(11),
            0x58 => KeyCode::Function(12),
            0x5e => KeyCode::Home,
            0x5f => KeyCode::Up,
            0x60 => KeyCode::PageUp,
            0x61 => KeyCode::Left,
            0x62 => KeyCode::Right,
            0x63 => KeyCode::End,
            0x64 => KeyCode::Down,
            0x65 => KeyCode::PageDown,
            0x66 => KeyCode::Insert,
            0x67 => KeyCode::Delete,
            _ => KeyCode::Char(
                keymap
                    .and_then(|map| map.char_for(code, self.modifiers))
                    .or_else(|| fallback_ascii_char(code, self.modifiers))?,
            ),
        };

        Some(KeyEvent {
            code: key_code,
            modifiers: self.modifiers,
        })
    }
}

#[cfg(target_os = "freebsd")]
pub(super) mod ioctl {
    use std::io;
    use std::mem;
    use std::os::fd::RawFd;

    use super::FreeBsdConsoleKeyMap;

    const K_CODE: libc::c_int = 2;

    const fn ioc(inout: libc::c_ulong, group: u8, num: u8, len: usize) -> libc::c_ulong {
        const IOCPARM_SHIFT: libc::c_ulong = 13;
        const IOCPARM_MASK: libc::c_ulong = (1 << IOCPARM_SHIFT) - 1;
        inout
            | (((len as libc::c_ulong) & IOCPARM_MASK) << 16)
            | ((group as libc::c_ulong) << 8)
            | (num as libc::c_ulong)
    }

    const fn io(group: u8, num: u8) -> libc::c_ulong {
        const IOC_VOID: libc::c_ulong = 0x2000_0000;
        ioc(IOC_VOID, group, num, 0)
    }

    const fn ior_int(group: u8, num: u8) -> libc::c_ulong {
        const IOC_OUT: libc::c_ulong = 0x4000_0000;
        ioc(IOC_OUT, group, num, mem::size_of::<libc::c_int>())
    }

    const fn iowint(group: u8, num: u8) -> libc::c_ulong {
        const IOC_VOID: libc::c_ulong = 0x2000_0000;
        ioc(IOC_VOID, group, num, mem::size_of::<libc::c_int>())
    }

    const KDGKBMODE: libc::c_ulong = ior_int(b'K', 6);
    const KDSKBMODE: libc::c_ulong = iowint(b'K', 7);
    const GIO_KEYMAP: libc::c_ulong = io(b'k', 6);

    #[derive(Debug)]
    pub(crate) struct FreeBsdConsoleKeyboardGuard {
        fd: RawFd,
        original_mode: libc::c_int,
        keymap: Option<FreeBsdConsoleKeyMap>,
    }

    impl FreeBsdConsoleKeyboardGuard {
        pub(crate) fn enter(fd: RawFd) -> io::Result<Self> {
            let mut original_mode = 0;
            ioctl_ptr(fd, KDGKBMODE, &mut original_mode)?;
            let keymap = load_keymap(fd).ok();
            ioctl_int(fd, KDSKBMODE, K_CODE)?;
            Ok(Self {
                fd,
                original_mode,
                keymap,
            })
        }

        pub(crate) const fn keymap(&self) -> Option<&FreeBsdConsoleKeyMap> {
            self.keymap.as_ref()
        }
    }

    impl Drop for FreeBsdConsoleKeyboardGuard {
        fn drop(&mut self) {
            // SAFETY: `fd` is the console fd used to enter `K_CODE`; the mode
            // value was captured before switching and restoration is best-effort.
            unsafe {
                libc::ioctl(self.fd, KDSKBMODE, self.original_mode);
            }
        }
    }

    fn load_keymap(fd: RawFd) -> io::Result<FreeBsdConsoleKeyMap> {
        // SAFETY: the FreeBSD `GIO_KEYMAP` ioctl fills this C layout; the
        // zeroed value is only observed after a successful ioctl.
        let mut keymap = unsafe { mem::zeroed::<FreeBsdConsoleKeyMap>() };
        ioctl_ptr(fd, GIO_KEYMAP, &mut keymap)?;
        Ok(keymap)
    }

    fn ioctl_ptr<T>(fd: RawFd, request: libc::c_ulong, value: &mut T) -> io::Result<()> {
        // SAFETY: callers pass the request-specific C layout as writable
        // storage for FreeBSD console ioctls; errors are returned as `io::Error`.
        if unsafe { libc::ioctl(fd, request, value as *mut T) } < 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    fn ioctl_int(fd: RawFd, request: libc::c_ulong, value: libc::c_int) -> io::Result<()> {
        // SAFETY: these FreeBSD console requests take the integer value by
        // value; the fd remains caller-owned and ioctl errors are propagated.
        if unsafe { libc::ioctl(fd, request, value) } < 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }
}

fn state_index(modifiers: Modifiers) -> usize {
    usize::from(modifiers.shift)
        | (usize::from(modifiers.control) << 1)
        | (usize::from(modifiers.alt) << 2)
}

fn fallback_ascii_char(code: u8, modifiers: Modifiers) -> Option<char> {
    let base = match code {
        0x02 => '1',
        0x03 => '2',
        0x04 => '3',
        0x05 => '4',
        0x06 => '5',
        0x07 => '6',
        0x08 => '7',
        0x09 => '8',
        0x0a => '9',
        0x0b => '0',
        0x10 => 'q',
        0x11 => 'w',
        0x12 => 'e',
        0x13 => 'r',
        0x14 => 't',
        0x15 => 'y',
        0x16 => 'u',
        0x17 => 'i',
        0x18 => 'o',
        0x19 => 'p',
        0x1e => 'a',
        0x1f => 's',
        0x20 => 'd',
        0x21 => 'f',
        0x22 => 'g',
        0x23 => 'h',
        0x24 => 'j',
        0x25 => 'k',
        0x26 => 'l',
        0x2c => 'z',
        0x2d => 'x',
        0x2e => 'c',
        0x2f => 'v',
        0x30 => 'b',
        0x31 => 'n',
        0x32 => 'm',
        0x39 => ' ',
        _ => return None,
    };
    Some(if modifiers.shift {
        base.to_ascii_uppercase()
    } else {
        base
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(byte: u8) -> KeyEvent {
        let mut state = FreeBsdConsoleInputState::default();
        let Some(TerminalEvent::Key(event)) = state.decode_byte(byte, None) else {
            panic!("expected key event");
        };
        event
    }

    fn keymap_with_q_alt_layer() -> FreeBsdConsoleKeyMap {
        let mut keymap = unsafe { std::mem::zeroed::<FreeBsdConsoleKeyMap>() };
        keymap.n_keys = NUM_KEYS as libc::c_ushort;
        keymap.key[0x10].map[0] = 'q' as libc::c_uint;
        keymap.key[0x10].map[1] = 'Q' as libc::c_uint;
        keymap.key[0x10].map[4] = '@' as libc::c_uint;
        keymap
    }

    #[test]
    fn decodes_plain_function_keys() {
        assert_eq!(key(0x3f).code, KeyCode::Function(5));
        assert_eq!(key(0x40).code, KeyCode::Function(6));
        assert_eq!(key(0x57).code, KeyCode::Function(11));
        assert_eq!(key(0x58).code, KeyCode::Function(12));
    }

    #[test]
    fn tracks_control_for_function_keys() {
        let mut state = FreeBsdConsoleInputState::default();

        assert!(state.decode_byte(LEFT_CONTROL, None).is_none());
        let Some(TerminalEvent::Key(event)) = state.decode_byte(0x3f, None) else {
            panic!("expected key event");
        };
        assert_eq!(event.code, KeyCode::Function(5));
        assert!(event.modifiers.control);

        assert!(
            state
                .decode_byte(LEFT_CONTROL | SCAN_RELEASE, None)
                .is_none()
        );
        let Some(TerminalEvent::Key(event)) = state.decode_byte(0x40, None) else {
            panic!("expected key event");
        };
        assert_eq!(event.code, KeyCode::Function(6));
        assert!(!event.modifiers.control);
    }

    #[test]
    fn tracks_shift_for_navigation_keys() {
        let mut state = FreeBsdConsoleInputState::default();

        assert!(state.decode_byte(RIGHT_SHIFT, None).is_none());
        let Some(TerminalEvent::Key(event)) = state.decode_byte(0x65, None) else {
            panic!("expected key event");
        };
        assert_eq!(event.code, KeyCode::PageDown);
        assert!(event.modifiers.shift);
    }

    #[test]
    fn tracks_alt_for_letter_hotkeys() {
        let mut state = FreeBsdConsoleInputState::default();

        assert!(state.decode_byte(LEFT_ALT, None).is_none());
        let Some(TerminalEvent::Key(event)) = state.decode_byte(0x10, None) else {
            panic!("expected key event");
        };
        assert_eq!(event.code, KeyCode::Char('q'));
        assert!(event.modifiers.alt);
    }

    #[test]
    fn alt_letter_hotkeys_prefer_base_keymap_over_alt_layer() {
        let keymap = keymap_with_q_alt_layer();
        let mut state = FreeBsdConsoleInputState::default();

        assert!(state.decode_byte(LEFT_ALT, Some(&keymap)).is_none());
        let Some(TerminalEvent::Key(event)) = state.decode_byte(0x10, Some(&keymap)) else {
            panic!("expected key event");
        };
        assert_eq!(event.code, KeyCode::Char('q'));
        assert!(event.modifiers.alt);
    }

    #[test]
    fn reset_clears_sticky_modifier_state() {
        let mut state = FreeBsdConsoleInputState::default();

        assert!(state.decode_byte(LEFT_ALT, None).is_none());
        state.reset();
        let Some(TerminalEvent::Key(event)) = state.decode_byte(0x10, None) else {
            panic!("expected key event");
        };

        assert_eq!(event.code, KeyCode::Char('q'));
        assert_eq!(event.modifiers, Modifiers::default());
    }

    #[test]
    fn keymap_uses_plain_fallbacks_for_control_and_alt_layers() {
        let mut keymap = unsafe { std::mem::zeroed::<FreeBsdConsoleKeyMap>() };
        keymap.n_keys = NUM_KEYS as libc::c_ushort;
        keymap.key[0x21].map[0] = 'f' as libc::c_uint;
        keymap.key[0x21].map[1] = 'F' as libc::c_uint;
        keymap.key[0x21].map[2] = 0x06;
        keymap.key[0x21].map[4] = '@' as libc::c_uint;
        keymap.key[0x21].spcl = 0x80 >> 2;

        assert_eq!(keymap.char_for(0x21, Modifiers::default()), Some('f'));
        assert_eq!(
            keymap.char_for(
                0x21,
                Modifiers {
                    shift: false,
                    control: true,
                    alt: false,
                },
            ),
            Some('f')
        );
        assert_eq!(
            keymap.char_for(
                0x21,
                Modifiers {
                    shift: false,
                    control: false,
                    alt: true,
                },
            ),
            Some('f')
        );
    }

    #[test]
    fn fallback_ascii_covers_number_letters_space_and_shifted_letters() {
        assert_eq!(key(0x02).code, KeyCode::Char('1'));
        assert_eq!(key(0x0b).code, KeyCode::Char('0'));
        assert_eq!(key(0x11).code, KeyCode::Char('w'));
        assert_eq!(key(0x32).code, KeyCode::Char('m'));
        assert_eq!(key(0x39).code, KeyCode::Char(' '));

        let mut state = FreeBsdConsoleInputState::default();
        assert!(state.decode_byte(LEFT_SHIFT, None).is_none());
        let Some(TerminalEvent::Key(event)) = state.decode_byte(0x2e, None) else {
            panic!("expected key event");
        };
        assert_eq!(event.code, KeyCode::Char('C'));
        assert!(event.modifiers.shift);
    }

    #[test]
    fn decodes_escape_navigation_insert_delete_and_remaining_function_keys() {
        for (scan_code, expected) in [
            (0x01, KeyCode::Escape),
            (0x41, KeyCode::Function(7)),
            (0x42, KeyCode::Function(8)),
            (0x43, KeyCode::Function(9)),
            (0x44, KeyCode::Function(10)),
            (0x5e, KeyCode::Home),
            (0x5f, KeyCode::Up),
            (0x60, KeyCode::PageUp),
            (0x61, KeyCode::Left),
            (0x62, KeyCode::Right),
            (0x63, KeyCode::End),
            (0x64, KeyCode::Down),
            (0x66, KeyCode::Insert),
            (0x67, KeyCode::Delete),
        ] {
            assert_eq!(key(scan_code).code, expected);
        }
    }

    #[test]
    fn ignores_non_modifier_release_events() {
        let mut state = FreeBsdConsoleInputState::default();

        assert!(state.decode_byte(0x3f | SCAN_RELEASE, None).is_none());
    }
}
