//! Driver abstractions and built-in ANSI terminal drivers.
//!
//! The widget/runtime layer works only with normalized [`Event`] values and a
//! retained [`Surface`]. Input and output are therefore replaceable: a client
//! can keep the default ANSI terminal drivers, swap in a graphical host that
//! emulates an FV screen, or map the same UI onto an embedded display and a
//! handful of hardware buttons.

use std::collections::VecDeque;
use std::env;
use std::fs::OpenOptions;
use std::io::{self, Write};
use std::time::Duration;
use std::time::{SystemTime, UNIX_EPOCH};
use unicode_width::UnicodeWidthStr;

use crate::core::{
    Color, Event, KeyCode, KeyEvent, Modifiers, MouseButton, MouseEvent, Point, Size, Style,
    Surface,
};

#[cfg(unix)]
mod unix;
#[cfg(unix)]
use unix::{AnsiInputSession, AnsiOutputSession};
#[cfg(all(test, unix))]
use unix::{configure_raw_mode, poll_error_from_revents};

#[cfg(unix)]
type AnsiInputPlatformState = AnsiInputSession;
#[cfg(not(unix))]
type AnsiInputPlatformState = ();

#[cfg(unix)]
type AnsiOutputPlatformState = AnsiOutputSession;
#[cfg(not(unix))]
type AnsiOutputPlatformState = ();

/// Terminal-originated events before the app decides how to route them.
///
/// Keeping this separate from the widget/runtime `Event` model gives the
/// backend an explicit place for terminal lifecycle signals such as resize.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[allow(dead_code)]
pub(crate) enum TerminalEvent {
    Key(KeyEvent),
    Mouse(MouseEvent),
    Resize(Size),
    FocusGained,
    FocusLost,
    CloseRequested,
}

impl TerminalEvent {
    #[must_use]
    pub const fn into_runtime_event(self) -> Option<Event> {
        match self {
            Self::Key(key) => Some(Event::Key(key)),
            Self::Mouse(mouse) => Some(Event::Mouse(mouse)),
            Self::Resize(size) => Some(Event::Resize(size)),
            Self::FocusGained => Some(Event::FocusGained),
            Self::FocusLost => Some(Event::FocusLost),
            Self::CloseRequested => Some(Event::CloseRequested),
        }
    }
}

/// A replaceable source of normalized framework events.
///
/// Drivers are expected to translate device-specific input into the crate's
/// stable [`Event`] model. A keyboard-and-mouse terminal, a GUI host window,
/// or an embedded keypad can therefore all drive the same retained widget
/// tree.
pub trait InputDriver {
    /// Performs driver-specific setup before the application loop starts.
    ///
    /// ANSI terminal input uses this to enter raw mode and enable mouse and
    /// resize reporting. Simpler drivers can keep the default no-op
    /// implementation.
    fn enter(&mut self) -> io::Result<()> {
        Ok(())
    }

    /// Performs driver-specific cleanup after the application loop ends.
    ///
    /// The default no-op implementation keeps simple drivers lightweight while
    /// still letting terminal-oriented drivers restore device state.
    fn exit(&mut self) -> io::Result<()> {
        Ok(())
    }

    /// Blocks until the next normalized input event is available.
    fn read_event(&mut self) -> io::Result<Event>;

    /// Waits up to the requested duration for the next normalized input event.
    ///
    /// This gives passive widgets such as clocks a way to trigger periodic
    /// redraws without forcing every host to implement its own outer poll
    /// loop. Drivers that do not support timed waits can keep the default
    /// implementation, which simply blocks for the next event.
    fn read_event_timeout(&mut self, timeout: Duration) -> io::Result<Option<Event>> {
        let _ = timeout;
        self.read_event().map(Some)
    }
}

/// A replaceable renderer for the retained FV surface.
///
/// The runtime always renders into the same cell grid abstraction. Output
/// drivers decide how that surface reaches the user, whether via ANSI escape
/// sequences, a simulated DOS window, or a custom character LCD.
pub trait OutputDriver {
    /// Performs driver-specific setup before rendering starts.
    fn enter(&mut self) -> io::Result<()> {
        Ok(())
    }

    /// Performs driver-specific cleanup after rendering stops.
    fn exit(&mut self) -> io::Result<()> {
        Ok(())
    }

    /// Performs optional session-finalization work after an interactive run.
    ///
    /// This is distinct from `exit()`: a terminal driver may want to clear and
    /// reset the screen when an application session ends, while a one-shot
    /// render path should generally leave its output visible.
    fn finish_session(&mut self) -> io::Result<()> {
        Ok(())
    }

    /// Invalidates any cached frame state so the next render repaints the
    /// whole visible surface.
    fn invalidate_render_cache(&mut self) {}

    /// Returns the current drawable size of the output target.
    fn size(&mut self) -> io::Result<Size>;

    /// Renders one retained frame and optional text cursor position.
    fn render(&mut self, surface: &Surface, cursor_position: Option<Point>) -> io::Result<()>;
}

/// In-memory input driver for tests, demos, and non-terminal hosts.
///
/// This driver simply replays a queue of already-normalized framework events.
/// It is useful both as a fake driver in tests and as a tiny reference
/// implementation for alternate host integrations.
#[derive(Debug, Default, Clone)]
pub struct MemoryInputDriver {
    events: VecDeque<Event>,
    enter_count: usize,
    exit_count: usize,
}

impl MemoryInputDriver {
    #[must_use]
    pub fn new(events: impl Into<VecDeque<Event>>) -> Self {
        Self {
            events: events.into(),
            enter_count: 0,
            exit_count: 0,
        }
    }

    pub fn push_event(&mut self, event: Event) {
        self.events.push_back(event);
    }

    pub fn push_events(&mut self, events: impl IntoIterator<Item = Event>) {
        self.events.extend(events);
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }

    #[must_use]
    pub const fn enter_count(&self) -> usize {
        self.enter_count
    }

    #[must_use]
    pub const fn exit_count(&self) -> usize {
        self.exit_count
    }
}

impl InputDriver for MemoryInputDriver {
    fn enter(&mut self) -> io::Result<()> {
        self.enter_count += 1;
        Ok(())
    }

    fn exit(&mut self) -> io::Result<()> {
        self.exit_count += 1;
        Ok(())
    }

    fn read_event(&mut self) -> io::Result<Event> {
        self.events.pop_front().ok_or_else(|| {
            io::Error::new(io::ErrorKind::UnexpectedEof, "memory input queue is empty")
        })
    }

    fn read_event_timeout(&mut self, _timeout: Duration) -> io::Result<Option<Event>> {
        Ok(self.events.pop_front())
    }
}

/// In-memory output driver for tests, demos, and non-terminal hosts.
///
/// The driver remembers the last rendered retained surface and cursor
/// position, which makes it a convenient fake renderer for application tests
/// and a minimal host implementation for experimentation.
#[derive(Debug, Default, Clone)]
pub struct MemoryOutputDriver {
    size: Size,
    last_surface: Option<Surface>,
    last_cursor: Option<Point>,
    render_count: usize,
    finish_count: usize,
    enter_count: usize,
    exit_count: usize,
}

impl MemoryOutputDriver {
    #[must_use]
    pub const fn new(size: Size) -> Self {
        Self {
            size,
            last_surface: None,
            last_cursor: None,
            render_count: 0,
            finish_count: 0,
            enter_count: 0,
            exit_count: 0,
        }
    }

    pub fn set_size(&mut self, size: Size) {
        self.size = size;
    }

    #[must_use]
    pub const fn size_hint(&self) -> Size {
        self.size
    }

    #[must_use]
    pub const fn render_count(&self) -> usize {
        self.render_count
    }

    #[must_use]
    pub const fn finish_count(&self) -> usize {
        self.finish_count
    }

    #[must_use]
    pub const fn enter_count(&self) -> usize {
        self.enter_count
    }

    #[must_use]
    pub const fn exit_count(&self) -> usize {
        self.exit_count
    }

    #[must_use]
    pub const fn cursor_position(&self) -> Option<Point> {
        self.last_cursor
    }

    #[must_use]
    pub const fn surface(&self) -> Option<&Surface> {
        self.last_surface.as_ref()
    }
}

impl OutputDriver for MemoryOutputDriver {
    fn enter(&mut self) -> io::Result<()> {
        self.enter_count += 1;
        Ok(())
    }

    fn exit(&mut self) -> io::Result<()> {
        self.exit_count += 1;
        Ok(())
    }

    fn finish_session(&mut self) -> io::Result<()> {
        self.finish_count += 1;
        Ok(())
    }

    fn invalidate_render_cache(&mut self) {
        self.last_surface = None;
        self.last_cursor = None;
    }

    fn size(&mut self) -> io::Result<Size> {
        Ok(self.size)
    }

    fn render(&mut self, surface: &Surface, cursor_position: Option<Point>) -> io::Result<()> {
        self.render_count += 1;
        self.last_surface = Some(surface.clone());
        self.last_cursor = cursor_position;
        Ok(())
    }
}

/// Built-in ANSI/VT input driver.
///
/// This driver decodes terminal escape sequences into the stable runtime event
/// model. It is the default interactive input path for standard terminals, but
/// it is only one possible implementation of [`InputDriver`].
#[derive(Debug, Default)]
pub struct AnsiInputDriver {
    backend: AnsiBackend,
    platform: AnsiInputPlatformState,
}

impl AnsiInputDriver {
    #[must_use]
    pub fn new() -> Self {
        Self {
            backend: AnsiBackend::new(),
            platform: Default::default(),
        }
    }
}

/// Built-in ANSI/VT output driver.
///
/// This driver repaints the retained FV surface using ANSI escape sequences
/// and keeps enough frame state to avoid the flicker of full-screen redraws.
#[derive(Debug, Default)]
pub struct AnsiOutputDriver {
    backend: AnsiBackend,
    platform: AnsiOutputPlatformState,
}

impl AnsiOutputDriver {
    #[must_use]
    pub fn new() -> Self {
        Self {
            backend: AnsiBackend::new(),
            platform: Default::default(),
        }
    }
}

/// Placeholder Windows console input driver.
///
/// The public driver surface is ready for a native Windows implementation, but
/// the real console integration still needs to be developed and tested on a
/// Windows host.
#[derive(Debug, Default, Clone, Copy)]
pub struct WindowsInputDriver;

impl WindowsInputDriver {
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

impl InputDriver for WindowsInputDriver {
    fn enter(&mut self) -> io::Result<()> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "Windows console input driver is only a skeleton for now",
        ))
    }

    fn read_event(&mut self) -> io::Result<Event> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "Windows console input driver is only a skeleton for now",
        ))
    }

    fn read_event_timeout(&mut self, _timeout: Duration) -> io::Result<Option<Event>> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "Windows console input driver is only a skeleton for now",
        ))
    }
}

/// Placeholder Windows console output driver.
///
/// This establishes the public type and trait shape now, while leaving the
/// real implementation for testing on an actual Windows host.
#[derive(Debug, Clone, Copy)]
pub struct WindowsOutputDriver {
    size: Size,
}

impl WindowsOutputDriver {
    #[must_use]
    pub const fn new(size: Size) -> Self {
        Self { size }
    }
}

impl Default for WindowsOutputDriver {
    fn default() -> Self {
        Self::new(Size::new(80, 25))
    }
}

impl OutputDriver for WindowsOutputDriver {
    fn size(&mut self) -> io::Result<Size> {
        Ok(self.size)
    }

    fn render(&mut self, _surface: &Surface, _cursor_position: Option<Point>) -> io::Result<()> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "Windows console output driver is only a skeleton for now",
        ))
    }
}

/// Shared ANSI/VT implementation details used by the built-in drivers.
///
/// Input and output are exposed publicly as separate drivers, but they still
/// reuse the same low-level decoding and rendering helpers here.
#[derive(Debug, Default)]
pub(crate) struct AnsiBackend {
    last_style: Option<Style>,
    last_surface: Option<Surface>,
    pending_input: VecDeque<u8>,
    last_known_size: Option<Size>,
}

impl AnsiBackend {
    // Some terminals do not reliably deliver the initial press event unless
    // basic click tracking is enabled alongside motion reporting. We enable
    // both the base button-report mode (`1000`) and any-event tracking
    // (`1003`), with SGR (`1006`) for unambiguous coordinates.
    const ENABLE_MOUSE_REPORTING: &[u8] = b"\x1b[?1000h\x1b[?1003h\x1b[?1006h";
    const DISABLE_MOUSE_REPORTING: &[u8] = b"\x1b[?1006l\x1b[?1003l\x1b[?1000l";
    // Focus reports let the runtime pause hover state and react to terminal
    // focus changes instead of assuming the app window is always active.
    const ENABLE_FOCUS_REPORTING: &[u8] = b"\x1b[?1004h";
    const DISABLE_FOCUS_REPORTING: &[u8] = b"\x1b[?1004l";

    #[must_use]
    pub fn new() -> Self {
        Self {
            last_style: None,
            last_surface: None,
            pending_input: VecDeque::new(),
            last_known_size: None,
        }
    }

    fn invalidate_render_cache(&mut self) {
        self.last_style = None;
        self.last_surface = None;
    }

    /// Renders the current surface using ANSI/VT escape sequences.
    ///
    /// This backend now keeps the previous frame and only repaints changed
    /// cells. That avoids the visible flicker of clear-and-redraw rendering
    /// and is a much closer fit to FV's buffered screen model.
    fn render_to<W: Write>(
        &mut self,
        writer: &mut W,
        surface: &Surface,
        cursor_position: Option<Point>,
    ) -> io::Result<()> {
        self.last_style = None;
        writer.write_all(b"\x1b[?25l")?;

        let full_repaint = self
            .last_surface
            .as_ref()
            .is_none_or(|previous| previous.size() != surface.size());

        if full_repaint {
            writer.write_all(b"\x1b[H\x1b[2J")?;
            for (row_index, row) in surface.rows().enumerate() {
                self.render_row(writer, row_index as u16, row)?;
            }
        } else if let Some(previous) = self.last_surface.clone() {
            for y in 0..surface.size().height {
                let current_row = surface
                    .rows()
                    .nth(y as usize)
                    .expect("surface row in bounds");
                let previous_row = previous
                    .rows()
                    .nth(y as usize)
                    .expect("previous surface row in bounds");
                if row_contains_wide_glyph(current_row) || row_contains_wide_glyph(previous_row) {
                    if current_row != previous_row {
                        self.render_row(writer, y, current_row)?;
                    }
                    continue;
                }
                for x in 0..surface.size().width {
                    let current = surface.get(x, y).expect("surface cell in bounds");
                    let prior = previous.get(x, y).expect("previous surface cell in bounds");
                    if current == prior {
                        continue;
                    }

                    self.write_cursor_position(writer, y, x)?;
                    self.write_style(writer, current.style)?;
                    writer.write_all(current.symbol.as_bytes())?;
                }
            }
        }

        writer.write_all(b"\x1b[0m")?;
        if let Some(cursor) = cursor_position {
            self.write_cursor_position(writer, cursor.y as u16, cursor.x as u16)?;
            writer.write_all(b"\x1b[?25h")?;
        }
        writer.flush()?;
        self.last_surface = Some(surface.clone());
        Ok(())
    }

    fn render_row<W: Write>(
        &mut self,
        writer: &mut W,
        row_index: u16,
        row: &[crate::core::Cell],
    ) -> io::Result<()> {
        let mut x = 0usize;
        while x < row.len() {
            let cell = &row[x];
            let width = cell_display_width(&cell.symbol).max(1);
            self.write_style(writer, cell.style)?;
            self.write_cursor_position(writer, row_index, x as u16)?;
            writer.write_all(cell.symbol.as_bytes())?;
            x += width;
        }
        Ok(())
    }

    fn write_cursor_position<W: Write>(
        &self,
        writer: &mut W,
        row: u16,
        column: u16,
    ) -> io::Result<()> {
        write!(writer, "\x1b[{};{}H", row + 1, column + 1)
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

fn cell_display_width(symbol: &str) -> usize {
    UnicodeWidthStr::width(symbol)
}

fn row_contains_wide_glyph(row: &[crate::core::Cell]) -> bool {
    row.iter().any(|cell| cell_display_width(&cell.symbol) != 1)
}

fn trace_enabled() -> bool {
    env::var_os("FVISION_TRACE_INPUT").is_some()
}

fn trace_path() -> String {
    env::var("FVISION_TRACE_INPUT_FILE")
        .unwrap_or_else(|_| "/tmp/fvision_input_trace.log".to_string())
}

fn write_trace_line(line: &str) {
    if !trace_enabled() {
        return;
    }

    let path = trace_path();
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
        let timestamp_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_millis())
            .unwrap_or(0);
        let _ = writeln!(file, "[{timestamp_ms}] {line}");
    }
}

fn trace_terminal_event(event: &TerminalEvent, source: &str) {
    write_trace_line(&format!("[fvision:{source}] {event:?}"));
}

fn trace_bytes(source: &str, bytes: &[u8], event: &TerminalEvent) {
    write_trace_line(&format!(
        "[fvision:{source}] bytes={bytes:?} event={event:?}"
    ));
}

fn trace_raw_byte(source: &str, byte: u8) {
    write_trace_line(&format!("[fvision:{source}] raw-byte={byte}"));
}

#[cfg(not(unix))]
impl InputDriver for AnsiInputDriver {
    fn enter(&mut self) -> io::Result<()> {
        let _ = &self.platform;
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "interactive ANSI input is only implemented for unix-like terminals so far",
        ))
    }

    fn read_event(&mut self) -> io::Result<Event> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "interactive ANSI input is only implemented for unix-like terminals so far",
        ))
    }
}

#[cfg(not(unix))]
impl OutputDriver for AnsiOutputDriver {
    fn size(&mut self) -> io::Result<Size> {
        let _ = &self.platform;
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "ANSI output driver sizing is only implemented for unix-like terminals so far",
        ))
    }

    fn invalidate_render_cache(&mut self) {
        self.backend.invalidate_render_cache();
    }

    fn render(&mut self, surface: &Surface, cursor_position: Option<Point>) -> io::Result<()> {
        let stdout = io::stdout();
        let mut handle = stdout.lock();
        self.backend
            .render_to(&mut handle, surface, cursor_position)
    }
}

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

fn decode_byte(byte: u8) -> TerminalEvent {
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
        value if decode_ascii_control_key(value).is_some() => {
            TerminalEvent::Key(decode_ascii_control_key(value).expect("checked above"))
        }
        value => TerminalEvent::Key(KeyEvent {
            code: KeyCode::Char(value as char),
            modifiers: Modifiers::default(),
        }),
    }
}

fn utf8_sequence_len(first_byte: u8) -> Option<usize> {
    match first_byte {
        0x00..=0x7f => None,
        0xc2..=0xdf => Some(2),
        0xe0..=0xef => Some(3),
        0xf0..=0xf4 => Some(4),
        _ => None,
    }
}

fn decode_text_bytes(bytes: &[u8]) -> Option<TerminalEvent> {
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
fn decode_escape_sequence(bytes: &[u8]) -> TerminalEvent {
    decode_known_escape_sequence(bytes).unwrap_or(TerminalEvent::Key(KeyEvent {
        code: KeyCode::Escape,
        modifiers: Modifiers::default(),
    }))
}

#[cfg(test)]
fn decode_alt_byte(byte: u8) -> Option<TerminalEvent> {
    decode_alt_bytes(&[byte])
}

fn decode_alt_bytes(bytes: &[u8]) -> Option<TerminalEvent> {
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

fn decode_known_escape_sequence(bytes: &[u8]) -> Option<TerminalEvent> {
    if bytes.is_empty() {
        return None;
    }

    if let Some(mouse) = decode_x10_mouse_sequence(bytes) {
        return Some(TerminalEvent::Mouse(mouse));
    }

    if let Some(mouse) = decode_sgr_mouse_sequence(bytes) {
        return Some(TerminalEvent::Mouse(mouse));
    }

    if let Some(key) = decode_modified_csi_key(bytes) {
        return Some(TerminalEvent::Key(key));
    }

    let code = match bytes {
        [b'O', b'P'] => Some(KeyCode::Function(1)),
        [b'O', b'Q'] => Some(KeyCode::Function(2)),
        [b'O', b'R'] => Some(KeyCode::Function(3)),
        [b'O', b'S'] => Some(KeyCode::Function(4)),
        [b'[', b'I'] => return Some(TerminalEvent::FocusGained),
        [b'[', b'O'] => return Some(TerminalEvent::FocusLost),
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

    Some(TerminalEvent::Key(KeyEvent {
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
        return Some(MouseEvent::Move { position });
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
        return Some(MouseEvent::Move { position });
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
const ESCAPE_SEQUENCE_INITIAL_TIMEOUT_MS: i32 = 300;
const ESCAPE_SEQUENCE_CONTINUATION_TIMEOUT_MS: i32 = 40;
const ESCAPE_SEQUENCE_MAX_BYTES: usize = 64;

const KNOWN_ESCAPE_SEQUENCES: &[&[u8]] = &[
    b"OP", b"OQ", b"OR", b"OS", b"[I", b"[O", b"[A", b"[B", b"[C", b"[D", b"OA", b"OB", b"OC",
    b"OD", b"[H", b"[F", b"OH", b"OF", b"[Z", b"[11~", b"[12~", b"[13~", b"[14~", b"[15~", b"[17~",
    b"[18~", b"[19~", b"[20~", b"[21~", b"[23~", b"[24~", b"[2~", b"[3~", b"[5~", b"[6~", b"[1~",
    b"[7~", b"[4~", b"[8~",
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

fn is_known_escape_prefix(bytes: &[u8]) -> bool {
    if bytes.is_empty() {
        return false;
    }

    KNOWN_ESCAPE_SEQUENCES
        .iter()
        .any(|sequence| sequence.starts_with(bytes))
        || is_x10_mouse_prefix(bytes)
        || is_sgr_mouse_prefix(bytes)
        || is_modified_csi_prefix(bytes)
}

fn is_x10_mouse_prefix(bytes: &[u8]) -> bool {
    match bytes {
        [b'['] | [b'[', b'M'] => true,
        [b'[', b'M', ..] => bytes.len() <= 5,
        _ => false,
    }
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
            || matches!(*byte, b'A'..=b'D' | b'F'..=b'H' | b'P'..=b'S' | b'~')
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::{Cell, Size};
    use std::time::Duration;

    #[test]
    fn ansi_renderer_emits_initial_clear_and_cell_content() {
        let mut surface = Surface::new(Size::new(2, 1));
        let _ = surface.set(0, 0, Cell::new("A", Style::default()));
        let _ = surface.set(
            1,
            0,
            Cell::new("B", Style::new(Color::Indexed(2), Color::Default)),
        );

        let mut backend = AnsiBackend::new();
        let mut output = Vec::new();
        backend.render_to(&mut output, &surface, None).unwrap();

        let rendered = String::from_utf8(output).unwrap();
        assert!(rendered.contains("\x1b[H\x1b[2J"));
        assert!(rendered.contains('A'));
        assert!(rendered.contains('B'));
        assert!(rendered.contains("\x1b[0m"));
    }

    #[test]
    fn ansi_renderer_only_emits_changed_cells_after_first_frame() {
        let mut surface = Surface::new(Size::new(2, 1));
        let _ = surface.set(0, 0, Cell::new("A", Style::default()));
        let _ = surface.set(1, 0, Cell::new("B", Style::default()));

        let mut backend = AnsiBackend::new();
        let mut first = Vec::new();
        backend.render_to(&mut first, &surface, None).unwrap();

        let _ = surface.set(1, 0, Cell::new("C", Style::default()));
        let mut second = Vec::new();
        backend.render_to(&mut second, &surface, None).unwrap();

        let rendered = String::from_utf8(second).unwrap();
        assert!(!rendered.contains("\x1b[H\x1b[2J"));
        assert!(!rendered.contains('A'));
        assert!(rendered.contains('C'));
        assert!(rendered.contains("\x1b[1;2H"));
    }

    #[test]
    fn ansi_renderer_repaints_changed_wide_glyph_rows_without_full_clear() {
        let mut surface = Surface::new(Size::new(4, 1));
        let _ = surface.set(0, 0, Cell::new("A", Style::default()));
        let _ = surface.set(1, 0, Cell::new("😀", Style::default()));
        let _ = surface.set(2, 0, Cell::new(" ", Style::default()));
        let _ = surface.set(3, 0, Cell::new("B", Style::default()));

        let mut backend = AnsiBackend::new();
        let mut first = Vec::new();
        backend.render_to(&mut first, &surface, None).unwrap();

        let _ = surface.set(0, 0, Cell::new("C", Style::default()));
        let mut second = Vec::new();
        backend.render_to(&mut second, &surface, None).unwrap();

        let rendered = String::from_utf8(second).unwrap();
        assert!(!rendered.contains("\x1b[H\x1b[2J"));
        assert!(rendered.contains("\x1b[1;1H"));
        assert!(rendered.contains('😀'));
        assert!(rendered.contains('C'));
        assert!(rendered.contains('B'));
    }

    #[test]
    fn ansi_renderer_only_shows_terminal_cursor_when_requested() {
        let surface = Surface::new(Size::new(2, 1));
        let mut backend = AnsiBackend::new();

        let mut hidden = Vec::new();
        backend.render_to(&mut hidden, &surface, None).unwrap();
        let hidden_rendered = String::from_utf8(hidden).unwrap();
        assert!(!hidden_rendered.contains("\x1b[?25h"));

        let mut shown = Vec::new();
        backend
            .render_to(&mut shown, &surface, Some(Point::new(1, 0)))
            .unwrap();
        let shown_rendered = String::from_utf8(shown).unwrap();
        assert!(shown_rendered.contains("\x1b[1;2H"));
        assert!(shown_rendered.contains("\x1b[?25h"));
    }

    #[test]
    fn decodes_basic_keyboard_bytes() {
        assert_eq!(
            decode_byte(b'\t'),
            TerminalEvent::Key(KeyEvent {
                code: KeyCode::Tab,
                modifiers: Modifiers::default(),
            })
        );
        assert_eq!(
            decode_byte(b'\r'),
            TerminalEvent::Key(KeyEvent {
                code: KeyCode::Enter,
                modifiers: Modifiers::default(),
            })
        );
        assert_eq!(
            decode_byte(0x1b),
            TerminalEvent::Key(KeyEvent {
                code: KeyCode::Escape,
                modifiers: Modifiers::default(),
            })
        );
        assert_eq!(
            decode_byte(b'q'),
            TerminalEvent::Key(KeyEvent {
                code: KeyCode::Char('q'),
                modifiers: Modifiers::default(),
            })
        );
        assert_eq!(
            decode_byte(0x18),
            TerminalEvent::Key(KeyEvent {
                code: KeyCode::Char('x'),
                modifiers: Modifiers {
                    shift: false,
                    control: true,
                    alt: false,
                },
            })
        );
    }

    #[cfg(unix)]
    #[test]
    fn configure_raw_mode_disables_canonical_echo_and_sets_byte_reads() {
        let mut termios = unsafe { std::mem::zeroed::<libc::termios>() };
        termios.c_iflag = libc::BRKINT | libc::ICRNL | libc::INPCK | libc::ISTRIP | libc::IXON;
        termios.c_oflag = libc::OPOST;
        termios.c_cflag = 0;
        termios.c_lflag = libc::ECHO | libc::ECHONL | libc::ICANON | libc::IEXTEN | libc::ISIG;
        termios.c_cc[libc::VMIN] = 9;
        termios.c_cc[libc::VTIME] = 9;

        configure_raw_mode(&mut termios);

        assert_eq!(
            termios.c_iflag
                & (libc::BRKINT | libc::ICRNL | libc::INPCK | libc::ISTRIP | libc::IXON),
            0
        );
        assert_eq!(termios.c_oflag & libc::OPOST, 0);
        assert_ne!(termios.c_cflag & libc::CS8, 0);
        assert_eq!(
            termios.c_lflag
                & (libc::ECHO | libc::ECHONL | libc::ICANON | libc::IEXTEN | libc::ISIG),
            0
        );
        assert_eq!(termios.c_cc[libc::VMIN], 1);
        assert_eq!(termios.c_cc[libc::VTIME], 0);
    }

    #[cfg(unix)]
    #[test]
    fn poll_error_maps_hup_to_unexpected_eof() {
        let error =
            poll_error_from_revents(libc::POLLHUP, "stdin").expect("hangup should map to an error");
        assert_eq!(error.kind(), io::ErrorKind::UnexpectedEof);
        assert!(error.to_string().contains("stdin"));
    }

    #[cfg(unix)]
    #[test]
    fn poll_error_maps_nval_to_other_error() {
        let error = poll_error_from_revents(libc::POLLNVAL, "stdin")
            .expect("invalid fd should map to an error");
        assert_eq!(error.kind(), io::ErrorKind::Other);
        assert!(error.to_string().contains("valid polled file descriptor"));
    }

    #[test]
    fn decodes_common_escape_sequences() {
        assert_eq!(
            decode_escape_sequence(b"[A"),
            TerminalEvent::Key(KeyEvent {
                code: KeyCode::Up,
                modifiers: Modifiers::default(),
            })
        );
        assert_eq!(
            decode_escape_sequence(b"[D"),
            TerminalEvent::Key(KeyEvent {
                code: KeyCode::Left,
                modifiers: Modifiers::default(),
            })
        );
        assert_eq!(
            decode_escape_sequence(b"[Z"),
            TerminalEvent::Key(KeyEvent {
                code: KeyCode::BackTab,
                modifiers: Modifiers::default(),
            })
        );
        assert_eq!(
            decode_escape_sequence(b"[3~"),
            TerminalEvent::Key(KeyEvent {
                code: KeyCode::Delete,
                modifiers: Modifiers::default(),
            })
        );
        assert_eq!(
            decode_escape_sequence(b"[21~"),
            TerminalEvent::Key(KeyEvent {
                code: KeyCode::Function(10),
                modifiers: Modifiers::default(),
            })
        );
        assert_eq!(decode_escape_sequence(b"[I"), TerminalEvent::FocusGained);
        assert_eq!(decode_escape_sequence(b"[O"), TerminalEvent::FocusLost);
    }

    #[test]
    fn decodes_alt_modified_bytes() {
        assert_eq!(
            decode_alt_byte(b'f'),
            Some(TerminalEvent::Key(KeyEvent {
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
    fn decodes_utf8_characters() {
        assert_eq!(
            decode_text_bytes("ƒ".as_bytes()),
            Some(TerminalEvent::Key(KeyEvent {
                code: KeyCode::Char('ƒ'),
                modifiers: Modifiers::default(),
            }))
        );
    }

    #[test]
    fn decodes_alt_modified_utf8_characters() {
        assert_eq!(
            decode_alt_bytes("ƒ".as_bytes()),
            Some(TerminalEvent::Key(KeyEvent {
                code: KeyCode::Char('ƒ'),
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
            TerminalEvent::Mouse(MouseEvent::Down {
                button: MouseButton::Left,
                position: Point::new(3, 4),
            })
        );
        assert_eq!(
            decode_escape_sequence(b"[<0;4;5m"),
            TerminalEvent::Mouse(MouseEvent::Up {
                button: MouseButton::Left,
                position: Point::new(3, 4),
            })
        );
        assert_eq!(
            decode_escape_sequence(b"[<2;4;5m"),
            TerminalEvent::Mouse(MouseEvent::Up {
                button: MouseButton::Right,
                position: Point::new(3, 4),
            })
        );
        assert_eq!(
            decode_escape_sequence(b"[<32;12;9M"),
            TerminalEvent::Mouse(MouseEvent::Move {
                position: Point::new(11, 8),
            })
        );
    }

    #[test]
    fn decodes_x10_mouse_press() {
        assert_eq!(
            decode_escape_sequence(&[b'[', b'M', 32, 37, 38]),
            TerminalEvent::Mouse(MouseEvent::Down {
                button: MouseButton::Left,
                position: Point::new(4, 5),
            })
        );
    }

    #[test]
    fn decodes_sgr_mouse_wheel_events() {
        assert_eq!(
            decode_escape_sequence(b"[<64;7;3M"),
            TerminalEvent::Mouse(MouseEvent::ScrollUp {
                position: Point::new(6, 2),
            })
        );
        assert_eq!(
            decode_escape_sequence(b"[<65;7;3M"),
            TerminalEvent::Mouse(MouseEvent::ScrollDown {
                position: Point::new(6, 2),
            })
        );
    }

    #[test]
    fn decodes_shifted_cursor_keys() {
        assert_eq!(
            decode_escape_sequence(b"[1;2D"),
            TerminalEvent::Key(KeyEvent {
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
            TerminalEvent::Key(KeyEvent {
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
            TerminalEvent::Key(KeyEvent {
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
    fn decodes_control_modified_function_key() {
        assert_eq!(
            decode_escape_sequence(b"[15;5~"),
            TerminalEvent::Key(KeyEvent {
                code: KeyCode::Function(5),
                modifiers: Modifiers {
                    shift: false,
                    control: true,
                    alt: false,
                },
            })
        );
        assert_eq!(
            decode_escape_sequence(b"[1;5Q"),
            TerminalEvent::Key(KeyEvent {
                code: KeyCode::Function(2),
                modifiers: Modifiers {
                    shift: false,
                    control: true,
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
        assert!(is_known_escape_prefix(b"[1;5Q"));
        assert!(is_known_escape_prefix(b"[I"));
        assert!(is_known_escape_prefix(b"[O"));
        assert_eq!(
            decode_known_escape_sequence(b"[A"),
            Some(TerminalEvent::Key(KeyEvent {
                code: KeyCode::Up,
                modifiers: Modifiers::default(),
            }))
        );
        assert!(decode_known_escape_sequence(b"[3~").is_some());
        assert!(decode_known_escape_sequence(b"[<0;4;5M").is_some());
    }

    #[test]
    fn memory_input_driver_timeout_returns_none_when_queue_is_empty() {
        let mut input = MemoryInputDriver::default();

        let event = input
            .read_event_timeout(Duration::from_millis(250))
            .expect("timed memory waits should not fail");

        assert_eq!(event, None);
    }
}
