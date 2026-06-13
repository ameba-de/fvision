#[cfg(target_os = "freebsd")]
mod freebsd_probe {
    use std::io::{self, Write};
    use std::mem;
    use std::os::fd::RawFd;

    const K_CODE: libc::c_int = 2;
    const NUM_KEYS: usize = 256;
    const NUM_STATES: usize = 8;

    const SCAN_RELEASE: u8 = 0x80;

    const LEFT_SHIFT: u8 = 0x2a;
    const RIGHT_SHIFT: u8 = 0x36;
    const LEFT_CONTROL: u8 = 0x1d;
    const RIGHT_CONTROL: u8 = 0x5a;
    const LEFT_ALT: u8 = 0x38;
    const RIGHT_ALT: u8 = 0x5d;

    const ESCAPE_KEY: u8 = 0x01;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct KeyEntry {
        map: [libc::c_uint; NUM_STATES],
        spcl: libc::c_uchar,
        flgs: libc::c_uchar,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct KeyMap {
        n_keys: libc::c_ushort,
        key: [KeyEntry; NUM_KEYS],
    }

    #[derive(Debug, Default, Clone, Copy)]
    struct Modifiers {
        shift: bool,
        control: bool,
        alt: bool,
    }

    struct TermiosGuard {
        fd: RawFd,
        original: libc::termios,
    }

    struct KeyboardModeGuard {
        fd: RawFd,
        original: libc::c_int,
    }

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

    impl KeyMap {
        fn load(fd: RawFd) -> io::Result<Self> {
            let mut keymap = unsafe { mem::zeroed::<Self>() };
            ioctl_ptr(fd, GIO_KEYMAP, &mut keymap)?;
            Ok(keymap)
        }

        fn char_for(self, code: u8, modifiers: Modifiers) -> Option<char> {
            let state = state_index(modifiers);
            let entry = self.key.get(code as usize)?;
            if entry.spcl & (0x80 >> state) != 0 {
                return None;
            }
            let value = entry.map[state];
            char::from_u32(value)
                .filter(|ch| !ch.is_control())
                .or_else(|| fallback_ascii_char(code, modifiers))
        }
    }

    impl TermiosGuard {
        fn enter_raw(fd: RawFd) -> io::Result<Self> {
            let mut original = unsafe { mem::zeroed::<libc::termios>() };
            if unsafe { libc::tcgetattr(fd, &mut original) } < 0 {
                return Err(io::Error::last_os_error());
            }

            let mut raw = original;
            raw.c_iflag &= !(libc::BRKINT | libc::ICRNL | libc::INPCK | libc::ISTRIP | libc::IXON);
            raw.c_oflag &= !libc::OPOST;
            raw.c_cflag |= libc::CS8;
            raw.c_lflag &= !(libc::ECHO | libc::ICANON | libc::IEXTEN | libc::ISIG);
            raw.c_cc[libc::VMIN] = 1;
            raw.c_cc[libc::VTIME] = 0;

            if unsafe { libc::tcsetattr(fd, libc::TCSAFLUSH, &raw) } < 0 {
                return Err(io::Error::last_os_error());
            }

            Ok(Self { fd, original })
        }
    }

    impl Drop for TermiosGuard {
        fn drop(&mut self) {
            unsafe {
                libc::tcsetattr(self.fd, libc::TCSAFLUSH, &self.original);
            }
        }
    }

    impl KeyboardModeGuard {
        fn enter_code_mode(fd: RawFd) -> io::Result<Self> {
            let mut original = 0;
            ioctl_ptr(fd, KDGKBMODE, &mut original)?;
            ioctl_int(fd, KDSKBMODE, K_CODE)?;
            Ok(Self { fd, original })
        }
    }

    impl Drop for KeyboardModeGuard {
        fn drop(&mut self) {
            unsafe {
                libc::ioctl(self.fd, KDSKBMODE, self.original);
            }
        }
    }

    fn ioctl_ptr<T>(fd: RawFd, request: libc::c_ulong, value: &mut T) -> io::Result<()> {
        if unsafe { libc::ioctl(fd, request, value as *mut T) } < 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    fn ioctl_int(fd: RawFd, request: libc::c_ulong, value: libc::c_int) -> io::Result<()> {
        if unsafe { libc::ioctl(fd, request, value) } < 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    fn state_index(modifiers: Modifiers) -> usize {
        usize::from(modifiers.shift)
            | (usize::from(modifiers.control) << 1)
            | (usize::from(modifiers.alt) << 2)
    }

    fn update_modifier(code: u8, release: bool, modifiers: &mut Modifiers) -> bool {
        let pressed = !release;
        match code {
            LEFT_SHIFT | RIGHT_SHIFT => modifiers.shift = pressed,
            LEFT_CONTROL | RIGHT_CONTROL => modifiers.control = pressed,
            LEFT_ALT | RIGHT_ALT => modifiers.alt = pressed,
            _ => return false,
        }
        true
    }

    fn key_name(code: u8) -> Option<&'static str> {
        match code {
            ESCAPE_KEY => Some("Esc"),
            0x0e => Some("Backspace"),
            0x0f => Some("Tab"),
            0x1c => Some("Enter"),
            LEFT_CONTROL => Some("LeftCtrl"),
            LEFT_SHIFT => Some("LeftShift"),
            LEFT_ALT => Some("LeftAlt"),
            RIGHT_SHIFT => Some("RightShift"),
            RIGHT_CONTROL => Some("RightCtrl"),
            RIGHT_ALT => Some("RightAlt"),
            0x3b => Some("F1"),
            0x3c => Some("F2"),
            0x3d => Some("F3"),
            0x3e => Some("F4"),
            0x3f => Some("F5"),
            0x40 => Some("F6"),
            0x41 => Some("F7"),
            0x42 => Some("F8"),
            0x43 => Some("F9"),
            0x44 => Some("F10"),
            0x57 => Some("F11"),
            0x58 => Some("F12"),
            0x5e => Some("Home"),
            0x5f => Some("Up"),
            0x60 => Some("PageUp"),
            0x61 => Some("Left"),
            0x62 => Some("Right"),
            0x63 => Some("End"),
            0x64 => Some("Down"),
            0x65 => Some("PageDown"),
            0x66 => Some("Insert"),
            0x67 => Some("Delete"),
            _ => None,
        }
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

    fn read_byte(fd: RawFd) -> io::Result<u8> {
        let mut byte = 0;
        loop {
            let read = unsafe { libc::read(fd, &mut byte as *mut u8 as *mut libc::c_void, 1) };
            if read == 1 {
                return Ok(byte);
            }
            if read < 0 {
                let error = io::Error::last_os_error();
                if error.kind() == io::ErrorKind::Interrupted {
                    continue;
                }
                return Err(error);
            }
        }
    }

    pub fn main() -> io::Result<()> {
        let fd = libc::STDIN_FILENO;
        if unsafe { libc::isatty(fd) } == 0 {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "stdin is not a terminal",
            ));
        }

        let keymap = KeyMap::load(fd).ok();

        println!("FreeBSD console K_CODE probe");
        println!("Press Esc twice to exit. Suggested keys:");
        println!("  F5, F6, Shift+F6, Ctrl+F1..Ctrl+F12, Ctrl+F5");
        println!("  Ctrl+PgUp, Ctrl+PgDn, Alt+q, Alt+m");
        println!();
        io::stdout().flush()?;

        let _termios = TermiosGuard::enter_raw(fd)?;
        let _keyboard = KeyboardModeGuard::enter_code_mode(fd)?;

        let mut modifiers = Modifiers::default();
        let mut consecutive_escape_presses = 0;
        let mut stdout = io::stdout();

        loop {
            let byte = read_byte(fd)?;
            let release = byte & SCAN_RELEASE != 0;
            let code = byte & !SCAN_RELEASE;
            let was_modifier = update_modifier(code, release, &mut modifiers);
            let name = key_name(code).unwrap_or("Unknown");
            let ch = keymap.and_then(|keymap| keymap.char_for(code, modifiers));

            if code == ESCAPE_KEY && !release {
                consecutive_escape_presses += 1;
            } else if !release {
                consecutive_escape_presses = 0;
            }

            writeln!(
                stdout,
                "\rbyte=0x{byte:02x} code=0x{code:02x} {:7} key={name:<10} modifier={was_modifier:<5} mods=shift:{} ctrl:{} alt:{} state={} char={:?}",
                if release { "release" } else { "press" },
                modifiers.shift,
                modifiers.control,
                modifiers.alt,
                state_index(modifiers),
                ch
            )?;
            stdout.flush()?;

            if consecutive_escape_presses >= 2 {
                break;
            }
        }

        writeln!(stdout, "\rrestored console state")?;
        Ok(())
    }
}

#[cfg(target_os = "freebsd")]
fn main() -> std::io::Result<()> {
    freebsd_probe::main()
}

#[cfg(not(target_os = "freebsd"))]
fn main() {
    eprintln!("freebsd_console_probe only runs on FreeBSD.");
}
