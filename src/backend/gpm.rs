use std::io::{self, Read, Write};
use std::os::fd::{AsRawFd, RawFd};
use std::os::unix::net::UnixStream;

use crate::core::{Modifiers, MouseButton, MouseEvent, Point};

use super::TerminalEvent;

const GPM_CONTROL_SOCKET: &str = "/dev/gpmctl";
const GPM_MAGIC: u32 = 0x4770_6d4c;

const GPM_MOVE: u16 = 1;
const GPM_DRAG: u16 = 2;
const GPM_DOWN: u16 = 4;
const GPM_UP: u16 = 8;

const GPM_B_RIGHT: u8 = 1;
const GPM_B_MIDDLE: u8 = 2;
const GPM_B_LEFT: u8 = 4;

const GPM_CONNECT_LEN: usize = 16;
const GPM_EVENT_LEN: usize = 28;

#[derive(Debug)]
pub(super) struct GpmMouseSession {
    stream: UnixStream,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct GpmConnect {
    event_mask: u16,
    default_mask: u16,
    min_mod: u16,
    max_mod: u16,
    pid: i32,
    vc: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
struct GpmEvent {
    buttons: u8,
    modifiers: u8,
    vc: u16,
    dx: i16,
    dy: i16,
    x: i16,
    y: i16,
    event_type: i32,
    clicks: i32,
    margin: i32,
    wdx: i16,
    wdy: i16,
}

impl GpmMouseSession {
    pub(super) fn open() -> io::Result<Option<Self>> {
        let Some(vc) = current_virtual_console() else {
            return Ok(None);
        };

        let mut stream = match UnixStream::connect(GPM_CONTROL_SOCKET) {
            Ok(stream) => stream,
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::NotFound
                        | io::ErrorKind::NotConnected
                        | io::ErrorKind::ConnectionRefused
                        | io::ErrorKind::PermissionDenied
                ) =>
            {
                return Ok(None);
            }
            Err(error) => return Err(error),
        };

        let connect = GpmConnect {
            event_mask: GPM_MOVE | GPM_DRAG | GPM_DOWN | GPM_UP,
            default_mask: 0,
            min_mod: 0,
            max_mod: 0,
            pid: std::process::id().try_into().unwrap_or(i32::MAX),
            vc,
        };
        stream.write_all(&connect.to_ne_bytes())?;
        stream.flush()?;
        Ok(Some(Self { stream }))
    }

    pub(super) fn fd(&self) -> RawFd {
        self.stream.as_raw_fd()
    }

    pub(super) fn read_event(&mut self) -> io::Result<Option<TerminalEvent>> {
        let event = GpmEvent::read_from(&mut self.stream)?;
        Ok(event.into_terminal_event())
    }
}

impl GpmConnect {
    fn to_ne_bytes(self) -> [u8; GPM_CONNECT_LEN] {
        let mut bytes = [0_u8; GPM_CONNECT_LEN];
        bytes[0..2].copy_from_slice(&self.event_mask.to_ne_bytes());
        bytes[2..4].copy_from_slice(&self.default_mask.to_ne_bytes());
        bytes[4..6].copy_from_slice(&self.min_mod.to_ne_bytes());
        bytes[6..8].copy_from_slice(&self.max_mod.to_ne_bytes());
        bytes[8..12].copy_from_slice(&self.pid.to_ne_bytes());
        bytes[12..16].copy_from_slice(&self.vc.to_ne_bytes());
        bytes
    }
}

impl GpmEvent {
    fn read_from(reader: &mut impl Read) -> io::Result<Self> {
        let mut prefix = [0_u8; 4];
        reader.read_exact(&mut prefix)?;

        let mut bytes = [0_u8; GPM_EVENT_LEN];
        if u32::from_ne_bytes(prefix) == GPM_MAGIC {
            reader.read_exact(&mut bytes)?;
        } else {
            bytes[..prefix.len()].copy_from_slice(&prefix);
            reader.read_exact(&mut bytes[prefix.len()..])?;
        }

        Ok(Self {
            buttons: bytes[0],
            modifiers: bytes[1],
            vc: gpm_u16(&bytes, 2),
            dx: gpm_i16(&bytes, 4),
            dy: gpm_i16(&bytes, 6),
            x: gpm_i16(&bytes, 8),
            y: gpm_i16(&bytes, 10),
            event_type: gpm_i32(&bytes, 12),
            clicks: gpm_i32(&bytes, 16),
            margin: gpm_i32(&bytes, 20),
            wdx: gpm_i16(&bytes, 24),
            wdy: gpm_i16(&bytes, 26),
        })
    }

    fn into_terminal_event(self) -> Option<TerminalEvent> {
        let position = gpm_position(self.x, self.y);
        if self.wdy > 0 {
            return Some(TerminalEvent::Mouse(MouseEvent::ScrollUp { position }));
        }
        if self.wdy < 0 {
            return Some(TerminalEvent::Mouse(MouseEvent::ScrollDown { position }));
        }

        let bare_type = (self.event_type as u16) & 0x0f;
        match bare_type {
            GPM_MOVE => Some(TerminalEvent::Mouse(MouseEvent::Move { position })),
            GPM_DRAG => Some(TerminalEvent::Mouse(MouseEvent::Drag {
                button: gpm_button(self.buttons),
                position,
                modifiers: gpm_modifiers(self.modifiers),
            })),
            GPM_DOWN => Some(TerminalEvent::Mouse(MouseEvent::Down {
                button: gpm_button(self.buttons),
                position,
            })),
            GPM_UP => Some(TerminalEvent::Mouse(MouseEvent::Up {
                button: gpm_button(self.buttons),
                position,
            })),
            _ => None,
        }
    }
}

fn gpm_u16(bytes: &[u8; GPM_EVENT_LEN], offset: usize) -> u16 {
    u16::from_ne_bytes([bytes[offset], bytes[offset + 1]])
}

fn gpm_i16(bytes: &[u8; GPM_EVENT_LEN], offset: usize) -> i16 {
    i16::from_ne_bytes([bytes[offset], bytes[offset + 1]])
}

fn gpm_i32(bytes: &[u8; GPM_EVENT_LEN], offset: usize) -> i32 {
    i32::from_ne_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ])
}

fn current_virtual_console() -> Option<i32> {
    [libc::STDIN_FILENO, libc::STDOUT_FILENO, libc::STDERR_FILENO]
        .into_iter()
        .filter_map(tty_name)
        .find_map(|path| parse_linux_virtual_console(&path))
}

fn tty_name(fd: RawFd) -> Option<String> {
    let mut buffer = vec![0 as libc::c_char; 256];
    // SAFETY: `buffer` is writable C-char storage and `ttyname_r` writes a
    // null-terminated path on success or returns an error we map to `None`.
    if unsafe { libc::ttyname_r(fd, buffer.as_mut_ptr(), buffer.len()) } != 0 {
        return None;
    }
    // SAFETY: successful `ttyname_r` guarantees `buffer` contains a
    // null-terminated C string for the lifetime of this conversion.
    let cstr = unsafe { std::ffi::CStr::from_ptr(buffer.as_ptr()) };
    cstr.to_str().ok().map(str::to_owned)
}

fn parse_linux_virtual_console(path: &str) -> Option<i32> {
    path.strip_prefix("/dev/tty")
        .or_else(|| path.strip_prefix("/dev/vc/"))
        .and_then(|suffix| {
            (!suffix.is_empty() && suffix.chars().all(|ch| ch.is_ascii_digit())).then_some(suffix)
        })
        .and_then(|suffix| suffix.parse().ok())
}

fn gpm_position(x: i16, y: i16) -> Point {
    Point::new(
        i32::from(x.saturating_sub(1).max(0)),
        i32::from(y.saturating_sub(1).max(0)),
    )
}

fn gpm_button(buttons: u8) -> MouseButton {
    if buttons & GPM_B_LEFT != 0 {
        MouseButton::Left
    } else if buttons & GPM_B_MIDDLE != 0 {
        MouseButton::Middle
    } else if buttons & GPM_B_RIGHT != 0 {
        MouseButton::Right
    } else {
        MouseButton::Other(0)
    }
}

fn gpm_modifiers(modifiers: u8) -> Modifiers {
    Modifiers {
        shift: modifiers & (1 << 0) != 0,
        control: modifiers & (1 << 2) != 0,
        alt: modifiers & (1 << 3) != 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn parses_linux_virtual_console_paths() {
        assert_eq!(parse_linux_virtual_console("/dev/tty1"), Some(1));
        assert_eq!(parse_linux_virtual_console("/dev/vc/12"), Some(12));
        assert_eq!(parse_linux_virtual_console("/dev/tty001"), Some(1));
        assert_eq!(parse_linux_virtual_console("/dev/tty"), None);
        assert_eq!(parse_linux_virtual_console("/dev/ttyp0"), None);
        assert_eq!(parse_linux_virtual_console("/dev/pts/1"), None);
    }

    #[test]
    fn gpm_connect_serializes_native_layout_fields() {
        let connect = GpmConnect {
            event_mask: GPM_MOVE | GPM_DRAG | GPM_DOWN | GPM_UP,
            default_mask: 0x1234,
            min_mod: 0x5678,
            max_mod: 0x9abc,
            pid: 0x0102_0304,
            vc: 42,
        };
        let bytes = connect.to_ne_bytes();

        assert_eq!(
            u16::from_ne_bytes(bytes[0..2].try_into().unwrap()),
            GPM_MOVE | GPM_DRAG | GPM_DOWN | GPM_UP
        );
        assert_eq!(u16::from_ne_bytes(bytes[2..4].try_into().unwrap()), 0x1234);
        assert_eq!(u16::from_ne_bytes(bytes[4..6].try_into().unwrap()), 0x5678);
        assert_eq!(u16::from_ne_bytes(bytes[6..8].try_into().unwrap()), 0x9abc);
        assert_eq!(
            i32::from_ne_bytes(bytes[8..12].try_into().unwrap()),
            0x0102_0304
        );
        assert_eq!(i32::from_ne_bytes(bytes[12..16].try_into().unwrap()), 42);
    }

    #[test]
    fn gpm_events_are_normalized_to_runtime_mouse_events() {
        let event = GpmEvent {
            buttons: GPM_B_LEFT,
            modifiers: 0,
            vc: 1,
            dx: 0,
            dy: 0,
            x: 10,
            y: 5,
            event_type: i32::from(GPM_DOWN),
            clicks: 1,
            margin: 0,
            wdx: 0,
            wdy: 0,
        };

        assert_eq!(
            event.into_terminal_event(),
            Some(TerminalEvent::Mouse(MouseEvent::Down {
                button: MouseButton::Left,
                position: Point::new(9, 4),
            }))
        );
    }

    #[test]
    fn gpm_normalizes_move_drag_up_buttons_modifiers_and_unknown_events() {
        assert_eq!(gpm_position(0, -12), Point::new(0, 0));
        assert_eq!(gpm_position(2, 3), Point::new(1, 2));
        assert_eq!(gpm_button(GPM_B_LEFT | GPM_B_RIGHT), MouseButton::Left);
        assert_eq!(gpm_button(GPM_B_MIDDLE), MouseButton::Middle);
        assert_eq!(gpm_button(GPM_B_RIGHT), MouseButton::Right);
        assert_eq!(gpm_button(0), MouseButton::Other(0));
        assert_eq!(
            gpm_modifiers((1 << 0) | (1 << 2) | (1 << 3)),
            Modifiers {
                shift: true,
                control: true,
                alt: true,
            }
        );

        let move_event = GpmEvent {
            buttons: 0,
            modifiers: 0,
            vc: 1,
            dx: 0,
            dy: 0,
            x: 2,
            y: 3,
            event_type: i32::from(GPM_MOVE),
            clicks: 0,
            margin: 0,
            wdx: 0,
            wdy: 0,
        };
        assert_eq!(
            move_event.into_terminal_event(),
            Some(TerminalEvent::Mouse(MouseEvent::Move {
                position: Point::new(1, 2),
            }))
        );

        let drag_event = GpmEvent {
            buttons: GPM_B_MIDDLE,
            modifiers: (1 << 0) | (1 << 3),
            event_type: i32::from(GPM_DRAG),
            ..move_event
        };
        assert_eq!(
            drag_event.into_terminal_event(),
            Some(TerminalEvent::Mouse(MouseEvent::Drag {
                button: MouseButton::Middle,
                position: Point::new(1, 2),
                modifiers: Modifiers {
                    shift: true,
                    control: false,
                    alt: true,
                },
            }))
        );

        let up_event = GpmEvent {
            buttons: GPM_B_RIGHT,
            event_type: i32::from(GPM_UP),
            ..move_event
        };
        assert_eq!(
            up_event.into_terminal_event(),
            Some(TerminalEvent::Mouse(MouseEvent::Up {
                button: MouseButton::Right,
                position: Point::new(1, 2),
            }))
        );

        let unknown_event = GpmEvent {
            event_type: 0,
            ..move_event
        };
        assert_eq!(unknown_event.into_terminal_event(), None);
    }

    #[test]
    fn gpm_wheel_events_win_over_motion_type() {
        let event = GpmEvent {
            buttons: 0,
            modifiers: 0,
            vc: 1,
            dx: 0,
            dy: 0,
            x: 1,
            y: 1,
            event_type: i32::from(GPM_MOVE),
            clicks: 0,
            margin: 0,
            wdx: 0,
            wdy: -1,
        };

        assert_eq!(
            event.into_terminal_event(),
            Some(TerminalEvent::Mouse(MouseEvent::ScrollDown {
                position: Point::new(0, 0),
            }))
        );

        let event = GpmEvent { wdy: 1, ..event };
        assert_eq!(
            event.into_terminal_event(),
            Some(TerminalEvent::Mouse(MouseEvent::ScrollUp {
                position: Point::new(0, 0),
            }))
        );
    }

    #[test]
    fn gpm_event_reader_accepts_plain_event_bytes() {
        let mut bytes = event_bytes(GPM_B_LEFT, GPM_DOWN, 12, 7, 0);
        let event = GpmEvent::read_from(&mut Cursor::new(&mut bytes)).unwrap();

        assert_eq!(event.buttons, GPM_B_LEFT);
        assert_eq!(event.event_type, i32::from(GPM_DOWN));
        assert_eq!(event.x, 12);
        assert_eq!(event.y, 7);
    }

    #[test]
    fn gpm_event_reader_accepts_magic_prefixed_event_bytes() {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&GPM_MAGIC.to_ne_bytes());
        bytes.extend_from_slice(&event_bytes(GPM_B_RIGHT, GPM_UP, 3, 4, 0));
        let event = GpmEvent::read_from(&mut Cursor::new(bytes)).unwrap();

        assert_eq!(event.buttons, GPM_B_RIGHT);
        assert_eq!(event.event_type, i32::from(GPM_UP));
        assert_eq!(event.x, 3);
        assert_eq!(event.y, 4);
    }

    #[test]
    fn gpm_event_reader_reports_truncated_records() {
        let mut bytes = event_bytes(GPM_B_LEFT, GPM_DOWN, 12, 7, 0).to_vec();
        bytes.truncate(GPM_EVENT_LEN - 1);

        assert!(GpmEvent::read_from(&mut Cursor::new(bytes)).is_err());

        let mut magic_only = Vec::new();
        magic_only.extend_from_slice(&GPM_MAGIC.to_ne_bytes());
        assert!(GpmEvent::read_from(&mut Cursor::new(magic_only)).is_err());
    }

    fn event_bytes(buttons: u8, event_type: u16, x: i16, y: i16, wdy: i16) -> [u8; GPM_EVENT_LEN] {
        let mut bytes = [0_u8; GPM_EVENT_LEN];
        bytes[0] = buttons;
        bytes[2..4].copy_from_slice(&1_u16.to_ne_bytes());
        bytes[8..10].copy_from_slice(&x.to_ne_bytes());
        bytes[10..12].copy_from_slice(&y.to_ne_bytes());
        bytes[12..16].copy_from_slice(&i32::from(event_type).to_ne_bytes());
        bytes[26..28].copy_from_slice(&wdy.to_ne_bytes());
        bytes
    }
}
