//! Internal terminal backend abstraction.
//!
//! This module is intentionally kept internal for now so we can refine the
//! runtime/backend seam before committing to it as public API.

#![allow(dead_code)]

use std::collections::VecDeque;
use std::io::{self, Write};
use std::process::{Command, Stdio};

use crate::core::{
    Color, Event, KeyCode, KeyEvent, Modifiers, MouseButton, MouseEvent, Point, Style, Surface,
};

/// The internal contract between the runtime and terminal I/O code.
///
/// Keeping this internal for now lets us refine the backend boundary before we
/// promise it as public extension API.
pub(crate) trait Backend {
    fn read_event(&mut self) -> io::Result<Event>;
    fn render(&mut self, surface: &Surface) -> io::Result<()>;
}

/// Placeholder backend for the first ANSI/VT implementation.
///
/// This backend is primarily a proving path for Unix-like terminals and other
/// VT-capable consoles. It should not be mistaken for the final
/// cross-platform rendering story.
#[derive(Debug, Default)]
pub(crate) struct AnsiBackend {
    last_style: Option<Style>,
    pending_input: VecDeque<u8>,
}

impl AnsiBackend {
    // Menu hover and text selection both need motion reports. `1003` enables
    // any-event tracking, while SGR (`1006`) keeps coordinates unambiguous.
    const ENABLE_MOUSE_REPORTING: &[u8] = b"\x1b[?1003h\x1b[?1006h";
    const DISABLE_MOUSE_REPORTING: &[u8] = b"\x1b[?1006l\x1b[?1003l";

    #[must_use]
    pub fn new() -> Self {
        Self {
            last_style: None,
            pending_input: VecDeque::new(),
        }
    }

    /// Runs a closure while stdin is in a simple raw mode.
    ///
    /// The current implementation uses `stty` instead of low-level per-platform
    /// termios code so we can keep the first interactive loop dependency-free.
    /// This is a pragmatic prototype choice, not the intended final backend
    /// implementation strategy.
    #[cfg(unix)]
    pub fn with_raw_mode<T>(
        &mut self,
        operation: impl FnOnce(&mut Self) -> io::Result<T>,
    ) -> io::Result<T> {
        let _raw_mode = RawModeGuard::new()?;
        let _mouse_reporting = MouseReportingGuard::new()?;
        operation(self)
    }

    #[cfg(not(unix))]
    pub fn with_raw_mode<T>(
        &mut self,
        _operation: impl FnOnce(&mut Self) -> io::Result<T>,
    ) -> io::Result<T> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "interactive raw mode is only implemented for unix-like terminals so far",
        ))
    }

    /// Renders the current surface using ANSI/VT escape sequences.
    ///
    /// This is the first concrete backend path. It performs a full repaint on
    /// every frame so the runtime/backend split can be exercised before any
    /// diffing logic is introduced.
    fn render_to<W: Write>(&mut self, writer: &mut W, surface: &Surface) -> io::Result<()> {
        self.last_style = None;

        writer.write_all(b"\x1b[?25l\x1b[H\x1b[2J")?;

        for (row_index, row) in surface.rows().enumerate() {
            if row_index > 0 {
                writer.write_all(b"\r\n")?;
            }

            for cell in row {
                self.write_style(writer, cell.style)?;
                writer.write_all(cell.symbol.as_bytes())?;
            }
        }

        writer.write_all(b"\x1b[0m\x1b[?25h")?;
        writer.flush()
    }

    fn write_style<W: Write>(&mut self, writer: &mut W, style: Style) -> io::Result<()> {
        if self.last_style == Some(style) {
            return Ok(());
        }

        write!(writer, "\x1b[0")?;

        if style.bold {
            write!(writer, ";1")?;
        }
        if style.underline {
            write!(writer, ";4")?;
        }
        if style.reverse {
            write!(writer, ";7")?;
        }

        self.write_foreground(writer, style.foreground)?;
        self.write_background(writer, style.background)?;
        write!(writer, "m")?;

        self.last_style = Some(style);
        Ok(())
    }

    fn write_foreground<W: Write>(&self, writer: &mut W, color: Color) -> io::Result<()> {
        match color {
            Color::Default => write!(writer, ";39"),
            Color::Indexed(index) => write!(writer, ";38;5;{index}"),
            Color::Rgb(r, g, b) => write!(writer, ";38;2;{r};{g};{b}"),
        }
    }

    fn write_background<W: Write>(&self, writer: &mut W, color: Color) -> io::Result<()> {
        match color {
            Color::Default => write!(writer, ";49"),
            Color::Indexed(index) => write!(writer, ";48;5;{index}"),
            Color::Rgb(r, g, b) => write!(writer, ";48;2;{r};{g};{b}"),
        }
    }

    #[cfg(unix)]
    fn read_event_from_stdin(&mut self) -> io::Result<Event> {
        let first_byte = self.read_byte_blocking()?;
        if first_byte != 0x1b {
            return Ok(decode_byte(first_byte));
        }

        self.read_escape_event()
    }

    #[cfg(not(unix))]
    fn read_event_from_stdin(&mut self) -> io::Result<Event> {
        let stdin = io::stdin();
        let mut handle = stdin.lock();
        let mut byte = [0_u8; 1];
        handle.read_exact(&mut byte)?;

        if byte[0] == 0x1b {
            return Ok(Event::Key(KeyEvent {
                code: KeyCode::Escape,
                modifiers: Modifiers::default(),
            }));
        }

        Ok(decode_byte(byte[0]))
    }

    #[cfg(unix)]
    fn read_escape_event(&mut self) -> io::Result<Event> {
        let Some(next_byte) = self.read_byte_with_timeout(ESCAPE_SEQUENCE_INITIAL_TIMEOUT_MS)?
        else {
            return Ok(Event::Key(KeyEvent {
                code: KeyCode::Escape,
                modifiers: Modifiers::default(),
            }));
        };

        if next_byte != b'[' && next_byte != b'O' {
            if let Some(event) = decode_alt_byte(next_byte) {
                return Ok(event);
            }
        }

        let mut suffix = vec![next_byte];

        loop {
            if let Some(event) = decode_known_escape_sequence(&suffix) {
                return Ok(event);
            }

            if !is_known_escape_prefix(&suffix) || suffix.len() >= ESCAPE_SEQUENCE_MAX_BYTES {
                self.unread_bytes(&suffix);
                return Ok(Event::Key(KeyEvent {
                    code: KeyCode::Escape,
                    modifiers: Modifiers::default(),
                }));
            }

            let Some(next_byte) =
                self.read_byte_with_timeout(ESCAPE_SEQUENCE_CONTINUATION_TIMEOUT_MS)?
            else {
                self.unread_bytes(&suffix);
                return Ok(Event::Key(KeyEvent {
                    code: KeyCode::Escape,
                    modifiers: Modifiers::default(),
                }));
            };

            suffix.push(next_byte);
        }
    }

    #[cfg(unix)]
    fn read_byte_blocking(&mut self) -> io::Result<u8> {
        if let Some(byte) = self.pending_input.pop_front() {
            return Ok(byte);
        }

        read_stdin_byte_blocking()
    }

    #[cfg(unix)]
    fn read_byte_with_timeout(&mut self, timeout_ms: i32) -> io::Result<Option<u8>> {
        if let Some(byte) = self.pending_input.pop_front() {
            return Ok(Some(byte));
        }

        if !wait_for_input(libc::STDIN_FILENO, timeout_ms)? {
            return Ok(None);
        }

        read_stdin_byte_blocking().map(Some)
    }

    #[cfg(unix)]
    fn unread_bytes(&mut self, bytes: &[u8]) {
        for byte in bytes.iter().rev() {
            self.pending_input.push_front(*byte);
        }
    }
}

impl Backend for AnsiBackend {
    fn read_event(&mut self) -> io::Result<Event> {
        self.read_event_from_stdin()
    }

    fn render(&mut self, surface: &Surface) -> io::Result<()> {
        let stdout = io::stdout();
        let mut handle = stdout.lock();
        self.render_to(&mut handle, surface)
    }
}

#[cfg(unix)]
#[derive(Debug)]
struct RawModeGuard {
    original_mode: String,
}

#[cfg(unix)]
#[derive(Debug)]
struct MouseReportingGuard;

#[cfg(unix)]
impl RawModeGuard {
    fn new() -> io::Result<Self> {
        let original_mode = run_stty(["-g"])?;
        run_stty(["raw", "-echo"])?;
        Ok(Self {
            original_mode: original_mode.trim().to_string(),
        })
    }
}

#[cfg(unix)]
impl MouseReportingGuard {
    fn new() -> io::Result<Self> {
        write_control_sequence(AnsiBackend::ENABLE_MOUSE_REPORTING)?;
        Ok(Self)
    }
}

#[cfg(unix)]
impl Drop for RawModeGuard {
    fn drop(&mut self) {
        let _ = run_stty([self.original_mode.as_str()]);
    }
}

#[cfg(unix)]
impl Drop for MouseReportingGuard {
    fn drop(&mut self) {
        let _ = write_control_sequence(AnsiBackend::DISABLE_MOUSE_REPORTING);
    }
}

#[cfg(unix)]
fn run_stty<const N: usize>(args: [&str; N]) -> io::Result<String> {
    let output = Command::new("stty")
        .args(args)
        // `stty` must talk to the real controlling terminal. `Command::output`
        // would otherwise give it a closed stdin, which makes raw-mode setup
        // fail even when the parent process itself is interactive.
        .stdin(Stdio::inherit())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(io::Error::other(format!("stty failed: {stderr}")));
    }

    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

#[cfg(unix)]
fn write_control_sequence(sequence: &[u8]) -> io::Result<()> {
    let stdout = io::stdout();
    let mut handle = stdout.lock();
    handle.write_all(sequence)?;
    handle.flush()
}

fn decode_byte(byte: u8) -> Event {
    match byte {
        0x08 | 0x7f => Event::Key(KeyEvent {
            code: KeyCode::Backspace,
            modifiers: Modifiers::default(),
        }),
        b'\t' => Event::Key(KeyEvent {
            code: KeyCode::Tab,
            modifiers: Modifiers::default(),
        }),
        b'\r' | b'\n' => Event::Key(KeyEvent {
            code: KeyCode::Enter,
            modifiers: Modifiers::default(),
        }),
        b' ' => Event::Key(KeyEvent {
            code: KeyCode::Char(' '),
            modifiers: Modifiers::default(),
        }),
        0x1b => Event::Key(KeyEvent {
            code: KeyCode::Escape,
            modifiers: Modifiers::default(),
        }),
        value => Event::Key(KeyEvent {
            code: KeyCode::Char(value as char),
            modifiers: Modifiers::default(),
        }),
    }
}

fn decode_escape_sequence(bytes: &[u8]) -> Event {
    decode_known_escape_sequence(bytes).unwrap_or(Event::Key(KeyEvent {
        code: KeyCode::Escape,
        modifiers: Modifiers::default(),
    }))
}

fn decode_alt_byte(byte: u8) -> Option<Event> {
    let Event::Key(mut key) = decode_byte(byte) else {
        return None;
    };

    match key.code {
        KeyCode::Char(_) | KeyCode::Enter | KeyCode::Tab | KeyCode::Backspace => {
            key.modifiers.alt = true;
            Some(Event::Key(key))
        }
        _ => None,
    }
}

fn decode_known_escape_sequence(bytes: &[u8]) -> Option<Event> {
    if bytes.is_empty() {
        return None;
    }

    if let Some(mouse) = decode_sgr_mouse_sequence(bytes) {
        return Some(Event::Mouse(mouse));
    }

    if let Some(key) = decode_modified_csi_key(bytes) {
        return Some(Event::Key(key));
    }

    let code = match bytes {
        [b'O', b'P'] => Some(KeyCode::Function(1)),
        [b'O', b'Q'] => Some(KeyCode::Function(2)),
        [b'O', b'R'] => Some(KeyCode::Function(3)),
        [b'O', b'S'] => Some(KeyCode::Function(4)),
        [b'[', b'A'] | [b'O', b'A'] => Some(KeyCode::Up),
        [b'[', b'B'] | [b'O', b'B'] => Some(KeyCode::Down),
        [b'[', b'C'] | [b'O', b'C'] => Some(KeyCode::Right),
        [b'[', b'D'] | [b'O', b'D'] => Some(KeyCode::Left),
        [b'[', b'H'] | [b'O', b'H'] => Some(KeyCode::Home),
        [b'[', b'F'] | [b'O', b'F'] => Some(KeyCode::End),
        [b'[', b'Z'] => Some(KeyCode::BackTab),
        [b'[', b'1', b'1', b'~'] => Some(KeyCode::Function(1)),
        [b'[', b'1', b'2', b'~'] => Some(KeyCode::Function(2)),
        [b'[', b'1', b'3', b'~'] => Some(KeyCode::Function(3)),
        [b'[', b'1', b'4', b'~'] => Some(KeyCode::Function(4)),
        [b'[', b'1', b'5', b'~'] => Some(KeyCode::Function(5)),
        [b'[', b'1', b'7', b'~'] => Some(KeyCode::Function(6)),
        [b'[', b'1', b'8', b'~'] => Some(KeyCode::Function(7)),
        [b'[', b'1', b'9', b'~'] => Some(KeyCode::Function(8)),
        [b'[', b'2', b'0', b'~'] => Some(KeyCode::Function(9)),
        [b'[', b'2', b'1', b'~'] => Some(KeyCode::Function(10)),
        [b'[', b'2', b'3', b'~'] => Some(KeyCode::Function(11)),
        [b'[', b'2', b'4', b'~'] => Some(KeyCode::Function(12)),
        [b'[', b'2', b'~'] => Some(KeyCode::Insert),
        [b'[', b'3', b'~'] => Some(KeyCode::Delete),
        [b'[', b'5', b'~'] => Some(KeyCode::PageUp),
        [b'[', b'6', b'~'] => Some(KeyCode::PageDown),
        [b'[', b'1', b'~'] | [b'[', b'7', b'~'] => Some(KeyCode::Home),
        [b'[', b'4', b'~'] | [b'[', b'8', b'~'] => Some(KeyCode::End),
        _ => None,
    }?;

    Some(Event::Key(KeyEvent {
        code,
        modifiers: Modifiers::default(),
    }))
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
            button: MouseButton::Left,
            position,
        });
    }

    if button_code & 32 != 0 {
        return Some(MouseEvent::Move { position });
    }

    Some(MouseEvent::Down {
        button: decode_mouse_button(button_code)?,
        position,
    })
}

const ESCAPE_SEQUENCE_INITIAL_TIMEOUT_MS: i32 = 60;
const ESCAPE_SEQUENCE_CONTINUATION_TIMEOUT_MS: i32 = 25;
const ESCAPE_SEQUENCE_MAX_BYTES: usize = 64;

const KNOWN_ESCAPE_SEQUENCES: &[&[u8]] = &[
    b"OP", b"OQ", b"OR", b"OS", b"[A", b"[B", b"[C", b"[D", b"OA", b"OB", b"OC", b"OD", b"[H",
    b"[F", b"OH", b"OF", b"[Z", b"[11~", b"[12~", b"[13~", b"[14~", b"[15~", b"[17~", b"[18~",
    b"[19~", b"[20~", b"[21~", b"[23~", b"[24~", b"[2~", b"[3~", b"[5~", b"[6~", b"[1~", b"[7~",
    b"[4~", b"[8~",
];

fn decode_mouse_button(button_code: u16) -> Option<MouseButton> {
    match button_code & 0b11 {
        0 => Some(MouseButton::Left),
        1 => Some(MouseButton::Middle),
        2 => Some(MouseButton::Right),
        3 => None,
        _ => None,
    }
}

fn decode_wheel_event(button_code: u16, position: Point) -> MouseEvent {
    if button_code & 0b1 == 0 {
        MouseEvent::ScrollUp { position }
    } else {
        MouseEvent::ScrollDown { position }
    }
}

#[cfg(unix)]
fn wait_for_input(fd: i32, timeout_ms: i32) -> io::Result<bool> {
    let mut pollfd = libc::pollfd {
        fd,
        events: libc::POLLIN,
        revents: 0,
    };

    let result = unsafe { libc::poll(&mut pollfd, 1, timeout_ms) };
    if result < 0 {
        return Err(io::Error::last_os_error());
    }

    Ok(result > 0 && pollfd.revents & libc::POLLIN != 0)
}

#[cfg(unix)]
fn read_stdin_byte_blocking() -> io::Result<u8> {
    let mut byte = [0_u8; 1];

    loop {
        let read_result = unsafe { libc::read(libc::STDIN_FILENO, byte.as_mut_ptr().cast(), 1) };
        if read_result == 1 {
            return Ok(byte[0]);
        }
        if read_result == 0 {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "stdin reached EOF while reading terminal input",
            ));
        }

        let error = io::Error::last_os_error();
        if error.kind() == io::ErrorKind::Interrupted {
            continue;
        }

        return Err(error);
    }
}

fn is_known_escape_prefix(bytes: &[u8]) -> bool {
    if bytes.is_empty() {
        return false;
    }

    KNOWN_ESCAPE_SEQUENCES
        .iter()
        .any(|sequence| sequence.starts_with(bytes))
        || is_sgr_mouse_prefix(bytes)
        || is_modified_csi_prefix(bytes)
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
        byte.is_ascii_digit() || *byte == b';' || matches!(*byte, b'A'..=b'D' | b'F' | b'H' | b'~')
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::{Cell, Size};

    #[test]
    fn ansi_renderer_emits_clear_and_cell_content() {
        let mut surface = Surface::new(Size::new(2, 1));
        let _ = surface.set(0, 0, Cell::new("A", Style::default()));
        let _ = surface.set(
            1,
            0,
            Cell::new("B", Style::new(Color::Indexed(2), Color::Default)),
        );

        let mut backend = AnsiBackend::new();
        let mut output = Vec::new();
        backend.render_to(&mut output, &surface).unwrap();

        let rendered = String::from_utf8(output).unwrap();
        assert!(rendered.contains("\x1b[H\x1b[2J"));
        assert!(rendered.contains('A'));
        assert!(rendered.contains('B'));
        assert!(rendered.contains("\x1b[0m"));
    }

    #[test]
    fn decodes_basic_keyboard_bytes() {
        assert_eq!(
            decode_byte(b'\t'),
            Event::Key(KeyEvent {
                code: KeyCode::Tab,
                modifiers: Modifiers::default(),
            })
        );
        assert_eq!(
            decode_byte(b'\r'),
            Event::Key(KeyEvent {
                code: KeyCode::Enter,
                modifiers: Modifiers::default(),
            })
        );
        assert_eq!(
            decode_byte(0x1b),
            Event::Key(KeyEvent {
                code: KeyCode::Escape,
                modifiers: Modifiers::default(),
            })
        );
        assert_eq!(
            decode_byte(b'q'),
            Event::Key(KeyEvent {
                code: KeyCode::Char('q'),
                modifiers: Modifiers::default(),
            })
        );
    }

    #[test]
    fn decodes_common_escape_sequences() {
        assert_eq!(
            decode_escape_sequence(b"[A"),
            Event::Key(KeyEvent {
                code: KeyCode::Up,
                modifiers: Modifiers::default(),
            })
        );
        assert_eq!(
            decode_escape_sequence(b"[D"),
            Event::Key(KeyEvent {
                code: KeyCode::Left,
                modifiers: Modifiers::default(),
            })
        );
        assert_eq!(
            decode_escape_sequence(b"[Z"),
            Event::Key(KeyEvent {
                code: KeyCode::BackTab,
                modifiers: Modifiers::default(),
            })
        );
        assert_eq!(
            decode_escape_sequence(b"[3~"),
            Event::Key(KeyEvent {
                code: KeyCode::Delete,
                modifiers: Modifiers::default(),
            })
        );
        assert_eq!(
            decode_escape_sequence(b"[21~"),
            Event::Key(KeyEvent {
                code: KeyCode::Function(10),
                modifiers: Modifiers::default(),
            })
        );
    }

    #[test]
    fn decodes_alt_modified_bytes() {
        assert_eq!(
            decode_alt_byte(b'f'),
            Some(Event::Key(KeyEvent {
                code: KeyCode::Char('f'),
                modifiers: Modifiers {
                    shift: false,
                    control: false,
                    alt: true,
                },
            }))
        );
    }

    #[test]
    fn decodes_sgr_mouse_press_release_and_move() {
        assert_eq!(
            decode_escape_sequence(b"[<0;4;5M"),
            Event::Mouse(MouseEvent::Down {
                button: MouseButton::Left,
                position: Point::new(3, 4),
            })
        );
        assert_eq!(
            decode_escape_sequence(b"[<0;4;5m"),
            Event::Mouse(MouseEvent::Up {
                button: MouseButton::Left,
                position: Point::new(3, 4),
            })
        );
        assert_eq!(
            decode_escape_sequence(b"[<32;12;9M"),
            Event::Mouse(MouseEvent::Move {
                position: Point::new(11, 8),
            })
        );
    }

    #[test]
    fn decodes_sgr_mouse_wheel_events() {
        assert_eq!(
            decode_escape_sequence(b"[<64;7;3M"),
            Event::Mouse(MouseEvent::ScrollUp {
                position: Point::new(6, 2),
            })
        );
        assert_eq!(
            decode_escape_sequence(b"[<65;7;3M"),
            Event::Mouse(MouseEvent::ScrollDown {
                position: Point::new(6, 2),
            })
        );
    }

    #[test]
    fn decodes_shifted_cursor_keys() {
        assert_eq!(
            decode_escape_sequence(b"[1;2D"),
            Event::Key(KeyEvent {
                code: KeyCode::Left,
                modifiers: Modifiers {
                    shift: true,
                    control: false,
                    alt: false,
                },
            })
        );
        assert_eq!(
            decode_escape_sequence(b"[1;2C"),
            Event::Key(KeyEvent {
                code: KeyCode::Right,
                modifiers: Modifiers {
                    shift: true,
                    control: false,
                    alt: false,
                },
            })
        );
        assert_eq!(
            decode_escape_sequence(b"[1;2H"),
            Event::Key(KeyEvent {
                code: KeyCode::Home,
                modifiers: Modifiers {
                    shift: true,
                    control: false,
                    alt: false,
                },
            })
        );
    }

    #[test]
    fn escape_completion_waits_for_arrow_and_mouse_terminators() {
        assert!(is_known_escape_prefix(b"["));
        assert!(is_known_escape_prefix(b"O"));
        assert!(is_known_escape_prefix(b"[<0;4;5"));
        assert!(is_known_escape_prefix(b"[1;2"));
        assert!(is_known_escape_prefix(b"[21"));
        assert_eq!(
            decode_known_escape_sequence(b"[A"),
            Some(Event::Key(KeyEvent {
                code: KeyCode::Up,
                modifiers: Modifiers::default(),
            }))
        );
        assert!(decode_known_escape_sequence(b"[3~").is_some());
        assert!(decode_known_escape_sequence(b"[<0;4;5M").is_some());
    }
}
