use std::collections::VecDeque;
#[cfg(target_os = "freebsd")]
use std::fs::{File, OpenOptions};
#[cfg(target_os = "freebsd")]
use std::io;
#[cfg(target_os = "freebsd")]
use std::io::Read;
#[cfg(target_os = "freebsd")]
use std::os::fd::{AsRawFd, RawFd};
#[cfg(target_os = "freebsd")]
use std::os::unix::fs::OpenOptionsExt;

use crate::core::{Modifiers, MouseButton, MouseEvent, Point, Size};

use super::TerminalEvent;

#[cfg(target_os = "freebsd")]
const SYSMOUSE_DEVICE: &str = "/dev/sysmouse";
const SYSMOUSE_PACKET_SIZE: usize = 8;
const SYSMOUSE_SYNC_MASK: u8 = 0xf8;
const SYSMOUSE_SYNC: u8 = 0x80;

const SYSMOUSE_LEFT_UP: u8 = 0x04;
const SYSMOUSE_MIDDLE_UP: u8 = 0x02;
const SYSMOUSE_RIGHT_UP: u8 = 0x01;

const LEFT_BUTTON: u16 = 1 << 0;
const MIDDLE_BUTTON: u16 = 1 << 1;
const RIGHT_BUTTON: u16 = 1 << 2;

#[cfg(target_os = "freebsd")]
#[derive(Debug)]
pub(super) struct FreeBsdSysMouseSession {
    file: File,
    original_level: libc::c_int,
    decoder: SysMouseDecoder,
}

#[derive(Debug)]
struct SysMouseDecoder {
    bytes: VecDeque<u8>,
    pending: VecDeque<TerminalEvent>,
    position: Point,
    size: Option<Size>,
    buttons: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SysMousePacket {
    dx: i32,
    dy: i32,
    dz: i32,
    buttons: u16,
}

#[cfg(target_os = "freebsd")]
impl FreeBsdSysMouseSession {
    pub(super) fn open(initial_size: Option<Size>) -> io::Result<Option<Self>> {
        let file = match OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NONBLOCK | libc::O_CLOEXEC)
            .open(SYSMOUSE_DEVICE)
        {
            Ok(file) => file,
            Err(error) if is_optional_sysmouse_error(&error) => return Ok(None),
            Err(error) => return Err(error),
        };

        let fd = file.as_raw_fd();
        let mut original_level = 0;
        if let Err(error) = ioctl_ptr(fd, MOUSE_GETLEVEL, &mut original_level) {
            if is_optional_sysmouse_error(&error) {
                return Ok(None);
            }
            return Err(error);
        }
        if let Err(error) = ioctl_int(fd, MOUSE_SETLEVEL, 1) {
            if is_optional_sysmouse_error(&error) {
                return Ok(None);
            }
            return Err(error);
        }

        Ok(Some(Self {
            file,
            original_level,
            decoder: SysMouseDecoder::new(initial_size),
        }))
    }

    pub(super) fn fd(&self) -> RawFd {
        self.file.as_raw_fd()
    }

    pub(super) fn has_pending_event(&self) -> bool {
        self.decoder.has_pending()
    }

    pub(super) fn read_event(&mut self, size: Option<Size>) -> io::Result<Option<TerminalEvent>> {
        self.decoder.set_size(size);
        if let Some(event) = self.decoder.next_pending() {
            return Ok(Some(event));
        }

        let mut buffer = [0_u8; 64];
        loop {
            match self.file.read(&mut buffer) {
                Ok(0) => return Ok(None),
                Ok(count) => {
                    self.decoder.push_bytes(&buffer[..count]);
                    if let Some(event) = self.decoder.next_pending() {
                        return Ok(Some(event));
                    }
                    if count < buffer.len() {
                        return Ok(None);
                    }
                }
                Err(error)
                    if error.kind() == io::ErrorKind::Interrupted
                        || matches!(error.raw_os_error(), Some(code) if code == libc::EAGAIN || code == libc::EWOULDBLOCK) =>
                {
                    return Ok(None);
                }
                Err(error) => return Err(error),
            }
        }
    }
}

#[cfg(target_os = "freebsd")]
impl Drop for FreeBsdSysMouseSession {
    fn drop(&mut self) {
        let _ = ioctl_int(self.file.as_raw_fd(), MOUSE_SETLEVEL, self.original_level);
    }
}

impl SysMouseDecoder {
    fn new(size: Option<Size>) -> Self {
        Self {
            bytes: VecDeque::new(),
            pending: VecDeque::new(),
            position: initial_position(size),
            size,
            buttons: 0,
        }
    }

    fn set_size(&mut self, size: Option<Size>) {
        self.size = size;
        self.position = clamp_position(self.position, size);
    }

    fn next_pending(&mut self) -> Option<TerminalEvent> {
        self.pending.pop_front()
    }

    fn has_pending(&self) -> bool {
        !self.pending.is_empty()
    }

    fn push_bytes(&mut self, bytes: &[u8]) {
        self.bytes.extend(bytes);
        while let Some(packet) = self.next_packet() {
            self.queue_packet(packet);
        }
    }

    fn next_packet(&mut self) -> Option<SysMousePacket> {
        loop {
            let byte = *self.bytes.front()?;
            if byte & SYSMOUSE_SYNC_MASK == SYSMOUSE_SYNC {
                break;
            }
            self.bytes.pop_front();
        }

        if self.bytes.len() < SYSMOUSE_PACKET_SIZE {
            return None;
        }

        let mut bytes = [0_u8; SYSMOUSE_PACKET_SIZE];
        for byte in &mut bytes {
            *byte = self.bytes.pop_front()?;
        }
        Some(SysMousePacket::from_bytes(bytes))
    }

    fn queue_packet(&mut self, packet: SysMousePacket) {
        self.position = clamp_position(self.position.offset(packet.dx, packet.dy), self.size);

        if packet.dz > 0 {
            self.pending
                .push_back(TerminalEvent::Mouse(MouseEvent::ScrollUp {
                    position: self.position,
                }));
        } else if packet.dz < 0 {
            self.pending
                .push_back(TerminalEvent::Mouse(MouseEvent::ScrollDown {
                    position: self.position,
                }));
        }

        let previous = self.buttons;
        self.buttons = packet.buttons;
        let pressed = packet.buttons & !previous;
        let released = previous & !packet.buttons;

        for (mask, button) in mouse_buttons() {
            if pressed & mask != 0 {
                self.pending
                    .push_back(TerminalEvent::Mouse(MouseEvent::Down {
                        button,
                        position: self.position,
                    }));
            }
        }
        for (mask, button) in mouse_buttons() {
            if released & mask != 0 {
                self.pending.push_back(TerminalEvent::Mouse(MouseEvent::Up {
                    button,
                    position: self.position,
                }));
            }
        }

        if packet.dx != 0 || packet.dy != 0 {
            if let Some(button) = primary_button(packet.buttons) {
                self.pending
                    .push_back(TerminalEvent::Mouse(MouseEvent::Drag {
                        button,
                        position: self.position,
                        modifiers: Modifiers::default(),
                    }));
            } else {
                self.pending
                    .push_back(TerminalEvent::Mouse(MouseEvent::Move {
                        position: self.position,
                    }));
            }
        }
    }
}

impl SysMousePacket {
    fn from_bytes(bytes: [u8; SYSMOUSE_PACKET_SIZE]) -> Self {
        Self {
            dx: signed_byte(bytes[1]) + signed_byte(bytes[3]),
            dy: -(signed_byte(bytes[2]) + signed_byte(bytes[4])),
            dz: signed_seven_bit(bytes[5]) + signed_seven_bit(bytes[6]),
            buttons: packet_buttons(bytes),
        }
    }
}

fn packet_buttons(bytes: [u8; SYSMOUSE_PACKET_SIZE]) -> u16 {
    let mut buttons = 0;
    if bytes[0] & SYSMOUSE_LEFT_UP == 0 {
        buttons |= LEFT_BUTTON;
    }
    if bytes[0] & SYSMOUSE_MIDDLE_UP == 0 {
        buttons |= MIDDLE_BUTTON;
    }
    if bytes[0] & SYSMOUSE_RIGHT_UP == 0 {
        buttons |= RIGHT_BUTTON;
    }

    for index in 0..7 {
        if bytes[7] & (1 << index) == 0 {
            buttons |= 1 << (index + 3);
        }
    }

    buttons
}

fn signed_byte(byte: u8) -> i32 {
    i32::from(i8::from_ne_bytes([byte]))
}

fn signed_seven_bit(byte: u8) -> i32 {
    let value = byte & 0x7f;
    if value & 0x40 != 0 {
        i32::from(value) - 0x80
    } else {
        i32::from(value)
    }
}

fn initial_position(size: Option<Size>) -> Point {
    size.filter(|size| !size.is_empty())
        .map_or(Point::default(), |size| {
            Point::new(i32::from(size.width / 2), i32::from(size.height / 2))
        })
}

fn clamp_position(position: Point, size: Option<Size>) -> Point {
    let Some(size) = size.filter(|size| !size.is_empty()) else {
        return Point::new(position.x.max(0), position.y.max(0));
    };
    Point::new(
        position.x.clamp(0, i32::from(size.width.saturating_sub(1))),
        position
            .y
            .clamp(0, i32::from(size.height.saturating_sub(1))),
    )
}

fn mouse_buttons() -> [(u16, MouseButton); 10] {
    [
        (LEFT_BUTTON, MouseButton::Left),
        (MIDDLE_BUTTON, MouseButton::Middle),
        (RIGHT_BUTTON, MouseButton::Right),
        (1 << 3, MouseButton::Other(4)),
        (1 << 4, MouseButton::Other(5)),
        (1 << 5, MouseButton::Other(6)),
        (1 << 6, MouseButton::Other(7)),
        (1 << 7, MouseButton::Other(8)),
        (1 << 8, MouseButton::Other(9)),
        (1 << 9, MouseButton::Other(10)),
    ]
}

fn primary_button(buttons: u16) -> Option<MouseButton> {
    mouse_buttons()
        .into_iter()
        .find_map(|(mask, button)| (buttons & mask != 0).then_some(button))
}

#[cfg(target_os = "freebsd")]
fn is_optional_sysmouse_error(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::NotFound
            | io::ErrorKind::NotConnected
            | io::ErrorKind::ConnectionRefused
            | io::ErrorKind::PermissionDenied
            | io::ErrorKind::Unsupported
    ) || matches!(
        error.raw_os_error(),
        Some(code) if code == libc::ENXIO || code == libc::ENODEV || code == libc::EINVAL
    )
}

#[cfg(target_os = "freebsd")]
const fn ioc(inout: libc::c_ulong, group: u8, num: u8, len: usize) -> libc::c_ulong {
    const IOCPARM_SHIFT: libc::c_ulong = 13;
    const IOCPARM_MASK: libc::c_ulong = (1 << IOCPARM_SHIFT) - 1;
    inout
        | (((len as libc::c_ulong) & IOCPARM_MASK) << 16)
        | ((group as libc::c_ulong) << 8)
        | (num as libc::c_ulong)
}

#[cfg(target_os = "freebsd")]
const fn ior_int(group: u8, num: u8) -> libc::c_ulong {
    const IOC_OUT: libc::c_ulong = 0x4000_0000;
    ioc(IOC_OUT, group, num, std::mem::size_of::<libc::c_int>())
}

#[cfg(target_os = "freebsd")]
const fn iow_int(group: u8, num: u8) -> libc::c_ulong {
    const IOC_IN: libc::c_ulong = 0x8000_0000;
    ioc(IOC_IN, group, num, std::mem::size_of::<libc::c_int>())
}

#[cfg(target_os = "freebsd")]
const MOUSE_GETLEVEL: libc::c_ulong = ior_int(b'M', 4);
#[cfg(target_os = "freebsd")]
const MOUSE_SETLEVEL: libc::c_ulong = iow_int(b'M', 5);

#[cfg(target_os = "freebsd")]
fn ioctl_ptr<T>(fd: RawFd, request: libc::c_ulong, value: &mut T) -> io::Result<()> {
    // SAFETY: callers pass the request-specific C layout as writable storage
    // for FreeBSD sysmouse ioctls; errors are returned as `io::Error`.
    if unsafe { libc::ioctl(fd, request, value as *mut T) } < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(target_os = "freebsd")]
fn ioctl_int(fd: RawFd, request: libc::c_ulong, value: libc::c_int) -> io::Result<()> {
    // SAFETY: `MOUSE_SETLEVEL` expects a pointer to an integer value; the value
    // lives for the duration of the call and the fd remains caller-owned.
    if unsafe { libc::ioctl(fd, request, &value) } < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const RELEASED: u8 = SYSMOUSE_SYNC | SYSMOUSE_LEFT_UP | SYSMOUSE_MIDDLE_UP | SYSMOUSE_RIGHT_UP;

    #[test]
    fn decodes_split_motion_and_inverted_y() {
        let packet = SysMousePacket::from_bytes([RELEASED, 5, 0xfe, 4, 0xff, 0, 0, 0x7f]);

        assert_eq!(packet.dx, 9);
        assert_eq!(packet.dy, 3);
        assert_eq!(packet.dz, 0);
        assert_eq!(packet.buttons, 0);
    }

    #[test]
    fn decodes_signed_seven_bit_wheel_motion() {
        assert_eq!(
            SysMousePacket::from_bytes([RELEASED, 0, 0, 0, 0, 0x01, 0x02, 0x7f]).dz,
            3
        );
        assert_eq!(
            SysMousePacket::from_bytes([RELEASED, 0, 0, 0, 0, 0x7f, 0x7e, 0x7f]).dz,
            -3
        );
    }

    #[test]
    fn decodes_standard_and_extended_buttons() {
        let packet = SysMousePacket::from_bytes([SYSMOUSE_SYNC, 0, 0, 0, 0, 0, 0, 0x7e]);

        assert_eq!(
            packet.buttons,
            LEFT_BUTTON | MIDDLE_BUTTON | RIGHT_BUTTON | (1 << 3)
        );
    }

    #[test]
    fn queues_button_transitions_and_drag_motion() {
        let mut decoder = SysMouseDecoder::new(Some(Size::new(80, 25)));
        decoder.push_bytes(&[
            SYSMOUSE_SYNC | SYSMOUSE_MIDDLE_UP | SYSMOUSE_RIGHT_UP,
            2,
            0,
            0,
            0,
            0,
            0,
            0x7f,
        ]);

        assert_eq!(
            decoder.next_pending(),
            Some(TerminalEvent::Mouse(MouseEvent::Down {
                button: MouseButton::Left,
                position: Point::new(42, 12),
            }))
        );
        assert_eq!(
            decoder.next_pending(),
            Some(TerminalEvent::Mouse(MouseEvent::Drag {
                button: MouseButton::Left,
                position: Point::new(42, 12),
                modifiers: Modifiers::default(),
            }))
        );
        assert_eq!(decoder.next_pending(), None);
    }

    #[test]
    fn queues_scroll_events_before_motion() {
        let mut decoder = SysMouseDecoder::new(Some(Size::new(80, 25)));
        decoder.push_bytes(&[RELEASED, 1, 0, 0, 0, 1, 0, 0x7f]);

        assert_eq!(
            decoder.next_pending(),
            Some(TerminalEvent::Mouse(MouseEvent::ScrollUp {
                position: Point::new(41, 12),
            }))
        );
        assert_eq!(
            decoder.next_pending(),
            Some(TerminalEvent::Mouse(MouseEvent::Move {
                position: Point::new(41, 12),
            }))
        );
    }

    #[test]
    fn resynchronizes_after_garbage_bytes() {
        let mut decoder = SysMouseDecoder::new(Some(Size::new(10, 5)));
        decoder.push_bytes(&[0, 1, 2, RELEASED, 1, 0, 0, 0, 0, 0, 0x7f]);

        assert_eq!(
            decoder.next_pending(),
            Some(TerminalEvent::Mouse(MouseEvent::Move {
                position: Point::new(6, 2),
            }))
        );
        assert_eq!(decoder.next_pending(), None);
    }
}
