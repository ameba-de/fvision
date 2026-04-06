//! Internal terminal backend abstraction.
//!
//! This module is intentionally kept internal for now so we can refine the
//! runtime/backend seam before committing to it as public API.

#![allow(dead_code)]

use std::io::{self, Read, Write};
use std::process::{Command, Stdio};

use crate::core::{Color, Event, KeyCode, KeyEvent, Modifiers, Style, Surface};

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
}

impl AnsiBackend {
    #[must_use]
    pub fn new() -> Self {
        Self { last_style: None }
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
}

impl Backend for AnsiBackend {
    fn read_event(&mut self) -> io::Result<Event> {
        read_event_from_stdin()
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
impl Drop for RawModeGuard {
    fn drop(&mut self) {
        let _ = run_stty([self.original_mode.as_str()]);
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

fn read_event_from_stdin() -> io::Result<Event> {
    let stdin = io::stdin();
    let mut handle = stdin.lock();
    let mut byte = [0_u8; 1];
    handle.read_exact(&mut byte)?;
    decode_input(&mut handle, byte[0])
}

fn decode_input<R: Read>(reader: &mut R, first_byte: u8) -> io::Result<Event> {
    if first_byte == 0x1b {
        let suffix = read_escape_suffix(reader)?;
        return Ok(decode_escape_sequence(&suffix));
    }

    Ok(decode_byte(first_byte))
}

fn decode_byte(byte: u8) -> Event {
    match byte {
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
    if bytes.is_empty() {
        return Event::Key(KeyEvent {
            code: KeyCode::Escape,
            modifiers: Modifiers::default(),
        });
    }

    let code = match bytes {
        [b'[', b'A'] => Some(KeyCode::Up),
        [b'[', b'B'] => Some(KeyCode::Down),
        [b'[', b'C'] => Some(KeyCode::Right),
        [b'[', b'D'] => Some(KeyCode::Left),
        [b'[', b'H'] | [b'O', b'H'] => Some(KeyCode::Home),
        [b'[', b'F'] | [b'O', b'F'] => Some(KeyCode::End),
        [b'[', b'Z'] => Some(KeyCode::BackTab),
        [b'[', b'2', b'~'] => Some(KeyCode::Insert),
        [b'[', b'3', b'~'] => Some(KeyCode::Delete),
        [b'[', b'5', b'~'] => Some(KeyCode::PageUp),
        [b'[', b'6', b'~'] => Some(KeyCode::PageDown),
        [b'[', b'1', b'~'] | [b'[', b'7', b'~'] => Some(KeyCode::Home),
        [b'[', b'4', b'~'] | [b'[', b'8', b'~'] => Some(KeyCode::End),
        _ => None,
    };

    if let Some(code) = code {
        return Event::Key(KeyEvent {
            code,
            modifiers: Modifiers::default(),
        });
    }

    Event::Key(KeyEvent {
        code: KeyCode::Escape,
        modifiers: Modifiers::default(),
    })
}

fn read_escape_suffix<R: Read>(reader: &mut R) -> io::Result<Vec<u8>> {
    #[cfg(unix)]
    {
        return read_escape_suffix_unix(reader);
    }

    #[cfg(not(unix))]
    {
        let _ = reader;
        Ok(Vec::new())
    }
}

#[cfg(unix)]
fn read_escape_suffix_unix<R: Read>(reader: &mut R) -> io::Result<Vec<u8>> {
    use std::os::fd::AsRawFd;

    let stdin = io::stdin();
    let fd = stdin.as_raw_fd();
    let previous_flags = unsafe { libc::fcntl(fd, libc::F_GETFL) };
    if previous_flags < 0 {
        return Err(io::Error::last_os_error());
    }

    let set_result = unsafe { libc::fcntl(fd, libc::F_SETFL, previous_flags | libc::O_NONBLOCK) };
    if set_result < 0 {
        return Err(io::Error::last_os_error());
    }

    let mut suffix = Vec::new();
    let mut buffer = [0_u8; 1];

    loop {
        match reader.read(&mut buffer) {
            Ok(0) => break,
            Ok(_) => suffix.push(buffer[0]),
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => break,
            Err(error) => {
                let _ = unsafe { libc::fcntl(fd, libc::F_SETFL, previous_flags) };
                return Err(error);
            }
        }
    }

    let restore_result = unsafe { libc::fcntl(fd, libc::F_SETFL, previous_flags) };
    if restore_result < 0 {
        return Err(io::Error::last_os_error());
    }

    Ok(suffix)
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
    }
}
