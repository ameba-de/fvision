use std::collections::VecDeque;
use std::io::{self, Write};
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::time::Duration;

#[cfg(any(target_os = "linux", test))]
use crate::core::ColorTable16;
use crate::{
    core::{Event, KeyCode, KeyEvent, Modifiers, Point, Size, Surface},
    driver::{InputDriver, OutputDriver},
};

use super::control::{
    BRACKETED_PASTE_END, BRACKETED_PASTE_START, TerminalControl, TerminalControlProfile,
    emitted_controls_for_profile, input_session_enter_controls, mouse_reporting_enter_controls,
    output_session_enter_controls, write_control_with_profile, write_controls_with_profile,
    write_full_terminal_reset_with_profile,
};
use super::freebsd_console::FreeBsdConsoleKeyMap;
#[cfg(target_os = "freebsd")]
use super::freebsd_console::ioctl::FreeBsdConsoleKeyboardGuard;
#[cfg(target_os = "linux")]
use super::gpm::GpmMouseSession;
use super::input::{
    ESCAPE_SEQUENCE_CONTINUATION_TIMEOUT_MS, ESCAPE_SEQUENCE_INITIAL_TIMEOUT_MS,
    ESCAPE_SEQUENCE_MAX_BYTES, bracketed_paste_char_event, decode_alt_bytes,
    decode_alt_escape_sequence_with_capabilities, decode_byte,
    decode_known_escape_sequence_with_capabilities, decode_meta_byte, decode_text_bytes,
    is_known_escape_prefix_of_longer_with_capabilities, is_known_escape_prefix_with_capabilities,
    utf8_sequence_len,
};
#[cfg(target_os = "linux")]
use super::linux_console::{
    LinuxConsoleFunctionKeyMap, LinuxConsoleKeyMap, LinuxConsoleKeyboardGuard,
};
#[cfg(target_os = "freebsd")]
use super::sysmouse::FreeBsdSysMouseSession;
#[cfg(target_os = "linux")]
use super::trace_message;
use super::{
    AnsiBackend, AnsiInputDriver, AnsiOutputDriver, TerminalCapabilities, TerminalEvent,
    TerminalFamily, TerminalSessionOptions, trace_bytes, trace_raw_byte, trace_terminal_event,
};

#[derive(Debug, Default)]
pub(super) struct AnsiInputSession {
    raw_mode: Option<RawModeGuard>,
    #[cfg(target_os = "freebsd")]
    freebsd_keyboard: Option<FreeBsdConsoleKeyboardGuard>,
    #[cfg(target_os = "linux")]
    linux_keyboard: Option<LinuxConsoleKeyboardGuard>,
    mouse_reporting: Option<MouseReportingGuard>,
    #[cfg(target_os = "linux")]
    gpm_mouse: Option<GpmMouseSession>,
    #[cfg(target_os = "freebsd")]
    freebsd_mouse: Option<FreeBsdSysMouseSession>,
    focus_reporting: Option<FocusReportingGuard>,
    bracketed_paste: Option<BracketedPasteGuard>,
    resize_signal: Option<ResizeSignalGuard>,
    nesting: usize,
}

#[derive(Debug, Default)]
pub(super) struct AnsiOutputSession {
    alternate_screen: Option<AlternateScreenGuard>,
    autowrap: Option<AutowrapGuard>,
    cursor_visibility: Option<CursorVisibilityGuard>,
    cursor_shape: Option<CursorShapeGuard>,
    #[cfg(target_os = "linux")]
    linux_console_palette: Option<LinuxConsolePaletteGuard>,
    nesting: usize,
}

pub(super) enum ByteRead {
    Byte(u8),
    Timeout,
    Resize,
    ExternalInput,
}

#[derive(Debug)]
pub(super) enum TerminalInputRead {
    Event(TerminalEvent),
    Timeout,
    ExternalInput,
}

enum TextEventRead {
    Event(Vec<u8>, TerminalEvent),
    ExternalInput,
}

enum AltTextEventRead {
    Event(Vec<u8>, Option<TerminalEvent>),
    Resize,
    ExternalInput,
}

#[derive(Debug)]
pub(super) struct RawModeGuard {
    fd: libc::c_int,
    original_mode: libc::termios,
}

#[derive(Debug)]
pub(super) struct MouseReportingGuard {
    profile: TerminalControlProfile,
}

#[derive(Debug)]
pub(super) struct FocusReportingGuard {
    profile: TerminalControlProfile,
}

#[derive(Debug)]
pub(super) struct BracketedPasteGuard {
    profile: TerminalControlProfile,
}

#[derive(Debug)]
pub(super) struct CursorVisibilityGuard {
    profile: TerminalControlProfile,
}

#[derive(Debug)]
pub(super) struct CursorShapeGuard {
    profile: TerminalControlProfile,
}

#[derive(Debug)]
pub(super) struct AlternateScreenGuard {
    profile: TerminalControlProfile,
}

#[derive(Debug)]
pub(super) struct AutowrapGuard {
    profile: TerminalControlProfile,
}

#[cfg(target_os = "linux")]
#[derive(Debug)]
pub(super) struct LinuxConsolePaletteGuard {
    state: LinuxConsolePaletteState,
}

#[cfg(target_os = "linux")]
const GIO_CMAP: libc::c_ulong = 0x4B70;

#[cfg(any(target_os = "linux", test))]
#[derive(Debug)]
struct LinuxConsolePaletteState {
    default: ColorTable16,
    active_custom: Option<ColorTable16>,
}

#[derive(Debug)]
pub(super) struct ResizeSignalGuard {
    previous_handler: libc::sighandler_t,
    read_fd: libc::c_int,
    write_fd: libc::c_int,
}

pub(super) enum WaitStatus {
    Ready,
    Timeout,
    Resize,
    ExternalInput,
}

impl RawModeGuard {
    pub(super) fn new() -> io::Result<Self> {
        let fd = libc::STDIN_FILENO;
        ensure_tty_fd(fd, "stdin")?;
        let original_mode = get_termios(fd)?;
        let mut raw_mode = original_mode;
        configure_raw_mode(&mut raw_mode);
        set_termios(fd, &raw_mode)?;
        Ok(Self { fd, original_mode })
    }
}

impl MouseReportingGuard {
    pub(super) fn new(
        capabilities: TerminalCapabilities,
        options: TerminalSessionOptions,
    ) -> io::Result<Self> {
        let profile = TerminalControlProfile::from_capabilities(capabilities);
        write_terminal_controls(
            profile,
            &mouse_reporting_enter_controls(capabilities, options),
        )?;
        Ok(Self { profile })
    }
}

impl FocusReportingGuard {
    pub(super) fn new(capabilities: TerminalCapabilities) -> io::Result<Self> {
        let profile = TerminalControlProfile::from_capabilities(capabilities);
        write_terminal_control(profile, TerminalControl::EnableFocusReporting)?;
        Ok(Self { profile })
    }
}

impl BracketedPasteGuard {
    pub(super) fn new(capabilities: TerminalCapabilities) -> io::Result<Self> {
        let profile = TerminalControlProfile::from_capabilities(capabilities);
        write_terminal_control(profile, TerminalControl::EnableBracketedPaste)?;
        Ok(Self { profile })
    }
}

impl CursorVisibilityGuard {
    pub(super) fn new(capabilities: TerminalCapabilities) -> io::Result<Self> {
        let profile = TerminalControlProfile::from_capabilities(capabilities);
        write_terminal_control(profile, TerminalControl::HideCursor)?;
        Ok(Self { profile })
    }
}

impl CursorShapeGuard {
    pub(super) fn new(capabilities: TerminalCapabilities) -> io::Result<Self> {
        let profile = TerminalControlProfile::from_capabilities(capabilities);
        // DECSCUSR: request a steady block cursor while the ANSI driver owns
        // the terminal. Terminals that do not support it will simply ignore it.
        write_terminal_control(profile, TerminalControl::SetCursorSteadyBlock)?;
        Ok(Self { profile })
    }
}

impl AlternateScreenGuard {
    pub(super) fn new(capabilities: TerminalCapabilities) -> io::Result<Self> {
        let profile = TerminalControlProfile::from_capabilities(capabilities);
        write_terminal_control(profile, TerminalControl::EnterAlternateScreen)?;
        Ok(Self { profile })
    }
}

impl AutowrapGuard {
    pub(super) fn new(capabilities: TerminalCapabilities) -> io::Result<Self> {
        let profile = TerminalControlProfile::from_capabilities(capabilities);
        write_terminal_control(profile, TerminalControl::DisableAutowrap)?;
        Ok(Self { profile })
    }
}

#[cfg(target_os = "linux")]
impl LinuxConsolePaletteGuard {
    fn new(fd: libc::c_int) -> io::Result<Self> {
        ensure_tty_fd(fd, "stdout")?;
        let mut bytes = [0_u8; 48];
        // SAFETY: `bytes` provides the 48 writable bytes required by GIO_CMAP
        // and `fd` was validated as the active terminal output descriptor.
        let default = if unsafe { libc::ioctl(fd, GIO_CMAP as _, bytes.as_mut_ptr()) } < 0 {
            super::color::ANSI16_COLOR_TABLE
        } else {
            color_table_from_linux_cmap(bytes)
        };
        Ok(Self {
            state: LinuxConsolePaletteState {
                default,
                active_custom: None,
            },
        })
    }

    fn apply<W: Write>(
        &mut self,
        requested: Option<ColorTable16>,
        writer: &mut W,
    ) -> io::Result<ColorTable16> {
        self.state.apply(requested, writer)
    }
}

#[cfg(any(target_os = "linux", test))]
impl LinuxConsolePaletteState {
    fn active_table(&self) -> ColorTable16 {
        self.active_custom.unwrap_or(self.default)
    }

    fn apply<W: Write>(
        &mut self,
        requested: Option<ColorTable16>,
        writer: &mut W,
    ) -> io::Result<ColorTable16> {
        if requested == self.active_custom {
            return Ok(self.active_table());
        }

        let command = linux_console_palette_command(requested);
        if let Err(error) = writer.write_all(&command).and_then(|_| writer.flush()) {
            let _ = writer
                .write_all(linux_console_palette_command(None).as_slice())
                .and_then(|_| writer.flush());
            self.active_custom = None;
            return Err(error);
        }

        self.active_custom = requested;
        Ok(self.active_table())
    }

    fn reset<W: Write>(&mut self, writer: &mut W) -> io::Result<()> {
        if self.active_custom.is_none() {
            return Ok(());
        }
        writer.write_all(linux_console_palette_command(None).as_slice())?;
        writer.flush()?;
        self.active_custom = None;
        Ok(())
    }
}

impl ResizeSignalGuard {
    pub(super) fn new() -> io::Result<Self> {
        RESIZE_PENDING.store(false, Ordering::SeqCst);
        let (read_fd, write_fd) = create_resize_pipe()?;
        RESIZE_PIPE_READ.store(read_fd, Ordering::SeqCst);
        RESIZE_PIPE_WRITE.store(write_fd, Ordering::SeqCst);
        // SAFETY: `handle_sigwinch` has the C signal-handler ABI and only
        // touches atomics plus `write`, which POSIX permits in a signal handler.
        let previous_handler = unsafe {
            libc::signal(
                libc::SIGWINCH,
                handle_sigwinch as *const () as libc::sighandler_t,
            )
        };
        if previous_handler == libc::SIG_ERR {
            RESIZE_PIPE_READ.store(-1, Ordering::SeqCst);
            RESIZE_PIPE_WRITE.store(-1, Ordering::SeqCst);
            let _ = close_fd(read_fd);
            let _ = close_fd(write_fd);
            return Err(io::Error::last_os_error());
        }

        Ok(Self {
            previous_handler,
            read_fd,
            write_fd,
        })
    }
}

impl Drop for RawModeGuard {
    fn drop(&mut self) {
        let _ = set_termios(self.fd, &self.original_mode);
    }
}

impl Drop for MouseReportingGuard {
    fn drop(&mut self) {
        let _ = write_terminal_control(self.profile, TerminalControl::DisableMouseReporting);
    }
}

impl Drop for FocusReportingGuard {
    fn drop(&mut self) {
        let _ = write_terminal_control(self.profile, TerminalControl::DisableFocusReporting);
    }
}

impl Drop for BracketedPasteGuard {
    fn drop(&mut self) {
        let _ = write_terminal_control(self.profile, TerminalControl::DisableBracketedPaste);
    }
}

impl Drop for CursorVisibilityGuard {
    fn drop(&mut self) {
        let _ = write_terminal_control(self.profile, TerminalControl::ShowCursor);
    }
}

impl Drop for CursorShapeGuard {
    fn drop(&mut self) {
        // Restore the terminal's default cursor shape when the session ends.
        let _ = write_terminal_control(self.profile, TerminalControl::RestoreCursorShape);
    }
}

impl Drop for AlternateScreenGuard {
    fn drop(&mut self) {
        let _ = write_terminal_control(self.profile, TerminalControl::ExitAlternateScreen);
    }
}

impl Drop for AutowrapGuard {
    fn drop(&mut self) {
        let _ = write_terminal_control(self.profile, TerminalControl::EnableAutowrap);
    }
}

#[cfg(target_os = "linux")]
impl Drop for LinuxConsolePaletteGuard {
    fn drop(&mut self) {
        let stdout = io::stdout();
        let mut handle = stdout.lock();
        let _ = self.state.reset(&mut handle);
    }
}

#[cfg(any(target_os = "linux", test))]
fn linux_console_palette_command(table: Option<ColorTable16>) -> Vec<u8> {
    let Some(table) = table else {
        return b"\x1b]R".to_vec();
    };
    let mut command = Vec::with_capacity(16 * 10);
    const HEX: &[u8; 16] = b"0123456789abcdef";
    for (index, [red, green, blue]) in table.colors().into_iter().enumerate() {
        command.extend_from_slice(b"\x1b]P");
        command.push(HEX[index]);
        for channel in [red, green, blue] {
            command.push(HEX[usize::from(channel >> 4)]);
            command.push(HEX[usize::from(channel & 0x0f)]);
        }
    }
    command
}

#[cfg(test)]
fn color_table_to_linux_cmap(table: ColorTable16) -> [u8; 48] {
    let mut bytes = [0_u8; 48];
    for (index, color) in table.colors().iter().enumerate() {
        bytes[index * 3..index * 3 + 3].copy_from_slice(color);
    }
    bytes
}

#[cfg(any(target_os = "linux", test))]
fn color_table_from_linux_cmap(bytes: [u8; 48]) -> ColorTable16 {
    let mut colors = [[0_u8; 3]; 16];
    for (index, color) in colors.iter_mut().enumerate() {
        color.copy_from_slice(&bytes[index * 3..index * 3 + 3]);
    }
    ColorTable16::new(colors)
}

impl Drop for ResizeSignalGuard {
    fn drop(&mut self) {
        // SAFETY: `previous_handler` is the value returned by `signal` when
        // this guard installed its handler, and restoring it is best-effort.
        let _ = unsafe { libc::signal(libc::SIGWINCH, self.previous_handler) };
        RESIZE_PIPE_READ.store(-1, Ordering::SeqCst);
        RESIZE_PIPE_WRITE.store(-1, Ordering::SeqCst);
        let _ = close_fd(self.read_fd);
        let _ = close_fd(self.write_fd);
    }
}

static RESIZE_PENDING: AtomicBool = AtomicBool::new(false);
static RESIZE_PIPE_READ: AtomicI32 = AtomicI32::new(-1);
static RESIZE_PIPE_WRITE: AtomicI32 = AtomicI32::new(-1);

extern "C" fn handle_sigwinch(_: libc::c_int) {
    RESIZE_PENDING.store(true, Ordering::SeqCst);
    let write_fd = RESIZE_PIPE_WRITE.load(Ordering::SeqCst);
    if write_fd >= 0 {
        let byte = [1_u8; 1];
        // SAFETY: `write_fd` is published by `ResizeSignalGuard` while the
        // pipe is alive; `write` is async-signal-safe and the byte buffer is
        // valid for the one-byte write.
        let _ = unsafe { libc::write(write_fd, byte.as_ptr().cast(), 1) };
    }
}

pub(super) fn take_resize_pending() -> bool {
    RESIZE_PENDING.swap(false, Ordering::SeqCst)
}

fn create_resize_pipe() -> io::Result<(libc::c_int, libc::c_int)> {
    let mut fds = [0; 2];
    // SAFETY: `fds` points to two writable `c_int` slots as required by
    // `pipe`; on success both descriptors are owned by the returned guard path.
    if unsafe { libc::pipe(fds.as_mut_ptr()) } != 0 {
        return Err(io::Error::last_os_error());
    }

    if let Err(error) = set_nonblocking(fds[0]).and_then(|_| set_nonblocking(fds[1])) {
        let _ = close_fd(fds[0]);
        let _ = close_fd(fds[1]);
        return Err(error);
    }

    Ok((fds[0], fds[1]))
}

fn set_nonblocking(fd: libc::c_int) -> io::Result<()> {
    // SAFETY: `fd` is supplied by the caller as an open file descriptor; this
    // `fcntl` command reads descriptor flags without additional pointers.
    let flags = unsafe { libc::fcntl(fd, libc::F_GETFL) };
    if flags < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: `fd` remains caller-owned; this command sets the flag value just
    // read above plus `O_NONBLOCK`.
    if unsafe { libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK) } != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

fn close_fd(fd: libc::c_int) -> io::Result<()> {
    // SAFETY: ownership of this descriptor has been transferred to this helper
    // by setup/drop code, so closing it cannot invalidate another owner.
    if unsafe { libc::close(fd) } != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

fn drain_resize_pipe() {
    let read_fd = RESIZE_PIPE_READ.load(Ordering::SeqCst);
    if read_fd < 0 {
        let _ = take_resize_pending();
        return;
    }

    let mut buffer = [0_u8; 64];
    loop {
        // SAFETY: `read_fd` is the live resize-pipe read end while the guard is
        // installed, and `buffer` is a valid writable byte slice.
        let read_result = unsafe { libc::read(read_fd, buffer.as_mut_ptr().cast(), buffer.len()) };
        if read_result > 0 {
            continue;
        }
        if read_result == 0 {
            break;
        }

        let error = io::Error::last_os_error();
        if matches!(error.raw_os_error(), Some(code) if code == libc::EAGAIN || code == libc::EWOULDBLOCK)
        {
            break;
        }
        if error.kind() == io::ErrorKind::Interrupted {
            continue;
        }
        break;
    }

    let _ = take_resize_pending();
}

pub(super) fn query_terminal_size() -> io::Result<Size> {
    for fd in [libc::STDOUT_FILENO, libc::STDIN_FILENO, libc::STDERR_FILENO] {
        if !fd_is_tty(fd) {
            continue;
        }
        if let Some(size) = query_terminal_size_for_fd(fd)? {
            return Ok(size);
        }
    }

    Err(io::Error::new(
        io::ErrorKind::NotConnected,
        "unable to determine terminal size from stdin/stdout/stderr",
    ))
}

fn query_terminal_size_for_fd(fd: libc::c_int) -> io::Result<Option<Size>> {
    let mut winsize = libc::winsize {
        ws_row: 0,
        ws_col: 0,
        ws_xpixel: 0,
        ws_ypixel: 0,
    };

    // SAFETY: `winsize` is a valid writable `winsize` struct for the
    // `TIOCGWINSZ` request; errors from non-tty fds are handled below.
    let result = unsafe { libc::ioctl(fd, libc::TIOCGWINSZ, &mut winsize) };
    if result != 0 {
        let error = io::Error::last_os_error();
        return match error.raw_os_error() {
            Some(code) if code == libc::ENOTTY || code == libc::EINVAL => Ok(None),
            _ => Err(error),
        };
    }

    if winsize.ws_col == 0 || winsize.ws_row == 0 {
        return Ok(None);
    }

    Ok(Some(Size::new(winsize.ws_col, winsize.ws_row)))
}

fn write_terminal_control(
    profile: TerminalControlProfile,
    control: TerminalControl,
) -> io::Result<()> {
    let stdout = io::stdout();
    let mut handle = stdout.lock();
    write_control_with_profile(&mut handle, profile, control)?;
    handle.flush()
}

fn write_terminal_controls(
    profile: TerminalControlProfile,
    controls: &[TerminalControl],
) -> io::Result<()> {
    let stdout = io::stdout();
    let mut handle = stdout.lock();
    write_controls_with_profile(&mut handle, profile, controls)?;
    handle.flush()
}

fn get_termios(fd: libc::c_int) -> io::Result<libc::termios> {
    // SAFETY: `termios` is immediately initialized by successful `tcgetattr`;
    // on failure the zeroed value is not observed.
    let mut termios = unsafe { std::mem::zeroed::<libc::termios>() };
    // SAFETY: `termios` points to writable storage for `tcgetattr` to fill for
    // the caller-provided terminal fd.
    if unsafe { libc::tcgetattr(fd, &mut termios) } != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(termios)
}

fn set_termios(fd: libc::c_int, termios: &libc::termios) -> io::Result<()> {
    // SAFETY: `termios` points to a fully initialized termios value, normally
    // captured from `tcgetattr` and adjusted by `configure_raw_mode`.
    if unsafe { libc::tcsetattr(fd, libc::TCSANOW, termios) } != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

pub(super) fn configure_raw_mode(termios: &mut libc::termios) {
    termios.c_iflag &= !(libc::BRKINT | libc::ICRNL | libc::INPCK | libc::ISTRIP | libc::IXON);
    termios.c_oflag &= !libc::OPOST;
    termios.c_cflag |= libc::CS8;
    termios.c_lflag &= !(libc::ECHO | libc::ECHONL | libc::ICANON | libc::IEXTEN | libc::ISIG);
    termios.c_cc[libc::VMIN] = 1;
    termios.c_cc[libc::VTIME] = 0;
}

fn fd_is_tty(fd: libc::c_int) -> bool {
    // SAFETY: `isatty` only inspects the integer file descriptor; invalid fds
    // are reported as false through the libc return value.
    unsafe { libc::isatty(fd) == 1 }
}

pub(super) fn ensure_tty_fd(fd: libc::c_int, role: &str) -> io::Result<()> {
    if fd_is_tty(fd) {
        return Ok(());
    }

    Err(io::Error::new(
        io::ErrorKind::NotConnected,
        format!("{role} is not connected to a terminal"),
    ))
}

pub(super) fn clear_terminal_screen(capabilities: TerminalCapabilities) -> io::Result<()> {
    let stdout = io::stdout();
    let mut handle = stdout.lock();
    write_full_terminal_reset_with_profile(
        &mut handle,
        TerminalControlProfile::from_capabilities(capabilities),
    )?;
    handle.flush()
}

pub(super) fn wait_for_input(
    fd: i32,
    external_input_fd: Option<i32>,
    timeout_ms: i32,
) -> io::Result<WaitStatus> {
    loop {
        let resize_fd = RESIZE_PIPE_READ.load(Ordering::SeqCst);
        let mut pollfds = [
            libc::pollfd {
                fd,
                events: libc::POLLIN,
                revents: 0,
            },
            libc::pollfd {
                fd: resize_fd,
                events: libc::POLLIN,
                revents: 0,
            },
            libc::pollfd {
                fd: external_input_fd.unwrap_or(-1),
                events: libc::POLLIN,
                revents: 0,
            },
        ];
        let nfds = if external_input_fd.is_some() {
            3
        } else if resize_fd >= 0 {
            2
        } else {
            1
        };

        // SAFETY: `pollfds` has at least `nfds` initialized entries and remains
        // mutable for the duration of the call so libc can update `revents`.
        let result = unsafe { libc::poll(pollfds.as_mut_ptr(), nfds, timeout_ms) };
        if result < 0 {
            let error = io::Error::last_os_error();
            if error.kind() == io::ErrorKind::Interrupted {
                if take_resize_pending() {
                    drain_resize_pipe();
                    return Ok(WaitStatus::Resize);
                }
                continue;
            }
            return Err(error);
        }

        if result == 0 {
            return Ok(WaitStatus::Timeout);
        }

        if let Some(error) = poll_error_from_revents(pollfds[0].revents, "stdin") {
            return Err(error);
        }
        if resize_fd >= 0
            && let Some(error) = poll_error_from_revents(pollfds[1].revents, "resize pipe")
        {
            return Err(error);
        }
        if external_input_fd.is_some()
            && let Some(error) = poll_error_from_revents(pollfds[2].revents, "external input")
        {
            return Err(error);
        }

        if resize_fd >= 0 && pollfds[1].revents & libc::POLLIN != 0 {
            drain_resize_pipe();
            return Ok(WaitStatus::Resize);
        }

        if external_input_fd.is_some() && pollfds[2].revents & libc::POLLIN != 0 {
            return Ok(WaitStatus::ExternalInput);
        }

        if pollfds[0].revents & libc::POLLIN != 0 {
            return Ok(WaitStatus::Ready);
        }

        if take_resize_pending() {
            drain_resize_pipe();
            return Ok(WaitStatus::Resize);
        }
    }
}

pub(super) fn poll_error_from_revents(revents: libc::c_short, source: &str) -> Option<io::Error> {
    let flags = revents & (libc::POLLERR | libc::POLLHUP | libc::POLLNVAL);
    if flags == 0 {
        return None;
    }

    let message = if flags & libc::POLLNVAL != 0 {
        format!("{source} is not a valid polled file descriptor")
    } else if flags & libc::POLLHUP != 0 {
        format!("{source} hung up")
    } else {
        format!("{source} reported a poll error")
    };

    let kind = if flags & libc::POLLHUP != 0 {
        io::ErrorKind::UnexpectedEof
    } else {
        io::ErrorKind::Other
    };
    Some(io::Error::new(kind, message))
}

pub(super) fn read_stdin_byte_blocking() -> io::Result<ByteRead> {
    let mut byte = [0_u8; 1];

    loop {
        // SAFETY: stdin is read into a one-byte writable buffer; EOF and
        // interrupted/nonblocking errors are handled explicitly below.
        let read_result = unsafe { libc::read(libc::STDIN_FILENO, byte.as_mut_ptr().cast(), 1) };
        if read_result == 1 {
            trace_raw_byte("stdin", byte[0]);
            return Ok(ByteRead::Byte(byte[0]));
        }
        if read_result == 0 {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "stdin reached EOF while reading terminal input",
            ));
        }

        let error = io::Error::last_os_error();
        if matches!(error.raw_os_error(), Some(code) if code == libc::EAGAIN || code == libc::EWOULDBLOCK)
        {
            continue;
        }
        if error.kind() == io::ErrorKind::Interrupted {
            if take_resize_pending() {
                drain_resize_pipe();
                return Ok(ByteRead::Resize);
            }
            continue;
        }

        return Err(error);
    }
}

impl AnsiInputSession {
    #[cfg(target_os = "linux")]
    pub(super) fn external_input_fd(&self) -> Option<i32> {
        self.gpm_mouse.as_ref().map(GpmMouseSession::fd)
    }

    #[cfg(target_os = "freebsd")]
    pub(super) fn external_input_fd(&self) -> Option<i32> {
        self.freebsd_mouse.as_ref().map(FreeBsdSysMouseSession::fd)
    }

    #[cfg(not(any(target_os = "linux", target_os = "freebsd")))]
    pub(super) const fn external_input_fd(&self) -> Option<i32> {
        None
    }

    #[cfg(target_os = "freebsd")]
    pub(super) fn external_input_event_pending(&self) -> bool {
        self.freebsd_mouse
            .as_ref()
            .is_some_and(FreeBsdSysMouseSession::has_pending_event)
    }

    #[cfg(not(target_os = "freebsd"))]
    pub(super) const fn external_input_event_pending(&self) -> bool {
        false
    }

    #[cfg(target_os = "freebsd")]
    pub(super) fn freebsd_console_keymap(&self) -> Option<&FreeBsdConsoleKeyMap> {
        self.freebsd_keyboard
            .as_ref()
            .and_then(FreeBsdConsoleKeyboardGuard::keymap)
    }

    #[cfg(target_os = "freebsd")]
    pub(super) fn freebsd_console_keyboard_active(&self) -> bool {
        self.freebsd_keyboard.is_some()
    }

    #[cfg(not(target_os = "freebsd"))]
    pub(super) const fn freebsd_console_keymap(&self) -> Option<&FreeBsdConsoleKeyMap> {
        None
    }

    #[cfg(not(target_os = "freebsd"))]
    pub(super) const fn freebsd_console_keyboard_active(&self) -> bool {
        false
    }

    #[cfg(target_os = "linux")]
    pub(super) fn linux_console_keymap(&self) -> Option<&LinuxConsoleKeyMap> {
        self.linux_keyboard
            .as_ref()
            .and_then(LinuxConsoleKeyboardGuard::keymap)
    }

    #[cfg(target_os = "linux")]
    pub(super) fn linux_console_keyboard_active(&self) -> bool {
        self.linux_keyboard.is_some()
    }

    #[cfg(target_os = "linux")]
    pub(super) fn read_external_input_event(&mut self) -> io::Result<Option<TerminalEvent>> {
        let Some(gpm_mouse) = self.gpm_mouse.as_mut() else {
            return Ok(None);
        };
        match gpm_mouse.read_event() {
            Ok(event) => Ok(event),
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::UnexpectedEof
                        | io::ErrorKind::ConnectionReset
                        | io::ErrorKind::BrokenPipe
                ) =>
            {
                self.gpm_mouse = None;
                Ok(None)
            }
            Err(error) => Err(error),
        }
    }

    #[cfg(target_os = "freebsd")]
    pub(super) fn read_external_input_event(&mut self) -> io::Result<Option<TerminalEvent>> {
        let Some(freebsd_mouse) = self.freebsd_mouse.as_mut() else {
            return Ok(None);
        };
        match freebsd_mouse.read_event(query_terminal_size().ok()) {
            Ok(event) => Ok(event),
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::UnexpectedEof
                        | io::ErrorKind::ConnectionReset
                        | io::ErrorKind::BrokenPipe
                        | io::ErrorKind::NotFound
                        | io::ErrorKind::NotConnected
                        | io::ErrorKind::PermissionDenied
                ) =>
            {
                self.freebsd_mouse = None;
                Ok(None)
            }
            Err(error) => Err(error),
        }
    }

    #[cfg(not(any(target_os = "linux", target_os = "freebsd")))]
    pub(super) fn read_external_input_event(&mut self) -> io::Result<Option<TerminalEvent>> {
        Ok(None)
    }

    pub(super) fn enter(
        &mut self,
        capabilities: TerminalCapabilities,
        options: TerminalSessionOptions,
    ) -> io::Result<()> {
        if self.nesting > 0 {
            self.nesting += 1;
            return Ok(());
        }
        ensure_tty_fd(libc::STDIN_FILENO, "stdin")?;
        let profile = TerminalControlProfile::from_capabilities(capabilities);
        let enter_controls = emitted_controls_for_profile(
            profile,
            &input_session_enter_controls(capabilities, options),
        );
        if options.raw_mode && self.raw_mode.is_none() {
            self.raw_mode = Some(RawModeGuard::new()?);
        }
        #[cfg(target_os = "freebsd")]
        if capabilities.family == super::TerminalFamily::FreeBsdConsole
            && options.raw_mode
            && self.freebsd_keyboard.is_none()
        {
            self.freebsd_keyboard = FreeBsdConsoleKeyboardGuard::enter(libc::STDIN_FILENO).ok();
        }
        #[cfg(target_os = "linux")]
        if capabilities.family == super::TerminalFamily::LinuxConsole
            && options.raw_mode
            && self.linux_keyboard.is_none()
        {
            self.linux_keyboard = LinuxConsoleKeyboardGuard::enter(libc::STDIN_FILENO).ok();
        }
        #[cfg(target_os = "freebsd")]
        if capabilities.family == super::TerminalFamily::FreeBsdConsole
            && options.mouse_reporting
            && self.freebsd_mouse.is_none()
        {
            self.freebsd_mouse = FreeBsdSysMouseSession::open(query_terminal_size().ok())?;
        }
        if enter_controls.iter().any(|control| {
            matches!(
                control,
                TerminalControl::EnableMouseButtonReporting
                    | TerminalControl::EnableMouseDragReporting
                    | TerminalControl::EnableMouseAllMotionReporting
                    | TerminalControl::EnableSgrMouse
            )
        }) && self.mouse_reporting.is_none()
        {
            self.mouse_reporting = Some(MouseReportingGuard::new(capabilities, options)?);
        }
        #[cfg(target_os = "linux")]
        if capabilities.family == super::TerminalFamily::LinuxConsole
            && options.mouse_reporting
            && self.gpm_mouse.is_none()
        {
            self.gpm_mouse = GpmMouseSession::open()?;
        }
        if enter_controls.contains(&TerminalControl::EnableFocusReporting)
            && self.focus_reporting.is_none()
        {
            self.focus_reporting = Some(FocusReportingGuard::new(capabilities)?);
        }
        if enter_controls.contains(&TerminalControl::EnableBracketedPaste)
            && self.bracketed_paste.is_none()
        {
            self.bracketed_paste = Some(BracketedPasteGuard::new(capabilities)?);
        }
        if options.resize_reporting && self.resize_signal.is_none() {
            self.resize_signal = Some(ResizeSignalGuard::new()?);
        }
        self.nesting = 1;
        Ok(())
    }

    pub(super) fn exit(&mut self) {
        if self.nesting > 1 {
            self.nesting -= 1;
            return;
        }
        self.nesting = 0;
        self.resize_signal.take();
        self.bracketed_paste.take();
        self.focus_reporting.take();
        #[cfg(target_os = "linux")]
        self.gpm_mouse.take();
        #[cfg(target_os = "linux")]
        self.linux_keyboard.take();
        #[cfg(target_os = "freebsd")]
        self.freebsd_mouse.take();
        self.mouse_reporting.take();
        #[cfg(target_os = "freebsd")]
        self.freebsd_keyboard.take();
        self.raw_mode.take();
    }
}

impl AnsiOutputSession {
    pub(super) fn enter(
        &mut self,
        capabilities: TerminalCapabilities,
        options: TerminalSessionOptions,
    ) -> io::Result<()> {
        if self.nesting > 0 {
            self.nesting += 1;
            return Ok(());
        }
        ensure_tty_fd(libc::STDOUT_FILENO, "stdout")?;
        let profile = TerminalControlProfile::from_capabilities(capabilities);
        let enter_controls = emitted_controls_for_profile(
            profile,
            &output_session_enter_controls(capabilities, options),
        );
        if enter_controls.contains(&TerminalControl::EnterAlternateScreen)
            && self.alternate_screen.is_none()
        {
            self.alternate_screen = Some(AlternateScreenGuard::new(capabilities)?);
        }
        if enter_controls.contains(&TerminalControl::DisableAutowrap) && self.autowrap.is_none() {
            self.autowrap = Some(AutowrapGuard::new(capabilities)?);
        }
        if enter_controls.contains(&TerminalControl::SetCursorSteadyBlock)
            && self.cursor_shape.is_none()
        {
            self.cursor_shape = Some(CursorShapeGuard::new(capabilities)?);
        }
        if enter_controls.contains(&TerminalControl::HideCursor) && self.cursor_visibility.is_none()
        {
            self.cursor_visibility = Some(CursorVisibilityGuard::new(capabilities)?);
        }
        #[cfg(target_os = "linux")]
        if capabilities.family == TerminalFamily::LinuxConsole
            && self.linux_console_palette.is_none()
        {
            self.linux_console_palette = LinuxConsolePaletteGuard::new(libc::STDOUT_FILENO).ok();
        }
        self.nesting = 1;
        Ok(())
    }

    pub(super) fn exit(&mut self) {
        if self.nesting > 1 {
            self.nesting -= 1;
            return;
        }
        self.nesting = 0;
        self.cursor_visibility.take();
        self.cursor_shape.take();
        self.autowrap.take();
        self.alternate_screen.take();
        #[cfg(target_os = "linux")]
        self.linux_console_palette.take();
    }

    #[cfg(target_os = "linux")]
    fn apply_color_table_16(
        &mut self,
        capabilities: TerminalCapabilities,
        requested: Option<ColorTable16>,
        writer: &mut impl Write,
    ) -> io::Result<Option<(ColorTable16, bool)>> {
        if capabilities.family != TerminalFamily::LinuxConsole {
            return Ok(None);
        }
        let Some(palette) = self.linux_console_palette.as_mut() else {
            return Ok(None);
        };
        match palette.apply(requested, writer) {
            Ok(table) => Ok(Some((table, requested.is_some()))),
            Err(_) => Ok(Some((palette.state.default, false))),
        }
    }

    fn should_clear_on_finish(&self, options: TerminalSessionOptions) -> bool {
        options.clear_on_finish && self.nesting == 1
    }

    pub(super) fn finish_session(
        &mut self,
        capabilities: TerminalCapabilities,
        options: TerminalSessionOptions,
    ) -> io::Result<()> {
        if !self.should_clear_on_finish(options) {
            return Ok(());
        }
        clear_terminal_screen(capabilities)
    }
}

impl AnsiBackend {
    fn linux_console_modifiers_now(&self) -> Option<Modifiers> {
        if self.capabilities.family != TerminalFamily::LinuxConsole {
            return None;
        }

        #[cfg(target_os = "linux")]
        {
            let modifiers = linux_console_shift_state_modifiers(libc::STDIN_FILENO);
            trace_message(
                "linux-console-modifiers",
                &format!("modifiers={modifiers:?}"),
            );
            return modifiers;
        }

        #[cfg(not(target_os = "linux"))]
        {
            None
        }
    }

    fn normalize_linux_console_event(
        &mut self,
        event: TerminalEvent,
        #[cfg_attr(not(target_os = "linux"), allow(unused_variables))] bytes: &[u8],
        linux_modifiers: Option<Modifiers>,
    ) -> TerminalEvent {
        let Some(modifiers) = linux_modifiers else {
            return event;
        };

        let event = apply_linux_console_shift_state(event, modifiers);

        #[cfg(target_os = "linux")]
        {
            if let TerminalEvent::Key(key) = event
                && let Some(keymap) = self.linux_console_function_keymap()
            {
                return TerminalEvent::Key(keymap.resolve(bytes, modifiers, key));
            }
        }

        event
    }

    #[cfg(target_os = "linux")]
    fn linux_console_function_keymap(&mut self) -> Option<&LinuxConsoleFunctionKeyMap> {
        if self.capabilities.family != TerminalFamily::LinuxConsole {
            return None;
        }

        if self.linux_console_function_keymap.is_none() {
            let keymap = LinuxConsoleFunctionKeyMap::load(libc::STDIN_FILENO).ok();
            trace_message(
                "linux-console-keymap",
                &format!("loaded={}", keymap.is_some()),
            );
            self.linux_console_function_keymap = Some(keymap);
        }

        self.linux_console_function_keymap.as_ref()?.as_ref()
    }

    pub(super) fn refresh_terminal_size(&mut self) -> io::Result<Size> {
        let size = query_terminal_size()?;
        self.last_known_size = Some(size);
        Ok(size)
    }

    pub(super) fn read_terminal_event_from_stdin(
        &mut self,
        external_input_fd: Option<i32>,
        freebsd_console_keyboard_active: bool,
        freebsd_keymap: Option<&FreeBsdConsoleKeyMap>,
        #[cfg(target_os = "linux")] linux_console_keyboard_active: bool,
        #[cfg(target_os = "linux")] linux_keymap: Option<&LinuxConsoleKeyMap>,
    ) -> io::Result<TerminalInputRead> {
        if let Some(event) = self.pending_events.pop_front() {
            return Ok(TerminalInputRead::Event(event));
        }
        if take_resize_pending() {
            let size = self.refresh_terminal_size()?;
            trace_terminal_event(&TerminalEvent::Resize(size), "resize-signal");
            return Ok(TerminalInputRead::Event(TerminalEvent::Resize(size)));
        }

        if freebsd_console_keyboard_active
            && self.capabilities.family == TerminalFamily::FreeBsdConsole
        {
            return self.read_freebsd_console_event(external_input_fd, freebsd_keymap);
        }
        #[cfg(target_os = "linux")]
        if linux_console_keyboard_active && self.capabilities.family == TerminalFamily::LinuxConsole
        {
            return self.read_linux_console_event(external_input_fd, linux_keymap);
        }

        let first_byte = match self.read_byte_blocking(external_input_fd)? {
            ByteRead::Byte(byte) => byte,
            ByteRead::Resize => {
                let size = self.refresh_terminal_size()?;
                trace_terminal_event(&TerminalEvent::Resize(size), "resize-read");
                return Ok(TerminalInputRead::Event(TerminalEvent::Resize(size)));
            }
            ByteRead::Timeout => unreachable!("blocking reads do not time out"),
            ByteRead::ExternalInput => return Ok(TerminalInputRead::ExternalInput),
        };
        if first_byte != 0x1b {
            let TextEventRead::Event(bytes, event) =
                self.read_text_event(first_byte, external_input_fd)?
            else {
                return Ok(TerminalInputRead::ExternalInput);
            };
            trace_bytes("byte", &bytes, &event);
            return Ok(TerminalInputRead::Event(event));
        }

        let linux_modifiers = self.linux_console_modifiers_now();
        self.read_escape_event(external_input_fd, linux_modifiers)
    }

    pub(super) fn read_terminal_event_with_timeout(
        &mut self,
        timeout: Duration,
        external_input_fd: Option<i32>,
        freebsd_console_keyboard_active: bool,
        freebsd_keymap: Option<&FreeBsdConsoleKeyMap>,
        #[cfg(target_os = "linux")] linux_console_keyboard_active: bool,
        #[cfg(target_os = "linux")] linux_keymap: Option<&LinuxConsoleKeyMap>,
    ) -> io::Result<TerminalInputRead> {
        if let Some(event) = self.pending_events.pop_front() {
            return Ok(TerminalInputRead::Event(event));
        }
        if take_resize_pending() {
            let size = self.refresh_terminal_size()?;
            trace_terminal_event(&TerminalEvent::Resize(size), "resize-signal");
            return Ok(TerminalInputRead::Event(TerminalEvent::Resize(size)));
        }

        let timeout_ms = timeout
            .as_millis()
            .clamp(0, i32::MAX as u128)
            .try_into()
            .expect("clamped timeout fits in i32");
        if freebsd_console_keyboard_active
            && self.capabilities.family == TerminalFamily::FreeBsdConsole
        {
            return self.read_freebsd_console_event_with_timeout(
                timeout_ms,
                external_input_fd,
                freebsd_keymap,
            );
        }
        #[cfg(target_os = "linux")]
        if linux_console_keyboard_active && self.capabilities.family == TerminalFamily::LinuxConsole
        {
            return self.read_linux_console_event_with_timeout(
                timeout_ms,
                external_input_fd,
                linux_keymap,
            );
        }
        let first_byte = match self.read_byte_with_timeout(timeout_ms, external_input_fd)? {
            ByteRead::Byte(byte) => byte,
            ByteRead::Resize => {
                let size = self.refresh_terminal_size()?;
                trace_terminal_event(&TerminalEvent::Resize(size), "resize-read");
                return Ok(TerminalInputRead::Event(TerminalEvent::Resize(size)));
            }
            ByteRead::Timeout => return Ok(TerminalInputRead::Timeout),
            ByteRead::ExternalInput => return Ok(TerminalInputRead::ExternalInput),
        };
        if first_byte != 0x1b {
            let TextEventRead::Event(bytes, event) =
                self.read_text_event(first_byte, external_input_fd)?
            else {
                return Ok(TerminalInputRead::ExternalInput);
            };
            trace_bytes("byte", &bytes, &event);
            return Ok(TerminalInputRead::Event(event));
        }

        let linux_modifiers = self.linux_console_modifiers_now();
        self.read_escape_event(external_input_fd, linux_modifiers)
    }

    fn read_escape_event(
        &mut self,
        external_input_fd: Option<i32>,
        linux_modifiers: Option<Modifiers>,
    ) -> io::Result<TerminalInputRead> {
        let next_byte = match self
            .read_byte_with_timeout(ESCAPE_SEQUENCE_INITIAL_TIMEOUT_MS, external_input_fd)?
        {
            ByteRead::Byte(byte) => byte,
            ByteRead::Timeout => {
                let event = TerminalEvent::Key(KeyEvent {
                    code: KeyCode::Escape,
                    modifiers: Modifiers::default(),
                });
                trace_bytes("escape-timeout", &[0x1b], &event);
                return Ok(TerminalInputRead::Event(event));
            }
            ByteRead::Resize => {
                self.unread_bytes(&[0x1b]);
                let size = self.refresh_terminal_size()?;
                trace_terminal_event(&TerminalEvent::Resize(size), "escape-resize");
                return Ok(TerminalInputRead::Event(TerminalEvent::Resize(size)));
            }
            ByteRead::ExternalInput => {
                self.unread_bytes(&[0x1b]);
                return Ok(TerminalInputRead::ExternalInput);
            }
        };

        if next_byte == 0x1b {
            let mut suffix = Vec::new();

            loop {
                let next_suffix_byte = match self.read_byte_with_timeout(
                    ESCAPE_SEQUENCE_CONTINUATION_TIMEOUT_MS,
                    external_input_fd,
                )? {
                    ByteRead::Byte(byte) => byte,
                    ByteRead::Timeout => {
                        self.unread_bytes(&suffix);
                        self.unread_bytes(&[0x1b]);
                        let event = TerminalEvent::Key(KeyEvent {
                            code: KeyCode::Escape,
                            modifiers: Modifiers::default(),
                        });
                        trace_bytes("double-escape-timeout", &[0x1b], &event);
                        return Ok(TerminalInputRead::Event(event));
                    }
                    ByteRead::Resize => {
                        self.unread_bytes(&suffix);
                        self.unread_bytes(&[0x1b]);
                        self.unread_bytes(&[0x1b]);
                        let size = self.refresh_terminal_size()?;
                        trace_terminal_event(&TerminalEvent::Resize(size), "double-escape-resize");
                        return Ok(TerminalInputRead::Event(TerminalEvent::Resize(size)));
                    }
                    ByteRead::ExternalInput => {
                        self.unread_bytes(&suffix);
                        self.unread_bytes(&[0x1b]);
                        self.unread_bytes(&[0x1b]);
                        return Ok(TerminalInputRead::ExternalInput);
                    }
                };
                suffix.push(next_suffix_byte);

                if let Some(event) =
                    decode_alt_escape_sequence_with_capabilities(self.capabilities, &suffix)
                {
                    if is_known_escape_prefix_of_longer_with_capabilities(
                        self.capabilities,
                        &suffix,
                    ) {
                        match self.read_byte_with_timeout(
                            ESCAPE_SEQUENCE_CONTINUATION_TIMEOUT_MS,
                            external_input_fd,
                        )? {
                            ByteRead::Byte(byte) => {
                                suffix.push(byte);
                                continue;
                            }
                            ByteRead::Timeout => {}
                            ByteRead::Resize => {
                                self.unread_bytes(&suffix);
                                self.unread_bytes(&[0x1b]);
                                self.unread_bytes(&[0x1b]);
                                let size = self.refresh_terminal_size()?;
                                trace_terminal_event(
                                    &TerminalEvent::Resize(size),
                                    "double-escape-ambiguous-resize",
                                );
                                return Ok(TerminalInputRead::Event(TerminalEvent::Resize(size)));
                            }
                            ByteRead::ExternalInput => {
                                self.unread_bytes(&suffix);
                                self.unread_bytes(&[0x1b]);
                                self.unread_bytes(&[0x1b]);
                                return Ok(TerminalInputRead::ExternalInput);
                            }
                        }
                    }

                    let mut bytes = Vec::with_capacity(suffix.len() + 2);
                    bytes.push(0x1b);
                    bytes.push(0x1b);
                    bytes.extend_from_slice(&suffix);
                    let event = self.normalize_linux_console_event(event, &bytes, linux_modifiers);
                    trace_bytes("alt-escape-sequence", &bytes, &event);
                    return Ok(TerminalInputRead::Event(event));
                }

                if decode_known_escape_sequence_with_capabilities(self.capabilities, &suffix)
                    .is_some()
                    || suffix == BRACKETED_PASTE_START
                    || !is_known_escape_prefix_with_capabilities(self.capabilities, &suffix)
                    || suffix.len() >= ESCAPE_SEQUENCE_MAX_BYTES
                {
                    let event = TerminalEvent::Key(KeyEvent {
                        code: KeyCode::Escape,
                        modifiers: Modifiers::default(),
                    });
                    let mut bytes = Vec::with_capacity(suffix.len() + 2);
                    bytes.push(0x1b);
                    bytes.push(0x1b);
                    bytes.extend_from_slice(&suffix);
                    trace_bytes("double-escape-rejected", &bytes, &event);
                    self.unread_bytes(&suffix);
                    self.unread_bytes(&[0x1b]);
                    return Ok(TerminalInputRead::Event(event));
                }
            }
        }

        if next_byte != b'[' && next_byte != b'O' {
            match self.read_alt_text_event(next_byte, external_input_fd)? {
                AltTextEventRead::Event(bytes, event) => {
                    if let Some(event) = event {
                        let mut traced = Vec::with_capacity(bytes.len() + 1);
                        traced.push(0x1b);
                        traced.extend_from_slice(&bytes);
                        trace_bytes("alt-byte", &traced, &event);
                        return Ok(TerminalInputRead::Event(event));
                    }
                }
                AltTextEventRead::Resize => {
                    self.unread_bytes(&[0x1b]);
                    let size = self.refresh_terminal_size()?;
                    trace_terminal_event(&TerminalEvent::Resize(size), "alt-byte-resize");
                    return Ok(TerminalInputRead::Event(TerminalEvent::Resize(size)));
                }
                AltTextEventRead::ExternalInput => {
                    self.unread_bytes(&[0x1b]);
                    return Ok(TerminalInputRead::ExternalInput);
                }
            }
        }

        let mut suffix = vec![next_byte];

        loop {
            if let Some(event) =
                decode_known_escape_sequence_with_capabilities(self.capabilities, &suffix)
            {
                if is_known_escape_prefix_of_longer_with_capabilities(self.capabilities, &suffix) {
                    match self.read_byte_with_timeout(
                        ESCAPE_SEQUENCE_CONTINUATION_TIMEOUT_MS,
                        external_input_fd,
                    )? {
                        ByteRead::Byte(byte) => {
                            suffix.push(byte);
                            continue;
                        }
                        ByteRead::Timeout => {}
                        ByteRead::Resize => {
                            self.unread_bytes(&suffix);
                            self.unread_bytes(&[0x1b]);
                            let size = self.refresh_terminal_size()?;
                            trace_terminal_event(
                                &TerminalEvent::Resize(size),
                                "escape-ambiguous-resize",
                            );
                            return Ok(TerminalInputRead::Event(TerminalEvent::Resize(size)));
                        }
                        ByteRead::ExternalInput => {
                            self.unread_bytes(&suffix);
                            self.unread_bytes(&[0x1b]);
                            return Ok(TerminalInputRead::ExternalInput);
                        }
                    }
                }
                let mut bytes = Vec::with_capacity(suffix.len() + 1);
                bytes.push(0x1b);
                bytes.extend_from_slice(&suffix);
                let event = self.normalize_linux_console_event(event, &bytes, linux_modifiers);
                trace_bytes("escape-sequence", &bytes, &event);
                return Ok(TerminalInputRead::Event(event));
            }

            if suffix == BRACKETED_PASTE_START {
                return self.read_bracketed_paste_event(external_input_fd);
            }

            if !is_known_escape_prefix_with_capabilities(self.capabilities, &suffix)
                || suffix.len() >= ESCAPE_SEQUENCE_MAX_BYTES
            {
                let event = TerminalEvent::Key(KeyEvent {
                    code: KeyCode::Escape,
                    modifiers: Modifiers::default(),
                });
                let mut bytes = Vec::with_capacity(suffix.len() + 1);
                bytes.push(0x1b);
                bytes.extend_from_slice(&suffix);
                trace_bytes("escape-rejected", &bytes, &event);
                self.unread_bytes(&suffix);
                return Ok(TerminalInputRead::Event(event));
            }

            let next_byte = match self.read_byte_with_timeout(
                ESCAPE_SEQUENCE_CONTINUATION_TIMEOUT_MS,
                external_input_fd,
            )? {
                ByteRead::Byte(byte) => byte,
                ByteRead::Timeout => {
                    self.unread_bytes(&suffix);
                    let event = TerminalEvent::Key(KeyEvent {
                        code: KeyCode::Escape,
                        modifiers: Modifiers::default(),
                    });
                    trace_bytes("escape-prefix-timeout", &[0x1b], &event);
                    return Ok(TerminalInputRead::Event(event));
                }
                ByteRead::Resize => {
                    self.unread_bytes(&suffix);
                    self.unread_bytes(&[0x1b]);
                    let size = self.refresh_terminal_size()?;
                    trace_terminal_event(&TerminalEvent::Resize(size), "escape-prefix-resize");
                    return Ok(TerminalInputRead::Event(TerminalEvent::Resize(size)));
                }
                ByteRead::ExternalInput => {
                    self.unread_bytes(&suffix);
                    self.unread_bytes(&[0x1b]);
                    return Ok(TerminalInputRead::ExternalInput);
                }
            };

            suffix.push(next_byte);
        }
    }

    fn read_bracketed_paste_event(
        &mut self,
        external_input_fd: Option<i32>,
    ) -> io::Result<TerminalInputRead> {
        let mut bytes = Vec::new();
        let mut suffix = VecDeque::new();

        loop {
            let byte = match self.read_byte_blocking(external_input_fd)? {
                ByteRead::Byte(byte) => byte,
                ByteRead::Resize => continue,
                ByteRead::Timeout => unreachable!("blocking reads do not time out"),
                ByteRead::ExternalInput => return Ok(TerminalInputRead::ExternalInput),
            };

            suffix.push_back(byte);
            if suffix.len() > BRACKETED_PASTE_END.len() {
                let Some(front) = suffix.pop_front() else {
                    continue;
                };
                bytes.push(front);
            }

            if suffix.len() == BRACKETED_PASTE_END.len()
                && suffix
                    .iter()
                    .copied()
                    .eq(BRACKETED_PASTE_END.iter().copied())
            {
                break;
            }
        }

        self.queue_bracketed_paste_bytes(&bytes);
        if let Some(event) = self.pending_events.pop_front() {
            return Ok(TerminalInputRead::Event(event));
        }

        self.read_terminal_event_from_stdin(
            external_input_fd,
            false,
            None,
            #[cfg(target_os = "linux")]
            false,
            #[cfg(target_os = "linux")]
            None,
        )
    }

    fn read_freebsd_console_event(
        &mut self,
        external_input_fd: Option<i32>,
        keymap: Option<&FreeBsdConsoleKeyMap>,
    ) -> io::Result<TerminalInputRead> {
        loop {
            let byte = match self.read_byte_blocking(external_input_fd)? {
                ByteRead::Byte(byte) => byte,
                ByteRead::Resize => {
                    let size = self.refresh_terminal_size()?;
                    trace_terminal_event(&TerminalEvent::Resize(size), "freebsd-console-resize");
                    return Ok(TerminalInputRead::Event(TerminalEvent::Resize(size)));
                }
                ByteRead::Timeout => unreachable!("blocking reads do not time out"),
                ByteRead::ExternalInput => return Ok(TerminalInputRead::ExternalInput),
            };

            if let Some(event) = self.freebsd_console_input.decode_byte(byte, keymap) {
                trace_bytes("freebsd-console-code", &[byte], &event);
                return Ok(TerminalInputRead::Event(event));
            }
        }
    }

    fn read_freebsd_console_event_with_timeout(
        &mut self,
        mut timeout_ms: i32,
        external_input_fd: Option<i32>,
        keymap: Option<&FreeBsdConsoleKeyMap>,
    ) -> io::Result<TerminalInputRead> {
        loop {
            let before = std::time::Instant::now();
            let byte = match self.read_byte_with_timeout(timeout_ms, external_input_fd)? {
                ByteRead::Byte(byte) => byte,
                ByteRead::Resize => {
                    let size = self.refresh_terminal_size()?;
                    trace_terminal_event(&TerminalEvent::Resize(size), "freebsd-console-resize");
                    return Ok(TerminalInputRead::Event(TerminalEvent::Resize(size)));
                }
                ByteRead::Timeout => return Ok(TerminalInputRead::Timeout),
                ByteRead::ExternalInput => return Ok(TerminalInputRead::ExternalInput),
            };

            if let Some(event) = self.freebsd_console_input.decode_byte(byte, keymap) {
                trace_bytes("freebsd-console-code", &[byte], &event);
                return Ok(TerminalInputRead::Event(event));
            }

            let elapsed_ms = before.elapsed().as_millis().clamp(0, i32::MAX as u128) as i32;
            timeout_ms = timeout_ms.saturating_sub(elapsed_ms);
            if timeout_ms == 0 {
                return Ok(TerminalInputRead::Timeout);
            }
        }
    }

    #[cfg(target_os = "linux")]
    fn read_linux_console_event(
        &mut self,
        external_input_fd: Option<i32>,
        keymap: Option<&LinuxConsoleKeyMap>,
    ) -> io::Result<TerminalInputRead> {
        loop {
            let byte = match self.read_byte_blocking(external_input_fd)? {
                ByteRead::Byte(byte) => byte,
                ByteRead::Resize => {
                    let size = self.refresh_terminal_size()?;
                    trace_terminal_event(&TerminalEvent::Resize(size), "linux-console-resize");
                    return Ok(TerminalInputRead::Event(TerminalEvent::Resize(size)));
                }
                ByteRead::Timeout => unreachable!("blocking reads do not time out"),
                ByteRead::ExternalInput => return Ok(TerminalInputRead::ExternalInput),
            };

            if let Some(event) = self.linux_console_input.decode_byte(byte, keymap) {
                trace_bytes("linux-console-code", &[byte], &event);
                return Ok(TerminalInputRead::Event(event));
            }
        }
    }

    #[cfg(target_os = "linux")]
    fn read_linux_console_event_with_timeout(
        &mut self,
        mut timeout_ms: i32,
        external_input_fd: Option<i32>,
        keymap: Option<&LinuxConsoleKeyMap>,
    ) -> io::Result<TerminalInputRead> {
        loop {
            let before = std::time::Instant::now();
            let byte = match self.read_byte_with_timeout(timeout_ms, external_input_fd)? {
                ByteRead::Byte(byte) => byte,
                ByteRead::Resize => {
                    let size = self.refresh_terminal_size()?;
                    trace_terminal_event(&TerminalEvent::Resize(size), "linux-console-resize");
                    return Ok(TerminalInputRead::Event(TerminalEvent::Resize(size)));
                }
                ByteRead::Timeout => return Ok(TerminalInputRead::Timeout),
                ByteRead::ExternalInput => return Ok(TerminalInputRead::ExternalInput),
            };

            if let Some(event) = self.linux_console_input.decode_byte(byte, keymap) {
                trace_bytes("linux-console-code", &[byte], &event);
                return Ok(TerminalInputRead::Event(event));
            }

            let elapsed_ms = before.elapsed().as_millis().clamp(0, i32::MAX as u128) as i32;
            timeout_ms = timeout_ms.saturating_sub(elapsed_ms);
            if timeout_ms == 0 {
                return Ok(TerminalInputRead::Timeout);
            }
        }
    }

    fn queue_bracketed_paste_bytes(&mut self, bytes: &[u8]) {
        let text = String::from_utf8_lossy(bytes);
        let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
        self.pending_events
            .extend(normalized.chars().map(bracketed_paste_char_event));
    }

    fn read_byte_blocking(&mut self, external_input_fd: Option<i32>) -> io::Result<ByteRead> {
        if let Some(byte) = self.pending_input.pop_front() {
            return Ok(ByteRead::Byte(byte));
        }

        match wait_for_input(libc::STDIN_FILENO, external_input_fd, -1)? {
            WaitStatus::Ready => {}
            WaitStatus::Timeout => unreachable!("blocking waits do not time out"),
            WaitStatus::Resize => return Ok(ByteRead::Resize),
            WaitStatus::ExternalInput => return Ok(ByteRead::ExternalInput),
        }

        read_stdin_byte_blocking()
    }

    fn read_byte_with_timeout(
        &mut self,
        timeout_ms: i32,
        external_input_fd: Option<i32>,
    ) -> io::Result<ByteRead> {
        if let Some(byte) = self.pending_input.pop_front() {
            return Ok(ByteRead::Byte(byte));
        }

        match wait_for_input(libc::STDIN_FILENO, external_input_fd, timeout_ms)? {
            WaitStatus::Ready => {}
            WaitStatus::Timeout => return Ok(ByteRead::Timeout),
            WaitStatus::Resize => return Ok(ByteRead::Resize),
            WaitStatus::ExternalInput => return Ok(ByteRead::ExternalInput),
        }

        read_stdin_byte_blocking()
    }

    fn unread_bytes(&mut self, bytes: &[u8]) {
        for byte in bytes.iter().rev() {
            self.pending_input.push_front(*byte);
        }
    }

    fn read_text_event(
        &mut self,
        first_byte: u8,
        external_input_fd: Option<i32>,
    ) -> io::Result<TextEventRead> {
        if self.uses_console_meta_bytes()
            && let Some(event) = decode_meta_byte(first_byte)
        {
            return Ok(TextEventRead::Event(vec![first_byte], event));
        }

        let expected_len = utf8_sequence_len(first_byte).unwrap_or(1);
        let mut bytes = vec![first_byte];

        for _ in 1..expected_len {
            match self.read_byte_blocking(external_input_fd)? {
                ByteRead::Byte(byte) => bytes.push(byte),
                ByteRead::Resize => {
                    self.unread_bytes(&bytes);
                    let size = self.refresh_terminal_size()?;
                    return Ok(TextEventRead::Event(
                        Vec::new(),
                        TerminalEvent::Resize(size),
                    ));
                }
                ByteRead::Timeout => unreachable!("blocking reads do not time out"),
                ByteRead::ExternalInput => {
                    self.unread_bytes(&bytes);
                    return Ok(TextEventRead::ExternalInput);
                }
            }
        }

        let event = decode_text_bytes(&bytes).unwrap_or_else(|| decode_byte(first_byte));
        Ok(TextEventRead::Event(bytes, event))
    }

    fn uses_console_meta_bytes(&self) -> bool {
        matches!(
            self.capabilities.family,
            TerminalFamily::FreeBsdConsole | TerminalFamily::LinuxConsole
        )
    }

    fn read_alt_text_event(
        &mut self,
        first_byte: u8,
        external_input_fd: Option<i32>,
    ) -> io::Result<AltTextEventRead> {
        let expected_len = utf8_sequence_len(first_byte).unwrap_or(1);
        let mut bytes = vec![first_byte];

        for _ in 1..expected_len {
            let next_byte = match self.read_byte_with_timeout(
                ESCAPE_SEQUENCE_CONTINUATION_TIMEOUT_MS,
                external_input_fd,
            )? {
                ByteRead::Byte(byte) => byte,
                ByteRead::Timeout => return Ok(AltTextEventRead::Event(bytes, None)),
                ByteRead::Resize => {
                    self.unread_bytes(&bytes);
                    return Ok(AltTextEventRead::Resize);
                }
                ByteRead::ExternalInput => {
                    self.unread_bytes(&bytes);
                    return Ok(AltTextEventRead::ExternalInput);
                }
            };
            bytes.push(next_byte);
        }

        Ok(AltTextEventRead::Event(
            bytes.clone(),
            decode_alt_bytes(&bytes),
        ))
    }
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn apply_linux_console_shift_state(
    event: TerminalEvent,
    linux_modifiers: Modifiers,
) -> TerminalEvent {
    let TerminalEvent::Key(mut key) = event else {
        return event;
    };

    if !key_accepts_linux_console_shift_state(key.code) {
        return TerminalEvent::Key(key);
    }

    if linux_modifiers.shift && !key.modifiers.shift {
        key.code = match key.code {
            // The default Linux console keymap emits the same strings for
            // Shift+F1/F2 as plain F11/F12; the sampled shift state is the
            // only reliable way to separate those cases.
            KeyCode::Function(11) => KeyCode::Function(1),
            KeyCode::Function(12) => KeyCode::Function(2),
            code => code,
        };
    }

    key.modifiers.shift |= linux_modifiers.shift;
    key.modifiers.control |= linux_modifiers.control;
    key.modifiers.alt |= linux_modifiers.alt;
    TerminalEvent::Key(key)
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
const fn key_accepts_linux_console_shift_state(code: KeyCode) -> bool {
    matches!(
        code,
        KeyCode::BackTab
            | KeyCode::Up
            | KeyCode::Down
            | KeyCode::Left
            | KeyCode::Right
            | KeyCode::Home
            | KeyCode::End
            | KeyCode::PageUp
            | KeyCode::PageDown
            | KeyCode::Insert
            | KeyCode::Delete
            | KeyCode::Function(_)
    )
}

#[cfg(target_os = "linux")]
fn linux_console_shift_state_modifiers(fd: libc::c_int) -> Option<Modifiers> {
    const TIOCL_GETSHIFTSTATE: u8 = 6;
    const KG_SHIFT: u8 = 0;
    const KG_CTRL: u8 = 2;
    const KG_ALT: u8 = 3;
    const KG_SHIFTL: u8 = 4;
    const KG_SHIFTR: u8 = 5;
    const KG_CTRLL: u8 = 6;
    const KG_CTRLR: u8 = 7;

    let mut state = TIOCL_GETSHIFTSTATE;
    // SAFETY: Linux `TIOCLINUX` subcode 6 expects a pointer to one byte holding
    // the subcode and writes the current shift-state bits back into it.
    let result = unsafe { libc::ioctl(fd, libc::TIOCLINUX, &mut state) };
    if result != 0 {
        return None;
    }

    Some(Modifiers {
        shift: linux_console_shift_bit(state, KG_SHIFT)
            || linux_console_shift_bit(state, KG_SHIFTL)
            || linux_console_shift_bit(state, KG_SHIFTR),
        control: linux_console_shift_bit(state, KG_CTRL)
            || linux_console_shift_bit(state, KG_CTRLL)
            || linux_console_shift_bit(state, KG_CTRLR),
        alt: linux_console_shift_bit(state, KG_ALT),
    })
}

#[cfg(target_os = "linux")]
const fn linux_console_shift_bit(state: u8, bit: u8) -> bool {
    state & (1 << bit) != 0
}

impl InputDriver for AnsiInputDriver {
    fn enter(&mut self) -> io::Result<()> {
        self.platform.enter(self.capabilities, self.options)?;
        if self.platform.freebsd_console_keyboard_active() {
            self.backend.reset_freebsd_console_input();
        }
        #[cfg(target_os = "linux")]
        if self.platform.linux_console_keyboard_active() {
            self.backend.reset_linux_console_input();
        }
        Ok(())
    }

    fn exit(&mut self) -> io::Result<()> {
        self.platform.exit();
        Ok(())
    }

    fn read_event(&mut self) -> io::Result<Event> {
        loop {
            if self.platform.external_input_event_pending()
                && let Some(event) = self.platform.read_external_input_event()?
            {
                return event
                    .into_runtime_event()
                    .ok_or_else(|| io::Error::other("ANSI input produced an unroutable event"));
            }
            let external_input_fd = self.platform.external_input_fd();
            let freebsd_console_keyboard_active = self.platform.freebsd_console_keyboard_active();
            let freebsd_keymap = self.platform.freebsd_console_keymap();
            #[cfg(target_os = "linux")]
            let linux_console_keyboard_active = self.platform.linux_console_keyboard_active();
            #[cfg(target_os = "linux")]
            let linux_keymap = self.platform.linux_console_keymap();
            let event = match self.backend.read_terminal_event_from_stdin(
                external_input_fd,
                freebsd_console_keyboard_active,
                freebsd_keymap,
                #[cfg(target_os = "linux")]
                linux_console_keyboard_active,
                #[cfg(target_os = "linux")]
                linux_keymap,
            )? {
                TerminalInputRead::Event(event) => event,
                TerminalInputRead::ExternalInput => {
                    if let Some(event) = self.platform.read_external_input_event()? {
                        event
                    } else {
                        continue;
                    }
                }
                TerminalInputRead::Timeout => unreachable!("blocking reads do not time out"),
            };
            return event
                .into_runtime_event()
                .ok_or_else(|| io::Error::other("ANSI input produced an unroutable event"));
        }
    }

    fn supports_event_timeout(&self) -> bool {
        true
    }

    fn read_event_timeout(&mut self, timeout: Duration) -> io::Result<Option<Event>> {
        loop {
            if self.platform.external_input_event_pending()
                && let Some(event) = self.platform.read_external_input_event()?
            {
                return event
                    .into_runtime_event()
                    .ok_or_else(|| io::Error::other("ANSI input produced an unroutable event"))
                    .map(Some);
            }
            let external_input_fd = self.platform.external_input_fd();
            let freebsd_console_keyboard_active = self.platform.freebsd_console_keyboard_active();
            let freebsd_keymap = self.platform.freebsd_console_keymap();
            #[cfg(target_os = "linux")]
            let linux_console_keyboard_active = self.platform.linux_console_keyboard_active();
            #[cfg(target_os = "linux")]
            let linux_keymap = self.platform.linux_console_keymap();
            let event = match self.backend.read_terminal_event_with_timeout(
                timeout,
                external_input_fd,
                freebsd_console_keyboard_active,
                freebsd_keymap,
                #[cfg(target_os = "linux")]
                linux_console_keyboard_active,
                #[cfg(target_os = "linux")]
                linux_keymap,
            )? {
                TerminalInputRead::Event(event) => event,
                TerminalInputRead::Timeout => return Ok(None),
                TerminalInputRead::ExternalInput => {
                    if let Some(event) = self.platform.read_external_input_event()? {
                        event
                    } else {
                        continue;
                    }
                }
            };
            return event
                .into_runtime_event()
                .ok_or_else(|| io::Error::other("ANSI input produced an unroutable event"))
                .map(Some);
        }
    }
}

impl OutputDriver for AnsiOutputDriver {
    fn enter(&mut self) -> io::Result<()> {
        self.platform.enter(self.capabilities, self.options)
    }

    fn exit(&mut self) -> io::Result<()> {
        self.platform.exit();
        Ok(())
    }

    fn finish_session(&mut self) -> io::Result<()> {
        self.platform
            .finish_session(self.capabilities, self.options)
    }

    fn invalidate_render_cache(&mut self) {
        self.backend.invalidate_render_cache();
    }

    fn blank_for_resize(&mut self, size: Size) -> io::Result<bool> {
        let _ = size;
        let stdout = io::stdout();
        let handle = stdout.lock();
        let mut handle = io::BufWriter::new(handle);
        self.backend.blank_for_resize(&mut handle)?;
        Ok(true)
    }

    fn size(&mut self) -> io::Result<Size> {
        self.backend.refresh_terminal_size()
    }

    fn uses_software_mouse_cursor(&self) -> bool {
        self.capabilities.family == TerminalFamily::LinuxConsole
            && self.capabilities.mouse_reporting
    }

    fn render(&mut self, surface: &Surface, cursor_position: Option<Point>) -> io::Result<()> {
        let stdout = io::stdout();
        let handle = stdout.lock();
        let mut handle = io::BufWriter::new(handle);
        #[cfg(target_os = "linux")]
        if let Some((color_table, preserve_ansi16_slots)) = self.platform.apply_color_table_16(
            self.capabilities,
            surface.color_table_16(),
            &mut handle,
        )? {
            self.backend
                .set_color_table_16(color_table, preserve_ansi16_slots);
        }
        self.backend
            .render_to(&mut handle, surface, cursor_position)
    }
}

#[cfg(test)]
mod tests {
    use super::{
        AnsiInputSession, AnsiOutputSession, apply_linux_console_shift_state, ensure_tty_fd,
    };
    use crate::{
        core::{KeyCode, KeyEvent, Modifiers},
        driver::{TerminalCapabilities, TerminalEvent, TerminalSessionOptions},
    };

    #[test]
    fn linux_console_cmap_conversion_round_trips_all_sixteen_colors() {
        let table = crate::core::ColorTable16::new(std::array::from_fn(|index| {
            [index as u8, index as u8 + 16, index as u8 + 32]
        }));
        let cmap = super::color_table_to_linux_cmap(table);

        assert_eq!(&cmap[3..6], &[1, 17, 33]);
        assert_eq!(&cmap[12..15], &[4, 20, 36]);

        assert_eq!(super::color_table_from_linux_cmap(cmap), table);
    }

    #[test]
    fn linux_console_palette_sequences_use_logical_ansi_order() {
        let table = crate::core::ColorTable16::new(std::array::from_fn(|index| {
            [index as u8, index as u8 + 16, index as u8 + 32]
        }));
        let command = super::linux_console_palette_command(Some(table));

        assert!(command.starts_with(b"\x1b]P0001020"));
        assert!(command.windows(10).any(|part| part == b"\x1b]P4041424"));
        assert!(command.ends_with(b"\x1b]Pf0f1f2f"));
        assert_eq!(super::linux_console_palette_command(None), b"\x1b]R");
    }

    #[test]
    fn linux_console_palette_state_noops_and_resets_to_default() {
        let default = super::super::color::ANSI16_COLOR_TABLE;
        let custom = crate::core::ColorTable16::new([[0x23, 0x45, 0x67]; 16]);
        let mut state = super::LinuxConsolePaletteState {
            default,
            active_custom: None,
        };
        let mut output = Vec::new();

        assert_eq!(state.apply(Some(custom), &mut output).unwrap(), custom);
        let activation_len = output.len();
        assert_eq!(state.apply(Some(custom), &mut output).unwrap(), custom);
        assert_eq!(output.len(), activation_len);
        assert_eq!(state.apply(None, &mut output).unwrap(), default);
        assert!(output.ends_with(b"\x1b]R"));
        let reset_len = output.len();
        state.reset(&mut output).unwrap();
        assert_eq!(output.len(), reset_len);
    }

    #[test]
    fn linux_console_palette_activation_failure_falls_back_and_resets() {
        struct FailOnce {
            failed: bool,
            output: Vec<u8>,
        }

        impl std::io::Write for FailOnce {
            fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
                if !self.failed {
                    self.failed = true;
                    return Err(std::io::Error::other("intentional palette failure"));
                }
                self.output.extend_from_slice(bytes);
                Ok(bytes.len())
            }

            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }

        let default = super::super::color::ANSI16_COLOR_TABLE;
        let custom = crate::core::ColorTable16::new([[0x23, 0x45, 0x67]; 16]);
        let mut state = super::LinuxConsolePaletteState {
            default,
            active_custom: None,
        };
        let mut writer = FailOnce {
            failed: false,
            output: Vec::new(),
        };

        assert!(state.apply(Some(custom), &mut writer).is_err());
        assert_eq!(state.active_table(), default);
        assert_eq!(writer.output, b"\x1b]R");
    }

    #[test]
    fn input_session_exit_unwinds_nesting_without_terminal_guards() {
        let mut session = AnsiInputSession {
            nesting: 2,
            ..AnsiInputSession::default()
        };

        session.exit();
        assert_eq!(session.nesting, 1);

        session.exit();
        assert_eq!(session.nesting, 0);

        session.exit();
        assert_eq!(session.nesting, 0);
    }

    #[test]
    fn input_session_reports_no_external_input_without_gpm_session() {
        let mut session = AnsiInputSession::default();

        assert_eq!(session.external_input_fd(), None);
        assert_eq!(session.read_external_input_event().unwrap(), None);
    }

    #[test]
    fn output_session_exit_unwinds_nesting_without_terminal_guards() {
        let mut session = AnsiOutputSession {
            nesting: 2,
            ..AnsiOutputSession::default()
        };

        session.exit();
        assert_eq!(session.nesting, 1);

        session.exit();
        assert_eq!(session.nesting, 0);

        session.exit();
        assert_eq!(session.nesting, 0);
    }

    #[test]
    fn output_finish_session_skips_clear_when_option_disabled() {
        let mut session = AnsiOutputSession {
            nesting: 1,
            ..AnsiOutputSession::default()
        };
        let options = TerminalSessionOptions {
            clear_on_finish: false,
            ..TerminalSessionOptions::default()
        };

        session
            .finish_session(TerminalCapabilities::xterm_like(), options)
            .unwrap();
    }

    #[test]
    fn ensure_tty_fd_reports_not_connected_for_invalid_fd() {
        let error = ensure_tty_fd(-1, "test fd").expect_err("invalid fd is not a tty");
        assert_eq!(error.kind(), std::io::ErrorKind::NotConnected);
        assert!(error.to_string().contains("test fd"));
    }

    #[test]
    fn output_session_only_clears_on_outermost_finish() {
        let session = AnsiOutputSession {
            nesting: 0,
            ..AnsiOutputSession::default()
        };
        assert!(!session.should_clear_on_finish(TerminalSessionOptions::default()));

        let session = AnsiOutputSession {
            nesting: 1,
            ..AnsiOutputSession::default()
        };
        assert!(session.should_clear_on_finish(TerminalSessionOptions::default()));

        let session = AnsiOutputSession {
            nesting: 2,
            ..AnsiOutputSession::default()
        };
        assert!(!session.should_clear_on_finish(TerminalSessionOptions::default()));
    }

    #[test]
    fn output_session_respects_clear_on_finish_option() {
        let session = AnsiOutputSession {
            nesting: 1,
            ..AnsiOutputSession::default()
        };
        let options = TerminalSessionOptions {
            clear_on_finish: false,
            ..TerminalSessionOptions::default()
        };
        assert!(!session.should_clear_on_finish(options));
    }

    #[test]
    fn linux_console_shift_state_merges_function_key_modifiers() {
        let event = TerminalEvent::Key(KeyEvent {
            code: KeyCode::Function(5),
            modifiers: Modifiers::default(),
        });
        let modifiers = Modifiers {
            shift: false,
            control: true,
            alt: false,
        };

        assert_eq!(
            apply_linux_console_shift_state(event, modifiers),
            TerminalEvent::Key(KeyEvent {
                code: KeyCode::Function(5),
                modifiers,
            })
        );
    }

    #[test]
    fn linux_console_shift_state_preserves_existing_escape_modifiers() {
        let event = TerminalEvent::Key(KeyEvent {
            code: KeyCode::Function(6),
            modifiers: Modifiers {
                shift: true,
                control: false,
                alt: false,
            },
        });
        let modifiers = Modifiers {
            shift: false,
            control: true,
            alt: false,
        };

        assert_eq!(
            apply_linux_console_shift_state(event, modifiers),
            TerminalEvent::Key(KeyEvent {
                code: KeyCode::Function(6),
                modifiers: Modifiers {
                    shift: true,
                    control: true,
                    alt: false,
                },
            })
        );
    }

    #[test]
    fn linux_console_shift_state_disambiguates_shift_f1_from_f11() {
        let event = TerminalEvent::Key(KeyEvent {
            code: KeyCode::Function(11),
            modifiers: Modifiers::default(),
        });
        let modifiers = Modifiers {
            shift: true,
            control: false,
            alt: false,
        };

        assert_eq!(
            apply_linux_console_shift_state(event, modifiers),
            TerminalEvent::Key(KeyEvent {
                code: KeyCode::Function(1),
                modifiers,
            })
        );
    }

    #[test]
    fn linux_console_shift_state_ignores_printable_text() {
        let event = TerminalEvent::Key(KeyEvent {
            code: KeyCode::Char('A'),
            modifiers: Modifiers::default(),
        });
        let modifiers = Modifiers {
            shift: true,
            control: false,
            alt: false,
        };

        assert_eq!(apply_linux_console_shift_state(event, modifiers), event);
    }
}
